//! Markdown, as Jewel's `Markdown` draws it with the Int UI standalone styling (#422): paragraphs,
//! headings, quotes, lists, code blocks and rules, with emphasis, strong text, inline code, links and
//! line breaks. The app parses a source into a [`MarkdownDocument`] once and draws it with
//! [`markdown`]. See docs/markdown.md.
mod autolink;
mod blanks;
mod parse;
mod style;

pub use parse::{MarkdownDocument, MarkdownExtension};
use parse::{Block, Code, Inlines, List, Marker};
use style::{BLOCK_SPACING, CODE_PADDING, DISABLED_CODE_ALPHA, HEADING_PADDING, HeadingStyle, ITEM_BLOCK_SPACING, InlineStyle, LIST_INDENT, MARKER, QUOTE_LINE, QUOTE_PADDING, bullet, code_background, item_spacing, number, quote_colors, rule_look};

use super::divider::{DividerLook, Orientation, divider_with};
use super::fonts::CODE_LIGATURES;
use super::wrapping::{mixed_growth, wrapping, wrapping_text};
use super::scrollable_container::{HasScrolls, ScrollKeys, horizontal_scroll_around};
use super::theme::{ScrollbarStyle, TextStyle};
use super::{HasIx, Theme, UiKey};
use rune::text::{Link, LinkPaint, Span};
use rune::{Align, Color, Cx, El, col, el, row};

/// `doc` as a column `width` points wide. `width` decides where the lines break, which the height of
/// a line with code depends on.
///
/// Block `i` is keyed `<key>_<i>`, and its link `n` `<key>_<i>.link_<n>`. A block in a quote adds its
/// place in it, and one in a list its item's and its own: the second item's first paragraph is
/// `<key>_<i>_1_0`, and the item's bullet or number `<key>_<i>_1.marker`. A press on a link, or Enter
/// on a focused one, calls `on_url_click` with its destination: nothing opens by itself. With
/// `enabled` false the links are plain text, as in Jewel.
///
/// A code block longer than the document is wide scrolls sideways, with a scrollbar in the style
/// `scrollbar`: `&t.scrollbar.system_style(cx)` is the one Jewel uses.
#[allow(clippy::too_many_arguments)]
pub fn markdown<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, doc: &MarkdownDocument, width: f32, enabled: bool,
                                       scrollbar: &ScrollbarStyle, on_url_click: impl Fn(&mut S, &str) + Clone + 'static) -> El {
    let key = key.into();
    let around = Around { width, color: t.global_colors.text.normal, level: 0 };
    let page = Page { s, cx, t, scale: cx.env().scale, enabled, scrollbar, on_url_click };
    col().key(key.as_str()).w(width).items_start().gap(BLOCK_SPACING).children(page.blocks(key.as_str(), &doc.blocks, around))
}

/// What is the same for every block of a document.
struct Page<'a, S: 'static, F> { s: &'a S, cx: &'a Cx<S>, t: &'a Theme, scale: f32, enabled: bool, scrollbar: &'a ScrollbarStyle, on_url_click: F }

/// What a block takes from the blocks around it: its width, its text colour, and how many lists'
/// items it is in.
#[derive(Clone, Copy)]
struct Around { width: f32, color: Color, level: usize }

impl<S: HasIx + HasScrolls, F: Fn(&mut S, &str) + Clone + 'static> Page<'_, S, F> {
    fn blocks(&self, key: &str, blocks: &[Block], around: Around) -> Vec<El> {
        blocks.iter().enumerate().map(|(i, block)| {
            let key = format!("{key}_{i}");
            match block {
                Block::Paragraph(inlines) => self.text(key, &InlineStyle::paragraph(self.t, around.color), inlines, around.width),
                Block::Heading(level, inlines) => self.heading(key, *level, inlines, around),
                Block::Quote(blocks) => self.quote(&key, blocks, around),
                Block::List(list) => self.list(&key, list, around),
                Block::Code(code) => self.code(&key, code, around),
                Block::Rule => divider_with(self.t, Orientation::Horizontal, rule_look(self.t)).w(around.width),
            }
        }).collect()
    }

