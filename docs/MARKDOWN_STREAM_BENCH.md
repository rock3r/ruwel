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
| `code_500_lines` | One Rust code block |
| `code_2000_lines` | A longer one. All but its last 16 pieces is there before the clock starts |

## The numbers

Each one is the median over the rounds, with the least and the most.

| Key | What it is |
|---|---|
| `append_ms`, `colors_ms`, `frame_ms` | What one piece costs in the document, in `MarkdownHighlighting` and in the frame that shows it: the median piece, the 95th percentile, the slowest one and all of them together |
| `total_ms` | From the first piece to the frame with the finished document in its final colours |
| `colors_wait_ms` | How much of that is spent waiting for colours after the last piece. They come from another thread |
| `heap_bytes` | What the heap has more than with an empty document, once the document is finished and once it is gone. The view stays, so the second one is what its caches keep |
| `parse_ms` | One parse of the whole source |

A frame ends with Rune's list of what to draw. What the GPU does with it isn't measured.

## Results

On 26 December 2026, with a release build on an Apple M1 Max under macOS 27.3 that was busy with other work, the medians were:

| Document | Append, median | Frame, median | Frame, 95% | Total | Heap, finished | Whole parse |
|---|--:|--:|--:|--:|--:|--:|
| `mixed` | 0.04 ms | 1.5 ms | 1.9 ms | 0.6 s | 13 MB | 2.8 ms |
| `paragraph` | 0.52 ms | 3.8 ms | 6.8 ms | 0.6 s | 6 MB | 0.44 ms |
| `code_500_lines` | 0.03 ms | 1.0 ms | 2.2 ms | 0.15 s | 7 MB | 0.04 ms |
| `code_2000_lines` | 0.17 ms | 2.2 ms | 3.3 ms | 0.05 s | 6 MB | 0.12 ms |

Code was measured again on the same day, after its lines got their own layouts, with the machine much busier. In that
run the median frames of `mixed` and `paragraph` took 17% longer than in the table, though nothing changed for them.

### Code

A code block is one text, laid out line by line (`El::by_line` in Rune): when a piece arrives, only the lines it touches
are shaped again. Before, all of them were, and long code couldn't keep up:

| Document | Frame, median | Frame, 95% | Total | Heap, finished |
|---|--:|--:|--:|--:|
| `code_500_lines` | 52.8 ms | 98.7 ms | 6.1 s | 10 MB |
| `code_2000_lines` | 421 ms | 465 ms | 7.0 s | 43 MB |

Shaping is slow because of the code font's ligatures. The end of 2,000 lines took 401 ms a frame with them and 26 ms
without. One `//` or `->` was enough: 2,000 lines of plain words took 12 ms, and 229 ms with a single `->` among them, as
Rune takes a whole text through the font's rules when it has one. An earlier version of [markdown.md](markdown.md) said
29 ms for up to 10,000 lines. That test repeated a line without any ligature.

A block's first frame still shapes all of its lines: 162 ms with 2,000 lines of code and 40 ms with 500, where one layout
for the whole block took 398 and 92 ms. Scrolling, hovering and a new width then take under 1 ms.

### Memory after a document is gone

Rune keeps the layouts of texts that no longer show, in case they come back: up to 16 MB on a desktop, 384 KB on iOS,
Android and the web. It has smaller caches for glyphs and widths. So memory stays in use for as long as the window is open,
but it has a limit. This is what the heap had more than with an empty document, on macOS, with long documents one after
another in the same window:

| Documents | After the first | After the last | Then, over 600 more frames |
|---|--:|--:|--:|
| 10 with 2,000 lines of code | 5.8 MB | 6.5 MB | 6.5 MB |
| 10 with one long paragraph | 4.7 MB | 7.7 MB | 5.2 MB |
| 400 with mixed blocks | 1.9 MB | 23.5 MB | 23.5 MB |

The mixed documents add about 0.1 MB each at first, and nothing after some 350. Closing the window frees all but 2 MB.
