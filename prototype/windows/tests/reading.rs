//! Reads labels of a window of its own, then translates them. It shows a small
//! window for a moment, takes no focus and listens to no input:
//! `cargo test --release --test reading -- --ignored --nocapture`
#![cfg(windows)]

use std::sync::mpsc::{TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use glossarity_core::{Application, Translator};
use prototype_windows::reader::{Reader, program};
use prototype_windows::translations::Translations;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

const LABELS: [(&str, &str); 3] = [
    ("Trier par", "Sort by"),
    ("&Renommer", "Rename"),
    ("Ce PC", "This PC"),
];

#[test]
#[ignore = "shows a window, and needs the French and English language files"]
fn labels_are_read_and_translated() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).unwrap();
        let before = GetForegroundWindow();
        let (x, y, width, height) = (40, 40, 240, 40);
        let window = |style,
                      class,
                      text: &str,
                      place: (i32, i32),
                      size: (i32, i32),
                      parent: Option<HWND>| {
            let extended = WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
            let extended = if parent.is_none() {
                extended
            } else {
                WINDOW_EX_STYLE(0)
            };
            let text = HSTRING::from(text);
            CreateWindowExW(
                extended, class, &text, style, place.0, place.1, size.0, size.1, parent, None,
                None, None,
            )
            .unwrap()
        };
        let total = (width, height * LABELS.len() as i32);
        let main = window(WS_POPUP, w!("STATIC"), "", (x, y), total, None);
        for (row, (label, _)) in LABELS.iter().enumerate() {
            let place = (0, row as i32 * height);
            let style = WS_CHILD | WS_VISIBLE;
            window(
                style,
                w!("BUTTON"),
                label,
                place,
                (width, height),
                Some(main),
            );
        }
        let _ = ShowWindow(main, SW_SHOWNOACTIVATE);

        let (send, receive) = channel();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            let reader = Reader::new().unwrap();
            for row in 0..LABELS.len() as i32 {
                let point = POINT {
                    x: x + width / 2,
                    y: y + row * height + height / 2,
                };
                let start = Instant::now();
                let element = reader.at(point).unwrap();
                send.send((element, start.elapsed())).unwrap();
            }
        });
        // The window must answer UI Automation while it is being read.
        let mut found = Vec::new();
        let start = Instant::now();
        loop {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
            match receive.try_recv() {
                Ok(element) => found.push(element),
                Err(TryRecvError::Disconnected) => break,
                Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(1)),
            }
            assert!(start.elapsed() < Duration::from_secs(20), "no answer");
        }
        let after = GetForegroundWindow();
        DestroyWindow(main).unwrap();

        let translations = Translations::load(&["fr-FR".to_owned()], "en-US", true);
        let translator = Translator::new(vec![Box::new(translations)]);
        assert_eq!(found.len(), LABELS.len());
        for ((element, time), (label, expected)) in found.iter().zip(LABELS) {
            let program = program(element.pid);
            let answers = translator.look_up(&element.name, &Application::new(0, &program));
            println!(
                "\"{}\"  {}  {time:?}  {answers:?}",
                element.name, element.kind
            );
            assert_eq!(element.pid, std::process::id());
            assert_eq!(element.name, label.replace('&', ""));
            assert!(
                answers
                    .iter()
                    .any(|a| a.text.eq_ignore_ascii_case(expected))
            );
        }
        assert_eq!(before, after, "the focus changed");
    }
}
