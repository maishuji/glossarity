//! From a translated label back to its original text.

use std::collections::HashMap;

use crate::Application;
use crate::formats::Pairs;
use crate::label::clean;
use crate::sources::Meaning;

#[derive(Debug)]
struct Original {
    text: String,
    /// Index of the file's name in `Index::files`.
    file: usize,
}

#[derive(Debug, Default)]
pub struct Index {
    files: Vec<String>,
    originals: HashMap<String, Vec<Original>>,
}

impl Index {
    /// Adds the (original, translation) pairs of one file.
    pub fn add(&mut self, file: &str, pairs: Pairs) {
        let number = self.files.len();
        self.files.push(file.to_owned());
        for (original, translation) in pairs {
            let (label, text) = (clean(&translation), clean(&original));
            if !label.is_empty() && !text.is_empty() {
                let original = Original { text, file: number };
                self.originals.entry(label).or_default().push(original);
            }
        }
    }

    pub fn labels(&self) -> usize {
        self.originals.len()
    }

    /// Returns one meaning for each time the label occurs.
    pub fn look_up(
        &self,
        label: &str,
        application: &Application,
        source: &'static str,
    ) -> Vec<Meaning> {
        let originals = self.originals.get(&clean(label)).into_iter().flatten();
        originals
            .map(|original| Meaning {
                text: original.text.clone(),
                own: self.files[original.file] == application.name(),
                source,
            })
            .collect()
    }
}
