//! Translates the interface label under the mouse pointer.

pub mod background;
pub mod control;
pub mod draw;
pub mod geometry;
pub mod reader;
pub mod settings_window;
pub mod tray;
/// Everything that depends on X11 stays in this module (ADR 0006).
pub mod x11;

/// Language of the interface. Only Korean is supported in version 1.0.
pub const LANGUAGE: &str = "ko";
