# ADR 0005: A popup that takes neither focus nor clicks

Status: Accepted (2026-12-26)

## Context

A menu closes as soon as another window takes the focus. The answer must appear
without disturbing it.

## Considered options

- **Desktop notification:** simple, but far from the pointer.
- **Ordinary toolkit window:** good text, but the window manager may focus it.
- **Unmanaged window** (`override_redirect`) with an empty input area.

## Decision

Use an unmanaged window that never receives focus and lets clicks through. Place
it beside the pointer, and move it to the other side near a screen edge.

## Consequences

- Tested: the menu never closed and stayed usable under the popup.
- The popup can cover neighbouring menu entries for a few seconds.
- The real application needs proper text rendering, with Korean, Japanese and
  Chinese characters and desktop scaling.
- Wayland needs another method. Layer-shell is the likely one on KDE.
