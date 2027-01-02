# Windows prototype plan

Status: started (2026-12-27). The code is written. Steps 1 and 2 have been tried in
[French](#preliminary-run-in-french-2026-12-27), and the whole chain once,
[informally](#first-use-in-file-explorer-2026-12-28).

**Question:** can Glossarity find translations, read a label and show a popup on
Windows, while a menu is open?

This page contains what is needed to build the prototype on a Windows computer. The
[Windows analysis](windows-analysis.md) explains the choices behind it.

## Scope

- Windows 10 or 11, 64-bit, with Korean as the display language.
- File Explorer, because it is on every computer and uses classic resource files.
- Throwaway code in Rust, in `prototype/windows`.
- Debug output in a terminal, and a fixed text or plain window for the popup.

Out of scope: tray icon, settings, start at login, installer, modern applications
(Settings, Microsoft Store), Anki, browsers and OCR.

## Rules for a work computer

Steps 1 and 2 read files and labels. **Steps 3 to 5 listen to the keyboard of the
whole session.** Ask IT before running them on a work computer. If the programs in
steps 1 and 2 are not covered by the company's rules either, use a personal computer or
a virtual machine for everything.

If security software blocks a program, stop and report it. Do not add an exclusion.

Never print or save keys, in any step. Work labels can contain names of files or
people, so do not commit raw output or screenshots.

## Step 0: prepare the computer

### Languages

Add Korean in *Settings > Time & language > Language & region*, with its language
pack. Also add English (United States) if Windows runs in another language.

Check in PowerShell that both sets of files are present:

```powershell
Test-Path C:\Windows\System32\ko-KR\shell32.dll.mui
Test-Path C:\Windows\System32\en-US\shell32.dll.mui
```

Both must answer `True`. Step 1 does not need more. For the other steps, choose
Korean as the Windows display language, then sign out and in again. Write down the
path to this setting first, because it will be in Korean afterwards.

### Tools

1. Install [Git](https://git-scm.com/download/win).
2. Install Rust with [rustup](https://rustup.rs). It also proposes the Visual Studio
   C++ Build Tools, which are required and may need administrator rights.
3. Get the code and create a branch:

```powershell
git clone https://github.com/maishuji/glossarity.git
cd glossarity
git switch -c feat/windows-prototype
cargo test -p glossarity-core
```

The unit tests have not been run on Windows. At least one test uses Unix-only code
(`std::os::unix`, in `sources/desktop_entries.rs`), so the test build is expected to
fail there. Mark that test with `#[cfg(unix)]` and note any other failure.

### Project

Create this structure. The root workspace already ignores `prototype`.

```text
prototype/windows/
  Cargo.toml
  src/bin/strings.rs     step 1
  src/bin/read.rs        step 2
  src/bin/taps.rs        step 3
  src/bin/popup.rs       step 4
  src/bin/glossarity.rs  step 5
```

The [starter code](#starter-code) at the end covers the Windows calls of steps 1 to 4.

**Done when** `cargo run --bin strings -- C:\Windows\System32\ko-KR\shell32.dll.mui`,
run from `prototype\windows`, prints a number of strings above zero.

### Test labels

Choose 20 labels of File Explorer and write them in the [results](#labels) before
starting, so that the choice does not depend on what works:

| Place | Number |
|---|---|
| Navigation pane and column headers | 4 |
| Toolbar or ribbon | 4 |
| Context menu of an empty area, including one submenu | 6 |
| Context menu of a file | 3 |
| *Properties* window of a file: tabs and buttons | 3 |

On Windows 11, take half of the context menu labels from the new menu and half from
the classic one (*Show more options*). Record them separately.

To know the right English text, look at the same place with Windows in English, or on
another computer. Do not use the prototype's own answer as the reference.

## Step 1: translations

**Goal:** give a Korean label to a command and get its English text.

1. Start from `strings.rs`, which reads the string tables of one file.
2. Read every `*.mui` file in `C:\Windows\System32\ko-KR` and `C:\Windows\ko-KR`. Skip
   files that cannot be opened, and count them.
3. For each one, read the file with the same name in the matching `en-US` directory.
   Join the two by string number.
4. Clean both texts: cut at the first tab, because menus store `Copy\tCtrl+C`. Then
   remove shortcut markers and final ellipses. Copy `clean` from
   `crates/glossarity-core/src/label.rs`, which is private.
5. Drop empty texts, and pairs where both texts are equal.
6. Put the pairs in a type that implements `glossarity_core::sources::Source`.
   `Translator` then ranks them and returns three results.
7. Add two outputs: the answers for a label, and with `--files` every file that
   contains it. The second one shows where a label comes from.
8. Print the number of files, of pairs, and the loading time.

If fewer than 16 labels are found, add the menus. Open each file as above, list the
resources of type 4 (`RT_MENU`), load them with `LoadMenuW`, and read the entries with
`GetMenuItemInfoW`. Join them by menu, then by command number; use the position for
submenus, which have no number. Dialogs (type 5) come last.

**Passes when** the right English text is in the first three results for at least 16
of the 20 labels, and loading takes less than 3 seconds.

**Record:** which files the labels come from. The real application needs this to rank
the texts of File Explorer first.

**If it fails:** search the missing labels with `--files` in all of `C:\Windows`,
then look at `resources.pri` files. If most labels come from there, stop and review
the approach before step 2.

## Step 2: reading

**Goal:** print the label under the pointer.

1. Run `read.rs`. It prints the element under the pointer every two seconds.
2. Move over the 20 labels and compare the text exactly, shortcut letters included.
3. For a container or an empty name, also print the parent and the children that
   contain the point. Use `ControlViewWalker` for this.
4. Repeat at 100% and 150% scaling. With two screens, use a different scaling on each.
5. Measure the time of `ElementFromPoint` together with `CurrentName`.
6. Try the taskbar, the Start menu and Settings. Record them without counting them.

**Passes when** at least 18 of 20 labels are exact at both scalings, with the menu
still open, and a reading usually takes less than 100 ms.

**If it fails** in classic menus only, try `AccessibleObjectFromPoint`, the older
accessibility interface. If it fails elsewhere, record it as a case for OCR.

## Step 3: double tap

**Goal:** detect two taps on Left Ctrl, including while a menu is open.

1. Run `taps.rs`. It uses the gesture code of the core crate without changes, and
   prints a counter only.
2. Double-tap 20 times in a text editor, then 20 times with a context menu open.
3. Press Ctrl+C then Ctrl+V quickly, 20 times.
4. Do 5 quick Ctrl+clicks, and 5 double taps on *Right* Ctrl.
5. On a layout with AltGr, type 20 characters that need it, such as `@` or `#`.
6. Use the computer normally for ten minutes.
7. Look at the processor use in Task Manager while moving the mouse. If it is
   noticeable, register the mouse only between the first and second tap.

**Passes when** at least 19 of 20 are detected in both cases, the menu stays open, and
items 3 to 6 give no trigger.

**If it fails** with a menu open, try a low-level keyboard hook
(`SetWindowsHookExW` with `WH_KEYBOARD_LL`) on its own thread. It is more likely to be
flagged by security software, so mention it to IT before trying it at work.

## Step 4: popup

**Goal:** show a window that does not disturb the application.

1. Run `popup.rs`. It shows a fixed text next to the pointer every three seconds.
2. Open a context menu, then a submenu, and wait for the popup over each.
3. Click a menu entry through the popup.
4. Type in a text editor while the popup moves: no key may be lost.
5. Check the taskbar and Alt+Tab: the popup must not be listed.
6. Check that it appears above the Start menu and the Windows 11 context menu.
7. Repeat on a second screen, and near the right and bottom edges. The starter code
   does not keep the window inside the screen yet; use `MonitorFromPoint` and
   `GetMonitorInfoW` for that.

**Passes when** menus stay open every time, clicks reach the entry below, and focus
never changes.

**If it fails** only above the Start menu, record it as a limitation.

## Step 5: whole chain

**Goal:** double-tap on a label and see its English text.

Use two threads, as the Linux version does:

| Thread | Work |
|---|---|
| Main | Receives `WM_INPUT`, detects the gesture, owns the popup, hides it |
| Lookup | Loads the translations once, calls UI Automation, looks the label up |

1. On a double tap, the main thread reads the pointer position and sends it to the
   lookup thread through a channel.
2. The lookup thread sends the answer back through a second channel, then wakes the
   main thread with `PostMessageW` and a private message (`WM_APP`).
3. The main thread sets the text with `SetWindowTextW` and shows the popup.
4. The popup hides after four seconds, or at the next key or click.
5. Show "No translation found" or "No label found here" when there is no answer.

Then test the 20 labels again and measure the time from the second tap to the popup.

**Passes when** at least 16 of 20 labels show the right English text, menus never
close, and the popup usually appears in less than 300 ms.

## Results

Fill these tables on the Windows computer, and commit them with the code.

| Environment | Value |
|---|---|
| Windows version (`winver`) | |
| Personal, virtual or work computer | |
| Display languages installed | |
| Screens and scaling | |
| Date | |

| Step | Result | Pass? |
|---|---|---|
| 1. Labels translated | of 20, loaded in | |
| 2. Labels read at 100% | of 20 | |
| 2. Labels read at 150% | of 20 | |
| 3. Double taps, text editor | of 20 | |
| 3. Double taps, menu open | of 20 | |
| 3. False triggers | | |
| 4. Menus closed by the popup | | |
| 5. Labels translated, whole chain | of 20 | |
| 5. Time to popup | | |
| Security alerts | | |

### Labels

| # | Place | Korean label | English label | Translated | Read | File |
|---|---|---|---|---|---|---|
| 1 | | | | | | |

Add one row for each label.

### Preliminary run in French (2026-12-27)

Windows 11 25H2 (build 26200) on a work computer, displayed in English, with the French
language files but without Korean. This checks the method. It does not replace the
tables above, which stay empty until Korean is installed.

| Check | Result |
|---|---|
| Core unit tests | 41 pass, after limiting one symbolic link to Unix |
| Files read, French to English | 1727, none skipped |
| Pairs | 127,664 from string tables, 130,711 with menus |
| Loading time | 2.0 s the first time, then 0.3 s |
| Labels translated, string tables only | 18 of 20 |
| Labels translated, with menus | 19 of 20 (`Trier`, "Sort", is missing) |
| Reading a window of its own | 3 of 3 exact, 25 to 65 ms |
| Steps 3 to 5 | Written and compiled, not run that day |

The 20 labels are in `prototype/windows/labels-fr.tsv`. They were written from memory,
not copied from File Explorer. Real labels of File Explorer have not been read yet.

"Sort by" and "Group by" come from `shell32.dll`, not from `explorer.exe`. This confirms
that the texts of shared libraries must rank first for File Explorer.

### First use in File Explorer (2026-12-28)

Same computer, from English to French, on the navigation pane. This was an informal
use, without counting or measuring. The checks of steps 3 to 5 are still to do.

| Observation | Result |
|---|---|
| Double tap on Left Ctrl | Detected, popup shown next to the pointer |
| Focus | No loss noticed. Not checked with a menu or submenu open |
| `Downloads` | "No translation found" |

File Explorer names this item `Downloads (pinned)` for accessibility tools, and folders
of OneDrive `Pictures (OneDrive)`. The lookup now ignores these notes when the full
label is not found. Used again with this change, `Downloads` shows its translation.

## Decision

- **All steps pass:** write the decision record for Windows, then separate the Linux
  code from the shared code.
- **Only step 1 fails:** Windows needs another source of translations. Compare the
  Microsoft terminology files and a dictionary before continuing.
- **Step 2 fails:** wait for the OCR work planned in M2.
- **Step 3 or 4 fails:** try an ordinary shortcut registered with `RegisterHotKey`. It
  does not listen to the other keys, which may also suit a work computer better.

## Starter code

Checked on Linux with Rust 1.100 and Clippy for the `x86_64-pc-windows-msvc` target,
from `prototype/windows`. It compiles, but **has not been run on Windows**.

### `Cargo.toml`

```toml
[package]
name = "prototype-windows"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
glossarity-core = { path = "../../crates/glossarity-core" }
windows = { version = "0.101", features = [
    "Win32_Foundation",
    "Win32_Graphics_Gdi",
    "Win32_System_Com",
    "Win32_System_LibraryLoader",
    "Win32_System_Threading",
    "Win32_UI_Accessibility",
    "Win32_UI_HiDpi",
    "Win32_UI_Input",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_WindowsAndMessaging",
] }
```

### `src/bin/strings.rs`

```rust
use std::collections::HashMap;
use std::path::Path;
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::*;
use windows::core::{HSTRING, PCWSTR, Result};

/// Resource type of string tables (`RT_STRING` in the Windows headers).
const STRING_TABLE: PCWSTR = PCWSTR(6 as *const u16);

/// Reads the string tables of one `.mui` file, by string number.
fn strings(file: &Path) -> Result<HashMap<u32, String>> {
    let flags = LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE;
    let mut texts = HashMap::new();
    unsafe {
        let module = LoadLibraryExW(&HSTRING::from(file), None, flags)?;
        // Block N holds the strings (N - 1) * 16 to (N - 1) * 16 + 15.
        for block in 1..=4096_u16 {
            let name = PCWSTR(block as usize as *const u16);
            let Some(data) = resource(module, name) else {
                continue;
            };
            let mut units = data.as_chunks().0.iter().map(|&b| u16::from_le_bytes(b));
            for index in 0..16 {
                // Each string is its length, then its UTF-16 text. Unused ones have length 0.
                let Some(length) = units.next() else { break };
                let text: Vec<u16> = units.by_ref().take(length.into()).collect();
                if length > 0 {
                    let id = (u32::from(block) - 1) * 16 + index;
                    texts.insert(id, String::from_utf16_lossy(&text));
                }
            }
        }
        FreeLibrary(module)?;
    }
    Ok(texts)
}

/// Copies one string block out of the module.
unsafe fn resource(module: HMODULE, name: PCWSTR) -> Option<Vec<u8>> {
    unsafe {
        let found = FindResourceW(Some(module), name, STRING_TABLE);
        if found.is_invalid() {
            return None;
        }
        let size = SizeofResource(Some(module), found) as usize;
        let data = LockResource(LoadResource(Some(module), found).ok()?);
        (!data.is_null()).then(|| std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec())
    }
}

fn main() -> Result<()> {
    for arg in std::env::args().skip(1) {
        println!("{} strings", strings(Path::new(&arg))?.len());
    }
    Ok(())
}
```

### `src/bin/read.rs`

```rust
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::Result;

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let mut point = POINT::default();
            GetCursorPos(&mut point)?;
            match automation.ElementFromPoint(point) {
                Ok(element) => println!(
                    "{point:?}  \"{}\"  {}  pid {}",
                    String::from_utf16_lossy(&element.CurrentName()?),
                    String::from_utf16_lossy(&element.CurrentLocalizedControlType()?),
                    element.CurrentProcessId()?
                ),
                Err(error) => println!("{point:?}  {error}"),
            }
        }
    }
}
```

### `src/bin/taps.rs`

```rust
use glossarity_core::gesture::{DoubleTap, Input};
use std::mem::size_of;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

fn listen(window: HWND) -> Result<()> {
    // Usage page 1: usage 6 is the keyboard, usage 2 the mouse.
    let device = |usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: window,
    };
    unsafe { RegisterRawInputDevices(&[device(6), device(2)], size_of::<RAWINPUTDEVICE>() as u32) }
}

/// Reduces a `WM_INPUT` message to what the gesture needs.
fn input(message: LPARAM) -> Option<Input> {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let header = size_of::<RAWINPUTHEADER>() as u32;
    let handle = HRAWINPUT(message.0 as *mut _);
    let data = Some(&raw mut raw as *mut _);
    unsafe {
        if GetRawInputData(handle, RID_INPUT, data, &mut size, header) == u32::MAX {
            return None;
        }
        if raw.header.dwType == RIM_TYPEMOUSE.0 {
            // Moving is allowed between the taps; buttons and the wheel cancel.
            let buttons = raw.data.mouse.Anonymous.Anonymous.usButtonFlags;
            return (buttons != 0).then_some(Input::Other);
        }
        let key = raw.data.keyboard;
        let flags = u32::from(key.Flags);
        // Scan code 1D is Ctrl; the E0 prefix marks the right one.
        let left_ctrl = key.MakeCode == 0x1D && flags & (RI_KEY_E0 | RI_KEY_E1) == 0;
        Some(match (left_ctrl, flags & RI_KEY_BREAK != 0) {
            (true, false) => Input::TapKeyDown,
            (true, true) => Input::TapKeyUp,
            (false, _) => Input::Other,
        })
    }
}

fn main() -> Result<()> {
    unsafe {
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?;
        listen(window)?;
        let (mut gesture, mut taps) = (DoubleTap::default(), 0);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.message == WM_INPUT
                && let Some(input) = input(message.lParam)
                && gesture.feed(input, message.time)
            {
                taps += 1;
                println!("double tap {taps}");
            }
            DispatchMessageW(&message);
        }
    }
    Ok(())
}
```

### `src/bin/popup.rs`

```rust
use windows::Win32::Foundation::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let style =
            WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        // "STATIC" draws its own title: enough for a test.
        let popup = CreateWindowExW(
            style,
            w!("STATIC"),
            w!("Sort By"),
            WS_POPUP | WS_BORDER,
            0,
            0,
            240,
            60,
            None,
            None,
            None,
            None,
        )?;
        SetLayeredWindowAttributes(popup, COLORREF(0), 255, LWA_ALPHA)?;
        SetTimer(Some(popup), 1, 3000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.message == WM_TIMER {
                let mut at = POINT::default();
                GetCursorPos(&mut at)?;
                let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW;
                SetWindowPos(popup, Some(HWND_TOPMOST), at.x + 16, at.y + 24, 0, 0, flags)?;
            }
            DispatchMessageW(&message);
        }
    }
    Ok(())
}
```
