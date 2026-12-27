//! Positions shared by the platform code and the label reader.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x.saturating_add(self.width)).contains(&x)
            && (self.y..self.y.saturating_add(self.height)).contains(&y)
    }
}

/// The pointer position and the window below it, in physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub x: i32,
    pub y: i32,
    pub pid: u32,
    pub window: Rect,
    /// The window without the shadow that GTK applications draw around it.
    pub visible: Rect,
    /// A menu or another window that the window manager does not handle.
    pub popup: bool,
}
