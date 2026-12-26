//! Positions shared by the platform code and the label reader.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The pointer position and the window below it, in physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub x: i32,
    pub y: i32,
    pub pid: u32,
    pub window: Rect,
}
