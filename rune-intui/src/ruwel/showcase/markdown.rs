//! The showcase's Markdown page (#422): documents with text, links, every heading level, lists,
//! quotes, code and a rule, HTML and the source of an image, images, struck text, links made of addresses, and the text disabled.
use crate::ruwel::{HasIx, HasScrolls, MarkdownDocument, MarkdownExtension, MarkdownImage, MarkdownImageContent, Theme, group_header, markdown, markdown_with_images};
use rune::{Cx, El, col, el, text};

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
const HTML: &str = "Press <kbd>Enter</kbd> to go on.\n\nAn image: ![a cat](cat.png \"Cat\").";
const IMAGES: &str = "The accent ![Accent colour](accent) and the panel ![Panel colour](panel) of this theme, and an image \
    wider than the text:\n\n![Accent colour](wide)\n\n\
    A click on this one opens a link: [![The project's page](accent)](https://github.com/rock3r/ruwel)";
const STRUCK: &str = "- ~~Write the parser~~\n- ~~Draw **every** block~~\n- Rest";
const AUTOLINKS: &str = "Read https://example.com/guide, or write to me@example.com.";
/// The documents' width, in points.
const WIDTH: f32 = 420.0;

/// The page's documents, parsed once, and the last link that a click or Enter opened.
pub struct MarkdownPage { text: MarkdownDocument, headings: MarkdownDocument, lists: MarkdownDocument, quotes: MarkdownDocument, code: MarkdownDocument, html: MarkdownDocument, images: MarkdownDocument, struck: MarkdownDocument, autolinks: MarkdownDocument, opened: Option<String> }

impl Default for MarkdownPage {
    fn default() -> Self {
        let [text, headings, lists, quotes, code, html, images] = [TEXT, HEADINGS, LISTS, QUOTES, CODE, HTML, IMAGES].map(MarkdownDocument::parse);
        let struck = MarkdownDocument::parse_with(STRUCK, &[MarkdownExtension::Strikethrough]);
        let autolinks = MarkdownDocument::parse_with(AUTOLINKS, &[MarkdownExtension::Autolinks]);
        MarkdownPage { text, headings, lists, quotes, code, html, images, struck, autolinks, opened: None }
    }
}

/// The page, for an app state `S` that holds it where `page` finds it.
pub fn page<S: HasIx + HasScrolls>(s: &S, cx: &Cx<S>, state: &MarkdownPage, t: &Theme, page: impl Fn(&mut S) -> &mut MarkdownPage + Copy + 'static) -> El {
    let caption = |words: String| text(words).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info);
    let open = move |s: &mut S, url: &str| page(s).opened = Some(url.to_owned());
    let bar = &t.scrollbar.system_style(cx);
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
        .child(group_header(t, "Markdown HTML and images", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_html", &state.html, WIDTH, true, bar, open))
        .child(group_header(t, "Markdown images", true, None, None).w(WIDTH))
        .child(markdown_with_images(s, cx, t, "md_images", &state.images, WIDTH, true, bar, open, &|image| swatch(t, image)))
        .child(group_header(t, "Markdown strikethrough", true, None, None).w(WIDTH))
        .child(markdown(s, cx, t, "md_struck", &state.struck, WIDTH, true, bar, open))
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
    Some(MarkdownImageContent { size, content: el().fill(color).radius(3.0).border(1.0, t.global_colors.borders.normal) })
}
