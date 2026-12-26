# ADR 0002: Double tap through raw XInput2 events

Status: Accepted (2026-12-26)

## Context

The shortcut matters most while a menu is open, and that is when X11 gives the
menu exclusive use of the keyboard. The owner chose a double tap on Ctrl.

## Considered options

- **Desktop global shortcut:** standard and private, but not expected to fire
  while a menu holds the keyboard, and not meant for double taps. Not tested.
- **Raw XInput2 events:** delivered even during a grab, from XInput 2.1 on.
- **Reading input devices directly:** works everywhere, but needs access to all
  input devices.

## Decision

On X11, listen to raw XInput2 events and recognise two taps on **Left** Ctrl, each
under 200 ms and less than 350 ms apart. Any other key, click or scroll cancels.
Right Ctrl is ignored because it can be the Hanja key on Korean layouts.

## Consequences

- Tested: 20 of 20 double taps detected with a menu open, and no false trigger
  over 20 fast copy and paste pairs.
- A key release can arrive twice and must be ignored the second time.
- The process sees every key press. It must never store, log or send them.
- Applications that use double Ctrl themselves, such as JetBrains IDEs, will
  react too. The shortcut must become configurable.
- Wayland does not offer these events. An ordinary shortcut such as Meta+T is
  acceptable there.
