# Request: line breaks by Unicode's rules alone

Draft of a request to Rune, for #792. Not filed. The prototype is `rune-unicode-line-breaks.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)).

## Goal

An app that matches a toolkit built on ICU, such as Compose, Android's or Flutter's, wraps its texts at
the same places.

## The gap, measured at Rune `8d5f8571`

Rune takes the break between two ASCII characters from Chromium's table (`chromium_break_override`)
before it asks UAX #14. That is right for an app that matches the web. ICU's line break iterator (the one
in Skiko 0.150.1, on macOS arm64) has no such table. Of all pairs of printable ASCII characters without
the space, between two letters:

- 352 break in ICU and not in Rune. After a `/`, before letters and digits: `and/or`, a path, a URL.
- 53 break in Rune and not in ICU. After a `-`, before a digit: `UTF-8`, `2026-12-22`.

With the table left out, `rune_unicode::line_break_boundaries` gave ICU's answer in all 35,344 cases
(those pairs in four contexts).

## Request

`rune::text::set_unicode_line_breaks(bool)`, off by default and for the whole process, or an option of a
text system. With it, no line break comes from the table, in the fast paths for ASCII too.

The prototype gives up the deferred wrapping of a long field's paragraphs. A version inside Rune could
keep it, with a second table for the pairs whose break doesn't depend on more context.
