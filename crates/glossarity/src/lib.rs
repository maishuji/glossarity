//! Translates the interface label under the mouse pointer.

pub mod application;
pub mod draw;
pub mod geometry;
pub mod reader;
/// Everything that depends on X11 stays in this module (ADR 0006).
pub mod x11;
