//! Glossarity: ready tips for any label.
//!
//! Three threads pass work along, and each sleeps until it has some:
//! X11 events -> lookup -> popup. A slow application can delay an answer, but it
//! cannot block the trigger or freeze a visible popup.

use std::env;
use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Instant;

use glossarity::draw::Renderer;
use glossarity::reader::Reader;
use glossarity::x11::pointer;
use glossarity::x11::popup::Popup;
use glossarity::x11::trigger::Trigger;
use glossarity_core::integrations::{self, ApplicationTexts};
use glossarity_core::sources::{Catalogs, DesktopEntries, data_directories};
use glossarity_core::{Application, Translator};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::Window;
use x11rb::rust_connection::RustConnection;

type AnyError = Box<dyn Error>;

/// Language of the interface. It becomes a setting later.
const LANGUAGE: &str = "ko";
/// Language of the translations. It becomes a setting later.
const TARGET: &str = "en";

const HELP: &str = "\
Glossarity: ready tips for any label.

Point at a label and double-tap Left Ctrl to translate it.

Usage: glossarity [OPTION]

  --debug     Print each label that is looked up, with its translations
  --help      Show this help
  --version   Show the version";

/// What to show, for a double tap at the given time.
struct Answer {
    tapped: Instant,
    application: Application,
    label: Option<String>,
    lines: Vec<String>,
}

/// Prints the warnings of Glossarity's own crates, not those of libraries.
struct Warnings;

impl log::Log for Warnings {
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
    if log::set_logger(&Warnings).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let mut debug = false;
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "--debug" => debug = true,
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
    match run(debug) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("glossarity: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(debug: bool) -> Result<(), AnyError> {
    let (conn, screen) = x11rb::connect(None)?;
    let conn = Arc::new(conn);
    let screen = &conn.setup().roots[screen];
    let root = screen.root;
    let trigger = Trigger::new(&*conn, root)?;
    let mut popup = Popup::new(&*conn, screen)?;

    let (tap_sender, taps) = mpsc::channel();
    let (answer_sender, answers) = mpsc::channel();
    let events = Arc::clone(&conn);
    spawn("events", move || watch(&events, trigger, &tap_sender))?;
    let lookup = Arc::clone(&conn);
    spawn("lookup", move || {
        look_up(&lookup, root, debug, &taps, &answer_sender)
    })?;

    let mut renderer = Renderer::new(LANGUAGE);
    // The first drawing loads the fonts it needs: do it before it matters.
    renderer.draw(Some("가"), &["A"], 20.0, 100);
    loop {
        let received = match popup.hide_at() {
            Some(at) => answers.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => answers.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(answer) => {
                let lines: Vec<&str> = answer.lines.iter().map(String::as_str).collect();
                popup.show(&*conn, &mut renderer, answer.label.as_deref(), &lines)?;
                if debug {
                    let label = answer.label.as_deref().unwrap_or("-");
                    let elapsed = answer.tapped.elapsed().as_millis();
                    let application = answer.application.name();
                    println!(
                        "{label}  =>  {}  [{application}, {elapsed} ms]",
                        lines.join(" / ")
                    );
                }
            }
            Err(RecvTimeoutError::Timeout) => popup.hide(&*conn)?,
            // The thread that failed has explained why.
            Err(RecvTimeoutError::Disconnected) => return Err("stopped".into()),
        }
    }
}

/// Starts a thread. When it fails, its channel closes and the program ends.
fn spawn(
    name: &str,
    work: impl FnOnce() -> Result<(), AnyError> + Send + 'static,
) -> Result<(), AnyError> {
    let thread_name = name.to_owned();
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            if let Err(error) = work() {
                eprintln!("glossarity: {thread_name}: {error}");
            }
        })?;
    Ok(())
}

/// Waits for double taps.
fn watch(
    conn: &RustConnection,
    mut trigger: Trigger,
    taps: &Sender<Instant>,
) -> Result<(), AnyError> {
    loop {
        if trigger.handle(&conn.wait_for_event()?) {
            taps.send(Instant::now())?;
        }
    }
}

/// Reads and translates the label under the pointer after each double tap.
fn look_up(
    conn: &RustConnection,
    root: Window,
    debug: bool,
    taps: &Receiver<Instant>,
    answers: &Sender<Answer>,
) -> Result<(), AnyError> {
    // Connect first: menus opened from now on are known.
    let reader = Reader::connect()?;
    let start = Instant::now();
    let directories = data_directories();
    let catalogs = Catalogs::load(&directories, LANGUAGE, TARGET);
    let entries = DesktopEntries::load(&directories, LANGUAGE, TARGET);
    if debug {
        let (catalogs, entries) = (catalogs.labels(), entries.labels());
        let elapsed = start.elapsed().as_millis();
        println!(
            "ready: {catalogs} labels in catalogs, {entries} in desktop files  [{elapsed} ms]"
        );
    }
    let applications = ApplicationTexts::new(integrations::all(), LANGUAGE, TARGET);
    let translator = Translator::new(vec![
        Box::new(applications),
        Box::new(catalogs),
        Box::new(entries),
    ]);
    while let Ok(first) = taps.recv() {
        // After a slow lookup, only the latest double tap still matters.
        let tapped = taps.try_iter().last().unwrap_or(first);
        let target = pointer::target(conn, root)?;
        let application = target.map_or_else(
            || Application::new(0, "desktop"),
            |target| Application::from_pid(target.pid),
        );
        let found = match &target {
            Some(target) => reader.label_at(target),
            None => Ok(None),
        };
        let (label, lines) = match found {
            Ok(Some(label)) => {
                let translations = translator.look_up(&label.text, &application);
                let mut lines: Vec<_> = translations.into_iter().map(|t| t.text).collect();
                if lines.is_empty() {
                    lines.push("No translation found".to_owned());
                }
                (Some(label.text), lines)
            }
            Ok(None) => (None, vec!["No label found here".to_owned()]),
            Err(error) => {
                eprintln!(
                    "glossarity: could not read a label of {}: {error}",
                    application.name()
                );
                (None, vec!["This label could not be read".to_owned()])
            }
        };
        answers.send(Answer {
            tapped,
            application,
            label,
            lines,
        })?;
    }
    Ok(())
}
