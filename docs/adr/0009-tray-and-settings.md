# ADR 0009: Tray icon with a settings window

Status: Accepted (2026-12-26)

## Context

Glossarity runs in the background. The owner wants to click its icon in the panel
to reach the settings and an on/off switch, with nothing else on the screen.

## Considered options

- **Tray menu only:** light, but poor for choosing languages and sizes.
- **Main window kept open or minimised:** takes space in the task bar.
- **Tray icon that opens a settings window.**

## Decision

Show a tray icon through the desktop's standard protocol (StatusNotifierItem).

- A click opens the settings window, with the on/off switch at the top.
- The icon's menu offers the same switch, Settings and Quit.
- The icon looks different while Glossarity is off.
- The icon tells the desktop it needs no attention, so KDE can keep it behind the
  tray arrow.

Build the window with `egui`, as in the owner's `skill-monitor` application. Run
it as a separate short-lived process, started on click. It saves the settings and
tells the background process over D-Bus to apply them.

## Consequences

- The background process stays small: it never loads the window toolkit.
- This adds an exception to [ADR 0006](0006-structure.md): two processes while
  the settings are open.
- The D-Bus name also prevents a second copy from starting (REQ-11).
- Checked in M1: `ksni` 0.3 works with our D-Bus library. Its version 0.4 needs
  `zbus` 6, which [ADR 0006](0006-structure.md) avoids. How KDE places the icon is
  still to be seen in a real session.
- A click while the window is open replaces the window, which could be hidden
  behind others. Nothing is lost, since each change is saved at once.
- Both processes write the settings file. Each change reads it again first.
- Desktops without a tray, such as plain GNOME, need `glossarity --settings`.
