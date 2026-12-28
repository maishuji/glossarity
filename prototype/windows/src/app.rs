//! The whole chain: double-tap Left Ctrl on a label to see its meaning.
//! LISTENS TO THE KEYBOARD: see the rules for a work computer in the plan.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Instant;

use glossarity_core::gesture::{DoubleTap, Input};
use glossarity_core::{Application, Translator};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};

use crate::popup::Popup;
use crate::reader::{Element, Reader, program};
use crate::translations::Translations;
use crate::tray::{self, Choice, Tray};
use crate::trigger;

/// Tells the main thread that an answer is ready.
const ANSWER: u32 = WM_APP;
const VISIBLE_MS: u32 = 4000;

pub struct Options {
    pub from: String,
    pub to: String,
    /// Show an icon near the clock. Without it, the program ends with Ctrl+C.
    pub tray: bool,
    /// Start turned off: no input is received until it is turned on.
    pub off: bool,
}

struct Request {
    point: POINT,
    start: Instant,
}

struct Answer {
    text: String,
    request: Request,
}

/// Reports an error in a window, because the application has no terminal.
pub fn fail(text: &str) -> ! {
    eprintln!("{text}");
    let style = MB_ICONWARNING | MB_SETFOREGROUND;
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Glossarity"), style) };
    std::process::exit(1);
}

pub fn run(options: Options) -> Result<()> {
    let Options { from, to, .. } = options;
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        // Two programs would show two popups. Windows frees the name at the end.
        CreateMutexW(None, false, w!("Local\\Glossarity"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            fail("Glossarity is already open. Its icon is near the clock, or behind the ^ arrow.");
        }
    }
    let mut popup = Popup::new()?;
    let (requests, incoming) = channel();
    let (outgoing, answers) = channel();
    let languages = format!("{from} to {to}");
    // Window handles cannot move to a thread, but their value can.
    let window = popup.window().0 as usize;
    thread::spawn(move || {
        if let Err(error) = look_up(&from, &to, incoming, outgoing, window) {
            fail(&format!("Glossarity stopped: {error}"));
        }
    });

    let mut enabled = !options.off;
    let (input, mut tray) = if options.tray {
        let tray = Tray::new(&languages, enabled)?;
        (tray.window(), Some(tray))
    } else {
        (trigger::window()?, None)
    };
    if enabled {
        trigger::listen(input)?;
    }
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
            tray::MENU | tray::RESTORE => {
                if let Some(tray) = &mut tray {
                    if message.message == tray::RESTORE {
                        tray.restore();
                    } else {
                        match tray.menu()? {
                            Some(Choice::Switch) => {
                                enabled = !enabled;
                                if enabled {
                                    trigger::listen(input)?;
                                } else {
                                    trigger::stop()?;
                                    popup.hide();
                                }
                                gesture = DoubleTap::default();
                                tray.set_enabled(enabled);
                            }
                            Some(Choice::Quit) => unsafe { PostQuitMessage(0) },
                            None => {}
                        }
                    }
                }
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
        "{from} to {to}: {} pairs, {} ms. Press Left Ctrl twice on a label.",
        translations.pairs,
        start.elapsed().as_millis()
    );
    if translations.pairs == 0 {
        fail(&format!(
            "Windows has no texts to translate from {from} to {to}."
        ));
    }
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

fn translate(translator: &Translator, element: &Element) -> Option<String> {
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
