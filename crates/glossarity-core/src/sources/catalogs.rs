//! Installed gettext catalogs.
//!
//! Applications ship `.mo` files that map English to each language. We read
//! them all and turn the mapping around.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Meaning, Source};
use crate::Application;
use crate::formats::{ki18n, mo};
use crate::index::Index;
use crate::template::PLURAL;

#[derive(Debug, Default)]
pub struct Catalogs {
    index: Index,
}

impl Catalogs {
    /// Reads every catalog of `language`, such as `ko` or `zh_TW`, below the
    /// data directories, with the meanings in `target`, or in English if there
    /// is none. Missing directories and damaged files are skipped.
    pub fn load(data_directories: &[PathBuf], language: &str, target: &str) -> Self {
        let mut catalogs = Self::default();
        for data_directory in data_directories {
            let locale = data_directory.join("locale");
            let directory = |language| locale.join(language).join("LC_MESSAGES");
            let files = fs::read_dir(directory(language)).into_iter().flatten();
            for path in files.flatten().map(|entry| entry.path()) {
                if path.extension().is_none_or(|extension| extension != "mo") {
                    continue;
                }
                let (Some(name), Some(file)) = (path.file_stem(), path.file_name()) else {
                    continue;
                };
                let meanings = read(&directory(target).join(file)).into_iter().collect();
                catalogs.add(&name.to_string_lossy(), read(&path), &meanings);
            }
        }
        catalogs
    }

    /// Number of different labels.
    pub fn labels(&self) -> usize {
        self.index.labels()
    }

    fn add(&mut self, name: &str, labels: Messages, meanings: &HashMap<String, String>) {
        let mut pairs = Vec::new();
        for (identifier, label) in labels {
            let meaning = meanings.get(&identifier).filter(|text| !text.is_empty());
            let meaning = meaning.map_or_else(|| mo::original(&identifier), String::as_str);
            for (form, label) in label.split(PLURAL).enumerate() {
                // The first form is for one thing, or for any number in
                // languages without plural.
                let meaning = match form {
                    0 => meaning,
                    _ => meaning.rsplit(PLURAL).next().unwrap_or(meaning),
                };
                let labels = ki18n::variants(label).into_iter();
                pairs.extend(labels.map(|label| (meaning.to_owned(), label)));
            }
        }
        self.index.add(name, pairs);
    }
}

/// Texts with their identifiers.
type Messages = Vec<(String, String)>;

fn read(path: &Path) -> Messages {
    let data = fs::read(path).ok();
    data.and_then(|data| mo::parse(&data)).unwrap_or_default()
}

impl Source for Catalogs {
    fn look_up(&self, label: &str, application: &Application) -> Vec<Meaning> {
        self.index.look_up(label, application, "catalog")
    }
}

#[cfg(test)]
mod tests {
    use super::Catalogs;
    use crate::Application;
    use crate::formats::mo::build;
    use crate::sources::Source;

    #[test]
    fn catalogs_of_the_language_are_loaded_from_every_directory() {
        let (system, local) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let write = |root: &std::path::Path, language: &str, name: &str, message| {
            let directory = root.join("locale").join(language).join("LC_MESSAGES");
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(directory.join(name), build(&[message])).unwrap();
        };
        write(system.path(), "ko", "dolphin.mo", ("Cut", "잘라내기"));
        write(system.path(), "ja", "dolphin.mo", ("Copy", "コピー"));
        write(local.path(), "ko", "other.mo", ("&Copy", "복사(&C)"));
        let directories = [
            "/does/not/exist".into(),
            system.path().into(),
            local.path().into(),
        ];

        let catalogs = Catalogs::load(&directories, "ko", "en");

        assert_eq!(catalogs.labels(), 2);
        let dolphin = Application::new(1, "dolphin");
        let cut = catalogs.look_up("잘라내기", &dolphin);
        assert_eq!((cut[0].text.as_str(), cut[0].own), ("Cut", true));
        let copy = catalogs.look_up("복사(C)", &dolphin);
        assert_eq!((copy[0].text.as_str(), copy[0].own), ("Copy", false));
    }

    #[test]
    fn meanings_use_the_target_language_or_english() {
        let data = tempfile::tempdir().unwrap();
        let write = |language: &str, messages: &[(&str, &str)]| {
            let directory = data
                .path()
                .join("locale")
                .join(language)
                .join("LC_MESSAGES");
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(directory.join("a.mo"), build(messages)).unwrap();
        };
        write(
            "ko",
            &[
                ("menu\x04Open", "열기"),
                ("state\x04Open", "열림"),
                ("Cut", "잘라내기"),
            ],
        );
        write(
            "fr",
            &[
                ("menu\x04Open", "Ouvrir"),
                ("state\x04Open", "Ouvert"),
                ("Cut", ""),
            ],
        );

        let catalogs = Catalogs::load(&[data.path().into()], "ko", "fr");

        let look_up = |label| {
            catalogs.look_up(label, &Application::new(1, "a"))[0]
                .text
                .clone()
        };
        assert_eq!(look_up("열기"), "Ouvrir");
        assert_eq!(look_up("열림"), "Ouvert");
        assert_eq!(look_up("잘라내기"), "Cut");
    }

    #[test]
    fn plural_forms_and_particles_are_labels_of_their_own() {
        let data = tempfile::tempdir().unwrap();
        let directory = data.path().join("locale/ko/LC_MESSAGES");
        std::fs::create_dir_all(&directory).unwrap();
        let messages = [
            ("%1 file\0%1 files", "%1 fichier\0%1 fichiers"),
            ("Open &with %1", "%1(으)로 열기(&W)|/|%1$[으 %1]로 열기(&W)"),
        ];
        std::fs::write(directory.join("a.mo"), build(&messages)).unwrap();
        let catalogs = Catalogs::load(&[data.path().into()], "ko", "en");
        for (label, expected) in [
            ("1 fichier", "1 file"),
            ("3 fichiers", "3 files"),
            ("Kate로 열기", "Open with Kate"),
            ("그림판으로 열기", "Open with 그림판"),
            ("Zed(으)로 열기", "Open with Zed"),
        ] {
            let found = catalogs.look_up(label, &Application::new(1, "a"));
            assert!(
                found.iter().any(|meaning| meaning.text == expected),
                "{label}: {found:?}"
            );
        }
    }
}
