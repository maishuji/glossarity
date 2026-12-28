//! The icon near the clock, with a menu to turn the program off or quit.

use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::languages::Language;

/// Resource number that build.rs gives to the icon.
const ICON: usize = 1;
/// Sent by Windows when the mouse is used on the icon.
const MOUSE: u32 = WM_APP + 1;
/// Asks the main loop to show the menu.
pub const MENU: u32 = WM_APP + 2;
/// Asks the main loop to add the icon again, after a restart of Explorer.
pub const RESTORE: u32 = WM_APP + 3;

/// Menu number of the first language.
const FIRST_LANGUAGE: usize = 10;

/// Number of the "taskbar created" message, chosen by Windows.
static TASKBAR: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, PartialEq, Eq)]
pub enum Choice {
    /// Turn on or off.
    Switch,
    /// Translate to this language.
    Target(Language),
    Quit,
}

pub struct Tray {
    window: HWND,
    icon: HICON,
    source: String,
    target: Language,
    enabled: bool,
}

impl Tray {
    pub fn new(source: &str, target: &Language, enabled: bool) -> Result<Self> {
        unsafe {
            TASKBAR.store(
                RegisterWindowMessageW(w!("TaskbarCreated")),
                Ordering::Relaxed,
            );
            let module = HINSTANCE::from(GetModuleHandleW(None)?);
            let class = w!("GlossarityTray");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(receive),
                hInstance: module,
                lpszClassName: class,
                ..Default::default()
            });
            // Never shown. It is not a message-only window, because those do not
            // receive the "taskbar created" message.
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                w!("Glossarity"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module),
                None,
            )?;
            let size = |index| GetSystemMetrics(index);
            let icon = LoadImageW(
                Some(module),
                PCWSTR(ICON as *const u16),
                IMAGE_ICON,
                size(SM_CXSMICON),
                size(SM_CYSMICON),
                LR_DEFAULTCOLOR,
            )?;
            let tray = Self {
                window,
                icon: HICON(icon.0),
                source: source.to_owned(),
                target: target.clone(),
                enabled,
            };
            let mut data = tray.data();
            data.uFlags |= NIF_INFO;
            write(&mut data.szInfoTitle, "Glossarity is open");
            let hint = if enabled {
                "Point at a label and press Left Ctrl twice. Quit from the icon near the clock."
            } else {
                "It is turned off. Turn it on from the icon near the clock."
            };
            write(&mut data.szInfo, hint);
            // Fails if the taskbar is not ready: `restore` adds the icon later.
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            Ok(tray)
        }
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data()) };
    }

    pub fn set_target(&mut self, target: &Language) {
        self.target = target.clone();
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data()) };
    }

    /// Shows a message of Windows.
    pub fn notify(&self, title: &str, text: &str) {
        let mut data = self.data();
        data.uFlags |= NIF_INFO;
        write(&mut data.szInfoTitle, title);
        write(&mut data.szInfo, text);
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    pub fn restore(&self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &self.data()) };
    }

    /// Shows the menu next to the pointer and waits for a choice.
    pub fn menu(&self, languages: &[Language]) -> Result<Option<Choice>> {
        let switch = if self.enabled { "Turn off" } else { "Turn on" };
        unsafe {
            let menu = CreatePopupMenu()?;
            let title = HSTRING::from(self.title());
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &title)?;
            AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
            let targets = CreatePopupMenu()?;
            for (index, language) in languages.iter().enumerate() {
                let checked = if *language == self.target {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                let name = HSTRING::from(language.name.as_str());
                AppendMenuW(targets, MF_STRING | checked, FIRST_LANGUAGE + index, &name)?;
            }
            // The menu now owns the submenu, and destroys it too.
            AppendMenuW(menu, MF_POPUP, targets.0 as usize, w!("Translate to"))?;
            AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(switch))?;
            AppendMenuW(menu, MF_STRING, 2, w!("Quit"))?;
            let mut at = POINT::default();
            GetCursorPos(&mut at)?;
            // Without this, a click elsewhere would not close the menu.
            let _ = SetForegroundWindow(self.window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            let choice = TrackPopupMenu(menu, flags, at.x, at.y, None, self.window, None);
            // Without this, the next menu can close at once (see TrackPopupMenu).
            PostMessageW(Some(self.window), WM_NULL, WPARAM(0), LPARAM(0))?;
            DestroyMenu(menu)?;
            Ok(match choice.0 {
                1 => Some(Choice::Switch),
                2 => Some(Choice::Quit),
                choice => {
                    let index = (choice as usize).checked_sub(FIRST_LANGUAGE);
                    let language = index.and_then(|index| languages.get(index));
                    language.cloned().map(Choice::Target)
                }
            })
        }
    }

    fn title(&self) -> String {
        let state = if self.enabled { "" } else { " (off)" };
        format!("Glossarity: {} to {}{state}", self.source, self.target.name)
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: MOUSE,
            hIcon: self.icon,
            ..Default::default()
        };
        write(&mut data.szTip, &self.title());
        data
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) };
    }
}

/// Copies a text into a fixed field, which must end with a zero.
fn write(field: &mut [u16], text: &str) {
    let last = field.len() - 1;
    for (unit, value) in field[..last].iter_mut().zip(text.encode_utf16()) {
        *unit = value;
    }
}

/// Windows calls this directly, so it only passes the work to the main loop.
unsafe extern "system" fn receive(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let post = |message| {
        let _ = unsafe { PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)) };
        LRESULT(0)
    };
    match message {
        MOUSE if [WM_LBUTTONUP, WM_RBUTTONUP].contains(&(l.0 as u32)) => post(MENU),
        // Lets another program close this one normally, icon included.
        WM_CLOSE => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ if message == TASKBAR.load(Ordering::Relaxed) => post(RESTORE),
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}
