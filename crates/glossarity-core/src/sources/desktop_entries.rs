//! Names and descriptions in `.desktop` files: applications, launcher
//! categories, settings pages and actions added to Dolphin's menus.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Meaning, Source};
use crate::Application;
use crate::formats::desktop_entry;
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

#[derive(Debug, Default)]
pub struct DesktopEntries {
    index: Index,
}

impl DesktopEntries {
    /// Reads the labels translated to `language`, such as `ko` or `zh_TW`, with
    /// their meanings in `target`, or in English if there is none.
    /// Missing directories and unreadable files are skipped.
    pub fn load(data_directories: &[PathBuf], language: &str, target: &str) -> Self {
        let mut entries = Self::default();
        for data_directory in data_directories {
            for directory in DIRECTORIES {
                entries.add_directory(&data_directory.join(directory), language, target);
            }
        }
        entries
    }

    /// Number of different labels.
    pub fn labels(&self) -> usize {
        self.index.labels()
    }

    fn add_directory(&mut self, directory: &Path, language: &str, target: &str) {
        for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
            let path = entry.path();
            // Links to directories are not followed: they could form a loop.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                self.add_directory(&path, language, target);
            } else if path.extension().is_some_and(is_entry)
                && let (Some(name), Ok(text)) = (path.file_stem(), fs::read_to_string(&path))
            {
                self.index.add(
                    &name.to_string_lossy(),
                    desktop_entry::parse(&text, language, target),
                );
            }
        }
    }
}

impl Source for DesktopEntries {
    fn look_up(&self, label: &str, application: &Application) -> Vec<Meaning> {
        self.index.look_up(label, application, "desktop file")
    }
}

fn is_entry(extension: &OsStr) -> bool {
    // Launcher categories use `.directory`.
    extension == "desktop" || extension == "directory"
}

#[cfg(test)]
mod tests {
    use super::DesktopEntries;
    use crate::Application;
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

    #[test]
    fn files_are_found_in_subdirectories() {
        let data = tempfile::tempdir().unwrap();
        let menus = data.path().join("kservices5/ServiceMenus");
        std::fs::create_dir_all(&menus).unwrap();
        std::fs::write(menus.join("k3b.desktop"), K3B).unwrap();
        std::fs::write(menus.join("notes.txt"), K3B).unwrap();
        std::fs::write(menus.join("damaged.desktop"), [0xff, 0xfe]).unwrap();
        // A link back to the parent must not cause an endless search.
        #[cfg(unix)]
        std::os::unix::fs::symlink(&menus, menus.join("again")).unwrap();

        let entries = DesktopEntries::load(&[data.path().into()], "ko", "en");

        let found = entries.look_up(
            "K3b로 데이터 프로젝트 만들기",
            &Application::new(1, "dolphin"),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].text, "Create data project with K3b");
    }
}
