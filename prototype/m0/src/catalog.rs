//! Finds the English original of a label in installed gettext catalogs.
//!
//! Applications ship `.mo` files that map English to each language. We read
//! them all and turn the mapping around.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

pub const MAX_RESULTS: usize = 3;

#[derive(Debug)]
struct Original {
    text: String,
    /// Index of the catalog in `Index::catalogs`.
    catalog: usize,
}

#[derive(Debug, Default)]
pub struct Index {
    catalogs: Vec<String>,
    originals: HashMap<String, Vec<Original>>,
}

impl Index {
    /// Reads every catalog of a directory such as `/usr/share/locale/ko/LC_MESSAGES`.
    /// Damaged files are skipped.
    pub fn load(directory: &Path) -> io::Result<Self> {
        let mut index = Self::default();
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.extension().is_none_or(|extension| extension != "mo") {
                continue;
            }
            let (Some(name), Ok(data)) = (path.file_stem(), fs::read(&path)) else {
                continue;
            };
            index.add(&name.to_string_lossy(), &data);
        }
        Ok(index)
    }

    pub fn labels(&self) -> usize {
        self.originals.len()
    }

    pub fn catalogs(&self) -> usize {
        self.catalogs.len()
    }

    fn add(&mut self, name: &str, data: &[u8]) {
        let Some(messages) = parse(data) else { return };
        let catalog = self.catalogs.len();
        self.catalogs.push(name.to_owned());
        for (original, translation) in messages {
            let (label, text) = (clean(&translation), clean(&original));
            if !label.is_empty() && !text.is_empty() {
                self.originals
                    .entry(label)
                    .or_default()
                    .push(Original { text, catalog });
            }
        }
    }

    /// Returns up to three originals: those from the application's own catalog
    /// first, then the most frequent ones.
    pub fn look_up(&self, label: &str, application: &str) -> Vec<String> {
        #[derive(Default)]
        struct Candidate<'a> {
            own: bool,
            count: usize,
            spellings: HashMap<&'a str, usize>,
        }
        // "Save As" and "Save as" are one answer.
        let mut candidates: HashMap<String, Candidate> = HashMap::new();
        for original in self.originals.get(&clean(label)).into_iter().flatten() {
            let candidate = candidates.entry(original.text.to_lowercase()).or_default();
            candidate.own |= self.catalogs[original.catalog] == application;
            candidate.count += 1;
            *candidate.spellings.entry(&original.text).or_default() += 1;
        }
        let mut ranked: Vec<_> = candidates.into_iter().collect();
        ranked.sort_by(|(a_text, a), (b_text, b)| {
            (b.own, b.count)
                .cmp(&(a.own, a.count))
                .then_with(|| a_text.cmp(b_text))
        });
        ranked
            .into_iter()
            .take(MAX_RESULTS)
            .filter_map(|(_, candidate)| {
                let best = candidate
                    .spellings
                    .into_iter()
                    .max_by_key(|&(text, n)| (n, text));
                best.map(|(text, _)| text.to_owned())
            })
            .collect()
    }
}

/// Removes what differs between a catalog entry and the label on screen:
/// shortcut markers such as `(&F)`, `(F)`, `&` and `_`, and a final ellipsis.
fn clean(text: &str) -> String {
    let mut text = text.trim();
    text = text.trim_end_matches(['.', '…']).trim_end();
    if let Some(start) = text.strip_suffix(')').and_then(|t| t.rfind('(')) {
        let inside = text[start + 1..text.len() - 1].trim_start_matches(['&', '_']);
        if inside.len() == 1 && inside.chars().all(|c| c.is_ascii_alphanumeric()) {
            text = text[..start].trim_end();
        }
    }
    let mut text = text.replace("&&", "\0").replace('&', "").replace('\0', "&");
    // One underscore marks a GTK shortcut; several usually belong to an identifier.
    if text.matches('_').count() == 1 {
        text = text.replace('_', "");
    }
    text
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
    use super::{Index, clean, parse};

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
    fn labels_match_with_and_without_shortcut_markers() {
        for text in [
            "새 창(&W)",
            "새 창(W)",
            "새 창(_W)...",
            "새 창(W)…",
            " 새 창 ",
        ] {
            assert_eq!(clean(text), "새 창");
        }
        assert_eq!(clean("&New Window"), "New Window");
        assert_eq!(clean("Cu_t"), "Cut");
        assert_eq!(clean("Copy && Paste"), "Copy & Paste");
        assert_eq!(clean("크기 (KB)"), "크기 (KB)");
        assert_eq!(clean("my_file_name"), "my_file_name");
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
    fn own_catalog_comes_first_then_the_most_frequent() {
        let mut index = Index::default();
        index.add("a", &catalog(&[("Revert", "되돌리기")]));
        index.add("b", &catalog(&[("Revert", "되돌리기")]));
        index.add("dolphin", &catalog(&[("&Undo", "되돌리기(&U)")]));
        index.add("c", &catalog(&[("Redo", "되돌리기")]));
        index.add("d", &catalog(&[("Roll Back", "되돌리기")]));
        assert_eq!(
            index.look_up("되돌리기", "dolphin"),
            ["Undo", "Revert", "Redo"]
        );
        assert_eq!(
            index.look_up("되돌리기", "other"),
            ["Revert", "Redo", "Roll Back"]
        );
        assert!(index.look_up("없음", "dolphin").is_empty());
    }

    #[test]
    fn capitalisation_does_not_create_duplicates() {
        let mut index = Index::default();
        index.add("a", &catalog(&[("Save As", "다른 이름으로 저장")]));
        index.add("b", &catalog(&[("Save As", "다른 이름으로 저장")]));
        index.add("c", &catalog(&[("Save as", "다른 이름으로 저장")]));
        assert_eq!(index.look_up("다른 이름으로 저장", ""), ["Save As"]);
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
