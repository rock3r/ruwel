# What a streaming Markdown document costs

`markdown_stream_bench` measures a Markdown document that arrives in pieces, as an agent's answer does. It takes about a
minute, opens no window and writes JSON:

```sh
cd rune-intui && cargo run --release --bin markdown_stream_bench > stream.json
```

`--rounds <n>` sets how many times it measures each document, 3 by default. It has no limits to pass: the times depend on
the machine and on what else runs there, so compare two builds on the same one. The nightly run measures `main` and shows
the numbers in its summary (see [CI.md](CI.md)).

## The documents

They are the same in each run, and arrive 256 bytes at a time with a frame after each piece. The view is a `lazy_markdown`
640 pt wide that colours code, fades new text in and stays at the bottom.

| Document | What is in it |
|---|---|
| `mixed` | 300 parts with a heading, a paragraph, lists, a quote, code and a table: 5,700 lines |
| `paragraph` | One paragraph of 1,000 sentences |
| `code_500_lines` | One JavaScript code block |
| `code_2000_lines` | A longer one. All but its last 16 pieces is there before the clock starts |
| `code_2000_lines_plain` | The same code marked as Rust, which stays without colours: [Ruwel has Jewel's languages](code-highlighting.md#languages), and Rust isn't one of them |

The benchmark stops if code that should have colours has none.

## The numbers

Each one is the median over the rounds, with the least and the most.

| Key | What it is |
|---|---|
| `append_ms`, `colors_ms`, `frame_ms` | What one piece costs in the document, in `MarkdownHighlighting` and in the frame that shows it: the median piece, the 95th percentile, the slowest one and all of them together |
| `total_ms` | From the first piece to the frame with the finished document in its final colours |
| `colors_wait_ms` | How much of that is spent waiting for colours after the last piece. They come from another thread |
| `heap_bytes` | What the heap has more than with an empty document, once the document is finished and once it is gone, each after the window came to rest. The view stays, so the second one is what its caches keep |
| `parse_ms` | One parse of the whole source |

A frame ends with Rune's list of what to draw. What the GPU does with it isn't measured.

## Results

On 26 December 2026, with a release build on an Apple M1 Max under macOS 27.3 that was busy with other work, the medians were:

| Document | Append, median | Frame, median | Frame, 95% | Total | Heap, finished | Whole parse |
|---|--:|--:|--:|--:|--:|--:|
| `mixed` | 0.06 ms | 1.5 ms | 2.1 ms | 0.6 s | 3.5 MB | 3.0 ms |
| `paragraph` | 0.55 ms | 4.4 ms | 7.7 ms | 0.7 s | 2.7 MB | 0.43 ms |
| `code_500_lines` | 0.03 ms | 1.1 ms | 1.4 ms | 0.13 s | 3.9 MB | 0.04 ms |
| `code_2000_lines` | 0.17 ms | 2.1 ms | 2.6 ms | 0.04 s | 10.7 MB | 0.12 ms |
| `code_2000_lines_plain` | 0.16 ms | 0.9 ms | 1.2 ms | 0.02 s | 2.6 MB | 0.12 ms |

Until 26 December 2026 all of the benchmark's code was Rust, so its earlier numbers are for code without colours.

### Code

A code block is one text, laid out line by line (`El::by_line` in Rune): when a piece arrives, only the lines it touches
are shaped again. With one layout for the whole block, all of them were, and long code couldn't keep up. That took, with
the heap as it was before the window came to rest:

| Document | Frame, median | Frame, 95% | Total | Heap, finished |
|---|--:|--:|--:|--:|
| `code_500_lines` | 16 ms | 41 ms | 2.1 s | 9 MB |
| `code_2000_lines` | 180 ms | 185 ms | 2.8 s | 30 MB |
| `code_2000_lines_plain` | 401 ms | 408 ms | 6.4 s | 43 MB |

Shaping is slow because of the code font's ligatures. Without colours, the end of 2,000 lines took 401 ms a frame with them
and 26 ms without. One `//` or `->` was enough: 2,000 lines of plain words took 12 ms, and 229 ms with a single `->` among
them, as Rune takes a whole text through the font's rules when it has one.

In a block's first frame, only the lines in view are shaped, and the others wait until they come into view. That takes
9 ms of CPU time with 2,000 lines of code and 8 ms with 500, where shaping all of them took 167 and 43 ms. Rune
lets lines with ligatures wait when the font's ligatures keep every character's width, and the text is
one that doesn't wrap, as Rune shapes every line that might. The colours come later, from another thread, and the frame
that first shows them takes another 8 or 7 ms. It took 89 or 24 ms before lines with bold keywords and italic comments could
wait as well. Scrolling, hovering and a new width then take under 1 ms without colours. These times were
measured on Rune fe9b5cfd with Ruwel's own patches. Rune a0965e85 has its own version of both changes.

### Colours

`SimpleCodeHighlighter` goes on from its last result, so a piece costs only the colours of its own lines. With 2,000 lines
of JavaScript, which have 14,000 coloured parts, a piece takes 0.09 ms, where all of them from the start take 4.6 ms. That
is on another thread. `MarkdownHighlighting::set` takes 0.17 ms on the UI thread.

The rest of what colours cost is in the frame, which takes 2.1 ms with them and 0.9 ms without. A profile shows that Rune
reads every line and every coloured part of the block again for each piece, to find what changed.

### One layout for each frame

A view that reads a size with `Cx::layout_size` is built and laid out again when that size changes, which the height of a
document that streams in does with each piece. So the scroll containers read only what they need of it, with
`Cx::layout_with`: whether the content scrolls, and how long the thumb is. With a long document the thumb has its shortest
length and the frame has one layout. An app that reads the size of a streaming document itself brings the second one back.
Before lines with ligatures could wait, a frame took 5.5 ms with two layouts and 3.1 ms with one for `code_2000_lines`, and 1.6 and 1.3 ms
for `mixed`. `code_500_lines` stayed at 1.5 ms.

### Memory

Rune keeps the layouts of texts that no longer show, in case they come back: up to 16 MB on a desktop, 384 KB on iOS,
Android and the web. It has smaller caches for glyphs and widths. When nothing has happened in the window for two seconds
it drops all that the window doesn't show. "Finished" is the heap after that. While pieces of `code_2000_lines` arrive it
goes up to 57 MB, as Rune lets go of the layouts of earlier pieces over the next few.

This is what the heap had more than with an empty document, on macOS, with long documents one after another in the same
window, each for a second, and an empty one after each:

| Documents | After the first | After the last | Two seconds later |
|---|--:|--:|--:|
| 10 with 2,000 lines of code without colours | 5.8 MB | 5.9 MB | 0.4 MB |
| 10 with one long paragraph | 4.6 MB | 7.6 MB | 0.5 MB |
| 400 with mixed blocks | 1.7 MB | 23.3 MB | 0.5 MB |

The mixed documents add about 0.1 MB each at first, and nothing after some 350.

## Next to @pierre/words

[`@pierre/words`](https://diffs.com/words) is a streaming Markdown renderer for the web, written in WebAssembly. Its
[benchmark](https://github.com/pierrecomputer/pierre/tree/main/packages/words/benchmark) sends pieces of up to 256
characters too, so the two can stand side by side. They can't be compared as a race: the documents, the machines and
the work that is timed all differ.

| | Ruwel, `mixed` | Words, `simd.md` | Words, `gfm-spec.md` |
|---|--:|--:|--:|
| Size | 97 KiB | 39 KiB | 211 KiB |
| Pieces | 387 | 156 | 844 |
| One piece, median | 1.6 ms | 0.4 ms | 0.3 ms |
| All pieces together | 0.6 s | 0.07 s | 0.26 s |
| Memory, finished | 3.5 MB | 1.1 MB | 1.9 MB |
| Machine | M1 Max | M4 Pro | M4 Pro |

Ruwel's numbers are those of the table above, on 26 December 2026. A piece is its append, its colours and its frame. The
numbers for Words are its own, from 16 November 2026, in Chromium with highlighting and fades. We haven't run it.

- **Time isn't like for like.** Words' time ends when the DOM is written. The browser's layout, text shaping and paint come
  after that, and aren't in it. Ruwel's ends with the list of what to draw, so it has layout and shaping, and lacks only
  the GPU's part. That frame is 1.5 of the 1.6 ms. The append and the colours, which are closer to what Words does, take
  0.1 ms together, but they don't build the elements that Words writes to the DOM.
- **Memory isn't like for like.** Words counts JavaScript's heap without the DOM, WebAssembly and graphics memory. Ruwel
  counts the whole heap of the process.
- **The whole parse isn't like for like.** Ruwel parses `mixed` at about 31 MiB/s into the blocks that it lays out. Words
  turns `gfm-spec.md` into an HTML string at 366 MiB/s on an M4 Max.

Words also publishes times from JSDOM. Those have no layout or paint either, and no highlighting, so they aren't here.
