//! Formats in which applications store their texts.
//!
//! Each module turns the content of a file into texts. It knows neither where
//! the file comes from nor which application uses it.

pub mod desktop_entry;
pub mod mo;

/// Texts as (original, translation).
pub type Pairs = Vec<(String, String)>;
