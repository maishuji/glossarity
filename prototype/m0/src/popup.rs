//! A small window near the pointer. It bypasses the window manager, never takes
//! focus and lets the mouse through, so an open menu does not notice it.

use std::error::Error;
use std::time::{Duration, Instant};

use x11rb::COPY_DEPTH_FROM_PARENT;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::*;

const PADDING: u16 = 10;
const OFFSET: i32 = 18;
const VISIBLE_FOR: Duration = Duration::from_secs(4);
/// Fonts of the X server, largest first. They cover Western text only; the real
/// application needs a proper text renderer.
const FONTS: [&[u8]; 2] = [b"10x20", b"fixed"];

pub struct Popup {
    window: Window,
    root: Window,
    screen: (u16, u16),
    gc: Gcontext,
    font: Font,
    ascent: u16,
    line_height: u16,
    lines: Vec<Vec<u8>>,
    hide_at: Option<Instant>,
}

impl Popup {
    pub fn new(conn: &impl Connection, screen: &Screen) -> Result<Self, Box<dyn Error>> {
        let font = conn.generate_id()?;
        let mut found = false;
        for name in FONTS {
            found = conn.open_font(font, name)?.check().is_ok();
            if found {
                break;
            }
        }
        if !found {
            return Err("no usable X font".into());
        }
        let extents = conn.query_text_extents(font, &[])?.reply()?;
        let window = conn.generate_id()?;
        let attributes = CreateWindowAux::new()
            .override_redirect(1)
            .background_pixel(screen.black_pixel)
            .event_mask(EventMask::EXPOSURE);
        conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            screen.root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &attributes,
        )?
        .check()?;
        // An empty input region sends every click to whatever is underneath.
        conn.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &[],
        )?
        .check()?;
        let gc = conn.generate_id()?;
        let colors = CreateGCAux::new()
            .font(font)
            .foreground(screen.white_pixel)
            .background(screen.black_pixel);
        conn.create_gc(gc, window, &colors)?.check()?;
        Ok(Self {
            window,
            root: screen.root,
            screen: (screen.width_in_pixels, screen.height_in_pixels),
            gc,
            font,
            ascent: extents.font_ascent.unsigned_abs(),
            line_height: (extents.font_ascent + extents.font_descent).unsigned_abs(),
            lines: Vec::new(),
            hide_at: None,
        })
    }

    pub fn show(&mut self, conn: &impl Connection, lines: &[&str]) -> Result<(), Box<dyn Error>> {
        self.lines = lines.iter().map(|line| latin1(line)).collect();
        let mut text_width = 0;
        for line in &self.lines {
            let chars: Vec<_> = line
                .iter()
                .map(|&byte2| Char2b { byte1: 0, byte2 })
                .collect();
            let extents = conn.query_text_extents(self.font, &chars)?.reply()?;
            text_width = text_width.max(extents.overall_width);
        }
        let width = u16::try_from(text_width)? + 2 * PADDING;
        let height = self.line_height * u16::try_from(self.lines.len())? + 2 * PADDING;
        let pointer = conn.query_pointer(self.root)?.reply()?;
        let geometry = ConfigureWindowAux::new()
            .x(place(pointer.root_x, width, self.screen.0))
            .y(place(pointer.root_y, height, self.screen.1))
            .width(u32::from(width))
            .height(u32::from(height))
            .stack_mode(StackMode::ABOVE);
        conn.configure_window(self.window, &geometry)?;
        conn.map_window(self.window)?;
        self.draw(conn)?;
        self.hide_at = Some(Instant::now() + VISIBLE_FOR);
        Ok(())
    }

    pub fn handle(&self, conn: &impl Connection, event: &Event) -> Result<(), Box<dyn Error>> {
        if matches!(event, Event::Expose(e) if e.window == self.window) {
            self.draw(conn)?;
        }
        Ok(())
    }

    /// Hides the popup when its time is over. Call it regularly.
    pub fn tick(&mut self, conn: &impl Connection) -> Result<(), Box<dyn Error>> {
        if self.hide_at.is_some_and(|at| Instant::now() >= at) {
            conn.unmap_window(self.window)?;
            self.hide_at = None;
        }
        Ok(())
    }

    fn draw(&self, conn: &impl Connection) -> Result<(), Box<dyn Error>> {
        conn.clear_area(false, self.window, 0, 0, 0, 0)?;
        let mut baseline = PADDING + self.ascent;
        for line in &self.lines {
            conn.image_text8(self.window, self.gc, PADDING as i16, baseline as i16, line)?;
            baseline += self.line_height;
        }
        Ok(())
    }
}

/// Puts the popup after the pointer, or before it when there is no room.
fn place(pointer: i16, size: u16, screen: u16) -> i32 {
    let (pointer, size) = (i32::from(pointer), i32::from(size));
    let after = pointer + OFFSET;
    if after + size <= i32::from(screen) {
        after
    } else {
        (pointer - OFFSET - size).max(0)
    }
}

/// The X request accepts one byte per character and at most 255 of them.
fn latin1(text: &str) -> Vec<u8> {
    text.chars()
        .take(80)
        .map(|c| u8::try_from(c).unwrap_or(b'?'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn popup_stays_on_screen() {
        assert_eq!(place(100, 50, 800), 118);
        assert_eq!(place(780, 50, 800), 712);
        assert_eq!(place(10, 900, 800), 0);
    }
}
