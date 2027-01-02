//! Formats in which applications store their texts.
//!
//! Each module turns the content of a file into texts. It knows neither where
//! the file comes from nor which application uses it.

pub mod desktop_entry;
pub mod fluent;
pub mod ki18n;
pub mod mo;
pub mod rust_tables;

/// Texts as (original, translation).
pub type Pairs = Vec<(String, String)>;
