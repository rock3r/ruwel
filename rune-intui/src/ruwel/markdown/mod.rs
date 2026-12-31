//! Markdown, as Jewel's `Markdown` draws it with the Int UI standalone styling (#422): paragraphs,
//! headings, quotes, lists, code blocks and rules, with emphasis, strong text, inline code, links and
//! line breaks. The app parses a source into a [`MarkdownDocument`] once and draws it with
//! [`markdown`]. See docs/markdown.md.
mod autolink;
mod blanks;
mod edit;
mod embedded;
mod front_matter;
mod highlighting;
mod html;
mod parse;
mod scroll_sync;
mod selection;
mod streaming;
mod style;
mod tables;
mod write;
mod lazy;

pub use lazy::{LazyMarkdownContents, lazy_markdown, lazy_markdown_with_menu};

pub use highlighting::MarkdownHighlighting;
pub(crate) use scroll_sync::Synced;
pub use scroll_sync::{MarkdownPanes, sync_markdown_scrolling};
pub use parse::{MarkdownDocument, MarkdownExtension};
use parse::{Alert, BROKEN_IMAGE, Block, Code, Fence, Inlines, LinkRun, List, Marker, Table};
use style::{ALERT_ICON, ALERT_LINE, BLOCK_SPACING, CELL_PADDING, CODE_PADDING, DISABLED_CODE_ALPHA, HEADING_PADDING, HeadingStyle, ITEM_BLOCK_SPACING, InlineStyle, LIST_INDENT, MARKER, QUOTE_LINE, QUOTE_PADDING, TABLE_BORDER, alert_color, alert_icon, alert_title, bullet, code_background, item_spacing, number, quote_colors, rule_look, table_colors};

use super::code::{CodeSpan, HighlightedCode};
use super::divider::{DividerLook, Orientation, divider_with};
use super::fonts::CODE_LIGATURES;
use super::icons::fixed_icon;
use super::wrapping::{LineText, RunFont, bottom_boxes, mixed_growth, wrapping, wrapping_on_bottom, wrapping_text};
use super::scrollable_container::{HasScrolls, ScrollKeys, horizontal_scroll_around};
use super::theme::{ScrollbarStyle, TextStyle};
use super::activation::on_activation_keys_tx;
use super::text_context_menu::HasTextMenu;
use super::{HasIx, Theme, UiKey, interactive};
use rune::text::{Link, LinkPaint, Span};
use rune::{Align, Color, Cx, El, col, el, row};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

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
    markdown_with_images(s, cx, t, key, doc, width, enabled, scrollbar, on_url_click, &|_| None)
}

/// An image that a document asks for: its number in the document, from 0, its destination, its
/// alternative text, its title, and the width and the height that the text gives it, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkdownImage<'a> { pub number: usize, pub url: &'a str, pub alt: &'a str, pub title: Option<&'a str>, pub width: Option<u32>, pub height: Option<u32> }

/// A document's code between fences: its number in the document, from 0, the code, and what the first
/// fence says after it, such as `kotlin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkdownCode<'a> { pub number: usize, pub code: &'a str, pub language: &'a str }

/// What a [`MarkdownImage`] draws: its size in points and its content, which fills that room or, when
/// the image is wider than its text can be, the smaller one that it gets.
pub struct MarkdownImageContent {
    pub size: (f32, f32),
    pub content: El,
    /// The accessible name, if it is not the image's title or alternative text.
    pub name: Option<String>,
    pub(super) failed: bool,
}

impl MarkdownImageContent {
    pub fn new(size: (f32, f32), content: El) -> Self { MarkdownImageContent { size, content, name: None, failed: false } }

    /// An image that can't be shown: a link to it takes its place in the text.
    pub fn failed() -> Self { MarkdownImageContent { failed: true, ..MarkdownImageContent::new((0.0, 0.0), el()) } }
}

/// [`markdown`] with the images that `images` gives a content for, each in the line it is in, as Jewel
/// draws them with an image renderer. An image without one shows as its source, and one that
/// [failed](MarkdownImageContent::failed) as a link. The image `n` of a block is keyed `<block>.image_<n>`.
#[allow(clippy::too_many_arguments)]
pub fn markdown_with_images<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, doc: &MarkdownDocument, width: f32, enabled: bool,
                                                   scrollbar: &ScrollbarStyle, on_url_click: impl Fn(&mut S, &str) + Clone + 'static,
                                                   images: &dyn Fn(MarkdownImage) -> Option<MarkdownImageContent>) -> El {
    markdown_with(s, cx, t, key, doc, width, enabled, scrollbar, on_url_click, MarkdownContents { images, ..Default::default() })
}

/// What the app gives a document's text: the content of an image, as [`markdown_with_images`] takes it, and
/// the colours of the code between two fences, such as [`MarkdownHighlighting::content`]. Code without them
/// is plain.
#[derive(Clone, Copy)]
pub struct MarkdownContents<'a> {
    pub images: &'a dyn Fn(MarkdownImage) -> Option<MarkdownImageContent>,
    pub code: &'a dyn Fn(MarkdownCode) -> Option<Arc<HighlightedCode>>,
    /// Whether people can select the document's text, across its blocks too, and copy it. Off by default, as in
    /// Jewel. [`markdown_with_menu`] gives it Jewel's menu too.
    pub selectable: bool,
    /// Whether the menu of [`markdown_with_menu`] also has Copy as Markdown. Off by default: Jewel has no such copy.
    pub copy_as_markdown: bool,
    /// Whether text that arrives fades in, for a document that the app [appends](MarkdownDocument::append) to. The text
    /// that is there stays as it is. Off by default: Jewel has no such mode. With reduced motion nothing fades.
    pub fade_in: bool,
}

impl Default for MarkdownContents<'_> {
    fn default() -> Self { MarkdownContents { images: &|_| None, code: &|_| None, selectable: false, copy_as_markdown: false, fade_in: false } }
}

/// [`markdown`] with what the app gives for its images and its code.
#[allow(clippy::too_many_arguments)]
pub fn markdown_with<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, doc: &MarkdownDocument, width: f32, enabled: bool,
                                            scrollbar: &ScrollbarStyle, on_url_click: impl Fn(&mut S, &str) + Clone + 'static, contents: MarkdownContents) -> El {
    document(s, cx, t, key.into(), doc, width, enabled, scrollbar, on_url_click, contents, false).0
}

/// [`markdown_with`] for a document whose text people can select, with Jewel's menu on a right press: Copy, in the
/// look of the other menus. The menu is keyed `<key>.menu` and its item `<key>.copy`. The app attaches
/// [`text_context_menu`](super::text_context_menu::text_context_menu) at the window root, as for a text field's.
#[allow(clippy::too_many_arguments)]
pub fn markdown_with_menu<S: HasTextMenu + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, key: impl Into<UiKey>, doc: &MarkdownDocument, width: f32, enabled: bool,
                                                       scrollbar: &ScrollbarStyle, on_url_click: impl Fn(&mut S, &str) + Clone + 'static, contents: MarkdownContents) -> El {
    let key = key.into();
    let (body, texts) = document(s, cx, t, key.clone(), doc, width, enabled, scrollbar, on_url_click, contents, true);
    match texts { Some(texts) => selection::menu_area(s, t, body, &key, selection::Source::Whole(texts, doc.blocks.clone()), contents.copy_as_markdown), None => body }
}

/// The document, and its texts if people can select them. With `menu`, the document around them opens the menu of a
/// right press.
#[allow(clippy::too_many_arguments)]
fn document<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, t: &Theme, key: UiKey, doc: &MarkdownDocument, width: f32, enabled: bool,
                                   scrollbar: &ScrollbarStyle, on_url_click: impl Fn(&mut S, &str) + Clone + 'static, contents: MarkdownContents, menu: bool) -> (El, Option<selection::Texts>) {
    let around = Around { width, color: t.global_colors.text.normal, level: 0, align: Align::Start };
    let page = Page { s, cx, t, scale: cx.env().scale, enabled, scrollbar, on_url_click, contents, menu, texts: RefCell::default() };
    // An image that loads takes its room at once, as in Jewel.
    let body = col().key(key.as_str()).w(width).items_start().gap(BLOCK_SPACING).instant_changes().children(doc.blocks.iter().zip(&*doc.ids).map(|(block, id)| page.block(format!("{}_{id}", key.as_str()), block, around)));
    if !page.contents.selectable { return (body, None) }
    let texts = Rc::new(page.texts.into_inner());
    let copy = texts.clone();
    (body.selection_group(true).selection_copy(move |selection| Some(selection::copied(selection, &copy))).selection_copy_html(|_| None), Some(texts))
}

