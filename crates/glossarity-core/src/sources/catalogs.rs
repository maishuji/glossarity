//! Installed gettext catalogs.
//!
//! Applications ship `.mo` files that map English to each language. We read
//! them all and turn the mapping around.

use std::fs;
use std::path::PathBuf;

use super::{Meaning, Source};
use crate::Application;
use crate::formats::mo;
use crate::index::Index;

#[derive(Debug, Default)]
pub struct Catalogs {
    index: Index,
}

impl Catalogs {
    /// Reads every catalog of `language`, such as `ko` or `zh_TW`, below the
    /// data directories. Missing directories and damaged files are skipped.
    pub fn load(data_directories: &[PathBuf], language: &str) -> Self {
        let mut catalogs = Self::default();
        for data_directory in data_directories {
            let directory = data_directory
                .join("locale")
                .join(language)
                .join("LC_MESSAGES");
            for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|extension| extension != "mo") {
                    continue;
                }
                if let (Some(name), Ok(data)) = (path.file_stem(), fs::read(&path)) {
                    catalogs.add(&name.to_string_lossy(), &data);
                }
            }
        }
        catalogs
    }

    /// Number of different labels.
    pub fn labels(&self) -> usize {
        self.index.labels()
    }

    fn add(&mut self, name: &str, data: &[u8]) {
        self.index.add(name, mo::parse(data).unwrap_or_default());
    }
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

        let catalogs = Catalogs::load(&directories, "ko");

        assert_eq!(catalogs.labels(), 2);
        let dolphin = Application::new(1, "dolphin");
        let cut = catalogs.look_up("잘라내기", &dolphin);
        assert_eq!((cut[0].text.as_str(), cut[0].own), ("Cut", true));
        let copy = catalogs.look_up("복사(C)", &dolphin);
        assert_eq!((copy[0].text.as_str(), copy[0].own), ("Copy", false));
    }
}
