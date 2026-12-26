//! An editor and the preview of its Markdown that scroll together, as with Jewel's `ScrollingSynchronizer`.
//!
//! Each block of the preview has the line that it starts on in the editor. While the editor goes from one block's line to
//! the next one's, the preview goes through the first of the two blocks, and the other way around, so that both move
//! all the time, however high a block is and however many lines its source has. They come to their ends together.
//!
//! A pane that follows is scrolled too, a frame later, and then the other one would follow it back. So `Synced::asked` has
//! which pane was asked to scroll. No pane moves that is already where it belongs.
use super::MarkdownDocument;
use super::selection::ROW;
use crate::ruwel::scrollable_container::OnScroll;
use crate::ruwel::theme::TextStyle;
use crate::ruwel::{HasScrolls, ScrollKeys, Theme};
use rune::{Cx, ScrollAnchor, ScrollPos, ScrollSource, Tx};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// An editor, and the preview of the Markdown in it: what [`sync_markdown_scrolling`] keeps in step.
pub struct MarkdownPanes<'a> {
    /// The keys of the editor, a [`TextArea`](crate::ruwel::text_field::TextArea).
    pub editor: &'a ScrollKeys,
    /// The editor's text.
    pub text: &'a str,
    /// The keys of the [`vertically_scrollable_container`](crate::ruwel::vertically_scrollable_container) that the preview scrolls in.
    pub preview: &'a ScrollKeys,
    /// The key of the preview, a [`lazy_markdown`](super::lazy_markdown).
    pub key: &'a str,
    pub document: &'a MarkdownDocument,
}

