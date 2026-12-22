//! The showcase's Markdown page (#422): a document with text, links and every heading level, and the
//! same text disabled.
use crate::ruwel::{HasIx, MarkdownDocument, Theme, group_header, markdown};
use rune::{El, col, text};

const TEXT: &str = "Markdown draws *emphasis*, **strong text** and `inline code` in a paragraph, and wraps \
    at the document's width.\n\n\
    A link goes to [the project's page](https://github.com/rock3r/ruwel) or to [**its** issues](https://github.com/rock3r/ruwel/issues). \
    Tab reaches it and Enter opens it.\n\n\
    A line can end  \nwhere the source says so.";
const HEADINGS: &str = "# Release notes\n\n## The `markdown` module\n\n### New in this version\n\n#### Fixed\n\n##### Known issues\n\n###### Written for the showcase";
/// The documents' width, in points.
const WIDTH: f32 = 420.0;

/// The page's documents, parsed once, and the last link that a click or Enter opened.
pub struct MarkdownPage { text: MarkdownDocument, headings: MarkdownDocument, opened: Option<String> }

impl Default for MarkdownPage {
    fn default() -> Self { MarkdownPage { text: MarkdownDocument::parse(TEXT), headings: MarkdownDocument::parse(HEADINGS), opened: None } }
}

/// The page, for an app state `S` that holds it where `page` finds it.
pub fn page<S: HasIx + 'static>(state: &MarkdownPage, t: &Theme, scale: f32, page: impl Fn(&mut S) -> &mut MarkdownPage + Copy + 'static) -> El {
    let caption = |words: String| text(words).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info);
    let open = move |s: &mut S, url: &str| page(s).opened = Some(url.to_owned());
    col().gap(12.0).items_start()
        .child(group_header(t, "Markdown text", true, None, None).w(WIDTH))
        .child(markdown(t, scale, "md_text", &state.text, WIDTH, true, open))
        .child(caption(state.opened.as_ref().map_or("The app decides what a link opens".into(), |url| format!("Opened {url}"))))
        .child(group_header(t, "Disabled Markdown text", true, None, None).w(WIDTH))
        .child(markdown(t, scale, "md_disabled", &state.text, WIDTH, false, open))
        .child(group_header(t, "Markdown headings", true, None, None).w(WIDTH))
        .child(markdown(t, scale, "md_headings", &state.headings, WIDTH, true, open))
}
