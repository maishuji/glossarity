# ADR 0008: Draw the popup with cosmic-text

Status: Accepted (2026-12-26)

## Context

The prototype's X font shows Western characters only and ignores scaling. The
popup must show Korean, Japanese and Chinese, at the desktop's scale, inside the
special window of [ADR 0005](0005-popup.md).

## Considered options

- **GUI toolkit** (GTK, Qt or Slint): complete, but large for one small box, and
  each manages windows its own way. Slint's licence options are also more
  restrictive.
- **Pango and Cairo:** proven text quality, with system libraries to install.
- **`cosmic-text`:** pure Rust, handles font fallback, MIT or Apache-2.0.

## Decision

Draw text with `cosmic-text` into an image, and copy it to the X11 window we
already have. Use the system's fonts.

## Consequences

- The window behaviour tested in M0 stays the same.
- The drawing code does not depend on X11 and could serve Wayland later.
- Checked at the start of M1, with 3,152 font faces installed: fonts load in about
  70 ms, the first popup takes under 50 ms and later ones a few milliseconds,
  for about 10 MB of memory. Korean, Japanese and Traditional Chinese are drawn
  correctly at 1x and 1.5x. Loading took one second in one run, so it must
  happen at startup, not on the first lookup.
- Shared Chinese characters look different in Japanese and Traditional Chinese.
  The font must follow the source language.
