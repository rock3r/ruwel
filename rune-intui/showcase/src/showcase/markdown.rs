//! The showcase's Markdown page (#422): documents with text, links, every heading level, lists,
//! quotes, code and a rule, code in colours, HTML and the source of an image, HTML that is read, images, images that load, struck text, alerts, tables, front matter, links made of addresses, a long document that builds only what is in view, an answer that streams in, and the text disabled.
use super::image_loading::gradient;
use crate::ruwel::image::{ComponentRegistry, DataSource, DefaultImageSourceResolver, FetchResult, Fetcher, FetcherFactory, ImageData, ImageLoader, LoadError, MarkdownImages, Options};
use crate::ruwel::code::{SimpleCodeHighlighter, SyntaxHighlightColors};
use crate::ruwel::scrollable_container::scrollbar_content_safe_padding;
use crate::ruwel::text_context_menu::HasTextMenu;
use crate::ruwel::{ButtonKind, HasScrolls, LazyMarkdownContents, MarkdownContents, MarkdownDocument, MarkdownExtension, MarkdownHighlighting, MarkdownImage, MarkdownImageContent, MarkdownPanes, ScrollKeys, Theme, bottom_following_container, button, group_header, lazy_markdown, lazy_markdown_with_menu, markdown, markdown_with, markdown_with_images, markdown_with_menu, sync_markdown_scrolling, vertically_scrollable_container};
use crate::ruwel::text_field::TextArea;
use rune::{Cx, El, ImageCache, TextEdit, Tx, Waker, col, el, row, text};
use std::sync::Arc;
use std::time::Duration;

const TEXT: &str = "Markdown draws *emphasis*, **strong text** and `inline code` in a paragraph, and wraps \
    at the document's width.\n\n\
    A link goes to [the project's page](https://github.com/rock3r/ruwel) or to [**its** issues](https://github.com/rock3r/ruwel/issues). \
    Tab reaches it and Enter opens it.\n\n\
    A line can end  \nwhere the source says so.";
const HEADINGS: &str = "# Release notes\n\n## The `markdown` module\n\n### New in this version\n\n#### Fixed\n\n##### Known issues\n\n###### Written for the showcase";
const LISTS: &str = "1. Numbers on the first level\n   1. Numerals on the second\n      1. Letters on the third\n2. And back\n\n\
    - A bullet\n  - A hollow one\n    - A square\n\n\
    * Items with a blank line between them\n\n* are further apart";
const QUOTES: &str = "> A quote can hold [links](https://github.com/rock3r/ruwel), lists and other quotes.\n>\n> - Like this item\n>\n> > or this quote";
const CODE: &str = "```rust\nlet document = MarkdownDocument::parse(source);\nlet bar = theme.scrollbar.system_style(cx); // a line wider than the document scrolls sideways\n```\n\n---\n\n    Indented code looks the same";
const COLORED: &str = "```kotlin\n// The colours of IntelliJ's own editor\nfun greet(name: String?): Int {\n    val times = if (name != null) 2 else 0\n    println(\"Hello, $name\")\n    return times\n}\n```\n\n```json\n{ \"width\": 420.0, \"wraps\": false }\n```";
const HTML: &str = "Press <kbd>Enter</kbd> to go on.\n\nAn image: ![a cat](cat.png \"Cat\").";
const EMBEDDED: &str = "<h3 align=\"center\">Ruwel</h3>\n<p align=\"center\">A page of a project, with <b>HTML</b> tags and <a href=\"https://github.com/rock3r/ruwel\">a link</a></p>\n\n\
    <ol>\n  <li>A list\n    <ul>\n      <li>and one in it</li>\n    </ul>\n  </li>\n  <li>with <code>code</code></li>\n</ol>\n\n\
    Press <kbd>Enter</kbd>: this tag means nothing.";
const SELECTABLE: &str = "### Before the release\n\nDrag across these blocks and **copy** them: the text goes to the clipboard *without its styles*. A right-click opens a menu with Copy.\n\n\
    1. Run `./gradlew test`\n2. Read [the checklist](https://github.com/rock3r/ruwel)\n\n> A click on a link still opens it.";
