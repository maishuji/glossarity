//! Step 5: double-tap Left Ctrl on a label to see its meaning.
//! LISTENS TO THE KEYBOARD: see the rules for a work computer in the plan.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Instant;

use glossarity_core::gesture::{DoubleTap, Input};
use glossarity_core::{Application, Translator};
use prototype_windows::popup::Popup;
use prototype_windows::reader::{Reader, program};
use prototype_windows::translations::Translations;
use prototype_windows::{option, trigger};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// Tells the main thread that an answer is ready.
const ANSWER: u32 = WM_APP;
const VISIBLE_MS: u32 = 4000;

struct Request {
    point: POINT,
    start: Instant,
}

struct Answer {
    text: String,
    request: Request,
}

fn main() -> Result<()> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let from = option(&mut arguments, "--from").unwrap_or("ko-KR".to_owned());
    let to = option(&mut arguments, "--to").unwrap_or("en-US".to_owned());
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    let mut popup = Popup::new()?;
    let (requests, incoming) = channel();
    let (outgoing, answers) = channel();
    // Window handles cannot move to a thread, but their value can.
    let window = popup.window().0 as usize;
    thread::spawn(move || {
        if let Err(error) = look_up(&from, &to, incoming, outgoing, window) {
            eprintln!("lookup stopped: {error}");
            std::process::exit(1);
        }
    });

    trigger::listen()?;
    let mut gesture = DoubleTap::default();
    let mut message = MSG::default();
    let mut timer = 0;
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
        match message.message {
            WM_INPUT => {
                if let Some(input) = trigger::input(message.lParam) {
                    if input != Input::TapKeyUp {
                        popup.hide();
                    }
                    let mut point = POINT::default();
                    if gesture.feed(input, message.time)
                        && unsafe { GetCursorPos(&mut point) }.is_ok()
                    {
                        let start = Instant::now();
                        let _ = requests.send(Request { point, start });
                    }
                }
            }
            ANSWER => {
                for Answer { text, request } in answers.try_iter() {
                    popup.show(&text, request.point)?;
                    println!("    popup after {} ms", request.start.elapsed().as_millis());
                    unsafe {
                        let _ = KillTimer(None, timer);
                        timer = SetTimer(None, 0, VISIBLE_MS, None);
                    }
                }
            }
            WM_TIMER if message.wParam.0 == timer => {
                popup.hide();
                let _ = unsafe { KillTimer(None, timer) };
            }
            _ => {}
        }
        unsafe { DispatchMessageW(&message) };
    }
    Ok(())
}

/// Lookup thread: loads the translations once, then answers requests.
fn look_up(
    from: &str,
    to: &str,
    requests: Receiver<Request>,
    answers: Sender<Answer>,
    window: usize,
) -> Result<()> {
    let reader = Reader::new()?;
    let start = Instant::now();
    let translations = Translations::load(from, to, true);
    println!(
        "{from} to {to}: {} pairs, {} ms. Press Left Ctrl twice on a label, Ctrl+C here to stop.",
        translations.pairs,
        start.elapsed().as_millis()
    );
    let translator = Translator::new(vec![Box::new(translations)]);
    for request in requests {
        let text = answer(&reader, &translator, request.point);
        if answers.send(Answer { text, request }).is_err() {
            break;
        }
        let window = HWND(window as *mut _);
        unsafe { PostMessageW(Some(window), ANSWER, WPARAM(0), LPARAM(0))? };
    }
    Ok(())
}

fn answer(reader: &Reader, translator: &Translator, point: POINT) -> String {
    let mut labels: Vec<_> = reader.at(point).into_iter().collect();
    labels.retain(|element| !element.name.trim().is_empty());
    if let Some(text) = labels.first().and_then(|e| translate(translator, e)) {
        return text;
    }
    // The element may be a container, or a part of the one with the label.
    let near = reader.around(point).unwrap_or_default();
    if let Some(text) = near.iter().find_map(|e| translate(translator, e)) {
        return text;
    }
    let found = !labels.is_empty() || !near.is_empty();
    let text = if found {
        "No translation found"
    } else {
        "No label found here"
    };
    text.to_owned()
}

fn translate(
    translator: &Translator,
    element: &prototype_windows::reader::Element,
) -> Option<String> {
    let application = Application::new(element.pid, &program(element.pid));
    let found = translator.look_up(&element.name, &application);
    println!(
        "{}  \"{}\"  {} answers",
        element.kind,
        element.name,
        found.len()
    );
    let texts: Vec<_> = found.into_iter().map(|answer| answer.text).collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}
