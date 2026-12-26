# Glossarity

**Ready tips for any label.**

Point at a label in any application, press a shortcut, and see what it means.
Glossarity is for people who run their desktop in a language they don't fully
read yet.

> **Status: early development.** It translates Korean labels to English on X11,
> tested with Dolphin and Anki.

## Getting started

You need Linux with X11, a recent [Rust toolchain](https://rustup.rs) and
applications with their Korean translations installed.

Try it without installing:

```sh
make run
```

Install it for every user of the computer. It then starts with your session:

```sh
make build
sudo make install
```

Start it the first time from the application menu. `sudo make uninstall` removes
it and keeps your settings, which are in `~/.config/glossarity`.

## Use it

- **Translate:** point at a Korean label and double-tap Left Ctrl.
- **Resize the text:** hold Ctrl and turn the mouse wheel while the popup is
  visible. Each screen keeps its size.
- **Settings:** click the 가 icon in the system tray. KDE may keep it behind the
  arrow. You can also run `glossarity --settings`.
- **Turn off or quit:** right-click the same icon.

To print each lookup in the terminal, use `make run ARGS=--debug`.

Glossarity sees every key press, to recognise the double tap. It stores and sends
none of them, and receives none while it is off.

## Goals

- Work the same way in system menus and application menus.
- Show up to three translations next to the pointer, without closing the menu.
- Run locally.
- Translate Korean first, then Japanese and Traditional Chinese.
- Translate to English by default, with a configurable target language.

Glossarity is a lookup tool, not a language-learning application.

## How it is meant to work

1. Double-tap Left Ctrl while pointing at a label.
2. Glossarity reads the label through the desktop's accessibility interface.
3. It finds the original English text in the translation files that applications
   already install.
4. A small popup shows the result.

Glossarity targets X11. Wayland is an optional step for later, once the
application is stable.

## Documentation

- [Version 1.0 requirements](docs/prd/v1.md)
- [M0 feasibility plan and results](docs/m0-feasibility.md)
- [M0 prototype architecture](docs/m0-architecture.md)
- [Decision records](docs/adr/README.md)

## Licence

[MIT](LICENSE)