const IMAGES: &str = "The accent ![Accent colour](accent) and the panel ![Panel colour](panel) of this theme, and an image \
    wider than the text:\n\n![Accent colour](wide)\n\n\
    A click on this one opens a link: [![The project's page](accent)](https://github.com/rock3r/ruwel)";
const FAILED: &str = "An image with a text: ![The project's logo](logo.png), one without: ![](images/map.png), and one in a link: \
    [the ![build badge](badge.svg) of the project](https://github.com/rock3r/ruwel)";
const STRUCK: &str = "- ~~Write the parser~~\n- ~~Draw **every** block~~\n- Rest";
const ALERTS: &str = "> [!NOTE]\n> Something to know, with a [link](https://github.com/rock3r/ruwel).\n\n> [!TIP]\n> Something that helps.\n\n\
    > [!IMPORTANT]\n> Something that must not be missed.\n\n> [!WARNING]\n> Something that can go wrong.\n\n> [!CAUTION]\n> Something that can't be undone.";
const TABLES: &str = "| Shortcut | What it does | |\n|:--|:--|--:|\n| `Cmd+C` | Copies the **selected** cells | 1 |\n| `Cmd+A` | Selects the whole document | 2 |\n\
    | `Tab` | Goes to the next [link](https://github.com/rock3r/ruwel) | 3 |";
const FRONT_MATTER: &str = "---\ntitle: Release notes\ntags: [parser, layout]\nsummary: >\n  What is new in this version,\n  and what to change in an app\n---\n\nThe document starts here.";
const AUTOLINKS: &str = "Read https://example.com/guide, or write to me@example.com.";
/// The document whose images load: the second one is the button's.
const LOADING: [&str; 2] = [
    "This image takes two seconds: ![Slow](demo://blue \"A blue gradient\"){width=128 height=128}\n\nThis one fails: ![a broken image](demo://broken)",
    "This image takes two seconds: ![Slow](demo://orange \"An orange gradient\"){width=128 height=128}\n\nThis one fails: ![a broken image](demo://broken)",
];
/// The parts of the long document, each a heading, two paragraphs, a list and code.
const PARTS: usize = 1000;
/// The documents' width, in points.
const WIDTH: f32 = 420.0;

/// Draws the images of the document that loads, after a wait, so the page needs no network.
struct Demo(Arc<ImageCache>);
struct DemoLoad { images: Arc<ImageCache>, name: String, options: Options }

impl FetcherFactory for Demo {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        Some(Box::new(DemoLoad { images: self.0.clone(), name: url.strip_prefix("demo://")?.to_owned(), options: options.clone() }))
    }
}

impl Fetcher for DemoLoad {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let broken = self.name == "broken";
        for _ in 0..if broken { 50 } else { 200 } {
            if self.options.cancel.is_cancelled() { return Err(LoadError::Cancelled) }
            rune::task::sleep(Duration::from_millis(10));
        }
        if broken { return Err(LoadError::Fetch("the demo's failing image".into())) }
        let colour = if self.name == "orange" { [0xE0, 0x8A, 0x3C] } else { [0x35, 0x74, 0xF0] };
        Ok(Some(FetchResult::Image { image: self.images.rgba(128, 128, gradient(128, colour)), is_sampled: false, data_source: DataSource::Network }))
    }
}

/// The answer that streams in, a few words at a time.
const ANSWER: &str = "## Why the list stutters\n\nThe list builds **every row** on each frame, also those that are *not in view*. With 5,000 rows that takes longer than a frame.\n\n\
    1. Build only the rows in view, with `lazy_column`\n2. Give each row a key, so that it keeps its state\n3. Measure again\n\n\
    ```rust\nlazy_column(cx, \"rows\", rows.len(), move |i| {\n    row(&rows[i])\n})\n```\n\n\
    > The scrollbar needs the height of all rows. A guess is enough until they are measured.\n\n\
    With that, only about *twenty rows* are built. The [guide to lazy lists](https://github.com/rock3r/ruwel) has more.\n";
/// How long the next words of the answer take, in seconds.
const NEXT_WORDS: f64 = 0.06;

/// An answer that streams in. It starts as a finished one.
struct Answer { document: MarkdownDocument, sent: usize, next: Option<f64> }

