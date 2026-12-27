# Let an app break lines by Unicode's rules, without Chromium's table

Not needed any more: Rune a0965e85 has this itself (`rune::text::set_unicode_line_breaks`), its c9eca82cd, for
[anomalyco/rune#11988](https://github.com/anomalyco/rune/issues/11988). `rune-unicode-line-breaks.patch` was removed on
2026-12-27.

Draft of an issue for Rune, for #792. Filed as [anomalyco/rune#11988](https://github.com/anomalyco/rune/issues/11988). The prototype is `rune-unicode-line-breaks.patch`
([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the issue. It was measured again on Rune's
unpatched `dev` branch on 2026-12-22.

**Version:** `dev` at `6b12813ddc`. Compared with ICU4J 77.1.

Some apps must wrap their text at the same places as a toolkit that uses ICU, as Android and Flutter do. Rune takes the break between two ASCII characters from Chromium's table before it asks the Unicode rules (UAX #14). That is right for an app that matches the web, but there is no way to turn it off.

## Measured

`measure_lines_styled` with a width of 1 pt, so that a line ends at every place where it can:

| Text | Rune's pieces | ICU's pieces |
| --- | --- | --- |
| `and/or` | `and/or` | `and/`, `or` |
| `https://a.b/guide/first` | `https://a.b/guide/first` | `https://`, `a.b/`, `guide/`, `first` |
| `UTF-8` | `UTF-`, `8` | `UTF-8` |
| `2026-12-22` | `2026-`, `12-`, `22` | `2026-12-22` |

Then every pair of printable ASCII characters without the space, 8,836 pairs, each between the letters `a` and `b`:

- 353 pairs break in ICU and not in Rune. The first character is `/` in 80 of them, and `!`, `|` or `}` in 76 each. The other 45 have another sign first.
- 53 pairs break in Rune and not in ICU. The first character is `-` in 14 of them.

`rune_unicode::line_break_boundaries` does not use the table. It gave the same answer as ICU for all 8,836 pairs.

## Request

An option to leave the table out, off by default. For example, `rune::text::set_unicode_line_breaks(bool)` for the whole process, or an option of a text system. With it, every path takes its breaks from the Unicode rules, also the fast paths for ASCII.
