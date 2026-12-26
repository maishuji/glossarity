//! M0 step 3: print the label under the pointer on each double tap.

use std::error::Error;
use std::time::Instant;

use glossarity_m0::pointer;
use glossarity_m0::reader::Reader;
use glossarity_m0::trigger::Trigger;
use x11rb::connection::Connection;

fn main() -> Result<(), Box<dyn Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let mut trigger = Trigger::new(&conn, root)?;
    let reader = Reader::connect()?;
    println!("Point at a label and double-tap Left Ctrl. Stop with Ctrl+C in this terminal.");
    loop {
        if !trigger.handle(&conn.wait_for_event()?) {
            continue;
        }
        let start = Instant::now();
        let label = match pointer::target(&conn, root)? {
            Some(target) => reader.label_at(&target),
            None => Ok(None),
        };
        let elapsed = start.elapsed().as_millis();
        match label {
            Ok(Some(label)) => {
                let place = if label.in_menu { "menu" } else { "window" };
                println!("{}  [{}, {place}, {elapsed} ms]", label.text, label.role);
            }
            Ok(None) => println!("no label found  [{elapsed} ms]"),
            Err(error) => println!("could not read: {error}  [{elapsed} ms]"),
        }
    }
}