    fn heading(&self, key: String, level: u8, inlines: &Inlines, around: Around) -> El {
        let (style, width) = (HeadingStyle::new(self.t, level, around.color), around.width);
        let text = self.text(key, &style.inlines, inlines, width);
        let heading = col().w(width).items_start().pt(HEADING_PADDING.0).pb(HEADING_PADDING.1).child(text);
        match style.underline {
            Some(u) => heading.child(el().h(u.gap))
                .child(divider_with(self.t, Orientation::Horizontal, DividerLook { color: Some(u.color), thickness: Some(u.width), start_indent: None }).w(width)),
            None => heading,
        }
    }

    fn quote(&self, key: &str, blocks: &[Block], around: Around) -> El {
        let (x, y) = QUOTE_PADDING;
        let (color, line) = quote_colors(self.t);
        let caps = QUOTE_LINE / 2.0;
        col().items_start().px(x).py(y).gap(BLOCK_SPACING)
            .child(el().pin(Some(0.0), Some(-caps), None, Some(-caps)).w(QUOTE_LINE).fill(line))
            .children(self.blocks(key, blocks, Around { width: (around.width - 2.0 * x).max(0.0), color, ..around }))
    }

    fn list(&self, key: &str, list: &List, around: Around) -> El {
        let mut style = self.t.default_text_style.clone();
        if list.marker == Marker::Bullet { style.font_weight = 900.0 }
        let items = list.items.iter().enumerate().map(|(i, blocks)| {
            let key = format!("{key}_{i}");
            let label = match list.marker {
                Marker::Bullet => bullet(around.level).to_owned(),
                Marker::Number { start, delimiter } => format!("{}{delimiter}", number(around.level, start + i as u64)),
            };
            let marker_width = self.width(&style, &label).max(MARKER.0);
            let align = if list.marker == Marker::Bullet { Align::Center } else { Align::End };
            let marker = wrapping_text(&style, self.scale, label.clone()).color(around.color).align(align).w_full();
            let marker = col().key(format!("{key}.marker")).label(label).w(marker_width).child(marker);
            let width = (around.width - LIST_INDENT - marker_width - MARKER.1).max(0.0);
            row().items_start().gap(MARKER.1).child(marker)
                .child(col().items_start().gap(ITEM_BLOCK_SPACING).children(self.blocks(&key, blocks, Around { width, level: around.level + 1, ..around })))
        });
        col().items_start().pl(LIST_INDENT).gap(item_spacing(list.tight)).children(items)
    }

    fn code(&self, key: &str, code: &str, around: Around) -> El {
        let background = code_background(self.t);
        let text = wrapping_text(&self.t.editor_text_style, self.scale, code).span_features(0..code.len(), CODE_LIGATURES).color(around.color);
        let text = col().key(key).label(code).child(text);
        let keys = ScrollKeys { container: format!("{key}.scroll").into(), content: format!("{key}.content").into(), scrollbar: format!("{key}.scrollbar").into() };
        let scroll = horizontal_scroll_around(self.s, self.cx, self.t, self.scale, keys, self.scrollbar, el().padding(CODE_PADDING).child(text));
        let scroll = scroll.role("presentation");
        let scroll = if self.enabled { scroll } else { scroll.opacity(DISABLED_CODE_ALPHA) };
        col().w(around.width).fill(background).child(scroll.w_full())
    }

    /// The width of one line of `style`, in whole device pixels as Compose rounds it: Rune's measure
    /// takes a pixel for a point.
    fn width(&self, style: &TextStyle, line: &str) -> f32 {
        let style = style.to_rune();
        rune::text::measure(line, &[], rune::TextStyle { size: style.size * self.scale, ..style }, None).0 / self.scale
    }

