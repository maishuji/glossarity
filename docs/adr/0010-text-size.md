# ADR 0010: Text size follows the desktop, then the user

Status: Accepted (2026-12-26)

## Context

The owner found the prototype's text too small on a 4K screen and right on a
1080p one. They asked for Ctrl + mouse wheel on the popup, and a default size in
the settings.

The popup lets the mouse through, so a menu below stays usable. Left alone, the
wheel would therefore reach the application underneath.

## Considered options

- **Fixed size with a setting:** wrong on one screen or the other.
- **Size from the screen's resolution:** fails on unusual screens. The owner's
  second screen is 3840 x 1100.
- **Size from the physical screen dimensions:** screens often report them wrongly,
  and viewing distance matters too.
- **Desktop scaling as the start, then the user's choice for each screen.**

## Decision

- Start from the desktop's scaling, at a size slightly larger than menu text.
- While the popup is visible, Ctrl + wheel changes the size at once, between 50%
  and 300%, and keeps the popup open.
- Remember the size for each screen.
- The settings offer a default size and a reset.

To catch the wheel, take over Ctrl + wheel **only while the popup is visible**,
and listen to raw events for the case of an open menu.

## Consequences

- Tested in a nested X server with a Qt application: in a window, Glossarity gets
  the wheel and the application does not.
- With a menu open, both get it. A menu long enough to scroll will move.
- Another program that already reserves Ctrl + wheel would win. The settings
  still work in that case.
- The wheel works anywhere on the screen while the popup is visible, not only over
  the popup, which sits beside the pointer.
