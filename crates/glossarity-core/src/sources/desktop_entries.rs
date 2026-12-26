//! Names and descriptions in `.desktop` files: applications, launcher
//! categories, settings pages and actions added to Dolphin's menus.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Meaning, Source};
use crate::index::Index;

/// Where KDE and other desktops keep these files, below a data directory.
const DIRECTORIES: [&str; 7] = [
    "applications",
    "desktop-directories",
    "kio/servicemenus",
    "kservices5",
    "plasma",
    "solid/actions",
    "systemsettings/categories",
];

/// Keys whose values are shown on screen.
const KEYS: [&str; 3] = ["Name", "GenericName", "Comment"];

#[derive(Debug, Default)]
pub struct DesktopEntries {
    index: Index,
}

impl DesktopEntries {
    /// Reads the labels translated to `language`, such as `ko` or `zh_TW`.
    /// Missing directories and unreadable files are skipped.
    pub fn load(data_directories: &[PathBuf], language: &str) -> Self {
        let mut entries = Self::default();
        for data_directory in data_directories {
            for directory in DIRECTORIES {
                entries.add_directory(&data_directory.join(directory), language);
            }
        }
        entries
    }

    /// Number of different labels.
    pub fn labels(&self) -> usize {
        self.index.labels()
    }

    fn add_directory(&mut self, directory: &Path, language: &str) {
        for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
            let path = entry.path();
            // Links to directories are not followed: they could form a loop.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                self.add_directory(&path, language);
            } else if path.extension().is_some_and(is_entry)
                && let (Some(name), Ok(text)) = (path.file_stem(), fs::read_to_string(&path))
            {
                self.index
                    .add(&name.to_string_lossy(), parse(&text, language));
            }
        }
    }
}

impl Source for DesktopEntries {
    fn look_up(&self, label: &str, application: &str) -> Vec<Meaning> {
        self.index.look_up(label, application, "desktop file")
    }
}

fn is_entry(extension: &OsStr) -> bool {
    // Launcher categories use `.directory`.
    extension == "desktop" || extension == "directory"
}

/// Reads one file as (original, translation) pairs.
fn parse(text: &str, language: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    // The same key can appear in every group, so each group is read alone.
    for group in text.split("\n[") {
        let mut labels = [const { (None, None) }; KEYS.len()];
        for line in group.lines() {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let name = name.trim();
            for (key, (original, translation)) in KEYS.iter().zip(&mut labels) {
                match name.strip_prefix(key) {
                    Some("") => *original = Some(value),
                    Some(suffix) if is_language(suffix, language) => *translation = Some(value),
                    _ => {}
                }
            }
        }
        pairs.extend(labels.into_iter().filter_map(|(original, translation)| {
            Some((unescape(original?.trim()), unescape(translation?.trim())))
        }));
    }
    pairs
}

/// Recognises the end of a key such as `Name[ko]`.
fn is_language(suffix: &str, language: &str) -> bool {
    let inside = suffix.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    inside == Some(language)
}

fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') => text.push('\\'),
            // Unknown escapes are kept as written.
            other => text.extend(['\\'].into_iter().chain(other)),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{DesktopEntries, parse};
    use crate::sources::Source;

    const K3B: &str = "\
[Desktop Entry]
Type=Service
Actions=CreateK3bDataProject;

[Desktop Action CreateK3bDataProject]
Exec=k3b --data %F
Name=Create data project with K3b
Name[ka]=მონაცემების პროექტის შექმნა K3b-ით
Name[ko]=K3b로 데이터 프로젝트 만들기
";

    fn pair(original: &str, translation: &str) -> (String, String) {
        (original.to_owned(), translation.to_owned())
    }

    #[test]
    fn only_the_requested_language_is_read() {
        let expected = pair(
            "Create data project with K3b",
            "K3b로 데이터 프로젝트 만들기",
        );
        assert_eq!(parse(K3B, "ko"), [expected]);
        assert!(parse(K3B, "k").is_empty());
        assert!(parse(K3B, "fr").is_empty());
    }

    #[test]
    fn each_group_keeps_its_own_labels() {
        let text = "\
[Desktop Entry]
Name[ko]=파일 관리자
Name = Files
GenericName=File Manager
Comment=Browse files
Comment[ko]=파일 탐색
[Desktop Action new]
Name[ko]=새 창
[Desktop Action other]
Name=Other
# Name[ko]=주석
";
        // The translation may come first; one without an original is dropped.
        let expected = [
            pair("Files", "파일 관리자"),
            pair("Browse files", "파일 탐색"),
        ];
        assert_eq!(parse(text, "ko"), expected);
    }

    #[test]
    fn commands_and_search_words_are_not_labels() {
        let text = "[Desktop Entry]\nExec=a\nExec[ko]=b\nKeywords=c;d;\nKeywords[ko]=e;f;\n";
        assert!(parse(text, "ko").is_empty());
    }

    #[test]
    fn escapes_are_decoded() {
        let text = "[Desktop Entry]\nName=a\\sb\\\\s\nName[ko]=가\\s나\\q\\";
        assert_eq!(parse(text, "ko"), [pair("a b\\s", "가 나\\q\\")]);
    }

    #[test]
    fn files_are_found_in_subdirectories() {
        let data = tempfile::tempdir().unwrap();
        let menus = data.path().join("kservices5/ServiceMenus");
        std::fs::create_dir_all(&menus).unwrap();
        std::fs::write(menus.join("k3b.desktop"), K3B).unwrap();
        std::fs::write(menus.join("notes.txt"), K3B).unwrap();
        std::fs::write(menus.join("damaged.desktop"), [0xff, 0xfe]).unwrap();
        // A link back to the parent must not cause an endless search.
        std::os::unix::fs::symlink(&menus, menus.join("again")).unwrap();

        let entries = DesktopEntries::load(&[data.path().into()], "ko");

        let found = entries.look_up("K3b로 데이터 프로젝트 만들기", "dolphin");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].text, "Create data project with K3b");
    }
}
