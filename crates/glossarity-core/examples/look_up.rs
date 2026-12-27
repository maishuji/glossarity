//! Looks labels up in the files installed on this computer:
//! `cargo run --release --example look_up -- dolphin 잘라내기 복사`
//!
//! Set `SOURCE=ja` for labels in another language than Korean, and `TARGET=fr` for
//! another translation than English. Applications with their own integration must
//! be running, and are given by their process number.

use std::env;
use std::time::Instant;

use glossarity_core::integrations::{self, ApplicationTexts};
use glossarity_core::sources::{Catalogs, DesktopEntries, data_directories};
use glossarity_core::{Application, Translator};

fn main() {
    let mut arguments = env::args().skip(1);
    let Some(application) = arguments.next() else {
        eprintln!("usage: look_up NAME|PID LABEL...");
        std::process::exit(2);
    };
    let source = env::var("SOURCE").unwrap_or("ko".to_owned());
    let target = env::var("TARGET").unwrap_or("en".to_owned());
    let start = Instant::now();
    let directories = data_directories();
    let catalogs = Catalogs::load(&directories, &source, &target);
    let entries = DesktopEntries::load(&directories, &source, &target);
    println!(
        "{} labels in catalogs, {} in desktop files, {} ms",
        catalogs.labels(),
        entries.labels(),
        start.elapsed().as_millis()
    );
    let applications = ApplicationTexts::new(integrations::all(), &source, &target);
    let translator = Translator::new(vec![
        Box::new(applications),
        Box::new(catalogs),
        Box::new(entries),
    ]);
    let application = match application.parse() {
        Ok(pid) => Application::from_pid(pid),
        Err(_) => Application::new(0, &application),
    };
    for label in arguments {
        let start = Instant::now();
        let translations = translator.look_up(&label, &application);
        println!(
            "{label}  ({:.1} ms)",
            start.elapsed().as_secs_f32() * 1000.0
        );
        for translation in translations {
            println!("    {}  [{}]", translation.text, translation.source);
        }
    }
}