/// Keeps an editor and its preview in step: when one of them scrolls, the other one goes to the same place in the
/// document. Call it in the view, before the view builds the two.
pub fn sync_markdown_scrolling<S: HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, panes: MarkdownPanes) {
    let MarkdownPanes { editor, text, preview, key, document } = panes;
    let scrolls = s.scrolls();
    let kept = scrolls.synced(&preview.container);
    let width = cx.layout_size(&editor.content).map_or(0.0, |size| size[0]);
    let scale = cx.env().scale;
    let tops = kept.tops(text, &t.default_text_style, width, scale);
    let lines = kept.lines(document);
    let sync = Rc::new(Sync {
        editor: scrolls.position(&editor.container), preview: scrolls.position(&preview.container),
        editor_key: editor.content.as_str().to_owned(), preview_key: preview.content.as_str().to_owned(), list: key.to_owned(),
        ids: document.ids.clone(), lines, tops, scale, kept,
    });
    let on_scroll = |lead: Pane| -> OnScroll {
        let sync = sync.clone();
        Rc::new(move |at, tx| sync.scrolled(lead, at, tx))
    };
    scrolls.follow(&editor.container, on_scroll(Pane::Editor));
    scrolls.follow(&preview.container, on_scroll(Pane::Preview));
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pane { Editor, Preview }
impl Pane { fn other(self) -> Pane { if self == Pane::Editor { Pane::Preview } else { Pane::Editor } } }

/// How many frames after a pane was asked to scroll it says that it did. It never does if it was there already.
const ECHO: u64 = 2;

/// What stays from one view to the next.
#[derive(Default)]
pub(crate) struct Synced {
    text: RefCell<Text>,
    document: RefCell<(u64, Rc<Vec<usize>>)>,
    /// The heights of blocks that fill the preview, by their ids: no other block in view tells where those end.
    heights: RefCell<HashMap<usize, f64>>,
    /// The pane that was last asked to scroll as the other one had, and in which frame.
    asked: Cell<Option<(Pane, u64)>>,
    /// The frame of the last scroll: what reads a layout doesn't know its own.
    frame: Cell<u64>,
}

/// The editor's text as it was last laid out, and where each of its lines starts, in points.
#[derive(Default)]
struct Text { text: String, layout: Option<(TextStyle, f32, f32)>, rows: Vec<Rows>, tops: Rc<Vec<f64>> }

/// A line of the text up to its `\n`: how many rows it takes, and on which of them a line of the source starts. That is
/// the first one, and one after each `\r` alone.
struct Rows { count: usize, starts: Vec<usize> }

impl Synced {
    fn tops(&self, text: &str, style: &TextStyle, width: f32, scale: f32) -> Rc<Vec<f64>> {
        let mut kept = self.text.borrow_mut();
        let layout = Some((style.clone(), width, scale));
        if kept.layout != layout { *kept = Text { layout, ..Text::default() } }
        if kept.rows.is_empty() || kept.text != text {
            // Only the lines that changed are laid out: all of a long text takes longer than a frame.
            let (old, new): (Vec<&str>, Vec<&str>) = (kept.text.split('\n').collect(), text.split('\n').collect());
            let old = &old[..kept.rows.len()];
            let same = |pairs: &mut dyn Iterator<Item = (&&str, &&str)>| pairs.take_while(|(old, new)| old == new).count();
            // Not the last one: a `\r` there is another line's end when a `\n` comes after it.
            let before = same(&mut old.iter().zip(&new).take(old.len().min(new.len()).saturating_sub(1)));
            let after = same(&mut old[before..].iter().rev().zip(new[before..].iter().rev()));
            let (changed, last) = (before..old.len() - after, new.len() - 1);
            let rows = (before..new.len() - after).map(|i| rows(new[i], i == last, style, width)).collect::<Vec<_>>();
            kept.rows.splice(changed, rows);
            kept.tops = Rc::new(tops(&kept.rows, style, scale));
            kept.text = text.to_owned();
        }
        kept.tops.clone()
    }

    /// The line that each block of `document` starts on.
    fn lines(&self, document: &MarkdownDocument) -> Rc<Vec<usize>> {
        let mut kept = self.document.borrow_mut();
        if kept.0 != document.source.version { *kept = (document.source.version, Rc::new(document.lines())) }
        kept.1.clone()
    }
}

fn rows(line: &str, last: bool, style: &TextStyle, width: f32) -> Rows {
    // A `\r` before the `\n` ends the same line.
    let line = if last { line } else { line.strip_suffix('\r').unwrap_or(line) };
    let laid_out = rune::text::measure_line_metrics_with(line, style.to_rune(), (width > 0.0).then_some(width), rune::text::RichLayoutOptions::new().wrap_anywhere());
    let starts = line_starts(line).map(|at| laid_out.partition_point(|l| l.range.start <= at).saturating_sub(1)).collect();
    Rows { count: laid_out.len().max(1), starts }
}

/// Where each line of the source starts in the editor, where it can take several rows.
fn tops(rows: &[Rows], style: &TextStyle, scale: f32) -> Vec<f64> {
    // As `wrapping` has them.
    let (first, middle) = style.compose_lines(scale).map_or((style.line_height, style.line_height), |c| (c.first / scale, c.middle / scale));
    let top = |row: usize| if row == 0 { 0.0 } else { f64::from(first) + f64::from(middle) * (row - 1) as f64 };
    let mut above = 0;
    rows.iter().flat_map(|line| {
        let first = above;
        above += line.count;
        line.starts.iter().map(move |row| first + row)
    }).map(top).collect()
}

/// Where the lines of `text` start, as Markdown counts them: a `\r` alone ends one too.
pub(super) fn line_starts(text: &str) -> impl Iterator<Item = usize> + '_ {
    let bytes = text.as_bytes();
    std::iter::once(0).chain((0..bytes.len()).filter(|&i| bytes[i] == b'\n' || bytes[i] == b'\r' && bytes.get(i + 1) != Some(&b'\n')).map(|i| i + 1))
}

/// The two panes as one view has them.
struct Sync {
    editor: Rc<Cell<Option<ScrollPos>>>,
    preview: Rc<Cell<Option<ScrollPos>>>,
    editor_key: String,
    preview_key: String,
    list: String,
    ids: Arc<Vec<usize>>,
    /// The line that each block starts on.
    lines: Rc<Vec<usize>>,
    /// Where each line starts in the editor.
    tops: Rc<Vec<f64>>,
    scale: f32,
    kept: Rc<Synced>,
}

