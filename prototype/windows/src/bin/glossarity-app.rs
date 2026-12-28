//! Step 5 as an application: no terminal, and an icon near the clock.
//! LISTENS TO THE KEYBOARD while it is on.
#![windows_subsystem = "windows"]

use prototype_windows::app::{self, Options};
use prototype_windows::{flag, option};

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = Options {
        from: option(&mut arguments, "--from").unwrap_or("ko-KR".to_owned()),
        to: option(&mut arguments, "--to").unwrap_or("en-US".to_owned()),
        tray: true,
        off: flag(&mut arguments, "--off"),
    };
    if !arguments.is_empty() {
        app::fail("Unknown option. Known options: --from, --to and --off.");
    }
    if let Err(error) = app::run(options) {
        app::fail(&format!("Glossarity stopped: {error}"));
    }
}
