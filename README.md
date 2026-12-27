# Glossarity

Ready tips for any label.

Glossarity translates the interface label under the mouse pointer. It is intended
for people who use their Linux desktop in a language they are still learning.

![The Dolphin context menu in Korean, with a popup translating one entry as "Sort By", "Sort order" and "Sort Type"](docs/images/popup.png)

## Getting Started

Requirements:

- Linux with an X11 session
- a recent stable [Rust toolchain](https://rustup.rs)
- at least one application displayed in Korean, or in another language chosen in the
  settings

```sh
git clone https://github.com/maishuji/glossarity.git
cd glossarity
make run
```

Point at a label and press Left Ctrl twice. The translation appears next to
the pointer.

## Overview

Many Linux applications install their translations as files that pair each English
text with its translated version. Glossarity reads the label through the desktop's
accessibility interface (AT-SPI), then searches these files in the other direction.
Lookups are local and need no network connection.

The project is at an early stage. Current support:

| | Status |
|---|---|
| Source language | Korean by default. The settings offer the other languages installed on the system, which have had little testing so far. |
| Target language | English by default, or another language installed on the system |
| Applications | Tested in Korean with Dolphin, GNOME Files and Anki. Other applications may work if they support AT-SPI. |
| Display server | X11. Wayland is not supported. |

Known limitations:

- Only interface labels are translated, not documents or web pages.
- Labels containing variable text, such as "3 files selected", are matched when they
  follow a single pattern. The variable part itself is not translated.
- Applications that do not expose their labels, such as Zed, cannot be read. Text
  recognition (OCR) is planned for these cases.

## Installation

```sh
make build
sudo make install
```

This installs Glossarity in `/usr/local` for all users and starts it at login. For
the first use, start it from the application menu.

`sudo make uninstall` removes it. User settings remain in `~/.config/glossarity`.

## Usage

| Action | Result |
|---|---|
| Press Left Ctrl twice | Translate the label under the pointer |
| Ctrl + mouse wheel, while the popup is visible | Change the text size for this screen |
| Click the tray icon (가) | Open the settings |
| Right-click the tray icon | Turn Glossarity off, or quit |

The settings can also be opened with `glossarity --settings`. To print each lookup
in the terminal, use `glossarity --debug`.

To detect the shortcut, Glossarity receives keyboard events from the whole session
while it is on. It does not record or transmit them.

## Development / Testing

```sh
make test        # unit tests
make lint        # clippy, warnings as errors
make fmt         # formatting check
make acceptance  # tests with real windows, in a nested X server
```

The acceptance tests take a few minutes. They need Xephyr, xdotool, KWin, the
Python bindings of Qt 5, GTK 3 and GTK 4, and Dolphin with its Korean translations.

Documentation:

- [Version 1.0 requirements](docs/prd/v1.md)
- [Design decisions](docs/adr/README.md)
- [Prototype results](docs/m0-feasibility.md) and
  [architecture](docs/m0-architecture.md)

## Contributing

Bug reports and suggestions are welcome in the
[issue tracker](https://github.com/maishuji/glossarity/issues). For a label that is
not translated, include the application, its version and the output of
`glossarity --debug`.

## License

[MIT](LICENSE)
