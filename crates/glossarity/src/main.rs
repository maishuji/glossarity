//! Glossarity: ready tips for any label.

use std::env;
use std::process::ExitCode;

use glossarity::{background, settings_window};

const HELP: &str = "\
Glossarity: ready tips for any label.

Point at a label and double-tap Left Ctrl to translate it.

Usage: glossarity [OPTION]

  --settings  Open the settings window
  --debug     Print each label that is looked up, with its translations
  --help      Show this help
  --version   Show the version";

/// Prints the messages of Glossarity's own crates, not those of libraries.
struct Messages;

impl log::Log for Messages {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.target().starts_with("glossarity")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("glossarity: {}", record.args());
        }
    }

    fn flush(&self) {}
}

fn main() -> ExitCode {
    if log::set_logger(&Messages).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let (mut debug, mut settings) = (false, false);
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "--debug" => debug = true,
            "--settings" => settings = true,
            "--help" => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--version" => {
                println!("glossarity {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("glossarity: unknown option {argument}\n\n{HELP}");
                return ExitCode::from(2);
            }
        }
    }
    let result = if settings {
        settings_window::run()
    } else {
        background::run(debug)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("glossarity: {error}");
            ExitCode::FAILURE
        }
    }
}
