# ADR 0007: Built-in extensions first

Status: Accepted (2026-12-26)

## Context

The owner wants functionality to be easy to add: dictionaries, readings for
Japanese and Chinese, sending words elsewhere. Translating labels must stay the
main purpose.

## Considered options

- **Public plugin interface now:** open early, but frozen before we know what
  extensions need.
- **Rust plugins loaded at run time:** fast, but Rust has no stable binary
  interface, and a crash takes the application down.
- **WebAssembly plugins:** isolated, but a heavy dependency for a small tool.
- **Built-in extensions first, separate programs later.**

## Decision

Define three kinds of extension, and add each interface only when its first real
user arrives:

| Kind | Does | First user |
|---|---|---|
| Source | Finds meanings for a label | Catalogs and `.desktop` files, in M1 |
| Annotator | Adds to a result, such as furigana | Japanese, after 1.0 |
| Action | Uses a result, such as copying it | After 1.0 |

Rules for all of them:

- The first answer is shown at once. Slower extensions add to it afterwards.
- Each has a time limit. A failure is logged and skipped, never blocking a lookup.
- Each result names its source, so uncertain ones can be marked.

Once two or three kinds are in use, open the system to external programs that
exchange JSON with Glossarity. That will need its own decision record.

## Consequences

- M1 needs only the Source interface, with two real implementations.
- Until external programs are supported, adding an extension means changing the
  code of Glossarity.
- External programs would see looked-up labels. The user must enable each one.