impl Answer {
    fn start(&mut self) { *self = Answer { document: MarkdownDocument::default(), sent: 0, next: Some(0.0) } }

    /// Adds the next words when it is time for them, and says when that is again. True when it did.
    fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let Some(next) = self.next else { return false };
        let due = clock >= next;
        if due {
            let rest = &ANSWER[self.sent..];
            let words = rest.split_inclusive(' ').take(2).map(str::len).sum::<usize>();
            self.document.append(&rest[..words]);
            self.sent += words;
            self.next = (self.sent < ANSWER.len()).then_some(clock + NEXT_WORDS);
            if self.next.is_none() { self.document.finish() }
        }
        if let Some(at) = self.next { tx.wake_at(at) }
        due
    }
}

/// The page's documents, parsed once, the images of the one that loads, and the last link that a click or
/// Enter opened.
pub struct MarkdownPage {
    text: MarkdownDocument, headings: MarkdownDocument, lists: MarkdownDocument, quotes: MarkdownDocument, code: MarkdownDocument, html: MarkdownDocument, embedded: MarkdownDocument, selectable: MarkdownDocument, long: MarkdownDocument,
    images: MarkdownDocument, struck: MarkdownDocument, alerts: MarkdownDocument, tables: MarkdownDocument, front_matter: MarkdownDocument, autolinks: MarkdownDocument, opened: Option<String>,
    failed: MarkdownDocument, loading: MarkdownDocument,
    /// A source that can be edited, and its preview.
    source_text: TextEdit, preview: MarkdownDocument,
    answer: Answer,
    loads: MarkdownImages,
    colored: MarkdownDocument,
    /// Its colours, and whether they are the dark theme's. Without them until the page shows.
    colors: MarkdownHighlighting, dark: Option<bool>,
    /// The document that loads, an index into [`LOADING`]. `None` until the page shows.
    source: Option<usize>,
    /// The images' and the colours' revisions at the last poll.
    seen: (u64, u64),
}

impl Default for MarkdownPage {
    fn default() -> Self {
        let [text, headings, lists, quotes, code, html, images, failed, loading] = [TEXT, HEADINGS, LISTS, QUOTES, CODE, HTML, IMAGES, FAILED, LOADING[0]].map(MarkdownDocument::parse);
        let struck = MarkdownDocument::parse_with(STRUCK, &[MarkdownExtension::Strikethrough]);
        let alerts = MarkdownDocument::parse_with(ALERTS, &[MarkdownExtension::Alerts]);
        let embedded = MarkdownDocument::parse_with(EMBEDDED, &[MarkdownExtension::Html]);
        let tables = MarkdownDocument::parse_with(TABLES, &[MarkdownExtension::Tables]);
        let front_matter = MarkdownDocument::parse_with(FRONT_MATTER, &[MarkdownExtension::FrontMatter]);
        let autolinks = MarkdownDocument::parse_with(AUTOLINKS, &[MarkdownExtension::Autolinks]);
        // Without a memory cache, so that the buttons show the load each time.
        let demo = Demo(Arc::new(ImageCache::new(Arc::new(|| {}))));
        let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(demo)).no_memory_cache().build();
        let loads = MarkdownImages::new(&loader, DefaultImageSourceResolver::default());
        let part = |n| format!("## Part {n}\n\nOnly the blocks in view are built, so this document opens and scrolls as fast as a short one.\n\nA selection can start in one part and end in *another*, far below.\n\n1. Drag\n2. Scroll\n\n```\nlet part = {n};\n```\n\n");
        let long = MarkdownDocument::parse(&(1..=PARTS).map(part).collect::<String>());
        let part = |n| format!("## Part {n}\n\nScroll the source or the preview, and the other one follows. A line of the source that wraps counts with all of its height.\n\n- Type here\n- See it there\n\n```\nlet part = {n};\n```\n\n");
        let source_text = (1..=40).map(part).collect::<String>();
        let preview = MarkdownDocument::parse(&source_text);
        MarkdownPage { answer: Answer { document: MarkdownDocument::parse(ANSWER), sent: ANSWER.len(), next: None }, source_text: TextEdit::new(source_text), preview, text, headings, lists, quotes, code, html, embedded, selectable: MarkdownDocument::parse(SELECTABLE), long, images, struck, alerts, tables, front_matter, autolinks, opened: None, failed, loading, loads, source: None, seen: (0, 0),
                       colored: MarkdownDocument::parse(COLORED), colors: MarkdownHighlighting::new(highlighter(false)), dark: None }
    }
}