/// What is before the item `i` of `list`, which is in `level` other lists.
fn marker(list: &List, level: usize, i: usize) -> String {
    match list.marker {
        Marker::Bullet => bullet(level).to_owned(),
        Marker::Number { start, delimiter } => format!("{}{delimiter}", number(level, start + i as u64)),
    }
}

/// A text without links and images.
fn plain(key: &str, content: &str) -> selection::Text { selection::Text { key: key.into(), content: content.into(), links: Vec::new(), images: Vec::new(), replaced: Vec::new() } }

/// How long a word that arrives takes to show, in seconds, as in Rune's own Markdown.
const FADE: f32 = 0.18;

/// What is the same for every block of a document.
struct Page<'a, S: 'static, F> { s: &'a S, cx: &'a Cx<S>, t: &'a Theme, scale: f32, enabled: bool, scrollbar: &'a ScrollbarStyle, on_url_click: F, contents: MarkdownContents<'a>, menu: bool, texts: RefCell<Vec<selection::Text>> }

/// What a block takes from the blocks around it: its width, its text colour, how many lists' items it
/// is in, and where its lines start.
#[derive(Clone, Copy)]
struct Around { width: f32, color: Color, level: usize, align: Align }

impl<S: HasIx + HasScrolls, F: Fn(&mut S, &str) + Clone + 'static> Page<'_, S, F> {
    /// `el`, which draws `text`: people can select it, and what arrives fades in, if the app asks for that.
    fn readable(&self, el: El, text: impl FnOnce() -> selection::Text) -> El {
        // With reduced motion Rune only makes the fade shorter.
        let el = if self.contents.fade_in && !self.cx.is_reduced_motion() { el.reveal(FADE) } else { el };
        if !self.contents.selectable { return el }
        self.texts.borrow_mut().push(text());
        // The text takes the right press, so Rune selects no word on the release and its own menus stay shut.
        let el = if self.menu { el.on_secondary_press(|_: &mut S, _, _| {}).on_link_secondary(|_: &mut S, _, _, _| {}) } else { el };
        // On Windows, Rune also selects the spaces after a word that a double-click takes, and an image
        // in the line counts as one. Compose selects the word alone on every system.
        el.selectable(true).trailing_space_on_double_click(false).selection_style(rune::SelectionStyle::new(self.t.extras.text_selection_background).radius(0.0))
    }

    fn blocks(&self, key: &str, blocks: &[Block], around: Around) -> Vec<El> {
        blocks.iter().enumerate().map(|(i, block)| self.block(format!("{key}_{i}"), block, around)).collect()
    }

    fn block(&self, key: String, block: &Block, around: Around) -> El {
        match block {
            Block::Paragraph(inlines) => self.text(key, &InlineStyle::paragraph(self.t, around.color), inlines, around),
            Block::Heading(level, inlines) => self.heading(key, *level, inlines, around),
            Block::Quote(blocks) => self.quote(&key, blocks, around),
            Block::Alert(alert, blocks) => self.alert(&key, *alert, blocks, around),
            Block::List(list) => self.list(&key, list, around),
            Block::Code(code, fence) => self.code(&key, code, fence.as_ref(), around),
            Block::Rule => divider_with(self.t, Orientation::Horizontal, rule_look(self.t)).w(around.width),
            Block::Attributed(None, block) => self.block(key, block, around),
            Block::Attributed(Some(align), block) => {
                let place = col().w(around.width);
                let place = match align { Align::Center => place.items_center(), Align::End => place.items_end(), _ => place.items_start() };
                place.child(self.block(key, block, Around { align: *align, ..around }))
            }
            Block::Table(table) => self.table(&key, table, around),
            Block::FrontMatter(rows) => self.front_matter(&key, rows, around),
            Block::Item(blocks) => col().items_start().gap(ITEM_BLOCK_SPACING).children(self.blocks(&key, blocks, around)),
        }
    }

    fn heading(&self, key: String, level: u8, inlines: &Inlines, around: Around) -> El {
        let (style, width) = (HeadingStyle::new(self.t, level, around.color), around.width);
        let text = self.text(key, &style.inlines, inlines, around);
        // As wide as its line, so that it can be placed, but Jewel's underline fills the width.
        let heading = col().max_w(width).items_start().pt(HEADING_PADDING.0).pb(HEADING_PADDING.1).child(text);
        match style.underline {
            Some(u) => heading.child(el().h(u.gap))
                .child(divider_with(self.t, Orientation::Horizontal, DividerLook { color: Some(u.color), thickness: Some(u.width), start_indent: None }).w(width)),
            None => heading,
        }
    }

    fn quote(&self, key: &str, blocks: &[Block], around: Around) -> El {
        let (color, line) = quote_colors(self.t);
        self.beside_line(QUOTE_LINE, line).children(self.blocks(key, blocks, Around { width: (around.width - 2.0 * QUOTE_PADDING.0).max(0.0), color, ..around }))
    }

    /// An alert, whose title is a text of its own, as in Jewel.
    fn alert(&self, key: &str, alert: Alert, blocks: &[Block], around: Around) -> El {
        let (color, title, title_key) = (alert_color(self.t, alert), alert.title(&self.t.texts), format!("{key}.title"));
        let style = alert_title(self.t);
        let text = self.readable(wrapping_text(&style, self.scale, title).color(color), || plain(&title_key, title));
        self.beside_line(ALERT_LINE, color)
            .child(row().h(style.line_height).items_center().gap(ALERT_ICON.1).child(fixed_icon(alert_icon(alert), ALERT_ICON.0, self.scale, color)).child(col().key(title_key).label(title.to_owned()).child(text)))
            .children(self.blocks(key, blocks, Around { width: (around.width - 2.0 * QUOTE_PADDING.0).max(0.0), ..around }))
    }

    /// Room for blocks with a line at their left, whose square caps go past them.
    fn beside_line(&self, width: f32, color: Color) -> El {
        let caps = width / 2.0;
        col().items_start().px(QUOTE_PADDING.0).py(QUOTE_PADDING.1).gap(BLOCK_SPACING)
            .child(el().pin(Some(0.0), Some(-caps), None, Some(-caps)).w(width).fill(color))
    }

    fn list(&self, key: &str, list: &List, around: Around) -> El {
        let mut style = self.t.default_text_style.clone();
        if list.marker == Marker::Bullet { style.font_weight = 900.0 }
        let level = if list.outermost { 0 } else { around.level };
        let items = list.items.iter().enumerate().map(|(i, blocks)| {
            let key = format!("{key}_{i}");
            let label = marker(list, level, i);
            let marker_width = self.width(&style, &label).max(MARKER.0);
            let align = if list.marker == Marker::Bullet { Align::Center } else { Align::End };
            let marker_key = format!("{key}.marker");
            let marker = self.readable(wrapping_text(&style, self.scale, label.clone()).color(around.color).align(align).w_full(), || plain(&marker_key, &label));
            let marker = col().key(marker_key).label(label).w(marker_width).child(marker);
            let width = (around.width - LIST_INDENT - marker_width - MARKER.1).max(0.0);
            row().items_start().gap(MARKER.1).child(marker)
                .child(col().items_start().gap(ITEM_BLOCK_SPACING).children(self.blocks(&key, blocks, Around { width, level: level + 1, ..around })))
        });
        col().items_start().pl(LIST_INDENT).gap(item_spacing(list.tight)).children(items)
    }

    fn table(&self, key: &str, table: &Table, around: Around) -> El {
        let second_row = table_colors(self.t).1;
        let style = |row: usize| {
            let mut style = InlineStyle::paragraph(self.t, around.color);
            if row == 0 { style.text.font_weight = 600.0 }
            style
        };
        let mut widths = vec![0.0_f32; table.columns.len()];
        for (row, cells) in table.rows.iter().enumerate() {
            let style = style(row);
            for (width, cell) in widths.iter_mut().zip(cells) { *width = width.max(self.natural_width(&style, cell)) }
        }
        self.grid(widths, table.rows.len(), around, |n, column, around| {
            let text = self.text(format!("{key}_{n}_{column}"), &style(n), &table.rows[n][column], around);
            let cell = col().role(if n == 0 { "columnheader" } else { "cell" }).child(text);
            let cell = match table.columns[column].unwrap_or(if n == 0 { Align::Center } else { Align::Start }) {
                Align::Center => cell.items_center(),
                Align::End => cell.items_end(),
                _ => cell.items_start(),
            };
            if n > 0 && n % 2 == 0 { cell.fill(second_row) } else { cell }
        })
    }