    /// One block's text. A paragraph that wraps is `width` wide, and one that doesn't as wide as its
    /// longest line, as Compose sizes them.
    fn text(&self, key: String, style: &InlineStyle, inlines: &Inlines, width: f32) -> El {
        let code = style.code(self.t);
        let spans = spans(style, code.font_size, inlines, self.enabled);
        let lines = Lines::new(&inlines.text, &spans, style.text.to_rune(), width);
        let backgrounds = lines.code_backgrounds(inlines, style.code_bg);
        let mut text = rune::rich(inlines.text.clone(), backgrounds).color(style.color).span_radius(0.0)
            .strikes(inlines.runs.iter().filter(|r| r.struck).flat_map(|r| lines.drawn(r.range.clone())).map(|r| (r.start, r.end, None)));
        for run in inlines.runs.iter().filter(|r| r.code.is_some()) { text = text.span_features(run.range.clone(), CODE_LIGATURES); }
        if self.enabled && !inlines.links.is_empty() {
            // Without a colour, as each run keeps its own: a tag in a link is grey also under the pointer.
            let on = LinkPaint::new().underline(style.link);
            let urls: Vec<(String, String)> = inlines.links.iter().enumerate().map(|(n, l)| (format!("{key}.link_{n}"), l.url.clone())).collect();
            for (l, (id, _)) in inlines.links.iter().zip(&urls) {
                text = text.link(Link::new(l.range.clone(), id.as_str()).hover(on).focused(on.bg(style.link_focused_bg)).pressed(on.bg(style.link_pressed_bg)));
            }
            let on_url_click = self.on_url_click.clone();
            text = text.on_link(move |s: &mut S, id: &str, tx| {
                tx.instant();
                if let Some((_, url)) = urls.iter().find(|(k, _)| k == id) { on_url_click(s, url) }
            });
        }
        let count = lines.count();
        // Measured once: `mixed_growth` asks about every line.
        let coded: Vec<_> = inlines.runs.iter().filter(|r| r.code.is_some()).map(|r| lines.of(r.range.clone())).collect();
        let growth = mixed_growth(&style.text, &code, self.scale, count, |i| coded.iter().any(|on| on.contains(&i)));
        let block = col().items_start().key(key).label(inlines.text.clone()).pb(growth).child(wrapping(&style.text, self.scale, text));
        if count > inlines.text.matches('\n').count() + 1 { block.w(width) } else { block }
    }
}

/// The runs of `inlines` as Rune's spans.
fn spans(style: &InlineStyle, code_size: f32, inlines: &Inlines, enabled: bool) -> Vec<Span> {
    inlines.runs.iter().map(|r| {
        let mut span = Span::new(r.range.start, r.range.end);
        if r.emphasis { span = span.italic() }
        // The heavier of the block's weight and bold: Markdown never makes text lighter (`smartMerge`).
        if r.strong { span = span.weight(style.text.font_weight.max(700.0)) }
        if r.code.is_some() { span = span.mono().size(code_size) }
        if r.link && enabled { span = span.color(style.link) }
        // Also in a link, as in Jewel.
        if r.code == Some(Code::Html) && enabled { span = span.color(style.html) }
        span
    }).collect()
}

/// Where a text's lines start, in bytes, when it is laid out at a width.
struct Lines<'a> { text: &'a str, spans: &'a [Span], starts: Vec<usize> }