/// A part of the document that the editor crosses from `editor.0` to `editor.1` while the preview goes `height` down
/// from the top of a block.
#[derive(Clone, Copy, Debug)]
struct Stretch { editor: (f64, f64), height: f64 }

impl Stretch {
    fn part(value: f64, length: f64) -> f64 { if length <= 0.0 { 0.0 } else { (value / length).clamp(0.0, 1.0) } }
    fn in_editor(&self, down: f64) -> f64 { self.editor.0 + (self.editor.1 - self.editor.0) * Stretch::part(down, self.height) }
    fn in_block(&self, editor: f64) -> f64 { self.height * Stretch::part(editor - self.editor.0, self.editor.1 - self.editor.0) }
}

/// How far a pane is scrolled, and how far it can be.
#[derive(Clone, Copy, Debug)]
struct At { offset: f64, max: f64 }
impl At {
    fn of(pos: ScrollPos) -> At {
        let max = f64::from(pos.max[1]);
        At { offset: f64::from(pos.offset[1]).clamp(0.0, max.max(0.0)), max }
    }
}

/// The blocks in the preview's view, from the top: their places in the document, and how far each is from the view's top.
struct InView { rows: Vec<(usize, f64)>, preview: At }

/// The height of this block has to be known first.
struct Unmeasured(usize);

impl Sync {
    fn scrolled(self: &Rc<Self>, pane: Pane, at: ScrollPos, tx: &mut Tx) {
        let frame = tx.frame_id();
        self.kept.frame.set(frame);
        let asked = self.kept.asked.get().filter(|(_, when)| frame.saturating_sub(*when) <= ECHO).map(|(pane, _)| pane);
        let lead = match (at.source, asked) {
            // It is on its way to where the other one was a frame ago, which can have gone on since.
            (ScrollSource::Programmatic, Some(asked)) if asked == pane => pane.other(),
            // Blocks that this scroll has brought into view have their heights now.
            (ScrollSource::None, Some(asked)) => asked.other(),
            // An edit or another size: the lines have moved, and the preview stays, as in Jewel.
            (ScrollSource::None, None) => {
                self.kept.heights.borrow_mut().clear();
                Pane::Preview
            }
            _ => pane,
        };
        self.follow(lead, tx);
    }

    fn follow(self: &Rc<Self>, lead: Pane, tx: &mut Tx) {
        let sync = self.clone();
        // More than are ever in view.
        tx.read_anchors_erased(self.list.clone(), 1000, move |_, anchors, tx| {
            tx.live_only();
            let (Some(editor), Some(preview)) = (sync.editor.get(), sync.preview.get()) else { return };
            let (editor, view) = (At::of(editor), InView { rows: sync.rows(&anchors), preview: At::of(preview) });
            if let Err(Unmeasured(block)) = sync.move_other(lead, editor, &view, tx) { sync.measure(block, lead, tx) }
        });
    }

    /// Goes on once the height of `block` is known, in the next frame.
    fn measure(self: &Rc<Self>, block: usize, lead: Pane, tx: &mut Tx) {
        let sync = self.clone();
        tx.read_layout_erased(self.row(block), move |_, rect, tx| {
            tx.live_only();
            let Some([_, _, _, height]) = rect else { return };
            sync.kept.heights.borrow_mut().insert(sync.ids[block], f64::from(height));
            sync.follow(lead, tx);
        });
    }

