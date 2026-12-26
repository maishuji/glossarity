//! Watches raw XInput2 events, which X delivers even while a menu grabs the
//! keyboard. Key codes are compared with Left Ctrl and then dropped.

use std::error::Error;

use glossarity_core::gesture::{DoubleTap, Input};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xproto::{ConnectionExt as _, Window};

const KEYSYM_CONTROL_L: u32 = 0xffe3;
/// X11 reports the mouse wheel as buttons.
const WHEEL_UP: u32 = 4;
const WHEEL_DOWN: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    DoubleTap,
    /// One step of the wheel: 1 away from the user, -1 towards them.
    Wheel(i32),
}

pub struct Trigger {
    left_ctrl: u32,
    gesture: DoubleTap,
}

impl Trigger {
    pub fn new(conn: &impl Connection) -> Result<Self, Box<dyn Error>> {
        // Raw events are delivered during grabs only for clients using 2.1 or later.
        let version = conn.xinput_xi_query_version(2, 2)?.reply()?;
        if (version.major_version, version.minor_version) < (2, 1) {
            return Err("XInput 2.1 or later is required".into());
        }
        Ok(Self {
            left_ctrl: find_keycode(conn, KEYSYM_CONTROL_L)?.ok_or("no Left Ctrl key found")?,
            gesture: DoubleTap::default(),
        })
    }

    /// Returns what the event asks for, if anything.
    pub fn handle(&mut self, event: &Event) -> Option<Action> {
        let (input, time) = match event {
            Event::XinputRawKeyPress(e) if e.detail == self.left_ctrl => {
                (Input::TapKeyDown, e.time)
            }
            Event::XinputRawKeyRelease(e) if e.detail == self.left_ctrl => {
                (Input::TapKeyUp, e.time)
            }
            Event::XinputRawKeyPress(e) => (Input::Other, e.time),
            Event::XinputRawButtonPress(e) => (Input::Other, e.time),
            _ => return None,
        };
        let double_tap = self.gesture.feed(input, time);
        match event {
            Event::XinputRawButtonPress(e) if e.detail == WHEEL_UP => Some(Action::Wheel(1)),
            Event::XinputRawButtonPress(e) if e.detail == WHEEL_DOWN => Some(Action::Wheel(-1)),
            _ => double_tap.then_some(Action::DoubleTap),
        }
    }
}

/// Starts or stops receiving keys and clicks. While stopped, X sends none.
pub fn listen(conn: &impl Connection, root: Window, on: bool) -> Result<(), Box<dyn Error>> {
    let mask = if on {
        XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE | XIEventMask::RAW_BUTTON_PRESS
    } else {
        XIEventMask::from(0_u32)
    };
    let selection = EventMask {
        deviceid: Device::ALL_MASTER.into(),
        mask: vec![mask],
    };
    conn.xinput_xi_select_events(root, &[selection])?.check()?;
    Ok(())
}

fn find_keycode(conn: &impl Connection, keysym: u32) -> Result<Option<u32>, Box<dyn Error>> {
    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let per_key = usize::from(map.keysyms_per_keycode);
    let index = map
        .keysyms
        .chunks(per_key)
        .position(|key| key.contains(&keysym));
    Ok(index.map(|i| u32::from(min) + i as u32))
}