fn highlighter(dark: bool) -> SimpleCodeHighlighter {
    SimpleCodeHighlighter::new(if dark { SyntaxHighlightColors::dark() } else { SyntaxHighlightColors::light() })
}

impl MarkdownPage {
    pub fn set_waker(&mut self, waker: Waker) {
        self.colors.set_waker(waker.clone());
        self.loads.set_waker(waker);
    }

    /// The poll hook: starts the loads when the page first shows, asks for the colours of the theme, and is
    /// true when an image, the code or the answer changed.
    pub fn poll(&mut self, dark: bool, clock: f64, tx: &mut Tx) -> bool {
        if self.source.is_none() { self.load(0) }
        if self.dark.replace(dark) != Some(dark) {
            self.colors.set_highlighter(highlighter(dark));
            self.colors.set(&self.colored);
        }
        let revision = (self.loads.revision(), self.colors.revision());
        self.answer.poll(clock, tx) | (std::mem::replace(&mut self.seen, revision) != revision)
    }

    fn load(&mut self, source: usize) {
        self.source = Some(source);
        self.loading = MarkdownDocument::parse(LOADING[source]);
        self.loads.set(self.loading.image_sources());
    }

    /// Loads the images as if they were new.
    fn load_again(&mut self) {
        self.loads.set([]);
        self.load(self.source.unwrap_or(0));
    }
}