    fn move_other(&self, lead: Pane, editor: At, view: &InView, tx: &mut Tx) -> Result<(), Unmeasured> {
        let belongs = match (self.editor_at(editor.max, view), lead) {
            (Ok(at), _) => Some(at),
            (Err(_), Pane::Editor) => None,
            (Err(unmeasured), Pane::Preview) => return Err(unmeasured),
        };
        // Compose's panes are at whole pixels, and Jewel leaves one that is up to two of them off.
        let pixels = |points: f64| (points * f64::from(self.scale)).round();
        if belongs.is_some_and(|at| (pixels(at) - pixels(editor.offset)).abs() <= 2.0) { return Ok(()) }
        match (lead, belongs) {
            (Pane::Preview, Some(at)) => {
                self.kept.asked.set(Some((Pane::Editor, self.kept.frame.get())));
                tx.scroll_to_y_f64(self.editor_key.clone(), pixels(at) / f64::from(self.scale));
                Ok(())
            }
            (Pane::Preview, None) => Ok(()),
            (Pane::Editor, _) => {
                self.kept.asked.set(Some((Pane::Preview, self.kept.frame.get())));
                self.move_preview(editor, view, tx)
            }
        }
    }

    fn move_preview(&self, editor: At, view: &InView, tx: &mut Tx) -> Result<(), Unmeasured> {
        if editor.max > 0.0 && editor.offset >= editor.max {
            tx.scroll_to_bottom_instant(self.preview_key.clone());
            return Ok(())
        }
        let Some(block) = (0..self.lines.len()).rev().find(|&i| self.top(i).is_some_and(|top| top <= editor.offset && top < editor.max)) else { return Ok(()) };
        let stretch = self.stretch(block, editor.max, view);
        let down = stretch.as_ref().map_or(0.0, |stretch| stretch.as_ref().map_or(0.0, |s| s.in_block(editor.offset)));
        let scale = f64::from(self.scale);
        tx.scroll_key_to(self.row(block), -((down * scale).round() / scale) as f32);
        stretch.map(|_| ())
    }

    /// Where the editor is when it shows what the preview does.
    fn editor_at(&self, editor_max: f64, view: &InView) -> Result<f64, Unmeasured> {
        let Some(&(block, top)) = view.rows.first() else { return Ok(0.0) };
        Ok(self.stretch(block, editor_max, view)?.map_or(0.0, |stretch| stretch.in_editor(-top)))
    }

    /// What the editor crosses while the preview goes through `block`: up to the next block's line, or to the end of the
    /// editor if that line can't get to its top. Nothing, if the next block is on the same line. `None` for a block on a line that the editor doesn't have.
    fn stretch(&self, block: usize, editor_max: f64, view: &InView) -> Result<Option<Stretch>, Unmeasured> {
        let Some(from) = self.top(block) else { return Ok(None) };
        let height = self.height(block, view)?;
        let to_end = view.to_end(block, self.lines.len());
        let next = self.top(block + 1).filter(|&next| next >= from && next < editor_max && to_end.is_none_or(|to_end| height <= to_end));
        Ok(Some(match next {
            Some(next) => Stretch { editor: (from, next), height },
            None => Stretch { editor: (from, editor_max), height: to_end.unwrap_or(height).max(0.0) },
        }))
    }

    fn height(&self, block: usize, view: &InView) -> Result<f64, Unmeasured> {
        let at = view.rows.iter().position(|(i, _)| *i == block);
        if let Some(at) = at && let Some((_, next)) = view.rows.get(at + 1) { return Ok(next - view.rows[at].1) }
        if at.is_some() && block + 1 == self.lines.len() && let Some(to_end) = view.to_end(block, self.lines.len()) { return Ok(to_end) }
        self.kept.heights.borrow().get(&self.ids[block]).copied().ok_or(Unmeasured(block))
    }

    /// Where the line that `block` starts on is in the editor.
    fn top(&self, block: usize) -> Option<f64> { self.tops.get(*self.lines.get(block)?).copied() }

    fn row(&self, block: usize) -> String { format!("{}_{}{ROW}", self.list, self.ids[block]) }

    fn rows(&self, anchors: &[ScrollAnchor]) -> Vec<(usize, f64)> {
        let id = |key: &str| key.strip_prefix(self.list.as_str())?.strip_prefix('_')?.strip_suffix(ROW)?.parse::<usize>().ok();
        let first = anchors.first().and_then(|a| id(&a.key)).and_then(|id| self.ids.iter().position(|i| *i == id));
        first.map_or_else(Vec::new, |first| anchors.iter().enumerate().map(|(i, a)| (first + i, -a.local_offset)).collect())
    }
}

