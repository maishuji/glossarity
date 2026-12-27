//! Finds the application window under the pointer on X11.

use std::error::Error;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};

use crate::geometry::{Rect, Target};

/// Returns nothing over the bare desktop or a window without a known process.
pub fn target(conn: &impl Connection, root: Window) -> Result<Option<Target>, Box<dyn Error>> {
    let pid_atom = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
    let shadow_atom = conn
        .intern_atom(false, b"_GTK_FRAME_EXTENTS")?
        .reply()?
        .atom;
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
        let popup = conn
            .get_window_attributes(window)?
            .reply()?
            .override_redirect;
        let size = conn.get_geometry(window)?.reply()?;
        let origin = conn.translate_coordinates(window, root, 0, 0)?.reply()?;
        let bounds = Rect {
            x: origin.dst_x.into(),
            y: origin.dst_y.into(),
            width: size.width.into(),
            height: size.height.into(),
        };
        let shadow = conn
            .get_property(false, window, shadow_atom, AtomEnum::CARDINAL, 0, 4)?
            .reply()?;
        let shadow: Vec<u32> = shadow.value32().into_iter().flatten().collect();
        return Ok(Some(Target {
            x: pointer.root_x.into(),
            y: pointer.root_y.into(),
            pid,
            window: bounds,
            visible: without_shadow(bounds, &shadow),
            popup,
        }));
    }
}

/// `shadow` holds the widths on the left, right, top and bottom.
fn without_shadow(window: Rect, shadow: &[u32]) -> Rect {
    let &[left, right, top, bottom] = shadow else {
        return window;
    };
    let [left, right, top, bottom] =
        [left, right, top, bottom].map(|width| i32::try_from(width).unwrap_or(0));
    Rect {
        x: window.x.saturating_add(left),
        y: window.y.saturating_add(top),
        width: window.width.saturating_sub(left).saturating_sub(right),
        height: window.height.saturating_sub(top).saturating_sub(bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::{Rect, without_shadow};

    #[test]
    fn the_shadow_is_not_part_of_the_visible_window() {
        let window = Rect {
            x: 194,
            y: 120,
            width: 1012,
            height: 672,
        };
        let visible = Rect {
            x: 255,
            y: 175,
            width: 890,
            height: 550,
        };
        assert_eq!(without_shadow(window, &[61, 61, 55, 67]), visible);
        assert_eq!(without_shadow(window, &[]), window);
    }
}
