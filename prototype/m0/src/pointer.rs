//! Finds the application window under the pointer on X11.

use std::error::Error;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};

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

pub fn target(conn: &impl Connection, root: Window) -> Result<Option<Target>, Box<dyn Error>> {
    let pid_atom = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
    let mut window = root;
    // Window managers wrap windows in frames: go down to the one that has a PID.
    loop {
        let pointer = conn.query_pointer(window)?.reply()?;
        if pointer.child == x11rb::NONE {
            return Ok(None);
        }
        window = pointer.child;
        let property = conn
            .get_property(false, window, pid_atom, AtomEnum::CARDINAL, 0, 1)?
            .reply()?;
        let Some(pid) = property.value32().and_then(|mut values| values.next()) else {
            continue;
        };
        let size = conn.get_geometry(window)?.reply()?;
        let origin = conn.translate_coordinates(window, root, 0, 0)?.reply()?;
        return Ok(Some(Target {
            x: pointer.root_x.into(),
            y: pointer.root_y.into(),
            pid,
            window: Rect {
                x: origin.dst_x.into(),
                y: origin.dst_y.into(),
                width: size.width.into(),
                height: size.height.into(),
            },
        }));
    }
}
