//! The background process.
//!
//! Threads pass work along, and each sleeps until it has some: X11 events ->
//! lookup -> main thread, which owns the popup, the tray icon and the settings.
//! A slow application can delay an answer, but it cannot block the trigger or
//! freeze a visible popup.

use std::env;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Instant;

use glossarity_core::integrations::{self, ApplicationTexts};
use glossarity_core::settings::{self, Settings};
use glossarity_core::sources::{Catalogs, DesktopEntries, data_directories};
use glossarity_core::{Application, Translator};
use ksni::blocking::Handle;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::Window;
use x11rb::rust_connection::RustConnection;

use crate::control;
use crate::draw::Renderer;
use crate::reader::Reader;
use crate::tray::{self, Tray};
use crate::x11::pointer;
use crate::x11::popup::Popup;
use crate::x11::trigger::{self, Action, Trigger};

type AnyError = Box<dyn Error>;

/// What the main thread reacts to.
pub enum Event {
    Answer(Answer),
    /// Steps of the mouse wheel, positive away from the user.
    Wheel(i32),
    /// The settings file has changed.
    Reload,
    Toggle,
    OpenSettings,
    Quit,
    /// A thread has ended, after explaining why.
    Stopped,
}

/// What to show, for a double tap at the given time.
pub struct Answer {
    tapped: Instant,
    application: Application,
    label: Option<String>,
    lines: Vec<String>,
}

/// Work for the lookup thread.
enum Request {
    LookUp(Instant),
    /// Use other languages.
    Languages {
        source: String,
        target: String,
    },
}

/// Runs until the user quits. If another copy runs already, opens its settings:
/// that is what someone starting it again from the menu needs.
pub fn run(debug: bool) -> Result<(), AnyError> {
    let (sender, events) = mpsc::channel();
    let Some(_name) = control::start(sender.clone())? else {
        println!("Glossarity is already running: opening its settings.");
        return Ok(control::open_settings()?);
    };
    let path = settings::default_path();
    let settings = Settings::load(&path).unwrap_or_else(|error| {
        log::warn!("using default settings: {}: {error}", path.display());
        Settings::default()
    });

    let (conn, screen) = x11rb::connect(None)?;
    let conn = Arc::new(conn);
    let screen = &conn.setup().roots[screen];
    let root = screen.root;
    let trigger = Trigger::new(&*conn)?;
    let popup = Popup::new(&*conn, screen)?;

    let (requests, work) = mpsc::channel();
    let (connection, output) = (Arc::clone(&conn), sender.clone());
    let taps = requests.clone();
    spawn("events", sender.clone(), move || {
        watch(&connection, trigger, &taps, &output)
    })?;
    let lookup = Lookup {
        conn: Arc::clone(&conn),
        root,
        debug,
        source: settings.source.clone(),
        target: settings.target.clone(),
        answers: sender.clone(),
    };
    spawn("lookup", sender.clone(), move || lookup.run(&work))?;

    let mut renderer = renderer(&settings.source);
    let tray = tray::start(&mut renderer, settings.enabled, sender)
        .inspect_err(|error| log::warn!("no tray icon, use `glossarity --settings`: {error}"))
        .ok();
    trigger::listen(&*conn, root, settings.enabled)?;
    let background = Background {
        conn,
        root,
        debug,
        path,
        settings,
        popup,
        renderer,
        tray,
        requests,
        window: None,
        resized: false,
    };
    background.run(&events)
}

/// Prepares the fonts for labels in a language.
fn renderer(source: &str) -> Renderer {
    let mut renderer = Renderer::new(source);
    // The first drawing loads the fonts it needs: do it before it matters.
    renderer.draw(Some("가あ中"), &["A"], 20.0, 100);
    renderer
}

/// Starts a thread, and reports when it ends.
fn spawn(
    name: &'static str,
    events: Sender<Event>,
    work: impl FnOnce() -> Result<(), AnyError> + Send + 'static,
) -> Result<(), AnyError> {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            if let Err(error) = work() {
                log::error!("{name}: {error}");
            }
            // Sending fails only if the program is already ending.
            let _ = events.send(Event::Stopped);
        })?;
    Ok(())
}

