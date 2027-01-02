//! Chooses a language in the menu of the icon, with keys sent to this menu only. It
//! shows the icon and the menu for a moment, and listens to no input:
//! `cargo test --release --test menu -- --ignored`
#![cfg(windows)]

use std::thread;
use std::time::Duration;

use prototype_windows::languages::Language;
use prototype_windows::tray::{Choice, Tray};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN};

#[test]
#[ignore = "shows an icon and a menu"]
fn a_language_is_chosen_in_the_menu() {
    let languages = [
        ("en-US", "English"),
        ("fr-FR", "French"),
        ("zh-TW", "Chinese"),
    ];
    let languages = languages.map(|(code, name)| Language {
        code: code.to_owned(),
        name: name.to_owned(),
    });
    let tray = Tray::new("Korean", &languages[0], false).unwrap();
    let choose = |keys: &'static [VIRTUAL_KEY]| {
        let window = tray.window().0 as usize;
        let sender = thread::spawn(move || {
            for key in keys {
                thread::sleep(Duration::from_millis(300));
                let key = WPARAM(key.0.into());
                let window = Some(HWND(window as *mut _));
                unsafe { PostMessageW(window, WM_KEYDOWN, key, LPARAM(0)) }.unwrap();
            }
        });
        let choice = tray.menu(&languages).unwrap();
        sender.join().unwrap();
        choice
    };
    // From the bottom: Quit, Turn on, Translate to.
    let french = [VK_UP, VK_UP, VK_UP, VK_RIGHT, VK_DOWN, VK_RETURN];
    let french: &'static [_] = Box::leak(Box::new(french));
    assert_eq!(choose(french), Some(Choice::Target(languages[1].clone())));
    assert_eq!(choose(&[VK_UP, VK_UP, VK_RETURN]), Some(Choice::Switch));
    assert_eq!(choose(&[VK_UP, VK_RETURN]), Some(Choice::Quit));
    assert_eq!(choose(&[VK_ESCAPE]), None);
}
