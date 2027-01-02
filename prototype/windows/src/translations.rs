//! Pairs of texts from the Windows files of two languages.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, thread};

use glossarity_core::Application;
use glossarity_core::sources::{Meaning, Source};

use crate::{languages, resources};

struct Original {
    text: String,
    /// Index in `Translations::files`.
    file: usize,
}

#[derive(Default)]
pub struct Translations {
    files: Vec<String>,
    originals: HashMap<String, Vec<Original>>,
    pub pairs: usize,
    /// Files that cannot be opened in one of the two languages.
    pub skipped: usize,
}

type Pairs = Vec<(String, String)>;

impl Translations {
    /// Reads the labels in the languages `from`, such as `ko-KR`, and their meaning
    /// in `to`.
    pub fn load(from: &[String], to: &str, menus: bool) -> Self {
        let windows = languages::windows_directory();
        let mut files = Vec::new();
        for parent in [windows.join("System32"), windows] {
            for from in from.iter().filter(|from| *from != to) {
                let entries = fs::read_dir(parent.join(from));
                for path in entries.into_iter().flatten().flatten().map(|e| e.path()) {
                    if path.extension().is_some_and(|extension| extension == "mui")
                        && let Some(name) = path.file_name()
                    {
                        let other = parent.join(to).join(name);
                        files.push((path, other));
                    }
                }
            }
        }
        let mut translations = Self::default();
        for (file, pairs) in read_all(&files, menus) {
            match pairs {
                Some(pairs) => translations.add(&files[file].0, pairs),
                None => translations.skipped += 1,
            }
        }
        translations
    }

    fn add(&mut self, path: &Path, pairs: Pairs) {
        let file = self.files.len();
        self.files.push(path.to_string_lossy().into_owned());
        self.pairs += pairs.len();
        for (label, text) in pairs {
            let original = Original { text, file };
            self.originals.entry(label).or_default().push(original);
        }
    }

    /// Texts of a label. File Explorer adds notes to the names it gives to
    /// accessibility tools, as in `Downloads (pinned)`. They are removed one by
    /// one, only while nothing is found.
    fn find(&self, label: &str) -> &[Original] {
        let mut label = clean(label);
        loop {
            if let Some(originals) = self.originals.get(&label) {
                return originals;
            }
            match without_note(&label) {
                Some(shorter) => label = clean(shorter),
                None => return &[],
            }
        }
    }

    pub fn files(&self) -> usize {
        self.files.len()
    }

    /// Meanings of a label, each with the files that contain it.
    pub fn origins(&self, label: &str) -> BTreeMap<&str, Vec<&str>> {
        let mut origins: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for original in self.find(label) {
            let files = origins.entry(&original.text).or_default();
            files.push(&self.files[original.file]);
        }
        origins
    }
}

impl Source for Translations {
    fn look_up(&self, label: &str, application: &Application) -> Vec<Meaning> {
        let meaning = |original: &Original| Meaning {
            text: original.text.clone(),
            own: is_own(&self.files[original.file], application.name()),
            source: "mui",
        };
        self.find(label).iter().map(meaning).collect()
    }
}

/// `application` is a file name such as `notepad.exe`.
fn is_own(file: &str, application: &str) -> bool {
    let name = file.rsplit('\\').next().unwrap_or_default();
    let name = name.strip_suffix(".mui").unwrap_or(name);
    name.eq_ignore_ascii_case(application)
}

/// Reads the files on several threads: opening them takes most of the time.
fn read_all(files: &[(PathBuf, PathBuf)], menus: bool) -> Vec<(usize, Option<Pairs>)> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut results = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some((from, to)) = files.get(index) else {
                return results;
            };
            results.push((index, pairs(from, to, menus)));
        }
    };
    let threads = thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let mut results: Vec<_> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let results = workers.into_iter().flat_map(|w| w.join().expect("reader"));
        results.collect()
    });
    results.sort_by_key(|(index, _)| *index);
    results
}

/// Joins two files by the place of each text.
fn pairs(from: &Path, to: &Path, menus: bool) -> Option<Pairs> {
    let labels = resources::read(from, menus).ok()?;
    let texts = resources::read(to, menus).ok()?;
    let pairs = labels.into_iter().filter_map(|(key, label)| {
        let (label, text) = (clean(&label), clean(texts.get(&key)?));
        (!label.is_empty() && !text.is_empty() && label != text).then_some((label, text))
    });
    Some(pairs.collect())
}

/// The label without the note in brackets at its end, if it has one.
fn without_note(label: &str) -> Option<&str> {
    let start = label.strip_suffix(')')?.rfind('(')?;
    let shorter = label[..start].trim_end();
    (!shorter.is_empty()).then_some(shorter)
}

/// Copy of the private `clean` in `glossarity-core/src/label.rs`. It also removes
/// the shortcut after a tab, as in `Copy\tCtrl+C`.
pub fn clean(text: &str) -> String {
    let mut text = text.split('\t').next().unwrap_or_default().trim();
    text = text.trim_end_matches(['.', '…']).trim_end();
    if let Some(start) = text.strip_suffix(')').and_then(|t| t.rfind('(')) {
        let inside = text[start + 1..text.len() - 1].trim_start_matches(['&', '_']);
        if inside.len() == 1 && inside.chars().all(|c| c.is_ascii_alphanumeric()) {
            text = text[..start].trim_end();
        }
    }
    let mut text = text.replace("&&", "\0").replace('&', "").replace('\0', "&");
    if text.matches('_').count() == 1 {
        text = text.replace('_', "");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Translations, clean, is_own};
    use std::path::Path;

    #[test]
    fn menu_shortcuts_are_removed() {
        assert_eq!(clean("&Copy\tCtrl+C"), "Copy");
        assert_eq!(clean("복사(&C)\tCtrl+C"), "복사");
        assert_eq!(clean("P&roperties..."), "Properties");
    }

    #[test]
    fn notes_are_ignored_only_when_needed() {
        let mut translations = Translations::default();
        let pair = |label: &str, text: &str| (label.to_owned(), text.to_owned());
        let pairs = vec![
            pair("Downloads", "Téléchargements"),
            pair("Copy", "Copier"),
            pair("Copy (all)", "Tout copier"),
        ];
        translations.add(Path::new("shell32.dll.mui"), pairs);
        let find = |label| {
            let found = translations.find(label);
            found.iter().map(|o| o.text.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(find("Downloads (pinned)"), ["Téléchargements"]);
        assert_eq!(find("Downloads(고정됨)"), ["Téléchargements"]);
        assert_eq!(find("Downloads (OneDrive) (pinned)"), ["Téléchargements"]);
        assert_eq!(find("Copy (all)"), ["Tout copier"]);
        assert!(find("(pinned)").is_empty());
        assert!(find("Unknown (pinned)").is_empty());
    }

    #[test]
    fn files_of_an_application_are_recognised() {
        let file = r"C:\Windows\ko-KR\explorer.exe.mui";
        assert!(is_own(file, "Explorer.EXE"));
        assert!(!is_own(file, "notepad.exe"));
        assert!(!is_own(file, ""));
    }
}
