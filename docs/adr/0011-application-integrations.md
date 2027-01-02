# ADR 0011: Integrate applications one small module at a time

Status: Accepted (2026-12-26)

## Context

Many applications do not use the shared catalogs of
[ADR 0004](0004-translation-source.md). Anki was the first the owner met: a third
of the labels tried had no translation. Others will follow, and each must not
become a special case spread over the code.

Applications differ in *where* they keep their texts, but share a few *formats*:

| Application | Format | Where | State |
|---|---|---|---|
| Dolphin and most KDE or GNOME programs | gettext `.mo`, `.desktop` | Shared directories | Done |
| Anki | Fluent | Inside its compiled library | Done, with this record |
| Firefox | Fluent | Language packs in the user's profile | To study in M2 |
| VS Code | JSON | Language pack extension | To study in M2 |
| Other Qt programs | `.qm` | Shared or private directories | To study |
| Chromium-based programs | `.pak` | Next to the program | To study |

## Considered options

- **One source written from scratch per application:** quick at first, then the
  same parsers and joins get written again.
- **A configuration file per application** (paths and format): no code to write,
  but it cannot describe a case like Anki's.
- **Asking the application itself**, for example by running Anki's own Python:
  exact, but it starts foreign code and breaks with each packaging method.
- **Formats and applications as separate, small modules.**

## Decision

Split the work into three layers of the core crate:

| Layer | Answers | Knows about |
|---|---|---|
| `formats` | What texts does this file contain? | One file format, no paths |
| `integrations` | Is this my application? Where are its texts? | One application |
| `sources` | What does this label mean? | Everything already read |

An integration is one type with three functions: `name`, `recognises` and `load`.
Shared code does the rest: caching, joining two languages, ranking, failures.

Rules for every integration:

- **Follow the running program.** Start from its process, not from a fixed
  path, so that the right version is read wherever it is installed.
- **Load at the first lookup**, once per process. Unused applications cost
  nothing, and an updated one is read again after it restarts.
- **Fail softly.** Check everything read. On failure, print one warning and use
  the shared catalogs.
- **Read only what is installed.** Copy neither code nor texts of the
  application into Glossarity, which keeps its licence simple.
- **Use an established parser** when there is one, such as `fluent-syntax` from
  the Fluent project.

Two established designs work alike. The NVDA screen reader has
[one module per application][nvda], named after its program and used while it
runs. The Translate Toolkit gives [every format the same base classes][toolkit].

[nvda]: https://download.nvaccess.org/releases/2024.2/documentation/developerGuide.html
[toolkit]: https://translate-toolkit.readthedocs.io/en/latest/formats/base_classes.html

## Consequences

- Supporting an application takes one module and one line in a list. A new format
  takes one more module, which other applications can reuse.
- Tested with Anki 26.09: 16 of 16 labels translated, with Anki's own words
  first. The first lookup takes about 40 ms more.
- Anki's library is read through a memory layout that Rust does not guarantee. A
  test checks it against the compiler in use, but a future Anki could still
  need a change.
- Texts with variables, such as "Studied 5 cards", are matched as described in
  [ADR 0004](0004-translation-source.md).
- Integrations only find texts. If an application also needs help with *reading*
  labels, that will be a separate decision.
- They are built in, as [ADR 0007](0007-extensions.md) decided. The small interface
  could later serve external programs.
