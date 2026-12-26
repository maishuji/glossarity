//! Desktop-independent logic of Glossarity: recognising the shortcut and
//! finding what a label means. Nothing here may depend on a desktop library.

pub mod gesture;
mod index;
mod label;
pub mod sources;
mod translator;

pub use translator::{MAX_RESULTS, Translation, Translator};
