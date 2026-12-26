//! Applications that keep their translations in a place of their own.
//!
//! Most applications need nothing here: the shared catalogs and desktop files
//! are read for all of them. To support one that is not covered:
//!
//! 1. Add a module with a type that implements [`Integration`].
//! 2. Read the files with a parser from [`crate::formats`]; add one if needed.
//! 3. List the type in [`all`].

mod anki;

use std::collections::HashMap;
use std::error::Error;
use std::sync::{Mutex, PoisonError};

use crate::Application;
use crate::formats::Pairs;
use crate::index::Index;
use crate::sources::{Meaning, Source};

/// Knows where one application keeps its texts.
pub trait Integration {
    fn name(&self) -> &'static str;

    /// Says if this is the application. It is called for every lookup, so it
    /// must be quick and must not read files.
    fn recognises(&self, application: &Application) -> bool;

    /// Reads the texts as (text in `target`, text in `language`) pairs. Texts
    /// missing in `target` are given in English.
    fn load(
        &self,
        application: &Application,
        language: &str,
        target: &str,
    ) -> Result<Pairs, Box<dyn Error>>;
}

type Shared = Box<dyn Integration + Send + Sync>;

/// Every supported application.
pub fn all() -> Vec<Shared> {
    vec![Box::new(anki::Anki)]
}

/// Finds meanings in the texts of the application that shows the label.
///
/// Texts are read at the first lookup in each running program, from the version
/// that is running. Applications that are not used cost nothing.
pub struct ApplicationTexts {
    integrations: Vec<Shared>,
    language: String,
    target: String,
    /// The latest process of each application, with its texts.
    loaded: Mutex<HashMap<&'static str, (u32, Index)>>,
}

impl ApplicationTexts {
    pub fn new(integrations: Vec<Shared>, language: &str, target: &str) -> Self {
        Self {
            integrations,
            language: language.to_owned(),
            target: target.to_owned(),
            loaded: Mutex::default(),
        }
    }
}

impl Source for ApplicationTexts {
    fn look_up(&self, label: &str, application: &Application) -> Vec<Meaning> {
        let mut integrations = self.integrations.iter();
        let Some(integration) = integrations.find(|known| known.recognises(application)) else {
            return Vec::new();
        };
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        let (pid, index) = loaded.entry(integration.name()).or_default();
        if *pid != application.pid() {
            // A failure leaves an empty index, so it is not repeated each time.
            (*pid, *index) = (application.pid(), Index::default());
            match integration.load(application, &self.language, &self.target) {
                Ok(pairs) => index.add(application.name(), pairs),
                Err(error) => log::warn!("no texts from {}: {error}", integration.name()),
            }
        }
        index.look_up(label, application, "application")
    }
}

/// Joins two languages of texts that share identifiers. `translated` gives the
/// labels; the first of `originals` that has the identifier gives the meaning.
fn join(translated: Vec<(String, String)>, originals: &[HashMap<String, String>]) -> Pairs {
    let pairs = translated.into_iter().filter_map(|(id, label)| {
        let original = originals.iter().find_map(|texts| texts.get(&id))?;
        Some((original.clone(), label))
    });
    pairs.collect()
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{ApplicationTexts, Integration, join};
    use crate::Application;
    use crate::formats::Pairs;
    use crate::sources::Source;

    /// Counts how often its texts are read.
    struct Fake {
        loads: Arc<AtomicUsize>,
        works: bool,
    }

    impl Integration for Fake {
        fn name(&self) -> &'static str {
            "fake"
        }

        fn recognises(&self, application: &Application) -> bool {
            application.name() == "fake"
        }

        fn load(&self, _: &Application, _: &str, _: &str) -> Result<Pairs, Box<dyn Error>> {
            self.loads.fetch_add(1, Ordering::Relaxed);
            if !self.works {
                return Err("moved".into());
            }
            Ok(vec![("Deck".to_owned(), "덱".to_owned())])
        }
    }

    fn source(works: bool) -> (ApplicationTexts, Arc<AtomicUsize>) {
        let loads = Arc::new(AtomicUsize::new(0));
        let fake = Fake {
            loads: Arc::clone(&loads),
            works,
        };
        (
            ApplicationTexts::new(vec![Box::new(fake)], "ko", "en"),
            loads,
        )
    }

    #[test]
    fn only_the_application_itself_uses_its_texts() {
        let (source, loads) = source(true);
        assert!(
            source
                .look_up("덱", &Application::new(1, "other"))
                .is_empty()
        );
        assert_eq!(loads.load(Ordering::Relaxed), 0);
        let found = source.look_up("덱", &Application::new(1, "fake"));
        assert_eq!((found[0].text.as_str(), found[0].own), ("Deck", true));
    }

    #[test]
    fn texts_are_read_once_for_each_process() {
        let (source, loads) = source(true);
        for pid in [1, 1, 1, 2, 2] {
            assert_eq!(
                source.look_up("덱", &Application::new(pid, "fake")).len(),
                1
            );
        }
        assert_eq!(loads.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn a_failure_is_not_retried_at_every_lookup() {
        let (source, loads) = source(false);
        for _ in 0..3 {
            assert!(
                source
                    .look_up("덱", &Application::new(1, "fake"))
                    .is_empty()
            );
        }
        assert_eq!(loads.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn missing_texts_fall_back_to_the_next_language() {
        let text = |id: &str, text: &str| (id.to_owned(), text.to_owned());
        let korean = vec![text("add", "추가"), text("deck", "덱"), text("old", "옛")];
        let french = [text("add", "Ajouter")].into();
        let english = [text("add", "Add"), text("deck", "Deck")].into();
        let expected = [text("Ajouter", "추가"), text("Deck", "덱")];
        assert_eq!(join(korean, &[french, english]), expected);
    }
}
