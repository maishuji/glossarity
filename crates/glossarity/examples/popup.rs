//! Shows a sample popup beside the pointer, to judge how it looks:
//! `cargo run --release --example popup`

use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

use glossarity::draw::Renderer;
use glossarity::x11::popup::Popup;
use glossarity_core::Settings;
use x11rb::connection::Connection;

const SAMPLES: [(&str, &[&str]); 3] = [
    ("설정", &["Settings", "Configure", "Configuration"]),
    (
        "K3b로 데이터 프로젝트 만들기",
        &["Create data project with K3b"],
    ),
    ("없는 말", &["No translation found"]),
];

fn main() -> Result<(), Box<dyn Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let mut popup = Popup::new(&conn, &conn.setup().roots[screen])?;
    let start = Instant::now();
    let mut renderer = Renderer::new("ko");
    println!("fonts: {} ms", start.elapsed().as_millis());
    for (label, translations) in SAMPLES {
        let start = Instant::now();
        let lines = translations.iter().map(|&line| line.to_owned()).collect();
        let label_text = Some(label.to_owned());
        popup.show(
            &conn,
            &mut renderer,
            &Settings::default(),
            label_text,
            lines,
        )?;
        println!("{label}: {:.1} ms", start.elapsed().as_secs_f32() * 1000.0);
        sleep(Duration::from_secs(4));
        popup.hide(&conn)?;
    }
    Ok(())
}
