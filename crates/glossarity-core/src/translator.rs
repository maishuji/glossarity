//! Combines the sources into one short answer.

use std::collections::HashMap;

use crate::Application;
use crate::sources::{Meaning, Source};

pub const MAX_RESULTS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub text: String,
    /// Kind of source it comes from. The first source wins if several agree.
    pub source: &'static str,
}

/// Looks a label up in every source.
pub struct Translator {
    sources: Vec<Box<dyn Source + Send + Sync>>,
}

#[derive(Default)]
struct Candidate {
    own: bool,
    count: usize,
    source: &'static str,
    spellings: HashMap<String, usize>,
}

impl Translator {
    pub fn new(sources: Vec<Box<dyn Source + Send + Sync>>) -> Self {
        Self { sources }
    }

    /// Returns up to three translations: those from the application itself
    /// first, then the most frequent ones. Only the closest matches count, so
    /// `%s(으)로 열기` hides `%s 열기`.
    pub fn look_up(&self, label: &str, application: &Application) -> Vec<Translation> {
        // "Save As" and "Save as" are one answer.
        let mut candidates: HashMap<String, Candidate> = HashMap::new();
        let sources = self.sources.iter();
        let mut meanings: Vec<_> = sources
            .flat_map(|source| source.look_up(label, application))
            .collect();
        let closest = meanings.iter().map(|meaning| meaning.fixed_letters).max();
        meanings.retain(|meaning| Some(meaning.fixed_letters) == closest);
        for Meaning {
            text, own, source, ..
        } in meanings
        {
            let candidate = candidates
                .entry(text.to_lowercase())
                .or_insert_with(|| Candidate {
                    source,
                    ..Candidate::default()
                });
            candidate.own |= own;
            candidate.count += 1;
            *candidate.spellings.entry(text).or_default() += 1;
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
                let source = candidate.source;
                let spellings = candidate.spellings.into_iter();
                let (text, _) = spellings.max_by(|(a, m), (b, n)| (m, a).cmp(&(n, b)))?;
                Some(Translation { text, source })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Translator;
    use crate::Application;
    use crate::sources::{Meaning, Source, WHOLE_LABEL};

    /// Answers every label with the same meanings. A `%` stands for a value.
    struct Fixed(&'static str, &'static [(&'static str, bool)]);

    impl Source for Fixed {
        fn look_up(&self, _: &str, _: &Application) -> Vec<Meaning> {
            let meaning = |&(text, own): &(&str, bool)| Meaning {
                text: text.to_owned(),
                own,
                source: self.0,
                fixed_letters: if text.contains('%') {
                    text.len()
                } else {
                    WHOLE_LABEL
                },
            };
            self.1.iter().map(meaning).collect()
        }
    }

    fn answer(sources: Vec<Fixed>) -> Vec<(String, &'static str)> {
        let boxed = sources.into_iter().map(|s| Box::new(s) as _).collect();
        let translations =
            Translator::new(boxed).look_up("되돌리기", &Application::new(1, "dolphin"));
        translations
            .into_iter()
            .map(|t| (t.text, t.source))
            .collect()
    }

    #[test]
    fn own_meanings_come_first_then_the_most_frequent_of_all_sources() {
        let first = Fixed("a", &[("Redo", false), ("Roll Back", false)]);
        let second = Fixed("b", &[("Redo", false), ("Undo", true), ("Reset", false)]);
        assert_eq!(
            answer(vec![first, second]),
            [
                ("Undo".to_owned(), "b"),
                ("Redo".to_owned(), "a"),
                ("Reset".to_owned(), "b")
            ]
        );
    }

    #[test]
    fn capitalisation_does_not_create_duplicates() {
        let source = Fixed(
            "a",
            &[("Save as", false), ("Save As", false), ("Save As", false)],
        );
        assert_eq!(answer(vec![source]), [("Save As".to_owned(), "a")]);
    }

    #[test]
    fn only_the_closest_matches_count() {
        let values = Fixed("a", &[("Open %", true), ("Open with %", false)]);
        assert_eq!(answer(vec![values]), [("Open with %".to_owned(), "a")]);
        let values = Fixed("a", &[("Open with %", true)]);
        let whole = Fixed("b", &[("Undo", false)]);
        assert_eq!(answer(vec![values, whole]), [("Undo".to_owned(), "b")]);
    }

    #[test]
    fn nothing_found_is_an_empty_answer() {
        assert!(answer(vec![Fixed("a", &[])]).is_empty());
        assert!(answer(Vec::new()).is_empty());
    }
}
