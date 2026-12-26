//! Looks labels up in the files installed on this computer:
//! `cargo run --release --example look_up -- dolphin 잘라내기 복사`

use std::env;
use std::time::Instant;

use glossarity_core::sources::{Catalogs, DesktopEntries, data_directories};
use glossarity_core::{Application, Translator};

fn main() {
    let mut arguments = env::args().skip(1);
    let Some(application) = arguments.next() else {
        eprintln!("usage: look_up APPLICATION LABEL...");
        std::process::exit(2);
    };
    let start = Instant::now();
    let directories = data_directories();
    let catalogs = Catalogs::load(&directories, "ko");
    let entries = DesktopEntries::load(&directories, "ko");
    println!(
        "{} labels in catalogs, {} in desktop files, {} ms",
        catalogs.labels(),
        entries.labels(),
        start.elapsed().as_millis()
    );
    let translator = Translator::new(vec![Box::new(catalogs), Box::new(entries)]);
    let application = Application::new(0, &application);
    for label in arguments {
        println!("{label}");
        for translation in translator.look_up(&label, &application) {
            println!("    {}  [{}]", translation.text, translation.source);
        }
    }
}
