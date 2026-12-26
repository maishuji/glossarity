//! The D-Bus name of the background process. It prevents a second copy, and
//! lets the settings window say that the settings have changed.

use std::sync::mpsc::Sender;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo::RequestNameFlags;
use zbus::interface;

use crate::background::Event;

const NAME: &str = "io.github.maishuji.Glossarity";
const PATH: &str = "/io/github/maishuji/Glossarity";
const INTERFACE: &str = "io.github.maishuji.Glossarity1";
const TIMEOUT: Duration = Duration::from_secs(1);

struct Control {
    events: Sender<Event>,
}

#[interface(name = "io.github.maishuji.Glossarity1")]
impl Control {
    /// Reads the settings file again.
    fn reload(&self) {
        // Sending fails only while the program is ending.
        let _ = self.events.send(Event::Reload);
    }

    fn open_settings(&self) {
        let _ = self.events.send(Event::OpenSettings);
    }
}

/// Takes the name. The caller keeps the connection for as long as it runs.
/// Returns nothing if another copy has it.
pub fn start(events: Sender<Event>) -> zbus::Result<Option<Connection>> {
    let connection = Builder::session()?
        .serve_at(PATH, Control { events })?
        .build()?;
    match connection.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
        Ok(_) => Ok(Some(connection)),
        Err(zbus::Error::NameTaken) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Tells the background process to read the settings again. Fails if it does
/// not run.
pub fn reload() -> zbus::Result<()> {
    call("Reload")
}

/// Asks the background process to open the settings window.
pub fn open_settings() -> zbus::Result<()> {
    call("OpenSettings")
}

fn call(method: &str) -> zbus::Result<()> {
    let connection = Builder::session()?.method_timeout(TIMEOUT).build()?;
    connection.call_method(Some(NAME), PATH, Some(INTERFACE), method, &())?;
    Ok(())
}
