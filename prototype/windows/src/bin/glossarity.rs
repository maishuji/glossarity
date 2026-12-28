//! Step 5 in a terminal: prints each lookup. Ctrl+C stops it.
//! LISTENS TO THE KEYBOARD: see the rules for a work computer in the plan.

use prototype_windows::app::{self, Options};
use prototype_windows::{flag, option, shortcut};
use windows::core::Result;

const USAGE: &str = "usage: glossarity [--from ko-KR] [--to en-US]
       glossarity --add-shortcut [--from ko-KR] [--to en-US]
       glossarity --remove-shortcut";

fn main() -> Result<()> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let from = option(&mut arguments, "--from").unwrap_or("ko-KR".to_owned());
    let to = option(&mut arguments, "--to").unwrap_or("en-US".to_owned());
    let add = flag(&mut arguments, "--add-shortcut");
    let remove = flag(&mut arguments, "--remove-shortcut");
    if !arguments.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    if add {
        println!("Start menu: {}", shortcut::add(&from, &to)?.display());
        return Ok(());
    }
    if remove {
        return shortcut::remove();
    }
    app::run(Options {
        from,
        to,
        tray: false,
        off: false,
    })
}
