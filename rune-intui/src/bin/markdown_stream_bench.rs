//! Measures a Markdown document that streams in, as an agent's answer does (#428):
//!
//! ```sh
//! cargo run --release --bin markdown_stream_bench > stream.json
//! ```
//!
//! Each document arrives in chunks of at most 256 bytes, with a frame after each one, in a `lazy_markdown` that fades new
//! text in, colours code and stays at the bottom. The chunks don't wait for the next refresh, so the times are of the work.
//! Of the longer code only the last 16 do: the rest (`bytes_before`) is there before the clock starts, so the times are
//! those of a long block. `code_2000_lines_plain` is the same code in a language that has no colours.
//! The JSON on stdout has, for each document:
//!
//! - `append_ms`, `colors_ms` and `frame_ms`: what a chunk costs on the UI thread, in the document, in
//!   `MarkdownHighlighting` and in the frame that shows it. A frame ends with its list of what to draw. The GPU isn't in it.
//! - `total_ms`: from the first chunk to the frame that shows the finished document with all of its colours. `colors_wait_ms`
//!   is the part of it, after the last chunk, that waits for them. They come from another thread.
//! - `heap_bytes`: what the heap has more than with an empty document, once the document is finished and once it is gone.
//!   The view stays, so the second one is what its caches keep.
//! - `parse_ms`: what one parse of the whole source takes.
//!
//! Each number is the median of the rounds, with the least and the most. One more round before them warms the caches up.
//! `--rounds <n>` changes how many there are.
use ruwel::code::{CodeHighlighter, SimpleCodeHighlighter, SyntaxHighlightColors};
use ruwel::{HasIx, HasScrolls, Ix, LazyMarkdownContents, MarkdownDocument, MarkdownExtension, MarkdownHighlighting, ScrollKeys, Scrolls, Theme, bottom_following_container, lazy_markdown};
use rune::{Cx, El, Env};
use serde_json::{Value, json};
use std::alloc::{GlobalAlloc, Layout, System};
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Instant;

/// The system's heap, with a count of the bytes in use.
struct Heap;
static USED: AtomicIsize = AtomicIsize::new(0);
#[global_allocator]
static HEAP: Heap = Heap;

fn used() -> isize { USED.load(Ordering::Relaxed) }

// SAFETY: every call goes to the system's allocator as it is.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        USED.fetch_add(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        USED.fetch_add(size as isize - layout.size() as isize, Ordering::Relaxed);
        unsafe { System.realloc(at, layout, size) }
    }
}

const CHUNK: usize = 256;
const SIZE: (f32, f32) = (640.0, 800.0);
const EXTENSIONS: [MarkdownExtension; 2] = [MarkdownExtension::Tables, MarkdownExtension::Strikethrough];

/// A document, whose first `there` bytes are there before the rest streams in. Its code has colours, or none when it is
/// `plain`.
struct Source { name: &'static str, text: String, there: usize, plain: bool }

/// The documents, which are the same in each run.
fn documents() -> [Source; 5] {
    let part = |n| format!("## Part {n}\n\nA paragraph with *emphasis*, **strong text**, `code` and [a link](https://example.com/{n}) that wraps onto a second line of the view.\n\n1. One\n   - Nested {n}\n2. Two\n\n> Quoted text number {n}\n\n```javascript\nlet part = {n};\nconsole.log(part > 0);\n```\n\n| Name | What it does |\n|---|---|\n| Part | A cell with number {n} |\n\n");
    let code = |language: &str, lines: usize| format!("```{language}\n{}```\n", (0..lines).map(|n| format!("    let value_{n} = [1, 2, 3].map(|x| x * {n}); // line {n}\n")).collect::<String>());
    let all = |name, text| Source { name, text, there: 0, plain: name == "paragraph" };
    let long = |name, language, plain| {
        let text = code(language, 2_000);
        Source { name, there: text.len() - 16 * CHUNK, text, plain }
    };
    [
        all("mixed", (0..300).map(part).collect()),
        all("paragraph", (0..1000).map(|n| format!("Several **words** and `code_{n}`. ")).collect()),
        all("code_500_lines", code("javascript", 500)),
        long("code_2000_lines", "javascript", false),
        // Ruwel, as Jewel, has no colours for Rust. The code is the same.
        long("code_2000_lines_plain", "rust", true),
    ]
}

fn chunks(mut source: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    while !source.is_empty() {
        let (chunk, rest) = source.split_at(source.floor_char_boundary(CHUNK));
        chunks.push(chunk);
        source = rest;
    }
    chunks
}

struct App { ix: Ix, scrolls: Scrolls, document: MarkdownDocument, colors: MarkdownHighlighting }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let bar = t.scrollbar.system_style(cx);
    let contents = LazyMarkdownContents { code: Rc::new(|s: &App, code| s.colors.content(code)), fade_in: true, ..Default::default() };
    let document = lazy_markdown(cx, &t, "answer", &s.document, SIZE.0 - 40.0, true, &bar, |_: &mut App, _: &str| {}, contents);
    let keys = ScrollKeys { container: "view".into(), content: "content".into(), scrollbar: "bar".into() };
    bottom_following_container(s, cx, &t, cx.env().scale, keys, &bar, document).w(SIZE.0).h(SIZE.1)
}

fn highlighter() -> SimpleCodeHighlighter { SimpleCodeHighlighter::new(SyntaxHighlightColors::light()) }

fn ms(since: Instant) -> f64 { since.elapsed().as_secs_f64() * 1e3 }

