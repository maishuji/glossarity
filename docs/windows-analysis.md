# Windows support: analysis

Status: draft for review (2026-12-27). Nothing here is implemented or has been
tested on Windows. Statements marked *to test* are expectations.

## Summary

Windows support looks feasible. Windows has an equivalent for each desktop
service Glossarity uses, and most of the core crate can be reused.

The main uncertainty is the translations. Windows does not use gettext catalogs,
so the pairs of Korean and English texts must come from Windows' own resource
files. Classic parts of Windows should work well. Modern applications may not.

Recommendation: write a small prototype first, as M0 did for X11. Test it on a
personal computer or virtual machine, then on the work laptop once IT agrees.

## Before using the work laptop

Glossarity listens to the keyboard in the background to detect the double tap. It
stores and sends nothing, but security software may treat this behaviour as a
keylogger. An unsigned program can also be blocked by SmartScreen or company rules.

Ask IT for permission first, and give them the link to the source code. Do not work
around a block.

Three facts about the laptop also change the design:

| Question | Why it matters |
|---|---|
| Windows 10 or 11? | Menus differ, and so do the rights needed to add a language |
| Which display language now? | It decides which translations are available, see below |
| Can you add Korean as a display language? | Without it, Windows has no Korean labels to translate |

On Windows 11, [standard accounts can add a display language][languages]. A company
policy can still prevent it.

## What the code needs

As a check, the current workspace was type-checked for `x86_64-pc-windows-msvc`. It
passes without changes, including the X11 and D-Bus libraries. This shows that the
dependencies are not an obstacle. The program would still stop at startup, because
it looks for a D-Bus session and an X11 server.

| Part | Today | On Windows | Work |
|---|---|---|---|
| Gesture, label cleaning, index, ranking | Core crate | Same code | None |
| Popup drawing | `cosmic-text` | Same code; other fonts, such as Segoe UI and Malgun Gothic | Small |
| Settings window | `eframe` | Same code | Small |
| Settings file | `~/.config/glossarity` | `%APPDATA%\glossarity` | Small |
| Name of the application | `/proc` | `QueryFullProcessImageNameW` | Small |
| Tray icon | `ksni` | `Shell_NotifyIcon`, or the `tray-icon` crate | Small |
| Single copy, reload message | D-Bus name | Named mutex and a window message | Small |
| Start at login | Autostart file | Shortcut in the user's Startup folder | Small |
| Double tap | Raw XInput2 events | Raw Input | Medium |
| Popup window | X11 window without focus | Layered window without activation | Medium |
| Reading labels | AT-SPI | UI Automation | Medium |
| Translations | `.mo` and `.desktop` files | `.mui` resource files | Large |

### Double tap

Use [Raw Input][rawinput] with `RIDEV_INPUTSINK`, which delivers keys while another
program is in the foreground. It is the closest match to the XInput2 events used now.
Microsoft [recommends it over a low-level keyboard hook][hook] in most cases. Windows
can also remove a slow hook without telling the program.

Two points *to test*:

- Some layouts, including French, produce a Left Ctrl press for AltGr. The Alt key
  that follows should cancel the gesture.
- Raw Input cannot stop an event from reaching the application. Ctrl + wheel would
  resize the popup and also zoom the page below. A mouse hook that is active only
  while the popup is visible could solve this.

### Reading labels

`IUIAutomation::ElementFromPoint` returns the element at a screen position, with its
name and process. The program must be [aware of screen scaling][scaling], because
UI Automation uses physical pixels. Calls should run on
[their own thread without windows][threading], as the lookup thread does already.

This may be simpler than on Linux, where open menus need special handling. *To test*
with classic menus, the Windows 11 context menu and the taskbar.

### Popup window

A window with the `WS_EX_NOACTIVATE`, `WS_EX_TOPMOST`, `WS_EX_TOOLWINDOW`,
`WS_EX_LAYERED` and `WS_EX_TRANSPARENT` styles should take neither focus nor clicks.
*To test:* open menus stay open, and the popup appears above the Start menu.

### Programs run as administrator

Windows separates them from normal programs. Glossarity will probably not work over
them. The [`uiAccess` permission][uiaccess] exists for assistive tools, but needs a
signed program in a protected folder. This is a limitation to accept at first.

## Where translations would come from

| Source | Covers | Assessment |
|---|---|---|
| `.mui` files | Classic Windows: File Explorer, dialogs, Control Panel, Notepad on Windows 10 | First choice |
| `resources.pri` files | Modern applications: Settings, parts of Windows 11 | To study; the English texts may not be installed |
| Application files | Anki, Firefox, VS Code, Chromium-based programs | One integration each, as on Linux |
| [Microsoft terminology][terms] | Common interface terms | Optional fallback; licence to check |

### `.mui` files

Windows keeps the texts of each program in one file per language, for example
`System32\ko-KR\shell32.dll.mui` and `System32\en-US\shell32.dll.mui`. A text has the
same number in both, so joining them gives the Korean and English pair. The core
already joins texts by identifier for Anki.

Both languages must be installed. If the laptop runs in French and Korean is added,
the pairs are Korean and French. Glossarity can show French, but English also requires
the English language pack.

Texts are stored in string tables, menus and dialogs. Start with string tables and
menus. Fixed texts in dialogs often have no number of their own and need matching by
position.

File Explorer takes many labels from shared libraries such as `shell32.dll`, not from
its own file. The "application's own texts first" rule therefore needs an adjustment.

### Anki

The current integration reads a Linux library format (ELF). The Windows version of
Anki uses another one (PE), so its reader needs a second implementation.

## Code structure

[ADR 0006](adr/0006-structure.md) already expects a second platform module. The
proposal is to:

1. Move the X11, AT-SPI, tray and D-Bus code into `platform/linux`.
2. Add `platform/windows` with the same small set of functions.
3. Select one at compile time, and list the dependencies of each platform separately.
4. Add a `.mui` parser to `formats` and a Windows source to `sources`.

`background.rs` mixes the general flow with X11 calls and needs the most care. This
step should not change anything on Linux, which the existing acceptance tests can
confirm.

The choice should be recorded in a new ADR. The [requirements](prd/v1.md) also need
an update, since version 1.0 targets X11 only.

## Building and testing

- **Build:** GitHub Actions has [Windows machines, free for public
  repositories][runners]. They can build the program and run the unit tests, so the
  work laptop needs no Rust toolchain.
- **Delivery:** a zip file with one program that runs without installation or
  administrator rights. An installer and code signing can come later.
- **Desktop tests:** the current acceptance scripts depend on X11. Start with a manual
  checklist on Windows.

## Prototype

The [prototype plan](windows-prototype.md) tests these points in five steps:
translations, reading, double tap, popup, then the whole chain.

Translations come first because they carry the most uncertainty. This step needs no
keyboard access, so it is also the easiest to run on a restricted computer.

If the prototype passes, the order is: platform split on Linux, Windows module, tray
and settings, then the packaged zip file.

## Decisions needed

1. Should Windows become a supported platform, or stay a personal experiment until
   the prototype passes? Recommendation: an experiment.
2. Should it come before Firefox, VS Code and OCR (M2)? Recommendation: do the
   prototype now, then decide with its results.
3. Is a personal Windows computer or virtual machine available for the first tests?

[languages]: https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/languages-overview
[rawinput]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice
[hook]: https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc
[scaling]: https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-screenscaling
[threading]: https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading
[uiaccess]: https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview
[terms]: https://learn.microsoft.com/en-us/globalization/reference/microsoft-terminology
[runners]: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