impl InView {
    /// How far the preview can go on from the top of `block`, if that one and the last of all `blocks` are in view.
    fn to_end(&self, block: usize, blocks: usize) -> Option<f64> {
        let (_, top) = self.rows.iter().find(|(i, _)| *i == block)?;
        (self.rows.last()?.0 + 1 == blocks).then_some(self.preview.max - self.preview.offset - top.min(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::markdown::MarkdownExtension;
    use crate::ruwel::{HasIx, Ix, LazyMarkdownContents, Scrolls, lazy_markdown, vertically_scrollable_container};
    use crate::ruwel::text_field::TextArea;
    use rune::{El, Env, Runtime, TextEdit, row};

    struct Pair { ix: Ix, scrolls: Scrolls, edit: TextEdit, doc: MarkdownDocument, synced: bool, width: f32 }
    impl HasIx for Pair {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasScrolls for Pair { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

    fn keys(pane: &str) -> ScrollKeys {
        ScrollKeys { container: pane.to_owned().into(), content: format!("{pane}.content").into(), scrollbar: format!("{pane}.scrollbar").into() }
    }

    fn view(s: &Pair, cx: &mut Cx<Pair>) -> El {
        let (t, editor, preview) = (Theme::light(), keys("editor"), keys("preview"));
        if s.synced { sync_markdown_scrolling(s, cx, &t, MarkdownPanes { editor: &editor, text: &s.edit.text, preview: &preview, key: "doc", document: &s.doc }) }
        let bar = t.scrollbar.system_style(cx);
        let area = TextArea::new(editor).on_edit(|s: &mut Pair| &mut s.edit).view(s, cx, &t, &s.edit).w(200.0).h(200.0);
        let doc = lazy_markdown(cx, &t, "doc", &s.doc, s.width, true, &bar, |_: &mut Pair, _: &str| {}, LazyMarkdownContents::default());
        row().child(area).child(vertically_scrollable_container(s, cx, &t, cx.env().scale, preview, &bar, doc).w(200.0).h(200.0))
    }

    /// The panes as they are in their first frame.
    fn start(source: &str) -> Runtime<Pair> {
        let state = Pair { ix: Ix::default(), scrolls: Scrolls::default(), edit: TextEdit::new(source), doc: MarkdownDocument::parse(source), synced: true, width: 200.0 };
        let mut rt = crate::ruwel::fonts::runtime(state, view, (400.0, 200.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt
    }

    fn show(source: &str) -> Runtime<Pair> {
        let mut rt = start(source);
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<Pair>) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }

    const EDITOR: f32 = 100.0;
    const PREVIEW: f32 = 300.0;
    fn wheel(rt: &mut Runtime<Pair>, pane: f32, down: f32) {
        rt.pointer_move(pane, 100.0);
        rt.wheel_xy(pane, 100.0, 0.0, -down);
        settle(rt);
    }

    /// How far down in its pane the paragraph `n` of [`paragraphs`] is, in the preview.
    fn block(rt: &Runtime<Pair>, n: usize) -> Option<f32> {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(&format!("doc_{n}.row"))).map(|e| e.rect[1])
    }
    fn offset(rt: &Runtime<Pair>, pane: &str) -> f32 { rt.state.scrolls.offset(pane.to_owned()) }
    fn max(rt: &Runtime<Pair>, pane: &str) -> f32 { rt.scroll_max_f64(&format!("{pane}.content")).unwrap().1 as f32 }

    /// Paragraph `n` is on the line `2 * n`.
    fn paragraphs(count: usize) -> String { (0..count).map(|n| format!("p{n}\n\n")).collect() }
    /// Where the line `n` of the editor starts: 35 device pixels a line, the first one 3 less (docs/markdown.md).
    fn line(n: usize) -> f32 { if n == 0 { 0.0 } else { (32.0 + 35.0 * (n - 1) as f32) / 2.0 } }

    #[test]
    fn the_preview_follows_the_editor() {
        let mut rt = show(&paragraphs(100));
        for n in [5, 40, 1] {
            let by = line(2 * n) - offset(&rt, "editor");
            wheel(&mut rt, EDITOR, by);
            assert_eq!(offset(&rt, "editor"), line(2 * n));
            assert_eq!(block(&rt, n), Some(0.0), "paragraph {n}");
        }
    }

    #[test]
    fn the_editor_follows_the_preview() {
        let mut rt = show(&paragraphs(100));
        for n in [5, 40, 1] {
            // The rows that were not in view yet are only about as high as this has it.
            let by = row_top(n) - offset(&rt, "preview");
            wheel(&mut rt, PREVIEW, by);
            let (first, down) = (n.max(3) - 3..n + 4).filter_map(|n| Some((n, -block(&rt, n)?))).filter(|(_, down)| *down >= 0.0).last().unwrap();
            let (from, to) = (line(2 * first), line(2 * first + 2));
            assert!((offset(&rt, "editor") - (from + (to - from) * down / 31.5)).abs() <= 0.5, "paragraph {first} at {down}");
        }
    }
    /// Where the row of paragraph `n` starts in the preview: 15.5 points of text with 8 above and below, but none above the first.
    fn row_top(n: usize) -> f32 { if n == 0 { 0.0 } else { 23.5 + 31.5 * (n - 1) as f32 } }

    /// Blocks and lines of all heights, so that the panes are at different places.
    fn mixed() -> String {
        (0..30).map(|n| format!("# Part {n}\n\n{}\n\n```\n{}```\n\n- One\n- Two\n\n\n\n", "Many words on one line. ".repeat(n % 7 + 1), "code\n".repeat(n % 11 * 3))).collect()
    }

    /// The pane that the user scrolls stays where they put it, whatever the other one does.
    #[test]
    fn only_the_other_pane_moves() {
        for pane in [EDITOR, PREVIEW] {
            let (name, other) = if pane == EDITOR { ("editor", "preview") } else { ("preview", "editor") };
            let mut rt = show(&mixed());
            let mut last = 0.0;
            for step in 1..60 {
                wheel(&mut rt, pane, 37.0);
                assert_eq!(offset(&rt, name), 37.0 * step as f32, "{name}");
                let now = offset(&rt, other);
                assert!(now >= last, "the {other} went back from {last} to {now} in step {step}");
                last = now;
            }
            assert!(last > 500.0, "{last}");
        }
    }

    /// Two blocks of the preview can come from one line. The editor stays there while the preview goes through the first
    /// of them. Jewel's goes nearly to its end, and back (docs/JEWEL_FINDINGS.md).
    #[test]
    fn the_editor_stays_at_a_line_with_two_blocks() {
        let source = "<p>a</p><p>b</p>\n\n".to_owned() + &paragraphs(50);
        let mut rt = show(&source);
        rt.update(move |s, _| s.doc = MarkdownDocument::parse_with(&source, &[MarkdownExtension::Html]));
        settle(&mut rt);
        let height = block(&rt, 1).unwrap() - block(&rt, 0).unwrap();
        let mut last = 0.0;
        for step in 1..20 {
            wheel(&mut rt, PREVIEW, 5.0);
            let now = offset(&rt, "editor");
            assert!(now >= last && (now == 0.0 || 5.0 * step as f32 > height), "from {last} to {now} in step {step}");
            last = now;
        }
        assert!(last > 0.0);
    }

    /// The preview gets another height as its blocks come into view for the first time, which is no edit.
    #[test]
    fn blocks_that_are_new_to_the_preview_do_not_move_the_editor() {
        for down in (10..600).step_by(10) {
            let mut rt = start(&mixed());
            wheel(&mut rt, EDITOR, down as f32);
            assert_eq!(offset(&rt, "editor"), down as f32);
        }
    }

    /// What is typed moves the lines under it: the preview stays, and the editor goes to where the preview is (the page
    /// `markdown_editor_preview`, scenario `type`).
    #[test]
    fn typing_leaves_the_preview_where_it_is() {
        let mut rt = show(&paragraphs(100));
        wheel(&mut rt, EDITOR, line(20) + 17.5);
        let before = block(&rt, 10).unwrap();
        assert_eq!(before, -16.0, "half of the paragraph");
        rt.update(|s, _| {
            let text = s.edit.text.replace("p10\n", "p10\n\n\n");
            s.edit = TextEdit::new(&text);
            s.doc.edit(&text);
        });
        settle(&mut rt);
        assert_eq!(block(&rt, 10), Some(before));
        let expected = line(20) + 70.0 * -before / 31.5;
        assert!((offset(&rt, "editor") - expected).abs() <= 0.5, "{} is not {expected}", offset(&rt, "editor"));
    }

    /// Each frame of a scroll that goes on, not only where it ends.
    #[test]
    fn the_other_pane_does_not_hold_a_scroll_back() {
        for (pane, name) in [(EDITOR, "editor"), (PREVIEW, "preview")] {
            let mut rt = show(&mixed());
            rt.pointer_move(pane, 100.0);
            for step in 1..200 {
                rt.wheel_xy(pane, 100.0, 0.0, -20.0);
                rt.frame(1.0 / 60.0);
                assert_eq!(offset(&rt, name), 20.0 * step as f32, "the {name} in frame {step}");
            }
        }
    }

    #[test]
    fn both_panes_are_at_their_ends_together() {
        for (pane, other, down) in [(EDITOR, "preview", PREVIEW), (PREVIEW, "editor", EDITOR)] {
            let mut rt = show(&mixed());
            for _ in 0..3 { wheel(&mut rt, pane, 90_000.0) }
            assert_eq!(offset(&rt, other), max(&rt, other), "the {other} is not at its end");
            wheel(&mut rt, down, -90_000.0);
            assert_eq!((offset(&rt, "editor"), offset(&rt, "preview")), (0.0, 0.0));
        }
    }

    /// Nothing below the block is in view to tell how high it is.
    #[test]
    fn a_block_higher_than_the_view_scrolls_with_its_lines() {
        let source = format!("First\n\n```\n{}```\n\n{}", "code\n".repeat(100), paragraphs(100));
        // The code starts on the line 2 and the next block on the line 105.
        let (top, bottom) = (line(2), line(105));
        let mut rt = show(&source);
        wheel(&mut rt, EDITOR, (top + bottom) / 2.0);
        let (start, height) = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_1.row")).map(|e| (e.rect[1], e.rect[3])).unwrap();
        assert!((start + height / 2.0).abs() <= 0.5, "the middle is at {}", start + height / 2.0);
        // The same from the preview, in a new window.
        let mut rt = show(&source);
        wheel(&mut rt, PREVIEW, 23.5 + height / 2.0);
        let at = offset(&rt, "editor");
        assert!((at - (top + bottom) / 2.0).abs() <= 1.0, "{at} is not in the middle of {top} and {bottom}");
    }

    #[test]
    fn a_block_higher_than_the_view_can_get_another_height() {
        let mut rt = show(&format!("First\n\n{}\n\n{}", "Many words on one line. ".repeat(100), paragraphs(100)));
        wheel(&mut rt, EDITOR, 600.0);
        rt.update(|s, _| s.width = 100.0);
        settle(&mut rt);
        wheel(&mut rt, EDITOR, 100.0);
        let row = |rt: &Runtime<Pair>| rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_1.row")).map(|e| (-e.rect[1], e.rect[3])).unwrap();
        let (down, height) = row(&rt);
        // The editor's part of it, from the line 2 to where the preview has the next block at its top.
        let part = (offset(&rt, "editor") - line(2)) / down * height;
        wheel(&mut rt, PREVIEW, height - down);
        assert_eq!(block(&rt, 2), Some(0.0));
        let whole = offset(&rt, "editor") - line(2);
        assert!((part - whole).abs() <= 2.0, "{part} is not {whole}");
    }

    #[test]
    fn a_line_that_wraps_counts_as_all_its_lines() {
        let mut rt = show(&format!("{}\n\n{}", "Many words. ".repeat(12), paragraphs(100)));
        let top = block(&rt, 1).unwrap();
        // The caret at the start of the second paragraph shows where its line is.
        let at = rt.state.edit.text.find("p0").unwrap();
        rt.pointer_move(EDITOR, 5.0);
        rt.button_down(EDITOR, 5.0, rune::PointerButton::Primary);
        rt.button_up(EDITOR, 5.0, rune::PointerButton::Primary);
        settle(&mut rt);
        rt.update(move |s, _| s.edit.set_selection(at, at));
        rt.frame(0.1);
        let caret = |rt: &Runtime<Pair>| rt.elements().iter().find_map(|e| e.caret).expect("a caret")[1];
        let before = caret(&rt);
        assert!(before > 60.0, "the first paragraph has too few lines");
        wheel(&mut rt, PREVIEW, top);
        assert_eq!(block(&rt, 1), Some(0.0));
        let after = caret(&rt);
        assert!((0.0..12.0).contains(&after), "the line went from {before} to {after}");
    }

    /// An edit lays out only the lines it changes, and the tops are those of its whole text.
    #[test]
    fn an_edit_gives_the_tops_of_its_text() {
        let _families = rune::text::with_families(crate::ruwel::fonts::FAMILIES.0, crate::ruwel::fonts::FAMILIES.1);
        let (style, long) = (&Theme::light().default_text_style, "Many words that wrap. ".repeat(9));
        let kept = Synced::default();
        for text in ["", "a", "a\r", "a\r\n", "a\r\nb", &format!("a\r\n{long}\nb"), &format!("a\r\n{long}{long}\nb"), &format!("a\n{long}\nb"), "a\nb\nb\nb", "a\nb\nb", "b\nb", "b\rb\nb", "\n\n"] {
            let whole = Synced::default().tops(text, style, 200.0, 2.0);
            assert_eq!((kept.tops(text, style, 200.0, 2.0), whole.len()), (whole, line_starts(text).count()), "{text:?}");
        }
    }

    #[test]
    fn another_text_style_gives_other_tops() {
        let _families = rune::text::with_families(crate::ruwel::fonts::FAMILIES.0, crate::ruwel::fonts::FAMILIES.1);
        let text = "Many words that wrap. ".repeat(9) + "\nb\nc";
        let small = Theme::light().default_text_style;
        let mut large = small.clone();
        (large.font_size, large.line_height) = (small.font_size * 2.0, small.line_height * 2.0);
        let kept = Synced::default();
        kept.tops(&text, &small, 200.0, 2.0);
        assert_eq!(kept.tops(&text, &large, 200.0, 2.0), Synced::default().tops(&text, &large, 200.0, 2.0));
    }

    #[test]
    fn lines_end_as_markdown_has_it() {
        for end in ["\n", "\r\n"] {
            let mut rt = show(&paragraphs(100).replace('\n', end));
            wheel(&mut rt, PREVIEW, row_top(3));
            assert_eq!(offset(&rt, "editor"), line(6), "{end:?}");
        }
        assert_eq!(line_starts("a\rb\r\nc\n").collect::<Vec<_>>(), [0, 2, 5, 7]);
    }

    /// Link definitions and front matter are lines without a block of their own.
    #[test]
    fn blocks_start_on_their_own_lines() {
        let lines = |source: &str| MarkdownDocument::parse_with(source, &[crate::ruwel::MarkdownExtension::FrontMatter]).lines();
        assert_eq!(lines("---\na: b\n---\n\nOne\ntwo\n\n[x]: u\n\n\n    code\n\n- a\n- b\n\n# H"), [0, 4, 10, 12, 15]);
        let mut doc = MarkdownDocument::parse("One\n\nTwo\n\nThree\n");
        doc.edit("One\n\n\n\nNew\n\nTwo\n\nThree\n");
        assert_eq!(doc.lines(), [0, 4, 6, 8]);
    }
}
