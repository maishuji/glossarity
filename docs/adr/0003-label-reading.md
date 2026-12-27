# ADR 0003: Read labels through AT-SPI, open menus first

Status: Accepted (2026-12-26)

## Context

Glossarity needs the exact text under the pointer, in any application.

## Considered options

- **AT-SPI**, the accessibility interface: exact text, element type and
  application, but only where the application supports it.
- **Screenshot and OCR:** works on anything visible, but slower, less exact and
  without element types.

## Decision

Use AT-SPI first. Keep OCR as a later fallback for applications without it.

Ask open menus before the window. Dolphin's context menus are missing from its
accessibility tree, and the window answers with what is *behind* the menu. Menus
announce themselves when they open, so the reader listens and remembers them.

Convert the pointer position by comparing the window's size in X11 and in AT-SPI,
because Qt reports unscaled sizes on a scaled display.

## Consequences

- Tested on Dolphin: 20 of 20 labels exact at normal and 1.5x scale, usually in
  under 20 ms.
- Events and questions need separate connections. On a shared one, a burst of
  events blocks every reply; Anki did this. `scripts/busy-test.sh` covers it.
- Menus opened before Glossarity starts are unknown to it.
- One status bar label (`확대/축소:`) could not be read; the cause is unknown.
- GTK needs its own handling, added on 2026-12-27. Its menus are not announced as
  popup menus, GTK 4 often does not answer what is under a point, and windows have
  an invisible shadow that the tree leaves out. The reader then searches the
  application and compares positions. `scripts/gtk3-test.sh` and
  `scripts/gtk4-test.sh` cover it.
- That search sends requests in groups. One at a time, a busy GNOME Files needed up
  to a second. It now usually takes under 50 ms.
- Icons without a text in GTK 4 give no label.
- Dolphin, GNOME Files and Anki can be read. Electron applications and Zed may need OCR.
- Calls have a 500 ms limit so a stuck application cannot block the lookup long.
