# ADR 0006: One process, with a desktop-independent core

Status: Accepted (2026-12-26)

## Context

Glossarity targets X11 now. The owner wants Wayland to stay possible, but only as
an optional step once the application is stable. Building for both today would
slow down the useful part.

## Considered options

- **One crate, no boundary:** quickest, but X11 details would spread everywhere.
- **A core crate and an application crate:** the compiler enforces the boundary.
- **Interfaces for every platform service now:** designed by guessing, since only
  one implementation would exist.
- **A background service and a separate popup process:** more parts to start,
  connect and debug, with no benefit yet.

## Decision

Use one Cargo workspace with two crates and one running process:

| Crate | Contains | May depend on |
|---|---|---|
| `glossarity-core` | Gesture, label cleaning, sources, ranking, settings | No desktop library |
| `glossarity` | X11 trigger, pointer and popup, AT-SPI reader, startup | Everything |

Keep all X11 code in one module of the application crate. Do not write Wayland
code or abstract interfaces for it before that work starts.

Start the process with the session through a standard autostart entry.

## Consequences

- Most logic can be tested without a desktop.
- Wayland would add a second platform module. The seam is known; its exact shape
  is left open.
- AT-SPI calls block. They run outside the event loop so a slow application
  cannot freeze the trigger or the popup.
- Blocking calls keep the application on `zbus` 5, last released in August 2026.
  Moving to version 6 means asynchronous code; revisit if version 5 stops
  receiving fixes.