    /// The keys of front matter next to their values, in a table without a header.
    fn front_matter(&self, key: &str, rows: &[[Block; 2]], around: Around) -> El {
        let style = InlineStyle::paragraph(self.t, around.color);
        let pixels = |points: f32| (points * self.scale).round();
        let natural = |block: &Block| match block {
            Block::Paragraph(inlines) => self.natural_width(&style, inlines),
            Block::List(list) => pixels(LIST_INDENT) + list.items.iter().flatten().map(|item| match item {
                Block::Paragraph(inlines) => pixels(MARKER.0) + pixels(MARKER.1) + self.natural_width(&style, inlines),
                _ => 0.0,
            }).fold(0.0, f32::max),
            _ => 0.0,
        };
        let widths = [0, 1].map(|column| rows.iter().map(|row| natural(&row[column])).fold(0.0, f32::max));
        self.grid(widths.to_vec(), rows.len(), around, |n, column, around| {
            col().role(if column == 0 { "rowheader" } else { "cell" }).items_start().child(self.block(format!("{key}_{n}_{column}"), &rows[n][column], around))
        })
    }

    /// `rows` rows of cells with lines around them, in columns as wide as `widths`, in pixels, and the cells' padding.
    /// When there is no room for that, all are narrower by the same factor (Jewel's `BasicTableLayout`).
    fn grid(&self, mut widths: Vec<f32>, rows: usize, around: Around, cell: impl Fn(usize, usize, Around) -> El) -> El {
        let pixels = |points: f32| (points * self.scale).round();
        let (border, padding) = (pixels(TABLE_BORDER), 2.0 * pixels(CELL_PADDING.0));
        let border_color = table_colors(self.t).0;
        for width in &mut widths { *width += padding }
        let (borders, room) = (border * (widths.len() + 1) as f32, (around.width * self.scale).floor());
        let natural = widths.iter().sum::<f32>() + borders;
        if natural > room { for width in &mut widths { *width = (*width * (room / natural)).floor() } }
        // Jewel doesn't count the borders for the factor. So the table is a little too wide, and Compose centres it.
        let shift = ((widths.iter().sum::<f32>() + borders - room).max(0.0) / 2.0).floor();
        let points = |pixels: f32| pixels / self.scale;
        let line = || el().fill(border_color);
        let across = || line().h(points(border));
        let lines = (0..rows).flat_map(|n| {
            let cells = widths.iter().enumerate().flat_map(|(column, width)| {
                let cell = cell(n, column, Around { width: points((width - padding).max(0.0)), ..around });
                [cell.column_index(column + 1).w(points(*width)).px(CELL_PADDING.0).py(CELL_PADDING.1).clip_rounded(0.0), line().w(points(border))]
            }).collect::<Vec<_>>();
            [row().role("row").row_index(n + 1).items_stretch().child(line().w(points(border))).children(cells), across()]
        }).collect::<Vec<_>>();
        col().role("table").row_count(rows).column_count(widths.len()).ml(-points(shift))
            .w(points(widths.iter().sum::<f32>() + borders)).child(across()).children(lines)
    }

    /// The width of `inlines` without wrapping, in whole device pixels.
    fn natural_width(&self, style: &InlineStyle, inlines: &Inlines) -> f32 {
        let (failed, images) = self.images(inlines);
        let inlines = inlines.with_failed(&failed.iter().map(|f| f.0).collect::<Vec<_>>());
        let (inlines, at) = inlines.without_images(&images.iter().map(|i| i.0).collect::<Vec<_>>());
        let boxes: Vec<_> = at.into_iter().zip(&images).map(|(at, (_, image))| (at, rune::InlineBox::new(image.size.0 * self.scale, 1.0))).collect();
        let text = style.text.to_rune();
        let spans = spans(style, style.code(self.t).font_size * self.scale, &inlines, self.enabled);
        rune::text::measure_inline(&inlines.text, &spans, &boxes, rune::TextStyle { size: text.size * self.scale, ..text }, None).0.ceil()
    }

    /// What the app gives for the images of `inlines`, by number: the ones that failed, and the others.
    #[allow(clippy::type_complexity)]
    fn images(&self, inlines: &Inlines) -> (Vec<(usize, MarkdownImageContent)>, Vec<(usize, MarkdownImageContent)>) {
        inlines.images.iter().enumerate().filter_map(|(n, i)| {
            Some((n, (self.contents.images)(MarkdownImage { number: i.number, url: &i.url, alt: &i.alt, title: i.title.as_deref(), width: i.width, height: i.height })?))
        }).partition(|(_, c)| c.failed)
    }

