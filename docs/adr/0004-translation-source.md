# ADR 0004: Translate with installed catalogs

Status: Accepted (2026-12-26)

## Context

Interface labels are short and technical. The answer should be instant, local and
as close as possible to what the developer wrote.

## Considered options

- **Installed gettext catalogs, reversed:** the original English label, whole
  phrases included, with no download. Limited to text the applications translated.
- **Dictionary:** explains words, but not which meaning a label uses.
- **Local language model:** handles anything, but is slower and can be wrong.

## Decision

Reverse the `.mo` catalogs into an in-memory index at startup. Show up to three
results: the application's own catalog first, then the most frequent. Dictionary
and model come later, for labels without a match.

Before comparing, remove shortcut markers such as `(&F)` and final ellipses.

## Consequences

- Tested on Dolphin: the right English is in the first three results for 19 of 20
  labels. The index holds about 102,700 labels and loads in under a second.
- The missed label comes from a `.desktop` file. Those files also hold
  translations and should be indexed next.
- Another target language can reuse the English original as a bridge.
- The same method should work for Japanese and Traditional Chinese. Not tested.
- The index must be rebuilt after applications are updated.