/// What one round measures. The first three are for each chunk.
#[derive(Default)]
struct Round { append: Vec<f64>, colors: Vec<f64>, frame: Vec<f64>, colors_wait: f64, total: f64, finished: isize, gone: isize, parse: f64 }

fn round(source: &Source) -> Round {
    let mut r = Round::default();
    let (there, arrives) = source.text.split_at(source.there);
    let (source, plain) = (&*source.text, source.plain);
    let whole = MarkdownDocument::parse_with(source, &EXTENSIONS);
    let all_colors: Vec<_> = whole.code_blocks().map(|c| highlighter().highlight(c.code, c.language, None)).collect();
    drop(whole);
    assert!(all_colors.iter().all(|c| c.spans().is_empty() == plain), "the code has colours, unless it is meant to have none");
    let app = App { ix: Ix::default(), scrolls: Scrolls::default(), document: MarkdownDocument::parse_with("", &EXTENSIONS), colors: MarkdownHighlighting::new(highlighter()) };
    let shown = |s: &App| s.document.code_blocks().zip(&all_colors).all(|(code, all)| s.colors.content(code).is_some_and(|c| c.spans() == all.spans()));
    let mut rt = ruwel::fonts::runtime(app, view, SIZE, Env::new(false, 2.0));
    let settle = |rt: &mut rune::Runtime<App>| for _ in 0..60 { rt.frame(1.0 / 60.0); };
    settle(&mut rt);

    let before = used();
    if !there.is_empty() {
        rt.update(|s, _| {
            s.document.append(there);
            s.colors.set(&s.document);
        });
        while rt.state.colors.revision() == 0 { std::thread::yield_now() }
        settle(&mut rt);
    }
    let start = Instant::now();
    for chunk in chunks(arrives) {
        rt.update(|s, _| {
            let at = Instant::now();
            s.document.append(chunk);
            r.append.push(ms(at));
            let at = Instant::now();
            s.colors.set(&s.document);
            r.colors.push(ms(at));
        });
        let at = Instant::now();
        rt.frame(1.0 / 60.0);
        r.frame.push(ms(at));
    }
    rt.update(|s, _| {
        s.document.finish();
        s.colors.set(&s.document);
    });
    let at = Instant::now();
    loop {
        let revision = rt.state.colors.revision();
        if shown(&rt.state) { break }
        while rt.state.colors.revision() == revision { std::thread::yield_now() }
    }
    r.colors_wait = ms(at);
    rt.update(|_, _| {});
    rt.frame(1.0 / 60.0);
    r.total = ms(start);

    settle(&mut rt);
    // As in a window where nothing happens for two seconds. Until then Rune still has layouts of the last pieces.
    rt.rest();
    r.finished = used() - before;
    rt.update(|s, _| {
        s.document = MarkdownDocument::parse_with("", &EXTENSIONS);
        s.colors.set(&s.document);
    });
    settle(&mut rt);
    rt.rest();
    r.gone = used() - before;

    let at = Instant::now();
    std::hint::black_box(MarkdownDocument::parse_with(source, &EXTENSIONS));
    r.parse = ms(at);
    r
}

/// The number that `of` gives for each round.
fn over(rounds: &[Round], of: impl Fn(&Round) -> f64) -> Value {
    let mut all: Vec<f64> = rounds.iter().map(of).collect();
    all.sort_by(f64::total_cmp);
    let short = |v: f64| (v * 1e4).round() / 1e4;
    json!({ "median": short(all[all.len() / 2]), "min": short(all[0]), "max": short(all[all.len() - 1]) })
}

fn for_chunks(rounds: &[Round], of: impl Fn(&Round) -> &Vec<f64>) -> Value {
    let at = |part: f64| over(rounds, |r| {
        let mut all = of(r).clone();
        all.sort_by(f64::total_cmp);
        all[((all.len() - 1) as f64 * part) as usize]
    });
    json!({ "p50": at(0.5), "p95": at(0.95), "max": at(1.0), "sum": over(rounds, |r| of(r).iter().sum()) })
}

fn main() {
    if cfg!(debug_assertions) { eprintln!("markdown_stream_bench: this is a debug build, so its times say nothing. Run it with --release") }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rounds = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Some(3),
        ["--rounds", n] => n.parse().ok().filter(|n| *n > 0),
        _ => None,
    };
    let Some(rounds) = rounds else {
        eprintln!("usage: markdown_stream_bench [--rounds <n>]");
        std::process::exit(2);
    };
    let documents: Vec<Value> = documents().into_iter().map(|source| {
        round(&source);
        let measured: Vec<Round> = (0..rounds).map(|_| round(&source)).collect();
        let m = &measured[..];
        eprintln!("{}: done", source.name);
        json!({
            "name": source.name, "bytes": source.text.len(), "lines": source.text.lines().count(), "bytes_before": source.there, "chunks": m[0].append.len(),
            "append_ms": for_chunks(m, |r| &r.append), "colors_ms": for_chunks(m, |r| &r.colors), "frame_ms": for_chunks(m, |r| &r.frame),
            "colors_wait_ms": over(m, |r| r.colors_wait), "total_ms": over(m, |r| r.total), "parse_ms": over(m, |r| r.parse),
            "heap_bytes": { "finished": over(m, |r| r.finished as f64), "gone": over(m, |r| r.gone as f64) },
        })
    }).collect();
    let report = json!({ "os": std::env::consts::OS, "arch": std::env::consts::ARCH, "release": !cfg!(debug_assertions), "chunk_bytes": CHUNK, "rounds": rounds, "documents": documents });
    println!("{report:#}");
}
