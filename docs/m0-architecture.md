# M0 prototype architecture

How the [feasibility prototype](m0-feasibility.md) works, and which parts of it
should survive. The code in `prototype/m0` is throwaway; the decisions it tested
are recorded in the [decision records](adr/README.md).

## What happens on a double tap

1. `trigger` receives raw key events from X11 and recognises two short taps on
   Left Ctrl.
2. `pointer` finds the window under the mouse, its size and its process.
3. `reader` asks the application, through AT-SPI, for the label at that point.
   Open menus are asked first.
4. `catalog` looks the label up in an index built at startup from the installed
   translation files.
5. `popup` shows up to three English originals next to the pointer for four
   seconds.

All of this runs in one process. A second thread only listens for menus opening
and closing.

## Modules

| Module | Responsibility | Depends on |
|---|---|---|
| `gesture` | Recognise a double tap from timed inputs | Nothing |
| `catalog` | Read `.mo` files, clean labels, rank results | Files only |
| `trigger` | Turn raw X11 events into gesture inputs | X11 |
| `pointer` | Window, process and position under the mouse | X11 |
| `popup` | Draw text without taking focus or clicks | X11 |
| `reader` | Read the label, remember open menus | AT-SPI over D-Bus |

`gesture` and `catalog` know nothing about the desktop, so they can move to a
Wayland version unchanged. `trigger`, `pointer` and `popup` would need a Wayland
counterpart. `reader` would stay mostly the same, but Wayland gives it less
information about window positions.

## Programs

| Program | Purpose |
|---|---|
| `glossarity` | The whole chain |
| `trigger`, `popup`, `read` | One step each, for diagnosis |

## How it was tested

- **Unit tests** cover the gesture rules, scaling, popup placement, `.mo` parsing,
  label cleaning and ranking.
- **`nested-test.sh`** checks the trigger and popup against an open menu.
- **`dolphin-test.sh`** checks 20 labels of Dolphin in Korean, from pointer to
  translation.

Both scripts use a nested X server, so simulated keys never reach the real
desktop. They have no window manager, which the real session does.

## Known limits

- **Text:** the popup uses an old X font that shows Western characters only, at a
  fixed size. It cannot display Korean and does not follow desktop scaling.
- **Sources:** labels from `.desktop` files and Qt's own `.qm` files are not
  indexed. Applications with private translations, such as Firefox, are not
  covered.
- **Filled-in labels:** "파일 1개" does not match its pattern "파일 %1개".
- **Context:** the application's own catalog comes first, but shared KDE
  libraries are not told apart from unrelated applications.
- **Settings:** the source language, the timings and the catalog folder are fixed
  in the code.
- **Windows of the same size:** the reader matches windows by shape, then by
  position. Two similar windows of one application could be confused.

## Privacy

The programs receive every key press while they run. Key codes are compared with
Left Ctrl and dropped; nothing is stored or sent. The `glossarity` and `read`
programs print the labels you look up in their terminal.