/// Waits for double taps and wheel steps.
fn watch(
    conn: &RustConnection,
    mut trigger: Trigger,
    requests: &Sender<Request>,
    events: &Sender<Event>,
) -> Result<(), AnyError> {
    loop {
        match trigger.handle(&conn.wait_for_event()?) {
            Some(Action::DoubleTap) => requests.send(Request::LookUp(Instant::now()))?,
            Some(Action::Wheel(steps)) => events.send(Event::Wheel(steps))?,
            None => {}
        }
    }
}

/// Reads and translates labels.
struct Lookup {
    conn: Arc<RustConnection>,
    root: Window,
    debug: bool,
    source: String,
    target: String,
    answers: Sender<Event>,
}

impl Lookup {
    fn run(mut self, work: &Receiver<Request>) -> Result<(), AnyError> {
        // Connect first: menus opened from now on are known.
        let reader = Reader::connect()?;
        let mut translator = self.load();
        while let Ok(first) = work.recv() {
            // After a slow lookup, only the latest double tap still matters.
            let (mut tapped, mut languages) = (None, None);
            for request in std::iter::once(first).chain(work.try_iter()) {
                match request {
                    Request::LookUp(at) => tapped = Some(at),
                    Request::Languages { source, target } => languages = Some((source, target)),
                }
            }
            if let Some((source, target)) = languages {
                (self.source, self.target) = (source, target);
                translator = self.load();
            }
            if let Some(tapped) = tapped {
                let answer = self.look_up(tapped, &reader, &translator)?;
                self.answers.send(Event::Answer(answer))?;
            }
        }
        Ok(())
    }

    fn load(&self) -> Translator {
        let start = Instant::now();
        let directories = data_directories();
        let catalogs = Catalogs::load(&directories, &self.source, &self.target);
        let entries = DesktopEntries::load(&directories, &self.source, &self.target);
        if self.debug {
            println!(
                "ready: {} labels in catalogs, {} in desktop files  [{} to {}, {} ms]",
                catalogs.labels(),
                entries.labels(),
                self.source,
                self.target,
                start.elapsed().as_millis()
            );
        }
        let applications = ApplicationTexts::new(integrations::all(), &self.source, &self.target);
        Translator::new(vec![
            Box::new(applications),
            Box::new(catalogs),
            Box::new(entries),
        ])
    }

    /// Fails only if X11 does. Problems with a label become the answer.
    fn look_up(
        &self,
        tapped: Instant,
        reader: &Reader,
        translator: &Translator,
    ) -> Result<Answer, AnyError> {
        let target = pointer::target(&*self.conn, self.root)?;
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
                let name = application.name();
                log::warn!("could not read a label of {name}: {error}");
                (None, vec!["This label could not be read".to_owned()])
            }
        };
        Ok(Answer {
            tapped,
            application,
            label,
            lines,
        })
    }
}

/// State of the main thread.
struct Background {
    conn: Arc<RustConnection>,
    root: Window,
    debug: bool,
    path: PathBuf,
    settings: Settings,
    popup: Popup,
    renderer: Renderer,
    tray: Option<Handle<Tray>>,
    requests: Sender<Request>,
    /// The settings window, if it was opened from here.
    window: Option<Child>,
    /// A size was changed with the wheel and is not saved yet.
    resized: bool,
}