impl<'a> Lines<'a> {
    /// One layout for the whole text, as asking about each word would lay out a long one hundreds of times.
    fn new(text: &'a str, spans: &'a [Span], style: rune::TextStyle, width: f32) -> Lines<'a> {
        let lines = rune::text::measure_lines_styled(text, spans, style, Some(width.max(1.0)), rune::text::RichLayoutOptions::default());
        Lines { text, spans, starts: lines.into_iter().map(|(range, _)| range.start).collect() }
    }

    fn count(&self) -> usize { self.starts.len().max(1) }

    /// The line that the byte at `at` is on.
    fn line(&self, at: usize) -> usize { self.starts.partition_point(|&start| start <= at).saturating_sub(1) }

    /// The spans with the code's background `bg`, which leaves out a space that ends a line: Skia
    /// draws none behind it, and Rune would.
    fn code_backgrounds(&self, inlines: &Inlines, bg: rune::Color) -> Vec<Span> {
        let mut out = Vec::new();
        for (run, span) in inlines.runs.iter().zip(self.spans) {
            if run.code != Some(Code::Inline) { out.push(span.clone()); continue }
            let mut from = span.start;
            for part in self.drawn(run.range.clone()) {
                let (start, end) = (part.start as u32, part.end as u32);
                if from < start { out.push(Span { start: from, end: start, ..span.clone() }) }
                out.push(Span { start, end, ..span.clone() }.bg(bg, 0.0));
                from = end;
            }
            if from < span.end { out.push(Span { start: from, ..span.clone() }) }
        }
        out
    }

    /// The parts of `range` that a background or a strike is drawn on: all but the spaces that end a line.
    fn drawn(&self, range: std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
        let (mut out, mut from) = (Vec::new(), range.start);
        for &start in self.starts.iter().filter(|&&start| range.start < start && start <= range.end) {
            let end = self.text[..start].trim_end_matches(' ').len();
            if from < end { out.push(from..end) }
            from = start;
        }
        if from < range.end { out.push(from..range.end) }
        out
    }

    /// The lines that `range` is on.
    fn of(&self, range: std::ops::Range<usize>) -> std::ops::RangeInclusive<usize> { self.line(range.start)..=self.line(range.end - 1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{Ix, Scrolls};

    struct Page { ix: Ix, scrolls: Scrolls, doc: MarkdownDocument, enabled: bool, opened: Vec<String> }
    impl HasIx for Page {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    impl HasScrolls for Page { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

    fn show(source: &str, enabled: bool) -> rune::Runtime<Page> { show_document(MarkdownDocument::parse(source), enabled) }

    fn show_document(doc: MarkdownDocument, enabled: bool) -> rune::Runtime<Page> {
        let page = Page { ix: Ix::default(), scrolls: Scrolls::default(), doc, enabled, opened: Vec::new() };
        let view = |s: &Page, cx: &mut rune::Cx<Page>| col().items_start()
            .child(markdown(s, cx, &Theme::light(), "doc", &s.doc, 296.0, s.enabled, &Theme::light().scrollbar.system_style(cx), |s: &mut Page, url: &str| s.opened.push(url.into())));
        let mut rt = crate::ruwel::fonts::runtime(page, view, (320.0, 400.0), rune::Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(0.0); }
        rt
    }

    /// Blocks have the sizes Jewel gives them at 2x (measured with the headless oracle): code makes a
    /// paragraph's first line half a point taller and its last line no taller, a hard break leaves a
    /// text as wide as its longest line, and a text that wraps takes the document's width.
    #[test]
    fn blocks_are_sized_as_jewel_sizes_them() {
        for (source, size) in [
            ("A paragraph wraps onto a second line when its pane is too narrow for all of its words.", [296.0, 33.0]),
            ("Some *emphasis*, **strong text**, ***both*** and `inline code`.", [296.0, 33.5]),
            ("A paragraph wraps onto a second line when its pane is too narrow for `it`.", [296.0, 33.0]),
            ("A soft\nbreak is a space, and a hard  \nbreak starts a new line.", [212.5, 33.0]),
            ("Disabled, with `code` and [a link](https://example.com/off).", [183.0, 16.0]),
        ] {
            let rt = show(source, false);
            let [x0, y0, x1, y1] = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0")).unwrap().rect;
            assert_eq!([x1 - x0, y1 - y0], size, "{source}");
        }
    }

    /// A strike ends with the last word of a line and not with the space after it, as in Compose.
    #[test]
    fn a_strike_ends_with_the_lines_last_word() {
        let rt = show_document(MarkdownDocument::parse_with("~~A text that is struck on both of the lines that it wraps onto.~~", &[MarkdownExtension::Strikethrough]), true);
        let rects = |glyph: bool| -> Vec<[f32; 4]> {
            rt.instances.iter().filter(|i| (i.params[1] == rune::render::KIND_GLYPH) == glyph && i.rect[2] > 0.0).map(|i| i.rect).collect()
        };
        // How far each strike goes past the last glyph on its line, in pixels.
        let past: Vec<f32> = rects(false).iter().map(|s| {
            let on_line = rects(true).into_iter().filter(|g| g[1] < s[1] + 8.0 && g[1] + g[3] > s[1] - 8.0);
            s[0] + s[2] - on_line.map(|g| g[0] + g[2]).fold(0.0, f32::max)
        }).collect();
        assert!(past.len() == 2 && past.iter().all(|p| p.abs() < 3.0), "{past:?}");
    }

    /// A struck link keeps its strike under the pointer and gets the underline too, where Jewel's
    /// loses the strike (docs/JEWEL_FINDINGS.md). The parity run can't tell: the strike's two rows of
    /// pixels are under its tolerance for text.
    #[test]
    fn a_struck_link_keeps_its_strike_under_the_pointer() {
        let mut rt = show_document(MarkdownDocument::parse_with("~~[struck](url)~~", &[MarkdownExtension::Strikethrough]), true);
        let lines = |rt: &rune::Runtime<Page>| -> Vec<[f32; 4]> {
            rt.instances.iter().filter(|i| i.params[1] != rune::render::KIND_GLYPH && i.rect[2] > 0.0).map(|i| i.rect).collect()
        };
        let strike = lines(&rt);
        assert_eq!(strike.len(), 1, "{strike:?}");
        let (x, y) = rt.find("doc_0.link_0").unwrap();
        rt.pointer_move(x, y);
        for _ in 0..3 { rt.frame(0.1); }
        let hovered = lines(&rt);
        assert!(hovered.len() == 2 && hovered.contains(&strike[0]), "at rest {strike:?}, under the pointer {hovered:?}");
    }

    /// An HTML tag in a link keeps its grey, also under the pointer, where inline code takes the link's
    /// colour, as in Jewel.
    #[test]
    fn a_tag_in_a_link_stays_grey() {
        let glyphs = |rt: &rune::Runtime<Page>| rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).map(|i| i.fill).collect::<Vec<_>>();
        let (tag, link) = (*glyphs(&show("a <b>", true)).last().unwrap(), glyphs(&show("[b](url)", true))[0]);
        assert_ne!(tag, link);
        for (source, color) in [("[<b>](url)", tag), ("[`b`](url)", link)] {
            let mut rt = show(source, true);
            assert!(glyphs(&rt).iter().all(|&c| c == color), "{source} at rest: {:?}", glyphs(&rt));
            let (x, y) = rt.find("doc_0.link_0").unwrap();
            rt.pointer_move(x, y);
            for _ in 0..3 { rt.frame(0.1); }
            assert!(glyphs(&rt).iter().all(|&c| c == color), "{source} under the pointer: {:?}", glyphs(&rt));
        }
    }

    /// A long struck text is laid out once, not once for each space: 800 words took 502 ms that way
    /// in a debug build on an M-series Mac, and take 0.04 ms.
    #[test]
    fn a_long_struck_text_is_laid_out_once() {
        let document = MarkdownDocument::parse_with(&format!("~~{}~~", ["word"; 800].join(" ")), &[MarkdownExtension::Strikethrough]);
        let [Block::Paragraph(inlines)] = document.blocks.as_slice() else { panic!("{document:?}") };
        let style = InlineStyle::paragraph(&Theme::light(), Color::BLACK);
        let spans = spans(&style, 11.0, inlines, true);
        let fastest = (0..3).map(|_| {
            let start = std::time::Instant::now();
            let lines = Lines::new(&inlines.text, &spans, style.text.to_rune(), 296.0);
            assert_eq!(lines.drawn(0..inlines.text.len()).len(), lines.count());
            start.elapsed()
        }).min().unwrap();
        assert!(fastest.as_millis() < 50, "{fastest:?}");
    }

    /// Code draws JetBrains Mono's ligatures (#789), in a paragraph and in a block: `->` is one wide
    /// glyph after an empty one, so it draws as many glyphs as a single character.
    #[test]
    fn code_draws_ligatures() {
        let glyphs = |source| crate::ruwel::layout_lint::window_instances(&show(source, true)).iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).count();
        assert_eq!(["`-`", "`->`", "    -", "    ->"].map(glyphs), [1, 1, 1, 1]);
    }

    /// A click on a link opens its own destination, also in a heading, and a disabled document's
    /// links open nothing.
    #[test]
    fn a_click_opens_the_link_under_it() {
        let source = "Read [one](first) or [two](second).\n\n### [three](third)";
        let mut rt = show(source, true);
        let links = ["doc_0.link_1", "doc_1.link_0"].map(|key| rt.find(key).unwrap_or_else(|| panic!("no {key}")));
        let click = |rt: &mut rune::Runtime<Page>| for (x, y) in links { rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.1); rt.pointer_up(x, y); rt.frame(0.1); };
        click(&mut rt);
        assert_eq!(rt.state.opened, ["second", "third"]);
        let mut off = show(source, false);
        click(&mut off);
        assert!(off.state.opened.is_empty(), "a disabled document opened {:?}", off.state.opened);
    }

    /// Tab stops at a heading's link too, where Jewel's skips it (docs/JEWEL_FINDINGS.md), and Enter
    /// opens the focused one.
    #[test]
    fn tab_and_enter_open_the_links_of_headings_too() {
        let mut rt = show("# [heading](first)\n\n[paragraph](second)", true);
        for key in [rune::Key::Tab, rune::Key::Enter, rune::Key::Tab, rune::Key::Enter] {
            let event = || rune::KeyEvent { key: key.clone(), mods: rune::Mods::default() };
            rt.key(event());
            rt.key_up(event());
            rt.frame(0.1);
        }
        assert_eq!(rt.state.opened, ["first", "second"]);
    }
}
