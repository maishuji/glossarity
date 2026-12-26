# M0: feasibility prototype

**Question:** can Glossarity detect the shortcut, read the label and show a popup
**while a menu is open**?

An open menu on X11 takes control of the keyboard and closes easily, so this is
the riskiest part of the project. M0 answers the question with throwaway code.

## Scope

- KDE Plasma on X11, Korean to English.
- Dolphin started in Korean, without changing the system language.
- Rust, the language of the real application, so that what we learn about its
  libraries carries over. Python is only for quick one-off checks.
- Throwaway code: it is not the base of the real application.

Out of scope: OCR, dictionary, language model, configuration, packaging, Wayland
and extensions.

## Steps

Each step is a small program that can be run on its own. Do them in this order,
because a failure in the first two changes the design.

| Step | What to try | Passes when |
|---|---|---|
| 1. Trigger | Listen to raw XInput2 key events and detect a double tap on Left Ctrl | It fires with a menu open, and the menu stays open |
| 2. Popup | Show a fixed text near the pointer in a window that never takes focus | The menu stays open and still responds to the mouse |
| 3. Read | Ask the accessibility interface (AT-SPI) for the element under the pointer | It returns the exact label |
| 4. Translate | Look the label up in an index built from the installed `.mo` files | It returns the English original, at most three results |
| 5. Combine | Connect the four steps | The acceptance tests below pass |

### Trigger rules

- Left Ctrl only; Right Ctrl can be the Hanja key on Korean layouts.
- Two short taps. Starting values to tune: each held under 200 ms, less than
  350 ms apart.
- Any other key, click or scroll in between cancels the gesture.

The listener sees every key press. It must keep only what it needs to recognise
the gesture, and never store or log other keys.

### Lookup rules

- Remove shortcut markers before comparing: `파일(&F)` becomes `파일`.
- Prefer the catalog of the application under the pointer, then rank the others
  by number of occurrences.
- Say "not found" when there is no match.

## Acceptance tests

| Test | Expected |
|---|---|
| 20 labels in Dolphin: menu bar, open menus, submenus, context menu, toolbar | At least 18 read exactly |
| The same 20 labels | At least 16 show the right English text in the first three results |
| Menu state after each lookup made in a menu | Still open, 100% of the time |
| 20 double taps with a menu open | At least 19 detected |
| Ten minutes of normal typing, with fast Ctrl+C and Ctrl+V | No accidental trigger |
| Time from second tap to popup, index already loaded | Under 300 ms |
| A few labels in the Plasma launcher and panel | Results recorded, not required to pass |

## Decision

- **All pass:** write the PRD and the architecture decision records.
- **Only reading fails:** try OCR around the pointer before going further.
- **Trigger or popup fails:** rethink the interaction first.

## Known so far

Checked on Debian 12 with KDE Plasma 5.27.5 on X11:

- 786 Korean catalogs give about 104,600 searchable strings in 0.87 s.
- All 12 common labels tried were found.
- Plasma exposes label text and positions through AT-SPI: 341 of 400 elements had
  a name.

## Results

### Steps 1 and 2: trigger and popup

Tested on 2026-12-26 with simulated keys and a small Qt 5 application, in a
nested X server without a window manager:

| Check | Result |
|---|---|
| Double taps detected with a menu open | 20 of 20 |
| Menu closed by the gesture or the popup | Never |
| Menu entries still respond to the mouse | Yes |
| False triggers over 20 fast Ctrl+C, Ctrl+V pairs | 0 |
| False triggers over 5 quick Ctrl+clicks | 0 |

A key release can arrive twice. The first version treated the second one as an
interruption and missed most double taps; it is now ignored.

The owner then tried it in the real KDE session with a physical keyboard: the
popup appears at the pointer and the tap speed feels right.

Still to confirm there: ten minutes of normal typing.

### Step 3: reading the label

Tested on 2026-12-26 with Dolphin in Korean, in a nested X server:

| Check | Normal scale | 1.5x scale, window moved |
|---|---|---|
| Window labels read exactly | 9 of 10 | 9 of 10 |
| Context and hamburger menu entries read exactly | 13 of 13 | 13 of 13 |
| Submenu entries, then back to the parent menu | 4 of 4 | Not tested |
| Time to read a label | 2 to 17 ms | 2 to 17 ms, once 180 ms |

The missed label is `확대/축소:` in the status bar. The cause is not known yet.

What we learned, and the real application must keep:

- **Ask open menus first.** Context menus are missing from Dolphin's accessibility
  tree. Asking the window what is under the pointer returns the file list behind
  the menu. Menus announce themselves when they open, so the reader remembers them.
- **Match windows by shape, not position.** The reader compares each window's size
  in X11 and in AT-SPI to convert the pointer position on scaled displays.
- **Applications need the accessibility address.** They find it in the `AT_SPI_BUS`
  property of the X display. The KDE session sets it, so Dolphin needs no special
  setting; a nested server started without `-noreset` loses it.
- **Some labels are not translated.** Dolphin shows a few in English even in
  Korean, such as "Select Files and Folders".
- **Shortcut letters are part of the text**, as in `새 창(W)`. Step 4 must remove
  them.

Still to confirm: the real KDE session, Plasma menus, and other applications.

### Steps 4 and 5: translation and the whole chain

Tested on 2026-12-26 with the 20 labels of `dolphin-test.sh`: the window, a
context menu and the hamburger menu.

| Check | Normal scale | 1.5x scale |
|---|---|---|
| Labels read exactly | 20 of 20 | 20 of 20 |
| Right English in the first three results | 19 of 20 | 19 of 20 |
| Time from second tap to popup, at normal scale | 2 to 28 ms | |

The missed label, from K3b, is translated in a `.desktop` file rather than a
catalog.

### Acceptance summary

| Test | Result |
|---|---|
| Labels read | Passed |
| Labels translated | Passed; the owner also tried it in the real session and found it works well |
| Menu stays open | Passed in the nested server |
| Double taps detected | Passed in the nested server |
| Ten minutes of normal typing | Not reported; to be checked during daily use in M1 |
| Time to popup | Passed |
| Plasma launcher and panel | Not reported; moved to M1 |

**Decision, 2026-12-26: go.** The riskiest assumptions hold, so the project moves
to its design documents. The choices made along the way are in the
[decision records](adr/README.md).
