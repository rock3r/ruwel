# Finding for co-review: "Advanced text and Markdown" risk

The report's risk map lists this risk (effort 8.6/10, unknown 8.8/10, the highest on the map):

> Some apps need text features beyond stock Compose: rich decoration through custom spans,
> programmatic selection control and access, selection toolbars, and Markdown text that fades in as
> it streams. Parity with plain Jewel is not enough. Rune's text layer must be able to host each of
> these, and none has been checked yet.
>
> Mitigation: spike each feature on Rune's text API before porting more components: custom span
> painting, a selection model the app can read and drive, a toolbar anchored to the selection, and
> per-glyph or per-run alpha during streaming.

## Questions for the reviewer

- Using Rune's sources (crates/rune/README.md sections "Rich text editing", "Selectable text",
  "Text fields", `text/span.rs`, `edit/`, rune-kit's markdown, and any streaming "reveal" support),
  which of the four features does Rune already support, partly support, or lack? Cite file:line.
- Is "none has been checked yet" accurate, and are the effort/unknown placements fair once Rune's
  existing support is taken into account?
- What should the spike for each feature verify first?
