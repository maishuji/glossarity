# Glossarity

**Ready tips for any label.**

Point at a label in any application, press a shortcut, and see what it means.
Glossarity is for people who run their desktop in a language they don't fully
read yet.

> **Status: early development.** Version 1.0 is being built in `crates/`, and
> there is nothing to install yet. A throwaway prototype translates Korean labels
> in Dolphin on X11: see how to [run it](prototype/m0/README.md).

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
