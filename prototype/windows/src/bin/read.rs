//! Step 2: prints the label under the pointer every two seconds.

use std::time::{Duration, Instant};

use prototype_windows::reader::{Reader, program};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::Result;

fn main() -> Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    let reader = Reader::new()?;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let mut point = POINT::default();
        // Fails while the screen is locked.
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            continue;
        }
        let start = Instant::now();
        let element = reader.at(point);
        let time = start.elapsed().as_millis();
        match element {
            Ok(e) => println!(
                "{},{}  \"{}\"  {}  {}  {time} ms",
                point.x,
                point.y,
                e.name,
                e.kind,
                program(e.pid)
            ),
            Err(error) => println!("{},{}  {error}  {time} ms", point.x, point.y),
        }
        for near in reader.around(point).unwrap_or_default() {
            println!("        near: \"{}\"  {}", near.name, near.kind);
        }
    }
}
