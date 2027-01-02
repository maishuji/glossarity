//! Step 4: shows a fixed text next to the pointer every three seconds.

use prototype_windows::popup::Popup;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

fn main() -> Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    let mut popup = Popup::new()?;
    unsafe { SetTimer(Some(popup.window()), 1, 3000, None) };
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
        let mut at = POINT::default();
        if message.message == WM_TIMER && unsafe { GetCursorPos(&mut at) }.is_ok() {
            popup.show("Sort By\nSort order", at)?;
        }
        unsafe { DispatchMessageW(&message) };
    }
    Ok(())
}
