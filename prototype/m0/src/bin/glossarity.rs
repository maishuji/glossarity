//! M0 step 5: translate the label under the pointer on each double tap.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use glossarity_m0::catalog::Index;
use glossarity_m0::pointer;
use glossarity_m0::popup::Popup;
use glossarity_m0::reader::Reader;
use glossarity_m0::trigger::Trigger;
use x11rb::connection::Connection;

const CATALOGS: &str = "/usr/share/locale/ko/LC_MESSAGES";

fn main() -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let index = Index::load(Path::new(CATALOGS))?;
    println!(
        "{} labels from {} catalogs in {} ms",
        index.labels(),
        index.catalogs(),
        start.elapsed().as_millis()
    );
    let (conn, screen) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[screen];
    let mut trigger = Trigger::new(&conn, screen.root)?;
    let mut popup = Popup::new(&conn, screen)?;
    let reader = Reader::connect()?;
    println!("Point at a label and double-tap Left Ctrl. Stop with Ctrl+C in this terminal.");
    loop {
        while let Some(event) = conn.poll_for_event()? {
            popup.handle(&conn, &event)?;
            if !trigger.handle(&event) {
                continue;
            }
            let start = Instant::now();
            let (label, results) = match translate(&conn, screen.root, &reader, &index) {
                Ok(Some(found)) => found,
                Ok(None) => ("-".into(), vec!["No label found here".into()]),
                Err(error) => ("-".into(), vec![format!("Could not read: {error}")]),
            };
            let lines: Vec<&str> = match results.as_slice() {
                [] => vec!["No translation found"],
                results => results.iter().map(String::as_str).collect(),
            };
            popup.show(&conn, &lines)?;
            conn.flush()?;
            println!(
                "{label}  =>  {}  [{} ms]",
                lines.join(" / "),
                start.elapsed().as_millis()
            );
        }
        popup.tick(&conn)?;
        conn.flush()?;
        sleep(Duration::from_millis(5));
    }
}

type Translation = (String, Vec<String>);

fn translate(
    conn: &impl Connection,
    root: u32,
    reader: &Reader,
    index: &Index,
) -> Result<Option<Translation>, Box<dyn Error>> {
    let Some(target) = pointer::target(conn, root)? else {
        return Ok(None);
    };
    let Some(label) = reader.label_at(&target)? else {
        return Ok(None);
    };
    // KDE applications name their catalog after their program.
    let application = fs::read_to_string(format!("/proc/{}/comm", target.pid)).unwrap_or_default();
    let results = index.look_up(&label.text, application.trim());
    Ok(Some((label.text, results)))
}
