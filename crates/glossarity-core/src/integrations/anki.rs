//! Anki keeps its texts as Fluent files inside its compiled library.

use std::collections::HashMap;
use std::error::Error;
use std::fs;

use super::{Integration, join};
use crate::Application;
use crate::formats::rust_tables::Tables;
use crate::formats::{Pairs, fluent, rust_tables};

/// Start of the library's file name.
const LIBRARY: &str = "_rsbridge";
/// The English originals, which other languages are translated from.
const ENGLISH: &str = "templates";

pub struct Anki;

impl Integration for Anki {
    fn name(&self) -> &'static str {
        "anki"
    }

    fn recognises(&self, application: &Application) -> bool {
        application.name() == "anki"
    }

    fn load(
        &self,
        application: &Application,
        language: &str,
        target: &str,
    ) -> Result<Pairs, Box<dyn Error>> {
        let library = application.mapped_file(LIBRARY)?;
        let library = fs::read(library)?;
        let tables = rust_tables::parse(&library)?;
        pairs(&tables, language, target).ok_or_else(|| "the texts were not found".into())
    }
}

fn pairs(tables: &Tables, language: &str, target: &str) -> Option<Pairs> {
    let translated = messages(find(tables, language)?);
    let english = tables.get(ENGLISH)?;
    let originals = [find(tables, target), Some(english)].into_iter().flatten();
    let originals: Vec<HashMap<_, _>> = originals
        .map(|files| messages(files).into_iter().collect())
        .collect();
    Some(join(translated, &originals))
}

fn messages(files: &[&str]) -> Vec<(String, String)> {
    files.iter().flat_map(|file| fluent::parse(file)).collect()
}

/// Finds a language such as `ko` or `zh_TW`. Anki names some with their
/// country only, such as `sv-SE`.
fn find<'a, 'b>(tables: &'a Tables<'b>, language: &str) -> Option<&'a Vec<&'b str>> {
    if language == "en" {
        return tables.get(ENGLISH);
    }
    let language = language.replace('_', "-");
    tables.get(language.as_str()).or_else(|| {
        let mut with_country = tables.iter().filter(|(name, _)| {
            let rest = name.strip_prefix(&language);
            rest.is_some_and(|rest| rest.starts_with('-'))
        });
        with_country.next().map(|(_, files)| files)
    })
}

#[cfg(test)]
mod tests {
    use super::pairs;
    use crate::formats::rust_tables::Tables;

    fn tables() -> Tables<'static> {
        Tables::from([
            ("templates", vec!["add = Add\ndeck = Deck", "due = Due"]),
            ("ko", vec!["due = 만기", "add = 추가\ndeck = 덱"]),
            ("sv-SE", vec!["add = Lägg till"]),
        ])
    }

    fn pair(original: &str, translation: &str) -> (String, String) {
        (original.to_owned(), translation.to_owned())
    }

    #[test]
    fn texts_are_joined_across_files() {
        let expected = [pair("Due", "만기"), pair("Add", "추가"), pair("Deck", "덱")];
        assert_eq!(pairs(&tables(), "ko", "en").unwrap(), expected);
    }

    #[test]
    fn another_target_language_falls_back_to_english() {
        let expected = [
            pair("Due", "만기"),
            pair("Lägg till", "추가"),
            pair("Deck", "덱"),
        ];
        assert_eq!(pairs(&tables(), "ko", "sv").unwrap(), expected);
        assert_eq!(
            pairs(&tables(), "ko", "xx").unwrap()[1],
            pair("Add", "추가")
        );
    }

    #[test]
    fn an_unknown_language_is_reported() {
        assert!(pairs(&tables(), "xx", "en").is_none());
    }
}
