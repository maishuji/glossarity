//! Throwaway Windows prototype, see `docs/windows-prototype.md`.
#![cfg(windows)]

pub mod app;
pub mod languages;
pub mod popup;
pub mod reader;
pub mod resources;
pub mod shortcut;
pub mod translations;
pub mod tray;
pub mod trigger;

/// Value of an option such as `--from fr-FR`, removed from the arguments.
pub fn option(arguments: &mut Vec<String>, name: &str) -> Option<String> {
    let at = arguments.iter().position(|argument| argument == name)?;
    arguments.remove(at);
    (at < arguments.len()).then(|| arguments.remove(at))
}

/// True if a flag such as `--files` is present. It is removed.
pub fn flag(arguments: &mut Vec<String>, name: &str) -> bool {
    let at = arguments.iter().position(|argument| argument == name);
    at.map(|at| arguments.remove(at)).is_some()
}
