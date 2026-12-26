//! M0 step 2: show a fixed text near the pointer on each double tap.

use std::error::Error;
use std::thread::sleep;
use std::time::Duration;

use glossarity_m0::popup::Popup;
use glossarity_m0::trigger::Trigger;
use x11rb::connection::Connection;

fn main() -> Result<(), Box<dyn Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[screen];
    let mut trigger = Trigger::new(&conn, screen.root)?;
    let mut popup = Popup::new(&conn, screen)?;
    println!("Double-tap Left Ctrl to show the popup. Stop with Ctrl+C in this terminal.");
    loop {
        while let Some(event) = conn.poll_for_event()? {
            if trigger.handle(&event) {
                popup.show(&conn, &["Glossarity: popup test"])?;
                println!("popup shown");
            }
            popup.handle(&conn, &event)?;
        }
        popup.tick(&conn)?;
        conn.flush()?;
        sleep(Duration::from_millis(5));
    }
}