    fn code(&self, key: &str, code: &str, fence: Option<&Fence>, around: Around) -> El {
        let background = code_background(self.t);
        let colors = fence.and_then(|f| (self.contents.code)(MarkdownCode { number: f.number, code, language: &f.language })).filter(|c| c.code() == code);
        let spans = colors.iter().flat_map(|c| c.spans()).map(|CodeSpan { range, style }| {
            let mut span = Span::new(range.start, range.end);
            if let Some(color) = style.color { span = span.color(color) }
            if style.bold { span = span.weight(700.0) }
            if style.italic { span = span.italic() }
            span
        }).collect();
        // By line, a change shapes only the lines it touches. One line stays whole, as Rune gives a single
        // line's height (`El::one_line_height`) only to such a text.
        let text = rune::rich(code, spans);
        let text = if code.contains('\n') { text.by_line() } else { text };
        // Jewel runs all code from left to right, where Rune would look at the text.
        let text = text.dir(rune::Direction::Ltr);
        let text = wrapping(&self.t.editor_text_style, self.scale, text).font_features(CODE_LIGATURES).color(around.color).align(around.align);
        // The block scrolls sideways, so its lines never wrap. Rune has to know: it shapes every line that might, also
        // those out of view. But it places the lines of a text that can't wrap at the left.
        let text = if around.align == Align::Start { text.nowrap() } else { text };
        let text = col().key(key).label(code).child(self.readable(text, || plain(key, code)));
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

    /// The link keyed `key` to `url` around an image called `name`, which takes the focus that a link's
    /// text takes otherwise, and shows it as an outline.
    fn image_link(&self, key: String, url: &str, name: String, image: El) -> El {
        let (on_url_click, url) = (self.on_url_click.clone(), url.to_owned());
        let link = col().key(key.as_str()).role("link").label(if name.is_empty() { url.clone() } else { name }).focusable(true)
            .focus_ring(self.t.global_metrics.outline_width, 0.0, self.t.global_colors.outlines.focused).child(image);
        on_activation_keys_tx::<S>(interactive::<S>(link, key.clone(), true), key, move |s: &mut S, _: &mut rune::Tx| on_url_click(s, &url))
    }

    /// The size of an image that is `size` in a text `width` wide: scaled down when it is wider, in
    /// whole device pixels, and never up (`scaleInlineContent`).
    fn fit(&self, (w, h): (f32, f32), width: f32) -> (f32, f32) {
        let (own, room) = ((w * self.scale).round(), (width * self.scale).floor());
        if own == 0.0 || room >= own { return (w, h) }
        (w * room / own, h * room / own)
    }

    /// One block's text. A paragraph that wraps is `width` wide, and one that doesn't as wide as its
    /// longest line, as Compose sizes them.
    fn text(&self, key: String, style: &InlineStyle, inlines: &Inlines, Around { width, align, .. }: Around) -> El {
        let (failed, contents) = self.images(inlines);
        let with_failed = (!failed.is_empty()).then(|| inlines.with_failed(&failed.iter().map(|f| f.0).collect::<Vec<_>>()));
        let (parsed, inlines) = (inlines, with_failed.as_ref().unwrap_or(inlines));
        let (drawn, images): (Vec<usize>, Vec<Image>) = contents.into_iter().map(|(n, MarkdownImageContent { size, content, name, .. })| {
            let i = &inlines.images[n];
            let link = inlines.links.iter().position(|l| l.range.start <= i.range.start && i.range.end <= l.range.end);
            (n, Image { size: self.fit(size, width), content, name: name.unwrap_or_else(|| i.title.clone().unwrap_or_else(|| i.alt.clone())), link })
        }).unzip();
        let (without, at) = inlines.without_images(&drawn);
        let sources: Vec<(usize, String)> = at.iter().copied().zip(drawn.iter().map(|&n| inlines.text[inlines.images[n].range.clone()].to_owned())).collect();
        let mut replaced: Vec<(Range<usize>, usize)> = drawn.iter().map(|&n| (n, 0)).chain(failed.iter().map(|f| (f.0, inlines.images[f.0].range.len())))
            .map(|(n, len)| (parsed.images[n].range.clone(), len)).collect();
        replaced.sort_unstable_by_key(|(range, _)| range.start);
        let inlines = if drawn.is_empty() { inlines } else { &without };
        // Without the spaces that were around the sources of the images.
        let name = if drawn.is_empty() { inlines.text.clone() } else { inlines.text.split([' ', '\n']).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ") };
        let boxes: Vec<(usize, f32)> = at.iter().zip(&images).map(|(&at, i)| (at, i.size.0)).collect();
        let code = style.code(self.t);
        let spans = spans(style, code.font_size, inlines, self.enabled);
        let lines = Lines::new(&inlines.text, &spans, &boxes, style.text.to_rune(), width);
        let mut backgrounds = lines.code_backgrounds(inlines, style.code_bg);
        // The text of a link shows the pointer on the link's images as the pointer on itself.
        for (image, n) in images.iter().zip(&drawn) {
            let Some(link) = image.link.filter(|_| self.enabled) else { continue };
            let state = self.s.ix().state(&format!("{key}.image_{n}"), true);
            if !state.hovered && !state.pressed { continue }
            let range = &inlines.links[link].range;
            for span in backgrounds.iter_mut().filter(|s| range.start <= s.start as usize && s.end as usize <= range.end) {
                span.underline = Some(style.link);
                if state.pressed { *span = span.clone().bg(style.link_pressed_bg, 2.0) }
            }
        }
        // The document's links keep their keys when an image fails.
        let link_key = |n: usize, l: &LinkRun| match l.image {
            Some(image) => format!("{key}.image_{image}"),
            None => format!("{key}.link_{}", inlines.links[..n].iter().filter(|l| l.image.is_none()).count()),
        };
        let mut text = rune::rich(inlines.text.clone(), backgrounds).color(style.color).span_radius(0.0)
            .strikes(inlines.runs.iter().filter(|r| r.struck).flat_map(|r| lines.drawn(r.range.clone())).map(|r| (r.start, r.end, None)));
        for run in inlines.runs.iter().filter(|r| r.code.is_some()) { text = text.span_features(run.range.clone(), CODE_LIGATURES); }
        if self.enabled && !inlines.links.is_empty() {
            // Without a colour, as each run keeps its own: a tag in a link is grey also under the pointer.
            let on = LinkPaint::new().underline(style.link);
            let urls: Vec<(String, String)> = inlines.links.iter().enumerate().map(|(n, l)| (link_key(n, l), l.url.clone())).collect();
            for (l, (id, _)) in inlines.links.iter().zip(&urls).filter(|(l, _)| !l.range.is_empty()) {
                text = text.link(Link::new(l.range.clone(), id.as_str()).hover(on).focused(on.bg(style.link_focused_bg)).pressed(on.bg(style.link_pressed_bg)));
            }
            let on_url_click = self.on_url_click.clone();
            text = text.on_link(move |s: &mut S, id: &str, tx| {
                tx.instant();
                if let Some((_, url)) = urls.iter().find(|(k, _)| k == id) { on_url_click(s, url) }
            });
        }
        let count = lines.count();
        let mut on_line: Vec<LineText> = (0..count).map(|i| lines.text_on(i)).collect();
        for run in inlines.runs.iter().filter(|r| r.code.is_some()) {
            for i in lines.of(run.range.clone()) { on_line[i].code = RunFont::of(&code, self.scale) }
        }
        for (at, _) in inlines.text.match_indices(BROKEN_IMAGE) { on_line[lines.line(at)].emoji = RunFont::emoji(&style.text, self.scale) }
        let on_lines: Vec<(usize, f32)> = lines.boxes.iter().zip(&images).map(|(&line, i)| (line, i.size.1)).collect();
        let placed = bottom_boxes(&style.text, self.scale, &on_line, &on_lines).filter(|_| !images.is_empty());
        let (above, below) = if placed.is_some() { (0.0, 0.0) } else { mixed_growth(&style.text, self.scale, &on_line) };
        let descent = style.text.font_extents(self.scale).map_or(0.0, |(_, descent)| descent / self.scale);
        let mut linked = None;
        for (i, (image, at)) in images.into_iter().zip(at).enumerate() {
            let (w, h) = image.size;
            let (baseline, shift) = placed.as_ref().map_or(((h - descent).max(0.0), 0.0), |p| (p.baselines[i], p.shifts[i]));
            // Compose cuts the room down to whole pixels.
            let floor = |v: f32| (v * self.scale + 0.01).floor() / self.scale;
            let room = rune::InlineBox::new(w, baseline + descent).baseline(baseline);
            if floor(w) <= 0.0 || floor(h) <= 0.0 {
                text = text.inline(at, room, el());
                continue;
            }
            let (image_key, image_name) = (format!("{key}.image_{}", drawn[i]), image.name);
            let mut content = col().key(image_key.as_str()).role("image").label(image_name.clone()).size(floor(w), floor(h))
                .child(image.content.size(floor(w), floor(h)));
            if let Some(link) = image.link.filter(|_| self.enabled) {
                let url = &inlines.links[link].url;
                // The first image of a link without text is where the link takes the focus.
                if inlines.links[link].range.is_empty() && linked != Some(link) { content = self.image_link(link_key(link, &inlines.links[link]), url, image_name, content).size(floor(w), floor(h)) }
                linked = Some(link);
                let (on_url_click, url) = (self.on_url_click.clone(), url.clone());
                content = interactive::<S>(content, image_key, true).cursor(rune::Cursor::Pointer).preserve_focus_on_press(true).on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); on_url_click(s, &url) });
            }
            text = text.inline(at, room, el().child(content.mt(shift)));
        }
        let text = match &placed { Some(p) => wrapping_on_bottom(&style.text, self.scale, text, p), None => wrapping(&style.text, self.scale, text) }.wrap_anywhere().align(align);
        let links = || if self.enabled { inlines.links.iter().enumerate().filter(|(_, l)| !l.range.is_empty()).map(|(n, l)| (link_key(n, l), l.range.clone())).collect() } else { Vec::new() };
        let text = self.readable(text, || selection::Text { key: key.clone(), content: inlines.text.clone(), links: links(), images: sources, replaced });
        let block = col().items_start().key(key).label(name).pt(above).pb(below);
        if count > inlines.text.matches('\n').count() + 1 { block.w(width).child(text.w(width)) } else { block.child(text) }
    }
}

/// An image as a text draws it: its size in points after [`Page::fit`], its accessible name, and the
/// number of the link it is in.
struct Image { size: (f32, f32), content: El, name: String, link: Option<usize> }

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

/// Where a text's lines start, in bytes, when it is laid out at a width, and the line of each of its boxes.
struct Lines<'a> { text: &'a str, spans: &'a [Span], starts: Vec<usize>, boxes: Vec<usize> }

