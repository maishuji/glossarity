//! M0 step 1: report each double tap on Left Ctrl.

use std::error::Error;

use glossarity_m0::trigger::Trigger;
use x11rb::connection::Connection;

fn main() -> Result<(), Box<dyn Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let mut trigger = Trigger::new(&conn, conn.setup().roots[screen].root)?;
    println!("Double-tap Left Ctrl. Stop with Ctrl+C in this terminal.");
    let mut count = 0;
    loop {
        if trigger.handle(&conn.wait_for_event()?) {
            count += 1;
            println!("double tap #{count}");
        }
    }
}
