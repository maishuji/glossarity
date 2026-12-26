//! A small window near the pointer. It bypasses the window manager, never takes
//! focus and lets the mouse through, so an open menu does not notice it.

use std::error::Error;
use std::time::{Duration, Instant};

use x11rb::COPY_DEPTH_FROM_PARENT;
use x11rb::connection::Connection;
use x11rb::image::{BitsPerPixel, Image as XImage, ImageOrder as XImageOrder, ScanlinePad};
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::*;
use x11rb::resource_manager;

use crate::draw::{Image, Renderer};

/// Text size on a desktop without scaling, slightly larger than menu text.
const TEXT_SIZE: f32 = 15.0;
/// Distance from the pointer, for the same desktop.
const OFFSET: f32 = 14.0;
const UNSCALED_DPI: f32 = 96.0;
const VISIBLE_FOR: Duration = Duration::from_secs(4);

pub struct Popup {
    window: Window,
    root: Window,
    depth: u8,
    gc: Gcontext,
    scale: f32,
    hide_at: Option<Instant>,
}

impl Popup {
    pub fn new(conn: &impl Connection, screen: &Screen) -> Result<Self, Box<dyn Error>> {
        if screen.root_depth != 24 {
            return Err(format!("unsupported color depth: {}", screen.root_depth).into());
        }
        let window = conn.generate_id()?;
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
            &CreateWindowAux::new().override_redirect(1),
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
        conn.create_gc(gc, window, &CreateGCAux::new())?.check()?;
        Ok(Self {
            window,
            root: screen.root,
            depth: screen.root_depth,
            gc,
            scale: desktop_scale(conn)?,
            hide_at: None,
        })
    }

    /// Shows a label and its translations beside the pointer.
    pub fn show(
        &mut self,
        conn: &impl Connection,
        renderer: &mut Renderer,
        label: &str,
        translations: &[&str],
    ) -> Result<(), Box<dyn Error>> {
        let pointer = conn.query_pointer(self.root)?.reply()?;
        let (x, y) = (i32::from(pointer.root_x), i32::from(pointer.root_y));
        let monitor = self.monitor_at(conn, x, y)?;
        let image = renderer.draw(
            label,
            translations,
            TEXT_SIZE * self.scale,
            u16::try_from(monitor.width)?,
        );
        let offset = (OFFSET * self.scale) as i32;
        let (width, height) = (i32::from(image.width), i32::from(image.height));
        let geometry = ConfigureWindowAux::new()
            .x(place(x, width, offset, monitor.x, monitor.width))
            .y(place(y, height, offset, monitor.y, monitor.height))
            .width(u32::from(image.width))
            .height(u32::from(image.height))
            .stack_mode(StackMode::ABOVE);
        conn.configure_window(self.window, &geometry)?;
        self.set_content(conn, image)?;
        conn.map_window(self.window)?;
        conn.flush()?;
        self.hide_at = Some(Instant::now() + VISIBLE_FOR);
        Ok(())
    }

    /// Hides the popup when its time is over. Call it regularly.
    pub fn tick(&mut self, conn: &impl Connection) -> Result<(), Box<dyn Error>> {
        if self.hide_at.is_some_and(|at| Instant::now() >= at) {
            conn.unmap_window(self.window)?;
            conn.flush()?;
            self.hide_at = None;
        }
        Ok(())
    }

    /// Makes the image the window's background, so the X server repaints it.
    fn set_content(&self, conn: &impl Connection, image: Image) -> Result<(), Box<dyn Error>> {
        let (width, height) = (image.width, image.height);
        let image = XImage::new(
            width,
            height,
            ScanlinePad::Pad32,
            self.depth,
            BitsPerPixel::B32,
            XImageOrder::LsbFirst,
            image.pixels.into(),
        )?;
        let pixmap = conn.generate_id()?;
        conn.create_pixmap(self.depth, pixmap, self.window, width, height)?;
        image
            .native(conn.setup())?
            .put(conn, pixmap, self.gc, 0, 0)?;
        let background = ChangeWindowAttributesAux::new().background_pixmap(pixmap);
        conn.change_window_attributes(self.window, &background)?;
        conn.clear_area(false, self.window, 0, 0, 0, 0)?;
        conn.free_pixmap(pixmap)?;
        Ok(())
    }

    /// Finds the monitor that shows a position, or the whole screen.
    fn monitor_at(
        &self,
        conn: &impl Connection,
        x: i32,
        y: i32,
    ) -> Result<Monitor, Box<dyn Error>> {
        let monitors = conn.randr_get_monitors(self.root, true)?.reply()?.monitors;
        let mut monitors = monitors.iter().map(|monitor| Monitor {
            x: monitor.x.into(),
            y: monitor.y.into(),
            width: monitor.width.into(),
            height: monitor.height.into(),
        });
        if let Some(monitor) = monitors.find(|monitor| monitor.contains(x, y)) {
            return Ok(monitor);
        }
        let screen = conn.get_geometry(self.root)?.reply()?;
        Ok(Monitor {
            x: 0,
            y: 0,
            width: screen.width.into(),
            height: screen.height.into(),
        })
    }
}

struct Monitor {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Monitor {
    fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// Reads the scaling that desktops publish for X11 applications.
fn desktop_scale(conn: &impl Connection) -> Result<f32, Box<dyn Error>> {
    let resources = resource_manager::new_from_default(conn)?;
    let dpi: Option<f32> = resources.get_value("Xft.dpi", "").unwrap_or_default();
    Ok(scale_from_dpi(dpi))
}

fn scale_from_dpi(dpi: Option<f32>) -> f32 {
    match dpi {
        Some(dpi) if dpi.is_finite() => (dpi / UNSCALED_DPI).clamp(0.5, 4.0),
        _ => 1.0,
    }
}

/// Puts the popup after the pointer, or before it when there is no room, within
/// the monitor that starts at `start`.
fn place(pointer: i32, size: i32, offset: i32, start: i32, length: i32) -> i32 {
    let after = pointer + offset;
    if after + size <= start + length {
        after
    } else {
        (pointer - offset - size).max(start)
    }
}

#[cfg(test)]
mod tests {
    use super::{place, scale_from_dpi};

    #[test]
    fn popup_stays_on_the_monitor_of_the_pointer() {
        assert_eq!(place(100, 50, 18, 0, 800), 118);
        assert_eq!(place(780, 50, 18, 0, 800), 712);
        assert_eq!(place(10, 900, 18, 0, 800), 0);
        // A monitor that begins at 2400, below another one.
        assert_eq!(place(2390, 50, 18, 0, 2400), 2322);
        assert_eq!(place(2410, 50, 18, 2400, 1100), 2428);
        assert_eq!(place(2410, 1090, 18, 2400, 1100), 2400);
    }

    #[test]
    fn unusable_scaling_values_are_harmless() {
        assert_eq!(scale_from_dpi(Some(144.0)), 1.5);
        assert_eq!(scale_from_dpi(None), 1.0);
        assert_eq!(scale_from_dpi(Some(f32::NAN)), 1.0);
        assert_eq!(scale_from_dpi(Some(0.0)), 0.5);
    }
}
