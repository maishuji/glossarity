//! Step 3: counts double taps on Left Ctrl.
//! LISTENS TO THE KEYBOARD: see the rules for a work computer in the plan.

use glossarity_core::gesture::DoubleTap;
use prototype_windows::trigger;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

fn main() -> Result<()> {
    trigger::listen(trigger::window()?)?;
    let (mut gesture, mut taps) = (DoubleTap::default(), 0);
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
        if message.message == WM_INPUT
            && let Some(input) = trigger::input(message.lParam)
            && gesture.feed(input, message.time)
        {
            taps += 1;
            println!("double tap {taps}");
        }
        unsafe { DispatchMessageW(&message) };
    }
    Ok(())
}
