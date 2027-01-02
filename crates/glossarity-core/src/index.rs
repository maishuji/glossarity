//! From a translated label back to its original text.

use std::collections::HashMap;

use crate::Application;
use crate::formats::Pairs;
use crate::label::{clean, without_end};
use crate::sources::{Meaning, WHOLE_LABEL};
use crate::template::{PLURAL, Template};

/// Longer texts with values are messages, not labels.
const MAX_TEMPLATE_LENGTH: usize = 300;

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
    /// Labels with values, each with the index of its file.
    templates: Vec<(Template, usize)>,
}

impl Index {
    /// Adds the (original, translation) pairs of one file. An original may hold
    /// several plural forms, separated by [`PLURAL`].
    pub fn add(&mut self, file: &str, pairs: Pairs) {
        let number = self.files.len();
        self.files.push(file.to_owned());
        for (original, translation) in pairs {
            let label = clean(&translation);
            let forms: Vec<_> = original.split(PLURAL).map(clean).collect();
            if label.len() <= MAX_TEMPLATE_LENGTH
                && let Some(template) = Template::new(&label, &forms.join("\0"))
            {
                self.templates.push((template, number));
                continue;
            }
            let text = forms.into_iter().next().unwrap_or_default();
            if !label.is_empty() && !text.is_empty() {
                let original = Original { text, file: number };
                self.originals.entry(label).or_default().push(original);
            }
        }
    }

    pub fn labels(&self) -> usize {
        self.originals.len() + self.templates.len()
    }

    /// Returns one meaning for each time the label occurs. Labels with values
    /// are only searched if the whole label is unknown.
    pub fn look_up(
        &self,
        label: &str,
        application: &Application,
        source: &'static str,
    ) -> Vec<Meaning> {
        let meaning = |text, file: usize, fixed_letters| Meaning {
            text,
            own: self.files[file] == application.name(),
            source,
            fixed_letters,
        };
        let cleaned = clean(label);
        if let Some(originals) = self.originals.get(&cleaned) {
            let originals = originals.iter();
            return originals
                .map(|original| meaning(original.text.clone(), original.file, WHOLE_LABEL))
                .collect();
        }
        // Names of files keep their `_` and `&`, unless these mark a shortcut.
        let raw = without_end(label);
        let templates = self.templates.iter();
        templates
            .filter_map(|(template, file)| {
                let own = self.files[*file] == application.name();
                let text = template
                    .fill(raw, own)
                    .or_else(|| template.fill(&cleaned, own))?;
                Some(meaning(text, *file, template.fixed_letters()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Index;
    use crate::Application;

    fn look_up(label: &str) -> Vec<String> {
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        let mut index = Index::default();
        index.add(
            "nautilus",
            vec![
                pair("Open With %s", "%s(으)로 열기(_O)"),
                pair("Open %s", "%s 열기"),
                pair("Open Folder", "폴더 열기"),
                pair("%d _item\0%d _items", "항목 %d개"),
            ],
        );
        let meanings = index.look_up(label, &Application::new(1, "nautilus"), "catalog");
        meanings.into_iter().map(|meaning| meaning.text).collect()
    }

    #[test]
    fn labels_with_values_are_found() {
        let all = ["Open With Zed", "Open Zed(으)로"];
        assert_eq!(look_up("Zed(으)로 열기(O)"), all);
        assert_eq!(look_up("my_file 열기"), ["Open my_file"]);
        assert_eq!(look_up("항목 2개"), ["2 items"]);
        assert!(look_up("Zed 닫기").is_empty());
    }

    #[test]
    fn a_whole_label_hides_the_ones_with_values() {
        assert_eq!(look_up("폴더 열기"), ["Open Folder"]);
    }
}