/// The page, for an app state `S` that holds it where `page` finds it.
pub fn page<S: HasTextMenu + HasScrolls>(s: &S, cx: &Cx<S>, state: &MarkdownPage, t: &Theme, page: impl Fn(&mut S) -> &mut MarkdownPage + Copy + 'static) -> El {
    let caption = |words: String| text(words).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info);
    let open = move |s: &mut S, url: &str| page(s).opened = Some(url.to_owned());
    let bar = &t.scrollbar.system_style(cx);
    let scale = cx.env().scale;
    let act = |key: &'static str, label: &'static str, act: fn(&mut MarkdownPage)| button(s, t, key, label, ButtonKind::Outlined, true, move |s: &mut S| act(page(s)));
    let long_keys = ScrollKeys { container: "md_long_view".into(), content: "md_long_content".into(), scrollbar: "md_long_scrollbar".into() };
    let long = LazyMarkdownContents { selectable: true, copy_as_markdown: true, ..Default::default() };
    let long = lazy_markdown_with_menu(s, cx, t, "md_long", &state.long, WIDTH - scrollbar_content_safe_padding(bar) - 16.0, true, bar, open, long);
    let half = (WIDTH - 8.0) / 2.0;
    let keys = |container: &'static str, content: &'static str, scrollbar: &'static str| ScrollKeys { container: container.into(), content: content.into(), scrollbar: scrollbar.into() };
    let (source_keys, preview_keys) = (keys("md_source", "md_source_content", "md_source_scrollbar"), keys("md_preview_view", "md_preview_content", "md_preview_scrollbar"));
    sync_markdown_scrolling(s, cx, t, MarkdownPanes { editor: &source_keys, text: &state.source_text.text, preview: &preview_keys, key: "md_preview", document: &state.preview });
    let source = TextArea::new(source_keys).placeholder("Markdown")
        .on_edit(move |s: &mut S| &mut page(s).source_text)
        .on_change(move |s: &mut S, text, _| page(s).preview.edit(text))
        .view(s, cx, t, &state.source_text);
    let preview = lazy_markdown(cx, t, "md_preview", &state.preview, half - scrollbar_content_safe_padding(bar) - 16.0, true, bar, open, LazyMarkdownContents::default());
    let answer_keys = keys("md_answer_view", "md_answer_content", "md_answer_scrollbar");
    let answer = lazy_markdown(cx, t, "md_answer", &state.answer.document, WIDTH - scrollbar_content_safe_padding(bar) - 16.0, true, bar, open, LazyMarkdownContents { fade_in: true, ..Default::default() });
    col().gap(12.0).items_start()
        .child(group_header(t, "Markdown text", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_text", &state.text, WIDTH, true, bar, open))
        .child(caption(state.opened.as_ref().map_or("The app decides what a link opens".into(), |url| format!("Opened {url}"))))
        .child(group_header(t, "Disabled Markdown text", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_disabled", &state.text, WIDTH, false, bar, open))
        .child(group_header(t, "Markdown headings", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_headings", &state.headings, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown lists", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_lists", &state.lists, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown quotes", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_quotes", &state.quotes, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown code", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_code", &state.code, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown: highlighted code", true, None, None).w(WIDTH))
        .child(markdown_with(s, cx, t, "md_colored", &state.colored, WIDTH, true, bar, open, MarkdownContents { code: &|code| state.colors.content(code), ..Default::default() }))
        .child(group_header(t, "Markdown selection", true, None, None).w(WIDTH))
        .child(markdown_with_menu(s, cx, t, "md_selectable", &state.selectable, WIDTH, true, bar, open, MarkdownContents { selectable: true, copy_as_markdown: true, ..Default::default() }))
        .child(group_header(t, "Markdown: lazy documents", true, None, None).w(WIDTH))
        .child(vertically_scrollable_container(s, cx, t, scale, long_keys, bar, long).w(WIDTH).h(240.0))
        .child(caption(format!("{PARTS} parts, and only those in view are built")))
        .child(group_header(t, "Markdown: editor preview", true, None, None).w(WIDTH))
        .child(row().gap(8.0)
            .child(source.w(half).min_w(half).h(240.0))
            .child(vertically_scrollable_container(s, cx, t, scale, preview_keys, bar, preview).w(half).h(240.0)))
        .child(caption("The preview takes over each edit, and the two scroll together".into()))
        .child(group_header(t, "Markdown: streaming text", true, None, None).w(WIDTH))
        .child(bottom_following_container(s, cx, t, scale, answer_keys, bar, answer).w(WIDTH).h(240.0))
        .child(act("md_stream", "Stream the answer", |p| p.answer.start()))
        .child(caption("The view stays at the bottom while text arrives, until you scroll up".into()))
        .child(group_header(t, "Markdown HTML and images", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_html", &state.html, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown: embedded HTML", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_embedded", &state.embedded, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown images", true, None, None).w(WIDTH))
        .child(markdown_with_images(s, cx, t, "md_images", &state.images, WIDTH, true, bar, open, &|image| swatch(t, image)))
        .child(group_header(t, "Markdown: loading images", true, None, None).w(WIDTH))
        .child(markdown_with_images(s, cx, t, "md_loading", &state.loading, WIDTH, true, bar, open, &|image| state.loads.content(image, scale)))
        .child(row().gap(8.0)
            .child(act("md_load_again", "Load again", MarkdownPage::load_again))
            .child(act("md_change_source", "Change the source", |p| p.load(1 - p.source.unwrap_or(0)))))
        .child(caption("The old image stays until the new one has loaded".into()))
        .child(group_header(t, "Markdown: failed images", true, None, None).w(WIDTH))
        .child(markdown_with_images(s, cx, t, "md_failed", &state.failed, WIDTH, true, bar, open, &|_| Some(MarkdownImageContent::failed())))
        .child(group_header(t, "Markdown strikethrough", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_struck", &state.struck, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown alerts", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_alerts", &state.alerts, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown tables", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_tables", &state.tables, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown front matter", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_front_matter", &state.front_matter, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown autolinks", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_autolinks", &state.autolinks, WIDTH, true, bar, open))
}

/// The page's images: swatches of the theme's colours, one of them 600 points wide.
fn swatch(t: &Theme, image: MarkdownImage) -> Option<MarkdownImageContent> {
    let (color, size) = match image.url {
        "accent" => (t.global_colors.outlines.focused, (32.0, 20.0)),
        "panel" => (t.global_colors.panel_background, (32.0, 20.0)),
        "wide" => (t.global_colors.outlines.focused, (600.0, 60.0)),
        _ => return None,
    };
    Some(MarkdownImageContent::new(size, el().fill(color).radius(3.0).border(1.0, t.global_colors.borders.normal)))
}
