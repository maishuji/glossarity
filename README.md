# Glossarity

**Ready tips for any label.**

Point at a label in any application, press a shortcut, and see what it means.
Glossarity is for people who run their desktop in a language they don't fully
read yet.

> **Status: planning.** Nothing is usable yet. The next step is a
> [feasibility prototype](docs/m0-feasibility.md).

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

X11 comes first. Wayland support is planned, starting with KDE.

## Documentation

- [M0 feasibility plan](docs/m0-feasibility.md)