impl<'a> Lines<'a> {
    /// One layout for the whole text, or for each piece of it between two boxes, as asking about each word
    /// would lay out a long one hundreds of times. `boxes` has each box's byte and width.
    fn new(text: &'a str, spans: &'a [Span], boxes: &[(usize, f32)], style: rune::TextStyle, width: f32) -> Lines<'a> {
        if !boxes.is_empty() { return Lines::with_boxes(text, spans, boxes, style, width) }
        let lines = rune::text::measure_lines_styled(text, spans, style, Some(width.max(1.0)), rune::text::RichLayoutOptions::new().wrap_anywhere());
        // An empty text has a line too.
        let starts = if text.is_empty() { vec![0] } else { lines.into_iter().map(|(range, _)| range.start).collect() };
        Lines { text, spans, starts, boxes: Vec::new() }
    }

    /// What text a line has besides its boxes.
    fn text_on(&self, line: usize) -> LineText {
        let text = &self.text[self.starts[line]..self.starts.get(line + 1).copied().unwrap_or(self.text.len())];
        LineText { any: !text.is_empty(), text: !text.trim_end_matches('\n').is_empty(), shown: !text.trim().is_empty(), ..LineText::default() }
    }

    /// Rune tells where the lines of a text start, but only the size of one with boxes. So this lays out
    /// each piece of text between two boxes, first in the room that the box before it leaves on its line.
    fn with_boxes(text: &'a str, spans: &'a [Span], boxes: &[(usize, f32)], style: rune::TextStyle, width: f32) -> Lines<'a> {
        let cut = |part: std::ops::Range<usize>| -> Vec<Span> {
            spans.iter().filter(|s| (s.start as usize) < part.end && part.start < s.end as usize)
                .map(|s| Span { start: (s.start as usize).saturating_sub(part.start) as u32, end: ((s.end as usize).min(part.end) - part.start) as u32, ..s.clone() }).collect()
        };
        // Where the lines of a part start, in a room of its own. Only a word too long for a whole line is broken.
        let starts_in = |part: std::ops::Range<usize>, room: f32, options: rune::text::RichLayoutOptions| -> Vec<usize> {
            let lines = rune::text::measure_lines_styled(&text[part.clone()], &cut(part.clone()), style, Some(room.max(1.0)), options);
            lines.into_iter().map(|(range, _)| part.start + range.start).collect()
        };
        // The size of a part and the boxes in it, with lines of 100 points, so that the height counts them.
        let size = |part: std::ops::Range<usize>, boxed: &[(usize, f32)], room: Option<f32>| -> (f32, f32) {
            let boxed: Vec<_> = boxed.iter().map(|&(at, w)| (at - part.start, rune::InlineBox::new(w, 1.0))).collect();
            rune::text::measure_inline(&text[part.clone()], &cut(part), &boxed, rune::TextStyle { line_height: 100.0, ..style }, room)
        };
        let fits = |part: std::ops::Range<usize>, boxed: &[(usize, f32)]| size(part, boxed, Some(width.max(1.0))).1 < 150.0;
        let (mut starts, mut on) = (vec![0], Vec::new());
        // The next byte to place, and the first box of the line that is being filled.
        let (mut at, mut first) = (0, 0);
        for n in 0..=boxes.len() {
            let end = boxes.get(n).map_or(text.len(), |b| b.0);
            if at < end && first < n {
                // After a box: what fits next to it, and the rest on lines of its own.
                let start = starts[starts.len() - 1];
                // Rune rounds a width up to a whole point, so the room can be a point more.
                let room = width - size(start..at, &boxes[first..n], None).0;
                let next = [room + 1.0, room].into_iter().map(|room| starts_in(at..end, room, Default::default()).get(1).copied()).find(|next| {
                    let words = text[..next.unwrap_or(end)].trim_end_matches([' ', '\n']).len().max(at);
                    fits(start..words, &boxes[first..n])
                });
                if let Some(next) = next.unwrap_or(Some(at)) {
                    starts.push(next);
                    (at, first) = (next, n);
                }
            }
            if at < end && first == n { starts.extend(starts_in(at..end, width, rune::text::RichLayoutOptions::new().wrap_anywhere()).into_iter().skip(1)) }
            at = end;
            if n == boxes.len() { break }
            let start = starts[starts.len() - 1];
            if (start < at || first < n) && !fits(start..at, &boxes[first..=n]) {
                starts.push(at);
                first = n;
            }
            on.push(starts.len() - 1);
        }
        Lines { text, spans, starts, boxes: on }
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
    /// text as wide as its longest line, a text that wraps takes the document's width, and one line of code is
    /// 17 points high between its paddings.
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
        let rt = show("```\nlet a = 1;\n```", true);
        let [_, top, _, bottom] = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0.scroll")).unwrap().rect;
        assert_eq!(bottom - top, 49.0, "one line of code with its padding");
    }

    /// The title is in another font than Jewel's (docs/JEWEL_FINDINGS.md), but what is under it is on Jewel's rows, from
    /// the headless oracle at 2x.
    #[test]
    fn the_blocks_of_alerts_are_where_jewel_has_them() {
        let source = "> [!NOTE]\n> A note with `code` and [a link](https://example.com/note) that wraps onto a second line.\n\n> [!TIP]\n> 1. One\n> 2. Two\n\n> [!IMPORTANT]\n> ### Heading\n> Text";
        let rt = show_document(MarkdownDocument::parse_with(source, &[MarkdownExtension::Alerts]), true);
        let top = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect[1];
        assert_eq!(["doc_0_0", "doc_1_0_0_0", "doc_2_0", "doc_2_1"].map(top), [40.5, 138.5, 262.0, 313.5]);
    }

    /// As Compose does: the sizes are Jewel's at 2x, from the headless oracle.
    #[test]
    fn a_word_too_long_for_a_line_is_broken() {
        let source = "| Name and **more** | What it does |\n|---|-:|\n| A link with a few words | Text that is much too long for its column, so it wraps |\n| Configurations | End |";
        let rt = show_document(MarkdownDocument::parse_with(source, &[MarkdownExtension::Tables]), true);
        let [_, _, width, height] = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0_2_0")).unwrap().rect;
        assert_eq!([width, height], [70.0, 33.0]);
    }

    /// Jewel's tables are only texts for a screen reader.
    #[test]
    fn a_table_has_the_roles_of_one() {
        let rt = show_document(MarkdownDocument::parse_with("| a | b |\n|---|---|\n| c | d |", &[MarkdownExtension::Tables]), true);
        let elements = rt.elements();
        let roles: Vec<&str> = elements.iter().map(|e| e.role).filter(|role| ["table", "row", "columnheader", "cell"].contains(role)).collect();
        assert_eq!(roles, ["table", "row", "columnheader", "columnheader", "row", "cell", "cell"]);
    }

    /// A document whose text can be selected, with a path as its key: `docs/doc`.
    fn show_selectable(source: &str) -> (rune::Runtime<Page>, rune::clipboard::MemoryClipboard) {
        let page = Page { ix: Ix::default(), scrolls: Scrolls::default(), doc: MarkdownDocument::parse(source), enabled: true, opened: Vec::new() };
        let view = |s: &Page, cx: &mut rune::Cx<Page>| {
            let t = Theme::light();
            let contents = MarkdownContents { selectable: true, images: &sized, ..Default::default() };
            col().items_start().child(markdown_with(s, cx, &t, "docs/doc", &s.doc, 296.0, true, &t.scrollbar.system_style(cx), |s: &mut Page, url: &str| s.opened.push(url.into()), contents))
        };
        let mut rt = crate::ruwel::fonts::runtime(page, view, (320.0, 600.0), rune::Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(0.0); }
        let clipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        (rt, clipboard)
    }

    /// Drags from the left of the text keyed `from` in `docs/` to the right of the one keyed `to`, and copies. The
    /// clipboard gets text alone, as from Jewel.
    fn drag_and_copy(source: &str, from: &str, to: &str) -> (rune::Runtime<Page>, Option<String>) {
        let (mut rt, clipboard) = show_selectable(source);
        let rect = |rt: &rune::Runtime<Page>, key: &str| rt.elements().iter().find(|e| e.key.as_deref().and_then(|k| k.strip_prefix("docs/")) == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect;
        let ([x0, y0, ..], [x1, y1, w, h]) = (rect(&rt, from), rect(&rt, to));
        rt.pointer_move(x0 + 0.5, y0 + 4.0);
        rt.pointer_down(x0 + 0.5, y0 + 4.0);
        rt.frame(0.1);
        rt.pointer_move(x1 + w - 0.5, y1 + h - 4.0);
        rt.frame(0.1);
        rt.pointer_up(x1 + w - 0.5, y1 + h - 4.0);
        rt.frame(0.1);
        rt.key(rune::KeyEvent { key: rune::Key::Command('c'), mods: rune::Mods { cmd: true, ..Default::default() } });
        rt.frame(0.1);
        assert_eq!(clipboard.content().and_then(|c| c.html().map(str::to_owned)), None);
        (rt, clipboard.text().map(|t| t.to_string()))
    }

    /// The text is what copying the same document gives in Jewel 0.45, measured in a Compose test.
    #[test]
    fn a_selection_goes_across_blocks_and_copies_their_text() {
        let source = "# Head\n\nOne *two* `three` [link](u).\n\n1. first\n2. second\n   - inner\n\n> quote\n\n```\nval a = 1\nval b = 2\n```\n\n---\n\nlast  \nline";
        let (_, all) = drag_and_copy(source, "doc_0", "doc_6");
        assert_eq!(all.as_deref(), Some("Head\nOne two three link.\n1.\nfirst\n2.\nsecond\n◦\ninner\nquote\nval a = 1\nval b = 2\nlast\nline"));
        let (_, some) = drag_and_copy(source, "doc_2_0_0", "doc_2_1_0");
        assert_eq!(some.as_deref(), Some("first\n2.\nsecond"), "without the marker before the selection");
    }

    /// Jewel copies the source of an image that the selection goes past, whether it is drawn or not.
    #[test]
    fn copying_past_an_image_gives_its_source() {
        for (source, to, copied) in [
            ("a ![alt text](8x8) b", "doc_0", "a  ![alt text](8x8)  b"),
            ("![one](8x8)![](8x8 \"Two\") b ![no](cat.png)", "doc_0", " ![one](8x8)  ![](8x8 \"Two\")  b  ![no](cat.png) "),
            ("a ![gone](bad) ![b](8x8)", "doc_0", "a \u{1F5BC}\u{A0}gone  ![b](8x8) "),
            ("first\n\n![only](8x8)\n\nlast", "doc_2", "first\n ![only](8x8) \nlast"),
            ("- a [![b](8x8)](url)\n- c", "doc_0_1_0", "a  ![b](8x8) \n•\nc"),
        ] {
            let from = if source.starts_with('-') { "doc_0_0_0" } else { "doc_0" };
            assert_eq!(drag_and_copy(source, from, to).1.as_deref(), Some(copied), "{source:?}");
        }
        let (mut rt, clipboard) = show_selectable("some ![b](8x8) words");
        let word = rt.elements().iter().find(|e| e.key.as_deref() == Some("docs/doc_0")).unwrap().rect;
        rt.pointer_move(word[0] + 4.0, word[1] + word[3] - 6.0);
        for _ in 0..2 {
            rt.pointer_down(word[0] + 4.0, word[1] + word[3] - 6.0);
            rt.pointer_up(word[0] + 4.0, word[1] + word[3] - 6.0);
        }
        rt.key(rune::KeyEvent { key: rune::Key::Command('c'), mods: rune::Mods { cmd: true, ..Default::default() } });
        rt.frame(0.1);
        assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("some"), "without the image outside the selection");
    }

    /// The highlight of selected text with an image in it stays inside the paragraph, as Compose's does: Rune's lines
    /// reach past it by the leading that Compose trims (`BottomBoxes`).
    #[test]
    fn a_selection_with_an_image_stays_inside_its_paragraph() {
        for source in ["some ![b](8x8) words", "![b](30x40) and words that go on for long enough to take a second line of the page", "words that go on for long enough to take a second line of the page ![b](30x40)"] {
            let (rt, _) = drag_and_copy(source, "doc_0", "doc_0");
            let [_, y, _, h] = rt.elements().iter().find(|e| e.key.as_deref() == Some("docs/doc_0")).unwrap().rect;
            // The highlight is the only rectangle that is see-through.
            let lit: Vec<_> = rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_RECT && i.fill[3] > 0.0 && i.fill[3] < 1.0).map(|i| (i.rect[1] / 2.0, (i.rect[1] + i.rect[3]) / 2.0)).collect();
            assert!(!lit.is_empty(), "{source}: nothing is lit");
            for (top, bottom) in lit { assert!(top >= y && bottom <= y + h, "{source}: {top}..{bottom} outside {y}..{}", y + h) }
        }
    }

    #[test]
    fn a_link_in_text_that_can_be_selected_opens_with_a_press_and_not_with_a_drag() {
        let source = "[first](one)\n\n[second](two)";
        let (rt, copied) = drag_and_copy(source, "doc_0", "doc_1");
        assert_eq!(copied.as_deref(), Some("first\nsecond"));
        assert!(rt.state.opened.is_empty(), "the drag opened {:?}", rt.state.opened);
        let (mut rt, _) = show_selectable(source);
        let (x, y) = rt.find("docs/doc_1.link_0").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        assert_eq!(rt.state.opened, ["two"]);
    }

    /// Rune's keys, where Jewel's do nothing (docs/markdown.md): Cmd+A selects the document the selection is in, but
    /// in a text field with the focus it selects the field's text.
    #[test]
    fn select_all_takes_the_document_or_the_focused_field() {
        #[derive(Default)]
        struct Page { ix: Ix, scrolls: Scrolls, doc: MarkdownDocument, field: rune::TextEdit }
        impl HasIx for Page {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        impl HasScrolls for Page { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
        let view = |s: &Page, cx: &mut rune::Cx<Page>| {
            let t = Theme::light();
            let contents = MarkdownContents { selectable: true, ..Default::default() };
            col().items_start()
                .child(markdown_with(s, cx, &t, "doc", &s.doc, 296.0, true, &t.scrollbar.system_style(cx), |_: &mut Page, _: &str| {}, contents))
                .child(crate::ruwel::text_field(s, &t, "field", &s.field, "", true, |s: &mut Page| &mut s.field))
        };
        let page = Page { doc: MarkdownDocument::parse("One\n\nTwo"), field: rune::TextEdit::new("typed"), ..Default::default() };
        let mut rt = crate::ruwel::fonts::runtime(page, view, (320.0, 200.0), rune::Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(0.0); }
        let command_a = |rt: &mut rune::Runtime<Page>| {
            rt.key(rune::KeyEvent { key: rune::Key::Command('a'), mods: rune::Mods { cmd: true, ..Default::default() } });
            rt.frame(0.1);
        };
        rt.update(|_, tx| tx.select_all_text("doc_0"));
        rt.frame(0.1);
        assert_eq!(rt.selected_text().as_deref(), Some("One"));
        command_a(&mut rt);
        assert_eq!(rt.selected_text().as_deref(), Some("One\nTwo"));
        let (x, y) = rt.find("field").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        command_a(&mut rt);
        assert_eq!(rt.state.field.range(), (0, 5), "the field's text");
        assert_eq!(rt.selected_text().filter(|t| t.contains("One")), None, "and not the document's");
    }

    #[test]
    fn text_is_not_selectable_unless_the_app_asks() {
        let mut rt = show("One\n\nTwo", true);
        rt.update(|_, tx| tx.select_all_text("doc"));
        rt.frame(0.1);
        assert_eq!(rt.selected_text(), None);
        let (mut rt, _) = show_selectable("One\n\nTwo");
        rt.update(|_, tx| tx.select_all_text("docs/doc"));
        rt.frame(0.1);
        assert_eq!(rt.selected_text().as_deref(), Some("One\nTwo"));
    }

    /// Images and their paragraphs have the sizes and places Jewel gives them at 2x (measured with the
    /// headless oracle, `MarkdownImagesFixture.kt`): on the bottom of the text, scaled down to the
    /// document's width and never up, each on its own scale.
    #[test]
    fn images_are_placed_and_scaled_as_jewel_does() {
        for (source, size, images) in [
            ("Text before ![](64x40) and after.", [199.5, 40.0], &[[73.5, 0.0, 64.0, 40.0]][..]),
            ("![](400x60)", [296.0, 44.5], &[[0.0, 0.0, 296.0, 44.0]]),
            ("Text, then ![](400x30)", [296.0, 38.0], &[[0.0, 16.0, 296.0, 22.0]]),
            ("![](400x30) then text.", [296.0, 39.5], &[[0.0, 0.0, 296.0, 22.0]]),
            ("![](48x24) ![](592x40)", [296.0, 44.5], &[[0.0, 0.0, 48.0, 24.0], [0.0, 24.5, 296.0, 20.0]]),
            ("An image ![](8x8) lower than its line.", [184.0, 15.5], &[[61.5, 7.5, 8.0, 8.0]]),
            ("One with ![](0x0) no width.", [119.0, 15.5], &[]),
            ("![](297x20)", [296.0, 20.0], &[[0.0, 0.0, 296.0, 19.5]]),
            ("A link: [![](32x20)](url).", [77.0, 20.0], &[[41.0, 0.0, 32.0, 20.0]]),
        ] {
            let rt = show_images(source);
            let rect = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{source}: no {key}")).rect;
            let block = rect("doc_0");
            assert_eq!([block[2], block[3]], size, "{source}");
            for (n, image) in images.iter().enumerate() {
                let [x, y, w, h] = rect(&format!("doc_0.image_{n}"));
                let at = [x - block[0], y - block[1], w, h];
                assert!(at.iter().zip(image).all(|(a, b)| (a - b).abs() < 0.25), "{source}: image {n} is at {at:?}, Jewel's at {image:?}");
            }
        }
    }

    /// A line of only an image is as tall as the image in whole pixels, below Compose's first line, at
    /// the scales where Rune and Skia round differently too.
    #[test]
    fn a_line_of_only_an_image_is_as_tall_as_the_image() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let first = Theme::light().default_text_style.compose_lines(scale).unwrap().first;
            for h in [17.0, 19.0, 30.0] {
                let rt = show_images_at(&format!("Text, then ![](290x{h})"), scale);
                let block = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0")).unwrap().rect;
                assert_eq!(block[3] * scale, first + (h * scale).round(), "{h} points at {scale}x");
            }
        }
    }

    /// A paragraph's name is its text without the source of the images it draws, which have names of their
    /// own: the title, or the alternative text. One that isn't drawn stays in the text.
    #[test]
    fn drawn_images_are_named_and_their_source_is_not_read() {
        let rt = show_images("A ![one](8x8 \"Title\") b ![two](8x8) c ![three](cat.png) [![four](8x8)](url)![](0x0).");
        let label = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.label.clone().unwrap_or_default());
        assert_eq!(label("doc_0").as_deref(), Some("A b c ![three](cat.png) ."));
        assert_eq!(["0", "1", "2", "3", "4"].map(|n| label(&format!("doc_0.image_{n}"))), [Some("Title".into()), Some("two".into()), None, Some("four".into()), None]);
    }

    /// An image in a link opens it: under a click, whether the link has other text or not, and with Tab
    /// and Enter when the image is all of the link, which has no text to focus then.
    #[test]
    fn an_image_in_a_link_opens_it() {
        let mut rt = show_images("[![](32x20)](alone) and [text ![](32x20)](both) ![](32x20)");
        for n in 0..3 {
            let (x, y) = rt.find(&format!("doc_0.image_{n}")).unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(0.1);
            rt.pointer_up(x, y);
            rt.frame(0.1);
            assert_eq!(rt.state.ix.focused, None, "a click does not move the focus, as in Jewel");
        }
        assert_eq!(rt.state.opened, ["alone", "both"]);
        // A link that is only images is an element of its own, with the size of the image.
        let mut rt = show_images("[text ![](32x20)](both) and [![Alone](32x20)](alone)");
        let link = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0.link_1")).map(|e| (e.role, e.label.clone(), [e.rect[2], e.rect[3]]));
        assert_eq!(link, Some(("link", Some("Alone".into()), [32.0, 20.0])));
        for key in [rune::Key::Tab, rune::Key::Enter, rune::Key::Tab, rune::Key::Enter] {
            let event = || rune::KeyEvent { key: key.clone(), mods: rune::Mods::default() };
            rt.key(event());
            rt.key_up(event());
            rt.frame(0.1);
        }
        assert_eq!(rt.state.opened, ["both", "alone"]);
    }

    /// The pointer on an image in a link does to the link's text what it does on the text: Jewel's image is
    /// part of its link.
    #[test]
    fn a_link_shows_the_pointer_on_its_image() {
        let mut rt = show_images("[text ![](32x20) more](url) and [another](other)");
        let link = |rt: &rune::Runtime<Page>| rt.instances.iter().filter(|i| i.params[1] != rune::render::KIND_GLYPH).map(|i| (i.rect, i.fill)).collect::<Vec<_>>();
        let rest = link(&rt);
        let block = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0")).unwrap().rect;
        let image = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0.image_0")).unwrap().rect;
        let on_text = (block[0] + 5.0, image[1] + image[3] - 6.0);
        let on_image = (image[0] + 5.0, image[1] + 5.0);
        let mut states = |(x, y): (f32, f32)| {
            rt.pointer_move(x, y);
            rt.frame(0.1);
            let hovered = link(&rt);
            rt.pointer_down(x, y);
            rt.frame(0.1);
            let pressed = link(&rt);
            rt.pointer_up(x, y);
            rt.pointer_move(300.0, 300.0);
            rt.frame(0.1);
            assert_eq!(link(&rt), rest, "nothing stays when the pointer leaves");
            (hovered, pressed)
        };
        let (text, image) = (states(on_text), states(on_image));
        assert!(text.0.len() > rest.len() && text.1 != text.0, "the link's text has an underline under the pointer, and a background while pressed");
        assert_eq!(image.0, text.0, "the pointer on the image");
        // Rune rounds the background of a link and that of a span each its own way.
        let near = |a: &[f32; 4], b: &[f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1.0);
        assert!(image.1.len() == text.1.len() && image.1.iter().zip(&text.1).all(|(i, t)| i.1 == t.1 && near(&i.0, &t.0)), "a press on the image: {:?}, and on the text: {:?}", image.1, text.1);
    }

    /// The lines of a paragraph with images are on Jewel's rows: its height, its text's baselines and the
    /// images' tops, in device pixels, measured in Jewel's.
    #[test]
    fn lines_with_images_are_on_jewels_rows() {
        let code = format!("**H ![](20x40) H** H `H` ![](20x20) *H*{}", " H".repeat(24));
        let wrapped = format!("H H ![](60x20){} ![](100x30){}", " H".repeat(34), " H".repeat(34));
        type Case<'a> = (&'a str, f32, f32, &'a [f32], &'a [f32]);
        let cases: [Case; 7] = [
            ("A\\\n![](40x30)\\\nB", 2.0, 127.0, &[25.0, 121.0], &[32.0]),
            ("H `H` ![](40x12) H", 2.0, 32.0, &[25.0], &[8.0]),
            // Jewel draws a line with code a pixel below the baseline that Compose reports.
            ("H `H` ![](40x30) H", 2.0, 60.0, &[54.0], &[0.0]),
            (&code, 2.0, 115.0, &[74.0, 109.0], &[0.0, 40.0]),
            (&wrapped, 2.0, 171.0, &[34.0, 69.0, 130.0, 165.0], &[0.0, 76.0]),
            // Without text, the image's line has the metrics of an empty one.
            ("![](40x17)\\\nH\\\nH", 1.25, 63.0, &[38.0, 59.0], &[0.0]),
            // An image all below the baseline, as one that loads is, next to a tall one.
            ("H ![](1x1) ![](40x20)", 2.0, 40.0, &[34.0], &[38.0, 0.0]),
        ];
        for (source, scale, height, baselines, tops) in cases {
            let mut rt = show_images_at(source, scale);
            // Glyphs with smoothing end on the baseline.
            rt.text.set_font_smoothing(rune::FontSmoothing::On);
            rt.frame(0.1);
            let rect = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
            let block = rect("doc_0");
            let mut rows: Vec<f32> = rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).map(|i| i.rect[1] + i.rect[3] - block[1] * scale).collect();
            rows.sort_by(f32::total_cmp);
            rows.dedup();
            let images: Vec<f32> = (0..tops.len()).map(|n| (rect(&format!("doc_0.image_{n}"))[1] - block[1]) * scale).collect();
            assert_eq!((block[3] * scale, rows.as_slice(), images.as_slice()), (height, baselines, tops), "{source:?} at {scale}x");
        }
    }

    /// Images whose URL is a size, as `8x8`; one that starts with `bad` fails, and any other isn't drawn.
    fn sized(image: MarkdownImage) -> Option<MarkdownImageContent> {
        if image.url.starts_with("bad") { return Some(MarkdownImageContent::failed()) }
        let (w, h) = image.url.split_once('x')?;
        Some(MarkdownImageContent::new((w.parse().ok()?, h.parse().ok()?), el().fill(Color::BLACK)))
    }

    /// `source` with its images drawn as boxes of the size in their destination, such as `64x40`.
    fn show_images(source: &str) -> rune::Runtime<Page> { show_images_at(source, 2.0) }

    fn show_images_at(source: &str, scale: f32) -> rune::Runtime<Page> {
        let page = Page { ix: Ix::default(), scrolls: Scrolls::default(), doc: MarkdownDocument::parse(source), enabled: true, opened: Vec::new() };
        let view = |s: &Page, cx: &mut rune::Cx<Page>| {
            let t = Theme::light();
            col().items_start().child(markdown_with_images(s, cx, &t, "doc", &s.doc, 296.0, s.enabled, &t.scrollbar.system_style(cx), |s: &mut Page, url: &str| s.opened.push(url.into()), &sized))
        };
        let mut rt = crate::ruwel::fonts::runtime(page, view, (320.0, 400.0), rune::Env::new(false, scale));
        for _ in 0..3 { rt.frame(0.0); }
        rt
    }

    /// A failed image is a link with its alternative text, or else with where the link goes: to the image,
    /// or where the link around it goes. Jewel's `rebuildWithFailedImagesAsLinks`.
    #[test]
    fn a_failed_image_is_a_link() {
        for (source, enabled, text, link, url) in [
            ("One ![a cat](bad \"Cat\") and **two ![](bad2)** end", true, "One \u{1F5BC}\u{A0}a cat and two \u{1F5BC}\u{A0}bad2 end", "doc_0.image_0", "bad"),
            ("One ![a cat](bad) and **two ![](bad2)** end", true, "One \u{1F5BC}\u{A0}a cat and two \u{1F5BC}\u{A0}bad2 end", "doc_0.image_1", "bad2"),
            ("![a cat](bad) then ![](40x20) and [a link](url)", true, "\u{1F5BC}\u{A0}a cat then and a link", "doc_0.link_0", "url"),
            ("[To ![](bad)](url)", true, "To \u{1F5BC}\u{A0}url", "doc_0.link_0", "url"),
            ("![a cat](bad)", false, "\u{1F5BC}\u{A0}a cat", "doc_0.image_0", ""),
        ] {
            let mut rt = show_images(source);
            rt.update(|s, _| s.enabled = enabled);
            for _ in 0..3 { rt.frame(0.1); }
            let label = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0")).unwrap().label.clone();
            assert_eq!(label.as_deref(), Some(text), "{source}");
            if let Some((x, y)) = rt.find(link) { rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.1); rt.pointer_up(x, y); rt.frame(0.1); }
            assert_eq!(rt.state.opened.concat(), url, "{source}");
        }
    }

    /// The emoji of a failed image has more above and below the baseline than the text around it, so its
    /// line is taller and its letters lower: Jewel's heights at 2x, and where the letters start.
    #[test]
    #[cfg(target_vendor = "apple")]
    fn a_failed_image_makes_its_line_taller() {
        for (source, height, down) in [("A ![](bad)", 17.0, 0.5), ("### A ![](bad)", 21.5, 1.0), ("A `b`", 16.0, 0.0), ("A b", 15.5, 0.0)] {
            let first_letter = |source: &str| {
                let mut rt = show_images(source);
                for _ in 0..3 { rt.frame(0.1); }
                let rect = rt.elements().iter().find(|e| e.key.as_deref() == Some("doc_0")).unwrap().rect;
                (rect[3], rt.instances.iter().find(|i| i.params[1] == rune::render::KIND_GLYPH).unwrap().rect[1] / 2.0 - rect[1])
            };
            let (h, y) = first_letter(source);
            assert_eq!((h, y - first_letter(if source.starts_with('#') { "### A" } else { "A" }).1), (height, down), "{source}");
        }
    }

    /// A heading and a paragraph without any characters are as high as ones of a line, as in Jewel.
    #[test]
    fn an_empty_text_is_a_line_high() {
        let heights = |source: &str| {
            let rt = show(source, true);
            let height = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect[3];
            (height("doc_0"), height("doc_1"))
        };
        assert_eq!(heights("#\n\n[](u)"), heights("# A\n\n[A](u)"));
    }

    /// The lines of a paragraph with `align` are placed in the document's width, also when it wraps.
    #[test]
    fn aligned_lines_are_placed_in_the_documents_width() {
        let ends = |align: &str| {
            let words = "Words that go on a second line, as there is no more room for them on the first one";
            let rt = show_document(MarkdownDocument::parse_with(&format!("<p align=\"{align}\">{words}</p>"), &[MarkdownExtension::Html]), true);
            let glyphs = || rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).map(|i| (i.rect[0] / 2.0, (i.rect[0] + i.rect[2]) / 2.0));
            (glyphs().map(|g| g.0).fold(f32::MAX, f32::min), glyphs().map(|g| g.1).fold(0.0, f32::max))
        };
        let (left, right) = ends("center");
        assert!((left - (296.0 - right)).abs() < 2.0, "{left} before the lines and {} after them", 296.0 - right);
        assert!(ends("right").1 > 294.0, "the lines end at {}", ends("right").1);
    }

    /// The shorter line of a code block with `align` is placed under the longer one, as in Jewel.
    #[test]
    fn aligned_lines_of_code_are_placed_under_the_longest() {
        let ends = |align: &str| {
            let rt = show_document(MarkdownDocument::parse_with(&format!("<pre align=\"{align}\">MMMMMMMM\nMM</pre>"), &[MarkdownExtension::Html]), true);
            let glyphs: Vec<_> = crate::ruwel::layout_lint::window_instances(&rt).iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).map(|i| (i.rect[0] / 2.0, (i.rect[0] + i.rect[2]) / 2.0)).collect();
            assert_eq!(glyphs.len(), 10);
            [(glyphs[0].0, glyphs[7].1), (glyphs[8].0, glyphs[9].1)]
        };
        let [long, short] = ends("right");
        assert!((long.1 - short.1).abs() < 0.6, "right: the lines end at {} and {}", long.1, short.1);
        let [long, short] = ends("center");
        assert!((long.0 + long.1 - short.0 - short.1).abs() < 1.2, "center: {long:?} and {short:?}");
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
        let (1, Block::Paragraph(inlines)) = (document.blocks.len(), &*document.blocks[0]) else { panic!("{document:?}") };
        let style = InlineStyle::paragraph(&Theme::light(), Color::BLACK);
        let spans = spans(&style, 11.0, inlines, true);
        // Also with an image in it.
        for boxes in [&[][..], &[(2000, 30.0)]] {
            let fastest = (0..3).map(|_| {
                let start = std::time::Instant::now();
                let lines = Lines::new(&inlines.text, &spans, boxes, style.text.to_rune(), 296.0);
                assert_eq!(lines.drawn(0..inlines.text.len()).len(), lines.count());
                start.elapsed()
            }).min().unwrap();
            assert!(fastest.as_millis() < 50, "{boxes:?}: {fastest:?}");
        }
    }

    /// With images, each word and each image is on the line that Rune draws it on: as many lines as the
    /// text up to there takes. The text has long words that break inside, line breaks and code.
    #[test]
    fn a_text_with_images_has_the_lines_that_rune_draws() {
        let style = InlineStyle::paragraph(&Theme::light(), Color::BLACK);
        let mut seed = 7u32;
        let mut random = |n: usize| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345); (seed >> 16) as usize % n };
        for _ in 0..200 {
            let words = ["a", "word", "well-known", "`code`", "https://example.com/a/long/address/that-breaks", "Donaudampfschifffahrtsgesellschaft", "end.\\\nNext"];
            let source = (0..3 + random(12)).map(|_| words[random(words.len())]).collect::<Vec<_>>().join(" ");
            let document = MarkdownDocument::parse(&source);
            let (1, Block::Paragraph(inlines)) = (document.blocks.len(), &*document.blocks[0]) else { panic!("{document:?}") };
            let text = inlines.text.as_str();
            let mut boxes: Vec<(usize, f32)> = (0..1 + random(3)).map(|_| (random(text.len() + 1), [8.0, 60.0, 150.0, 200.0][random(4)])).collect();
            boxes.iter_mut().for_each(|b| b.0 = text[..b.0].rfind([' ', '\n']).map_or(0, |i| i + 1));
            boxes.sort_by_key(|b| b.0);
            let spans = spans(&style, 11.0, inlines, true);
            let lines = Lines::new(text, &spans, &boxes, style.text.to_rune(), 200.0);
            // An image at the end changes no line before it, also not the ones that start inside a word.
            let (plain, last) = (Lines::new(text, &spans, &[], style.text.to_rune(), 200.0), Lines::new(text, &spans, &[(text.len(), 8.0)], style.text.to_rune(), 200.0));
            assert_eq!(last.starts[..plain.starts.len()], plain.starts, "{text:?}");
            let drawn = |to: usize, boxed: usize| {
                let spans: Vec<Span> = spans.iter().filter(|s| (s.start as usize) < to).map(|s| Span { end: s.end.min(to as u32), ..s.clone() }).collect();
                let boxes: Vec<_> = boxes[..boxed].iter().map(|&(at, w)| (at, rune::InlineBox::new(w, 1.0))).collect();
                (rune::text::measure_inline_with(&text[..to], &spans, &boxes, rune::TextStyle { line_height: 100.0, ..style.text.to_rune() }, Some(200.0), rune::text::RichLayoutOptions::new().wrap_anywhere()).1 / 100.0).round() as usize
            };
            assert_eq!(lines.count(), drawn(text.len(), boxes.len()), "{text:?} {boxes:?} {:?}", lines.starts);
            for (n, b) in boxes.iter().enumerate() { assert_eq!(lines.boxes[n] + 1, drawn(b.0, n + 1), "box {n} of {text:?} {boxes:?} {:?}", lines.starts) }
            for (at, word) in text.split([' ', '\n']).map(|w| (w.as_ptr() as usize - text.as_ptr() as usize, w)).filter(|(_, w)| !w.is_empty()) {
                let end = at + word.len();
                let boxed = boxes.partition_point(|b| b.0 <= at);
                assert_eq!(lines.line(end - 1) + 1, drawn(end, boxed), "{word:?} at {at} of {text:?} {boxes:?} {:?}", lines.starts);
            }
        }
    }

    /// Code draws JetBrains Mono's ligatures (#789), in a paragraph and in a block: `->` is one wide
    /// glyph after an empty one, so it draws as many glyphs as a single character.
    #[test]
    fn code_draws_ligatures() {
        let glyphs = |source| crate::ruwel::layout_lint::window_instances(&show(source, true)).iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).count();
        assert_eq!(["`-`", "`->`", "    -", "    ->"].map(glyphs), [1, 1, 1, 1]);
    }

    /// Each line of code runs from left to right, as Jewel's does, also when it starts with Hebrew: the
    /// `y` at its end, the tallest glyph here, stays on the right.
    #[test]
    fn code_runs_from_left_to_right() {
        for source in ["    x\n    שלוםy", "    שלוםy\n    x"] {
            let rt = show(source, true);
            let glyphs: Vec<_> = crate::ruwel::layout_lint::window_instances(&rt).into_iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).map(|i| i.rect).collect();
            let y = glyphs.iter().max_by(|a, b| a[3].total_cmp(&b[3])).expect("the code is drawn");
            assert!(glyphs.iter().all(|g| g[0] <= y[0]), "{source:?} draws its last letter at {y:?}, left of another in {glyphs:?}");
        }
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
