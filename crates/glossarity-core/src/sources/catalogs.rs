//! Installed gettext catalogs.
//!
//! Applications ship `.mo` files that map English to each language. We read
//! them all and turn the mapping around.

use std::fs;
use std::path::PathBuf;

use super::{Meaning, Source};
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
        self.index.add(name, parse(data).unwrap_or_default());
    }
}

impl Source for Catalogs {
    fn look_up(&self, label: &str, application: &str) -> Vec<Meaning> {
        self.index.look_up(label, application, "catalog")
    }
}

/// Reads a gettext `.mo` file as (original, translation) pairs.
fn parse(data: &[u8]) -> Option<Vec<(String, String)>> {
    let bytes =
        |at: usize| -> Option<[u8; 4]> { data.get(at..at.checked_add(4)?)?.try_into().ok() };
    let read: fn([u8; 4]) -> u32 = match bytes(0)? {
        [0xde, 0x12, 0x04, 0x95] => u32::from_le_bytes,
        [0x95, 0x04, 0x12, 0xde] => u32::from_be_bytes,
        _ => return None,
    };
    let number = |at: usize| bytes(at).map(|b| read(b) as usize);
    let string = |table: usize, i: usize| {
        let entry = table.checked_add(i.checked_mul(8)?)?;
        let (length, start) = (number(entry)?, number(entry.checked_add(4)?)?);
        std::str::from_utf8(data.get(start..start.checked_add(length)?)?).ok()
    };
    let (count, originals, translations) = (number(8)?, number(12)?, number(16)?);
    let mut messages = Vec::new();
    for i in 0..count.min(data.len() / 16) {
        let (Some(original), Some(translation)) = (string(originals, i), string(translations, i))
        else {
            continue;
        };
        // Layout: context \x04 singular \0 plural
        let original = original.rsplit('\x04').next().unwrap_or_default();
        let first = |text: &str| text.split('\0').next().unwrap_or_default().to_owned();
        let (original, translation) = (first(original), first(translation));
        // The entry without an original holds the file's metadata.
        if !original.is_empty() {
            messages.push((original, translation));
        }
    }
    Some(messages)
}

#[cfg(test)]
mod tests {
    use super::{Catalogs, parse};
    use crate::sources::Source;

    fn catalog(messages: &[(&str, &str)]) -> Vec<u8> {
        let count = messages.len() as u32;
        let (mut table, mut strings) = (Vec::new(), Vec::new());
        let start = 28 + 16 * count;
        let originals = messages.iter().map(|m| m.0);
        for text in originals.chain(messages.iter().map(|m| m.1)) {
            table.extend((text.len() as u32).to_le_bytes());
            table.extend((start + strings.len() as u32).to_le_bytes());
            strings.extend(text.bytes().chain([0]));
        }
        let header = [0x9504_12de, 0, count, 28, 28 + 8 * count, 0, 0];
        let mut data: Vec<u8> = header.iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
        data.extend(table);
        data.extend(strings);
        data
    }

    #[test]
    fn context_plural_and_metadata_are_handled() {
        let data = catalog(&[
            ("", "Language: ko\n"),
            ("@action\x04Cut", "잘라내기"),
            ("%1 file\0%1 files", "파일 %1개"),
        ]);
        let expected = [("Cut", "잘라내기"), ("%1 file", "파일 %1개")];
        let messages = parse(&data).unwrap();
        assert!(
            messages
                .iter()
                .map(|(a, b)| (a.as_str(), b.as_str()))
                .eq(expected)
        );
    }

    #[test]
    fn catalogs_of_the_language_are_loaded_from_every_directory() {
        let (system, local) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let write = |root: &std::path::Path, language: &str, name: &str, message| {
            let directory = root.join("locale").join(language).join("LC_MESSAGES");
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(directory.join(name), catalog(&[message])).unwrap();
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
        let cut = catalogs.look_up("잘라내기", "dolphin");
        assert_eq!((cut[0].text.as_str(), cut[0].own), ("Cut", true));
        let copy = catalogs.look_up("복사(C)", "dolphin");
        assert_eq!((copy[0].text.as_str(), copy[0].own), ("Copy", false));
    }

    #[test]
    fn damaged_files_do_not_panic() {
        let data = catalog(&[("Cut", "잘라내기"), ("Copy", "복사")]);
        for length in 0..data.len() {
            let _ = parse(&data[..length]);
        }
        assert!(parse(b"not a catalog at all").is_none());
    }
}
