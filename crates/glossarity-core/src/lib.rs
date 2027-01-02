//! Desktop-independent logic of Glossarity: recognising the shortcut and
//! finding what a label means. Nothing here may depend on a desktop library.

mod application;
pub mod formats;
pub mod gesture;
mod index;
pub mod integrations;
mod label;
pub mod languages;
pub mod settings;
pub mod sources;
mod template;
mod translator;

pub use application::Application;
pub use settings::Settings;
pub use translator::{MAX_RESULTS, Translation, Translator};