impl Background {
    fn run(mut self, events: &Receiver<Event>) -> Result<(), AnyError> {
        loop {
            let received = match self.popup.hide_at() {
                Some(at) => events.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => events.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match received {
                Ok(Event::Answer(answer)) => self.show(answer)?,
                Ok(Event::Wheel(steps)) => self.resize(steps)?,
                Ok(Event::Reload) => match Settings::load(&self.path) {
                    Ok(settings) => self.apply(settings)?,
                    Err(error) => log::warn!("settings not applied: {error}"),
                },
                Ok(Event::Toggle) => {
                    self.save(|settings| settings.enabled = !settings.enabled)?;
                }
                Ok(Event::OpenSettings) => self.open_settings(),
                Ok(Event::Quit) => return Ok(()),
                Err(RecvTimeoutError::Timeout) => self.hide()?,
                Ok(Event::Stopped) | Err(RecvTimeoutError::Disconnected) => {
                    return Err("stopped".into());
                }
            }
        }
    }

    fn show(&mut self, answer: Answer) -> Result<(), AnyError> {
        if !self.settings.enabled {
            return Ok(());
        }
        let text = self.debug.then(|| {
            let label = answer.label.as_deref().unwrap_or("-");
            format!("{label}  =>  {}", answer.lines.join(" / "))
        });
        let Answer { label, lines, .. } = answer;
        let (conn, settings) = (&*self.conn, &self.settings);
        self.popup
            .show(conn, &mut self.renderer, settings, label, lines)?;
        if let Some(text) = text {
            let application = answer.application.name();
            let elapsed = answer.tapped.elapsed().as_millis();
            println!("{text}  [{application}, {elapsed} ms]");
        }
        Ok(())
    }

    fn hide(&mut self) -> Result<(), AnyError> {
        self.popup.hide(&*self.conn)?;
        // Saving at each step of the wheel would write the file many times.
        if std::mem::take(&mut self.resized) {
            let screens = self.settings.screens.clone();
            self.save(|settings| settings.screens = screens)?;
        }
        Ok(())
    }

    /// Resizes the visible popup if Ctrl is held.
    fn resize(&mut self, steps: i32) -> Result<(), AnyError> {
        let Some(screen) = self.popup.screen() else {
            return Ok(());
        };
        if !self.popup.ctrl_is_held(&*self.conn)? {
            return Ok(());
        }
        self.settings.resize_on(screen, steps);
        self.resized = true;
        if self.debug {
            let size = self.settings.text_size_on(screen);
            println!("text size: {size} % on {screen}");
        }
        self.popup
            .refresh(&*self.conn, &mut self.renderer, &self.settings)
    }

    /// Changes the settings file, then applies it.
    fn save(&mut self, change: impl FnOnce(&mut Settings)) -> Result<(), AnyError> {
        match Settings::update(&self.path, change) {
            Ok(settings) => self.apply(settings),
            Err(error) => {
                log::warn!("settings not saved: {error}");
                Ok(())
            }
        }
    }

    fn apply(&mut self, settings: Settings) -> Result<(), AnyError> {
        let old = std::mem::replace(&mut self.settings, settings);
        let enabled = self.settings.enabled;
        if enabled != old.enabled {
            trigger::listen(&*self.conn, self.root, enabled)?;
            if let Some(tray) = &self.tray {
                tray.update(|tray| tray.set_enabled(enabled));
            }
            if !enabled {
                self.popup.hide(&*self.conn)?;
            }
            if self.debug {
                println!("{}", if enabled { "on" } else { "off" });
            }
        }
        if self.settings.source != old.source {
            // Shared Chinese characters follow the language of the labels.
            self.renderer = renderer(&self.settings.source);
        }
        if (&self.settings.source, &self.settings.target) != (&old.source, &old.target) {
            let source = self.settings.source.clone();
            let target = self.settings.target.clone();
            self.requests.send(Request::Languages { source, target })?;
        }
        self.popup
            .refresh(&*self.conn, &mut self.renderer, &self.settings)
    }

    /// Opens the settings window. A window that is already open could be hidden
    /// behind others, so it is replaced; it saves every change at once.
    fn open_settings(&mut self) {
        if let Some(mut window) = self.window.take() {
            // Killing fails if it is already closed.
            let _ = window.kill();
            let _ = window.wait();
        }
        let window = env::current_exe()
            .and_then(|program| Command::new(installed(&program)).arg("--settings").spawn());
        match window {
            Ok(window) => self.window = Some(window),
            Err(error) => log::warn!("the settings window did not open: {error}"),
        }
    }
}

/// After an update, Linux marks the path of the running program as deleted. The
/// new version is at the same place.
fn installed(program: &Path) -> PathBuf {
    let path = program.to_string_lossy();
    path.strip_suffix(" (deleted)")
        .map_or_else(|| program.to_owned(), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::installed;
    use std::path::Path;

    #[test]
    fn an_updated_program_is_found_again() {
        let path = Path::new("/usr/local/bin/glossarity");
        assert_eq!(installed(path), path);
        assert_eq!(
            installed(Path::new("/usr/local/bin/glossarity (deleted)")),
            path
        );
    }
}
