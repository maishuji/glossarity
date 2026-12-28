//! Receives keyboard and mouse input of the whole session with Raw Input.
//! Keys are only compared with Left Ctrl: none is identified, stored or printed.

use glossarity_core::gesture::Input;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

/// Creates an invisible window, to receive `WM_INPUT` messages.
pub fn window() -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
    }
}

/// Sends the input of the session to a window, until `stop`.
pub fn listen(window: HWND) -> Result<()> {
    register(RIDEV_INPUTSINK, window)
}

/// Stops receiving any input.
pub fn stop() -> Result<()> {
    register(RIDEV_REMOVE, HWND::default())
}

fn register(flags: RAWINPUTDEVICE_FLAGS, window: HWND) -> Result<()> {
    // Usage page 1: usage 6 is the keyboard, usage 2 the mouse.
    let device = |usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: flags,
        hwndTarget: window,
    };
    let devices = [device(6), device(2)];
    unsafe { RegisterRawInputDevices(&devices, size_of::<RAWINPUTDEVICE>() as u32) }
}

/// Reduces a `WM_INPUT` message to what the gesture needs.
pub fn input(message: LPARAM) -> Option<Input> {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let header = size_of::<RAWINPUTHEADER>() as u32;
    let handle = HRAWINPUT(message.0 as *mut _);
    let data = Some(&raw mut raw as *mut _);
    unsafe {
        if GetRawInputData(handle, RID_INPUT, data, &mut size, header) == u32::MAX {
            return None;
        }
        if raw.header.dwType == RIM_TYPEMOUSE.0 {
            // Moving is allowed between the taps; buttons and the wheel cancel.
            let buttons = raw.data.mouse.Anonymous.Anonymous.usButtonFlags;
            return (buttons != 0).then_some(Input::Other);
        }
        let key = raw.data.keyboard;
        Some(reduce(key.MakeCode, u32::from(key.Flags)))
    }
}

/// Scan code 1D is Ctrl; the E0 prefix marks the right one.
fn reduce(code: u16, flags: u32) -> Input {
    let left_ctrl = code == 0x1D && flags & (RI_KEY_E0 | RI_KEY_E1) == 0;
    match (left_ctrl, flags & RI_KEY_BREAK != 0) {
        (true, false) => Input::TapKeyDown,
        (true, true) => Input::TapKeyUp,
        (false, _) => Input::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_left_ctrl_is_a_tap() {
        assert_eq!(reduce(0x1D, 0), Input::TapKeyDown);
        assert_eq!(reduce(0x1D, RI_KEY_BREAK), Input::TapKeyUp);
        assert_eq!(reduce(0x1D, RI_KEY_E0), Input::Other); // Right Ctrl
        assert_eq!(reduce(0x1D, RI_KEY_E1), Input::Other); // Pause
        assert_eq!(reduce(0x2E, 0), Input::Other);
    }
}
