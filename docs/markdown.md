# Markdown

`ruwel::markdown` is Jewel's `Markdown` with the Int UI standalone styling: a component that draws a
Markdown document in the theme's fonts and colours. It draws paragraphs, headings, lists, quotes, code
blocks and rules, with emphasis, strong text, inline code, links and line breaks.

It draws images that the app gives it or that [it loads](#markdown-loading-images), and code in [the colours of its language](#markdown-highlighted-code).

## Using it

Parse the source once, when it changes, and keep the document in the app's state:

```rust
struct App { ix: Ix, scrolls: Scrolls, notes: MarkdownDocument, /* ... */ } // HasIx and HasScrolls

let app = App { notes: MarkdownDocument::parse("Read [the guide](https://example.com)."), /* ... */ };

// In the view:
let bar = t.scrollbar.system_style(cx);
markdown(s, cx, t, "notes", &s.notes, 420.0, true, &bar, |s: &mut App, url| s.open(url))
```

- The width, 420 points here, is where the lines break. The document is always that wide.
- `true` is `enabled`. In a disabled document the links are plain text, as in Jewel.
- `bar` is the look of the scrollbar under a code block that is wider than the document. Jewel uses the
  system's, as here. The app's state keeps where each block is scrolled to (`HasScrolls`).
- The last argument gets the destination of a link that a click or Enter activates. Nothing opens by
  itself, so the app can refuse a destination it does not trust.

Block `i` has the key `notes_<i>`, and its link `n` has `notes_<i>.link_<n>`, both from 0. A block in a
quote adds its place in the quote, and one in a list adds its item's place and its own: the first
paragraph of the second item is `notes_<i>_1_0`, and the item's bullet or number is
`notes_<i>_1.marker`.

## Markdown text

![Two panes, light and dark, each with a paragraph that wraps, one with emphasis, strong text and inline code, one with two links, one with a line break, and a disabled paragraph](img/markdown-text.png)

A paragraph uses the theme's default text style, and paragraphs are 16 points apart. A line break in
the source is a space. Two spaces or a backslash before it start a new line. After two spaces, the next line
break of the paragraph starts a new line too if the text before it ends with strong text, code, a link or such, as in
Jewel ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).

- **Strong text** has weight 700. Markdown never makes text lighter than the block it is in.
- **Inline code** uses the editor's font at 0.85 of the text's size, on a grey background. The font's
  ligatures join in all code, so `->` shows as an arrow.
- **Links** have the theme's link colour, and an underline while the pointer is over them. Tab goes
  from link to link, a focused link has a background and an underline, and Enter opens it.

## Markdown headings

![Two panes, light and dark, with a heading of each level from one to six, the first two with a line under them](img/markdown-headings.png)

| Level | Size against the text | Below it |
| --- | --- | --- |
| 1 | 2 | a line, 10 points down |
| 2 | 1.5 | a line, 6 points down |
| 3 | 1.25 | |
| 4 | 1 | |
| 5 | 0.875 | |
| 6 | 0.85, in grey | |

Every heading has weight 600, a line height of 1.25 times its size, and 24 points above it and 16
below, on top of the space between blocks.

In the dark theme, the links and lines of headings have the light theme's colours, as in Jewel
([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).

## Markdown lists

![Two panes, light and dark, with a numbered list three levels deep, a numbered list with space between its items, a bulleted list three levels deep, a list numbered from nine, a list of headings with space between its items, and a list with space between its items because of a link definition](img/markdown-lists.png)

| In | Bullet | Number |
| --- | --- | --- |
| no other list | • | 1, 2, 3 |
| one item | ◦ | i, ii, iii |
| two items or more | ▪ | a, b, c |

A numbered list starts at the number its source starts at, and has the source's `.` or `)` after each
number. Items are 4 points apart in a tight list and 16 in a loose one. A list is loose when a blank
line comes before one of its items, or between two blocks of an item. As in Jewel, a blank line after a
heading in an item does not count, and neither does one in a code block. A number that is wider than its 16 points moves the text of its own item, as in Jewel.

Lists and quotes nest up to 32 deep. What is deeper is left out, so that a source made to nest thousands
of levels can't overflow the stack.

## Markdown quotes

![Two panes, light and dark, with a quote that has text, a list with another quote in it, a nested quote and two headings, then a paragraph after it](img/markdown-quotes.png)

A quote's text and headings are grey, and a line of 4 points goes down its left side. The line is 2 points
longer than the quote at each end, as Jewel draws it with square caps.

## Markdown code blocks and rules

![Two panes, light and dark, with a fenced code block, an indented one that is wider than the pane, a rule, a list item with code and a rule in it, a quote with code, and a disabled document](img/markdown-code.png)

A code block has the editor's font at its own size, on a background of its own, with 16 points around the
text. In the light theme that background is almost the panel's colour, as in Jewel. Fenced and indented code look the same, and the language after a fence is not shown. The code is
in the colour of the text around it, unless the app [highlights it](#markdown-highlighted-code). Its lines run from left to right, whatever they start with, and do not wrap. A block wider than the
document scrolls sideways with the wheel or its scrollbar. A disabled document's code is half
transparent.

A rule is a grey line 2 points thick.

## Markdown: highlighted code

![Two panes, light and dark, with Kotlin and JSON in colours, a block in an unknown language and an indented one without them, and Python in colours in a disabled document](img/markdown-highlighted-code.png)

`MarkdownHighlighting` finds the colours of a document's code on a worker thread, with one of the highlighters in
[code-highlighting.md](code-highlighting.md). Keep it next to the document:

```rust
use ruwel::code::{SimpleCodeHighlighter, SyntaxHighlightColors};
use ruwel::{MarkdownContents, MarkdownHighlighting, markdown_with};

let mut colors = MarkdownHighlighting::new(SimpleCodeHighlighter::new(SyntaxHighlightColors::light()));
colors.set_waker(waker);       // the window's, from `AppSpec::setup`
colors.set(&app.notes);        // each time the document changes

// In the view:
let contents = MarkdownContents { code: &|code| s.colors.content(code), ..Default::default() };
markdown_with(s, cx, t, "notes", &s.notes, 420.0, true, &bar, on_url_click, contents)
```

`MarkdownContents` also has `images`, which is the last argument of `markdown_with_images`.

- **Until the colours are there**, the code shows plain. When it changes, the part before the change keeps its
  colours until the new ones are there. A result for older code is dropped.
- **When the theme changes**, call `set_highlighter` with one that has the other theme's colours. The code keeps
  the old ones until then.
- **An app with a poll hook** compares `revision()` with the last one, to know that its view has to run.
- **Only code between fences** with a language after the first one has colours. Indented code has none, as in Jewel.
- **On the web** there are no threads, so the work runs between two events of the page.

## Markdown selection

![A light and a dark pane with the same document. In the light one, the text from the heading to the last paragraph is selected, with the numbers of a list, a quote and code](img/markdown-selection.png)

People can select a document's text and copy it when the app allows it:

```rust
let contents = MarkdownContents { selectable: true, ..Default::default() };
markdown_with(s, cx, t, "notes", &s.notes, 420.0, true, &bar, on_url_click, contents)
```

A drag selects across blocks, a double-click takes a word, without the space after it, and a triple-click a whole block. A click on a link still
opens it, and a drag that starts on a link only selects. Copying gives plain text and no HTML, with each block on a
line of its own, and also each bullet or number of a list, as in Jewel. A drawn image copies as its Markdown source,
such as `![A cat](cat.png)`. An image can't be selected by itself.

`markdown_with_menu` takes the same arguments and gives the document Jewel's menu too:

![The same document with a selection from its heading to its list, and the menu open over it at the pointer. The menu has one item, Copy, with its icon and the keys Command C](img/markdown-selection-menu.png)

A right-click opens it at the pointer. It has one item, Copy. A right-click on a word outside the selection selects the
word first. One on a link or beside the text clears the selection, and Copy is disabled, as in Jewel. The text stays
selected after Copy. The app keeps one menu for all its texts: it implements `HasTextMenu` and attaches
`text_context_menu` at the window root, as for [text fields](context-menus.md#text-fields).

With `copy_as_markdown: true` in the `MarkdownContents`, the menu also has Copy as Markdown. It is Ruwel's own: Jewel
copies only plain text, and so do Copy and Command C here.

![The same menu with a second item, Copy as Markdown](img/markdown-copy-as-markdown.png)

It copies the selection as Markdown with its headings, lists, quotes, code, styles, links and images:

- **From one block** it copies only the text with its styles, without the `#` of a heading or the fence of code.
- **Across blocks** each one keeps its marker, also when only a part of it is selected.
- **The Markdown is written from what the document shows**, not cut out of its source. It reads as the same text but can
  be spelled another way: `__a__` comes back as `**a**`, and interpreted HTML as Markdown.
- **What Markdown has no syntax for** goes, such as an alignment from HTML or a line break in its code, which becomes a
  space. So do the title of a link, spaces at the start of a line, more than one beside an image, and those around the
  title or the alternative text of an image or the language of code.
- **A few things can read differently** when the Markdown is opened again: bold and italic parts that touch each other
  or a word can have other styles, an HTML tag alone in its paragraph is left out as an HTML block, and three empty lists inside each
  other are a rule.

## Markdown: lazy documents

![A light and a dark pane, each with a part of a long document and a scrollbar at its side. In the light one, a heading and the paragraph under it are selected](img/markdown-lazy.png)

`markdown` builds all of its document each time the view runs. For a long one there is `lazy_markdown`, which builds
only the blocks near the view, as Jewel's `LazyMarkdown` does:

```rust
let document = lazy_markdown(cx, t, "manual", &s.manual, 420.0, true, &bar, on_url_click, LazyMarkdownContents::default());
vertically_scrollable_container(s, cx, t, scale, keys, &bar, document).h(300.0)
```

It goes in a container that scrolls up and down, with nothing else in it. `LazyMarkdownContents` has the options of
`MarkdownContents`. Its functions for images and code also take the app's state, as a block is built when it comes into
view, and are in an `Rc`. `lazy_markdown_with_menu` gives it the menu for selected text.

- **A selection** can start and end anywhere in the document, and copies all that is between its ends, also blocks that
  have never been in view. A failed image in such a block copies as its Markdown source, as the document doesn't know
  yet that it failed.
- **The scrollbar** goes by an estimate of each block's height from its text, until the block has been in view. After the
  width changes, it goes by the old heights at first and gets closer as the document scrolls. So give the document its
  real width from the start, and not 0.
- **When the width changes**, the first block in view stays where it is.

### A source that is edited

Beside an editor, the document can follow each key. `MarkdownDocument::edit` takes the whole new source and gives the
same document as parsing it, but it parses only the blocks around the edit, as Jewel's `MarkdownMode.EditorPreview`
does:

```rust
s.preview.edit(&s.editor_text);
```

- **The other blocks stay as they were**: their keys, their layout, and the blocks in view of a `lazy_markdown` stay where
  they are, also when the edit is above them. So a block's key has the place it had when it was first parsed, and a new
  block gets a number that none had before. `markdown` draws all of its blocks, so what is under an edit moves with it.
- **An edit of a link's definition** parses the whole source, as links anywhere can go to it. So does one in front matter.
- The extensions are the ones that the document was parsed with.

### A source that streams in

An answer that arrives in chunks is added at the end, without parsing it all again:

```rust
s.answer = MarkdownDocument::parse_with("", &extensions);
s.answer.append(&chunk); // for each chunk
s.answer.finish();       // after the last one
```

Jewel has no such mode, and only a document that an app appends to is different. A chunk can end anywhere, also in the
middle of a marker or a line break.

**Until `finish`, the end of the source shows as what it probably becomes**, so that markers don't show and then go away:

- Bold, italic, struck and code texts that are still open have their look from the first letter: `**bo` is **bo**. So
  does the text of a link, which goes nowhere until its address is there. An image comes with its whole source.
- What says nothing yet is left out until more comes: markers at the end, a line of only `-` or `12.`, a fence until its
  line ends, a line that can be a link's definition, a tag until its `>`, and the first row of a table until the next line.
- Code shows as it arrives. Only a line that can be its closing fence waits.

Some of this can't be known. A text with a single `*` before a word is in italics up to the end of its paragraph, until
the paragraph ends. A line with `===` or `---` under it is a paragraph until then, front matter shows as text until its
last line, and a `[text]` is a link once its definition comes. In a source whose lines end with only `\r`, text can show
late.

**`finish` gives the document of the whole source**, the one that `parse_with` gives, also when a `**` or a fence was never
closed. Without it, the end stays a guess. `edit` also takes its source as it is.

![An answer that arrives a few words at a time. The last words are lighter than the ones before them, and get their full colour while the next ones come](img/markdown-streaming.gif)

**New text can fade in**, word by word, with `fade_in` in `MarkdownContents` or `LazyMarkdownContents`:

```rust
let contents = LazyMarkdownContents { fade_in: s.answer_is_arriving, ..Default::default() };
```

This is Ruwel's own too, and off by default. Only what arrives fades, in code as well: what was there, and what scrolls into
view, shows at once, and all is where it would be without the fade. Words that are still fading when it is turned off go on
to their end, so it can go off with `finish`. When the end of the document changes a text that showed, such as one with a
`**` that was never closed, it shows at once. Only a line that becomes a heading, with `===` under it, fades in again.
Another document that takes the place of this one while it is on fades in as a whole. With the system's reduced motion
setting nothing fades.

**The view can stay at the bottom** while the document grows. `bottom_following_container` is a
`vertically_scrollable_container` that does, for `markdown` and `lazy_markdown` alike:

```rust
let answer = lazy_markdown(cx, t, "answer", &s.answer, width, true, bar, open, contents);
bottom_following_container(s, cx, t, scale, keys, bar, answer).w(480.0).h(240.0)
```

It opens at the bottom. When the user scrolls up, with the wheel or the scrollbar, it stays at the text they went to, and
follows again once they are back at the bottom. Jewel has no such container. The showcase's Markdown page streams an answer
into one.

## Markdown: editor preview

![A light and a dark pane, each with a text area over the preview of the Markdown in it. In the light one, both are scrolled to the end of the first part](img/markdown-editor-preview.png)

An editor and the preview of its Markdown can scroll together, as with Jewel's `ContinuousScrollingSynchronizer`. The
editor is a `TextArea`, and the preview a `lazy_markdown` in a `vertically_scrollable_container`. Call
`sync_markdown_scrolling` in the view, before the two are built:

```rust
sync_markdown_scrolling(s, cx, t, MarkdownPanes { editor: &editor_keys, text: &s.editor.text, preview: &preview_keys, key: "preview", document: &s.preview });
let editor = TextArea::new(editor_keys)
    .on_edit(|s: &mut App| &mut s.editor)
    .on_change(|s: &mut App, text, _| s.preview.edit(text))
    .view(s, cx, t, &s.editor);
let preview = lazy_markdown(cx, t, "preview", &s.preview, 420.0, true, &bar, on_url_click, LazyMarkdownContents::default());
let preview = vertically_scrollable_container(s, cx, t, scale, preview_keys, &bar, preview);
```

- **The pane that scrolls leads**, whether the user or the app scrolls it, and the other one goes to the same place in the
  document. A block's top is where its first line is, and in between the two go at their own speeds. A line that wraps
  counts with all of its height.
- **At the end of one pane**, the other one is at its end too.
- **Two blocks from one line**, as an HTML block can give, keep the editor at that line until the preview is through the
  first one. Jewel's editor goes [far away and back](JEWEL_FINDINGS.md#two-blocks-on-one-source-line-send-a-markdown-editor-far-away).
- **An edit** leaves the preview where it is. When it moves the lines, the editor goes to where the preview is.
- **A pane that is up to two device pixels off** stays where it is, as in Jewel.

Give the document to `sync_markdown_scrolling` with the text it was made from. If the preview is late, the panes can be
at different places until it has the new text.

## Markdown HTML and images

![Two panes, light and dark, with HTML tags in grey in a paragraph and in a heading, an image and a linked image shown as their Markdown source, a link with a tag in grey, and a disabled document](img/markdown-html.png)

HTML is not interpreted, as in Jewel by default. An HTML tag in a text shows as it is written, in grey
and in the editor's font, also in a link, and an HTML block is left out.

[An extension](#markdown-embedded-html) interprets a subset of it.

With `markdown`, an image shows as its Markdown source, as in Jewel without its image extension. In a link, the source is
the link's text. A size right after an image, such as `{width=100}`, does not show.

## Markdown: embedded HTML

![Two panes, light and dark, with centred paragraphs made of HTML, a heading with a line under it whose text stays at the start, a heading at the end of its line, a link, a list in a list and code, and an unknown tag in grey](img/markdown-embedded-html.png)

An extension that reads a subset of HTML, off unless the app asks for it. It is Jewel's `parseEmbeddedHtml = true`:

```rust
MarkdownDocument::parse_with("<p align=\"center\">Some <b>HTML</b></p>", &[MarkdownExtension::Html])
```

| | Tags |
| --- | --- |
| Blocks | `p`, `h1` to `h6`, `ul`, `ol`, `li`, `pre`, `code`, `img` |
| In a text | `a`, `b`, `strong`, `i`, `em`, `code`, `pre`, `br`, `img` |

- **`align`** on a block puts it at the `left`, in the `center` or at the `right`, and its lines too. The text of an
  `h1` or `h2` stays at the start, as in Jewel: the line under it makes the heading as wide as the document. No other
  attribute does anything, except a link's `href` and an image's `src`, `alt`, `title`, `width` and `height`.
- **An unknown tag** in a text shows as it is written, in grey. An unknown block, such as a `div`, is left out
  with all that is in it, and so is a `table` without the [tables extension](#markdown-tables). After a blank line
  Markdown goes on, so a paragraph between two such `div` tags shows.
- **Markdown in HTML counts**, also in a `p`: `<p>*text*</p>` is emphasised.
- **HTML with errors is read as a browser would**: tags that aren't closed, or overlap.

Ruwel reads HTML as Jewel does, with what Jewel loses: an image alone in a `p`, and an `li` that has an attribute
([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).

## Markdown images in a text

![Two panes, light and dark, with blue boxes as images: one between words, some scaled down to the pane's width, two in one paragraph, one smaller than its line, one in a link and one in a heading](img/markdown-images.png)

`markdown_with_images` is `markdown` with one more argument, which gives each image its size and its
content:

```rust
markdown_with_images(s, cx, t, "notes", &s.notes, 420.0, true, &bar, |s: &mut App, url| s.open(url), &|image: MarkdownImage| {
    let logo = s.pictures.get(image.url)?; // The app's own pictures. `None` shows the image's source.
    Some(MarkdownImageContent::new((64.0, 40.0), el().pixels(&logo.pixels)))
})
```

- An image is on the bottom of its line, and makes the line taller when it needs to.
- An image wider than the text can be is scaled down to that width, and keeps its proportions. A smaller
  one is never scaled up. Each image has its own scale.
- An image in a link opens it, and the link's text is underlined with the pointer on the image. Tab
  reaches a link that has only images, which shows the focus as an outline around the first.
- Image `n` of a block has the key `notes_<i>.image_<n>`, from 0. Its accessible name is its title or,
  without one, its alternative text.

## Markdown: loading images

![A document while its image loads, with a loading indicator, and then with the image, a gradient. Below it is the link in place of an image that failed](img/markdown-loading.png)

`MarkdownImages` loads a document's images, as Jewel's Coil extension does. It works on Ruwel's
[image loader](image-loading.md). Keep it in the app's state, next to the document, and give it the
document's sources each time the document changes:

```rust
use ruwel::image::{ComponentRegistry, DefaultImageSourceResolver, MarkdownImages, RuneDecoderFactory};

// Once, with the state. An app that has a loader shares that one.
let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(waker.clone())));
let loader = MarkdownImages::default_loader("com.example.notes")
    .components(ComponentRegistry::new().add_decoder_factory(decoder)).build();
let mut images = MarkdownImages::new(&loader, DefaultImageSourceResolver::with_root(folder, true));
images.set_waker(waker); // the one that `AppSpec::setup` gives

// When the document changes:
s.notes = MarkdownDocument::parse(&source);
s.images.set(s.notes.image_sources());

// In the view:
let scale = cx.env().scale;
markdown_with_images(s, cx, t, "notes", &s.notes, 420.0, true, &bar, |s: &mut App, url| s.open(url), &|image| s.images.content(image, scale))
```

An app with a poll hook also returns true there when `images.revision()` went up.

- **A new image loads at once.** Until it has loaded, a grey loading indicator shows, named "Image loading
  indicator". It is as large as the size in the text, or 1 point where the text gives none.
- **A changed source loads after 300 ms** without another change, so a URL that is being typed loads once. The
  old image stays until the new one has loaded, with no loading indicator.
- **A loaded image has its own size**, one device pixel for each of its pixels. The text can give another in pixels,
  as `![](cat.png){width=100 height=50}`. With both sides the image is stretched to them, and with one the other
  follows the image's proportions.
- **An image that fails goes**, also one that showed before, and [a link](#markdown-failed-images) takes its place.
  `images.retry()` loads the failed images again. They show as failed until they load.
- **An image keeps its state when an edit moves it.** `set` finds it by its source. A source that was not in the
  document is an edit of the image between the same neighbours, or else a new image.
- **The size** is the loaded image's, in pixels: an image 200 pixels wide is 100 points wide at 2x. The text can
  give another one right after the image, also in pixels: `![](cat.png){width=100 height=50}`. With only one of
  them, the other follows the image's proportions.

`MarkdownImages::default_loader` sets what Jewel's `withDefaultLoader` does: a memory cache of 20 MiB and a disk
cache in the app's cache folder. The [resolver](image-loading.md) turns a source into something to load, such as a
path relative to the document's folder.

## Markdown: failed images

![Two panes, light and dark, with a small framed picture and a link in place of each image: in a sentence, in emphasis and bold, in a link, in a heading, next to an image that shows, and in a disabled document](img/markdown-failed-images.png)

A link takes the place of an image that fails to load. It starts with a small framed picture, and its text is the
image's alternative text in the style of the text around it. A click opens the image's URL.

- Without an alternative text, the link shows its URL.
- In a link, it is a part of that link and opens the same place.
- The link has the key that the image had, `notes_<i>.image_<n>`.

An app that draws the images itself returns `MarkdownImageContent::failed()` for one that it can't show. With `None`
the image's source shows instead.

## Markdown strikethrough

![Two panes, light and dark, with struck words, a struck text that wraps, a struck link, a link with a struck word, a heading with a struck word, and a disabled document](img/markdown-strikethrough.png)

GitHub's strikethrough is an extension, off unless the app asks for it, as in Jewel:

```rust
MarkdownDocument::parse_with("~~Done~~", &[MarkdownExtension::Strikethrough])
```

One tilde or two on each side strike a text, and the styles in it stay. Without the extension the
tildes show.

## Markdown alerts

![Two panes, light and dark, with an alert of each kind: a note with code and a link, a tip with a list, an important one with a heading, a warning with a quote and a caution with code, then a quote that is no alert, and a disabled document](img/markdown-alerts.png)

GitHub's alerts are an extension, off unless the app asks for it, as in Jewel:

```rust
MarkdownDocument::parse_with("> [!NOTE]\n> Good to know.", &[MarkdownExtension::Alerts])
```

An alert is a quote whose first line has only its kind: `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or
`[!CAUTION]`, in capitals or not. It can hold any other block. As in Jewel, there must be a space after the first `>`,
and an alert with nothing in it isn't drawn. Without the extension it is a quote with the kind in its text.

The title is a text like the others: people can select it, and a copy has it on a line of its own. Copy as Markdown
gives the alert back with its kind. An app can [translate the titles](THEME.md#translating-the-components-texts).

## Markdown tables

![Two panes, light and dark, with a table with a column of each alignment, a table that is too wide and wraps its cells, a table in a quote, and a disabled document](img/markdown-tables.png)

GitHub's tables are an extension, off unless the app asks for it, as in Jewel:

```rust
MarkdownDocument::parse_with("| Name | Size |\n|:-----|-----:|\n| a.rs | 12   |", &[MarkdownExtension::Tables])
```

The line under the header has a `-` for each column, with a `:` on the side that its text goes to, or on both to centre
it. Without one, the header's text is centred and the other cells' starts at the left. A cell can hold styles, code,
links and images, and `\|` is a `|` in it. Each row gets as many cells as the header has.

A column is as wide as its widest cell. If the document has no room for that, all columns shrink by the same factor and
their texts wrap. The cell `c` of row `r` has the key `<block's key>_<r>_<c>`; row 0 is the header.

A cell is a text like the others: people can select it, and a copy has each cell on a line of its own. Copy as Markdown
gives a table back, whose header is the first row that is selected.

## Markdown front matter

![Two panes, light and dark, with a table of keys and values: a title, a list of tags, a key without a value, a list whose second item wraps, a text of two paragraphs, a text with an indented line and a URL, then a paragraph, and a disabled document](img/markdown-front-matter.png)

Front matter is YAML between two `---` at the start of a document. Reading it is an extension, off unless the app asks
for it, as in Jewel:

```rust
MarkdownDocument::parse_with("---\ntitle: Release notes\ntags: [parser, layout]\n---\n\nText", &[MarkdownExtension::FrontMatter])
```

It shows as a table with a key and its value in each row. As in Jewel, it reads only a part of YAML:

- `key: value`, where the value can be in quotes. Styles and links in a value show as they are written.
- A list, as `[one, two]` or with each item after a `-` on a line of its own.
- A text of several lines after `|`, or after `>` to join them.
- Comments on lines of their own.

A line that is none of these ends the front matter. Without a second `---` there is no table, and the lines read until
then don't show ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry). So use the extension for documents that can have
front matter, and not for any text.

The key in row `r` has the key `<block's key>_<r>_0`, and the value `<block's key>_<r>_1`. Copy as Markdown gives front
matter back, with the whole keys of the rows that are selected.

## Markdown autolinks

![Two panes, light and dark, with links made of a URL in a sentence, a URL in brackets, an email address, a bold URL and a URL that wraps, a domain and a URL in code that are no links, and a disabled document](img/markdown-autolinks.png)

An extension that makes links of the addresses in a text, off unless the app asks for it, as in Jewel:

```rust
MarkdownDocument::parse_with("See https://example.com.", &[MarkdownExtension::Autolinks])
```

A URL needs its scheme, so `www.example.com` stays text. An email address opens a `mailto:` URL. The
punctuation that ends a sentence stays out of the link, and so does a closing bracket that has no
opening one in the address. Addresses in code and in links stay as they are.
Ruwel finds the same addresses as Jewel: `autolink.rs` is a port of the library Jewel uses,
[autolink-java](https://github.com/robinst/autolink-java).

## Differences from Jewel

- **The background of inline code** is up to 3 device pixels shorter at the bottom than Jewel's at 2x. Skia
  makes it as tall as the line, and Rune as tall as the code's font.
- **A line after a line with code** can be drawn up to 2 device pixels higher than Jewel's, and at 1.25x also
  one after a line with an image. The paragraph has Jewel's height: Ruwel adds the pixels at the end, where
  Compose adds them in the lines before. A line with an image is where Jewel's is.
- **A focused or pressed link's background** follows the text's capital letters, as Rune draws it, and
  not the height of the line.
- **Tab reaches a link in a heading.** Jewel's skips it, so only the pointer can open it
  ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **The title of an alert** is in the theme's font. Jewel's is in the system's, San Francisco on macOS, and is up to
  1.5 points wider ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry). Its size and the place of what is under it are
  Jewel's.
- **An alert directly in an alert** is drawn in it. Jewel ends the outer one there
  ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **An edited document has the blocks of its new text.** In Jewel's editor preview, a new fence takes in only the next
  block, and a link keeps its old destination when its definition changes
  ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **A table and front matter have the roles of a table**, so a screen reader can tell its rows, columns and headers. In
  Jewel the cells are only texts.
- **A table made to fill the memory** isn't read in full. A row gets as many cells as the header, so a few kilobytes
  can ask for millions. Ruwel adds at most 262,144 empty cells to a document, and shows the rows after that as text.
  It leaves out an HTML table that needs more than 16,384.
- **A line that starts with a tab and a `>`** goes on with the quote or alert before it. For Jewel it is indented too far
  for that, so it is code or text.
- **A struck link keeps its line** under the pointer or with the focus, next to the underline. In Jewel's one
  line replaces the other ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **The underline of a link with an HTML tag** has the link's colour also under the tag, where Jewel's is
  grey. Rune draws a link's underline in one colour.
- **Highlighted code** can be half a point narrower than Jewel's at 2x, when its width comes to whole device
  pixels: a line of 50 characters is 390 points wide, and 390.5 in Jewel. Code that scrolls then ends one
  device pixel further to the right. Code with `align="right"` is that pixel further to the left.
- **The keyboard changes the selection.** Cmd+A selects the whole document, and Shift with an arrow key moves the
  selection's end. In Jewel only a pointer can select ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry). These are
  Rune's keys for any text that can be selected, and people who don't use a pointer need them
  ([#425](https://github.com/rock3r/ruwel/issues/425)).
- **A drag that starts on a link** selects text. In Jewel it selects nothing ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md),
  [#425](https://github.com/rock3r/ruwel/issues/425)).
- **Copying a part of a paragraph with a drawn image** gives the selected text. Jewel cuts it short
  ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **The highlight of a selection** fills the space between an item's number and its text, and goes half a character
  past the end of each line of code that isn't the last. In Jewel it covers only the text. In a heading and at the top
  of code it is one device pixel taller. A click anywhere in the window clears the selection; in Jewel only a click in
  the document does ([#425](https://github.com/rock3r/ruwel/issues/425)).
- **A right-click between a word and the punctuation after it** selects the word when it is on the half of either that
  touches the other. Jewel selects the one under the pointer, and so does Ruwel beside a link.
- **A drag that starts above the first text** selects nothing when an element behind the document takes presses. In
  Jewel it selects ([#425](https://github.com/rock3r/ruwel/issues/425)).
- **The wheel during a drag** moves the selection's end when the pointer moves next. In Jewel it does at once
  ([#425](https://github.com/rock3r/ruwel/issues/425)).
- **A drag of the scrollbar of a lazy document** can show another block than Jewel's on its way, as the two estimate the
  heights of blocks that haven't been in view by other rules. At the end of the track both are at the end.
- **The menu of selected text** is Jewel's only with `markdown_with_menu`. With `markdown_with` it is Rune's, which is
  the system's on macOS ([#425](https://github.com/rock3r/ruwel/issues/425)).
- **A tab at the end of a line** goes. Jewel keeps it before the space that the line break makes.
- **Badly broken HTML** can be read in another way than Jewel's: `</` without a name, `<!` that isn't closed, blocks
  directly in a `<table>`, which Jewel moves out of it, a table in a `<pre>` or a heading, and some formatting tags
  that overlap blocks.
- **An address in `<code>`** stays when both the HTML and the autolink extension are on. Jewel leaves it out.
- **A strike** sits up to about 0.3 device pixels lower at 2x. It has the font's place and thickness, as in
  Jewel, but Rune's baseline is that much lower.
- **A roman numeral** ends at 3999, and a larger number is decimal. Jewel writes an m for each thousand.
- **Code that changes shows at once**, with the colours of the part before the change. Jewel shows the old code until
  the new colours are there ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **A list with a quote in an item** can be loose in one and tight in the other, when blank lines follow
  each other around the end of the quote (#422). In the example below, Jewel's list is tight and Ruwel's
  is loose. The blank line in the quote ends its paragraph, so at the next one commonmark-java finds only
  the quote open, and does not count it. `blanks.rs` goes by the quote's last block, the paragraph. In
  200,000 generated documents 226 had a list that differed like this, all but one with a quote. Only some
  of them were looked at one by one, so there can be other causes.

  ```markdown
  - > a
    >

    b
  ```
- **Some rare sources** are read in another way, as the two use different parsers (#422). Of 20,000 documents put
  together at random, with many link definitions, 526 differed, all in one of these ways or as in the list above:
  - an empty item in the line after a link definition is the text `-` or `1.`. In Jewel it is an item;
  - a second definition on the same line, as in `[a]: /b [c]: /d`, makes the line a text. Jewel draws nothing;
  - a definition of a name that is already defined doesn't make its list loose;
  - in code between fences, a line of only spaces in a list's item can keep some of them, and blank lines at the end can
    be missing when there is no closing fence;
  - inline code that goes on in an indented line keeps the spaces at the start of that line.
- **A paragraph with images has its text as its name** in the accessibility tree. Jewel's name also has the
  source of each image, such as `![](cat.png)`, next to the image's own name
  ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **An image keeps its state when an edit moves it.** Jewel's goes by its place in the document, so after an insertion
  or a move it can show another image, or that one's failure, until its own has loaded
  ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md) has an entry).
- **The picture before a failed image's text** is upright in emphasis. Jewel's is slanted with
  the text.
- **A line with a failed image** has Jewel's height on macOS, where the picture makes it taller. On other systems it
  has the height of the text: Ruwel doesn't know the metrics of their emoji fonts. Any other emoji in a text also
  makes its line taller in Jewel, and not in Ruwel.
- **The loading indicator** can be up to half a device pixel to the side of Jewel's, which is on a whole one.
- **Images with the same source** load once when they load together. Jewel loads one for each.
- **A failed image in a link** is a part of that link. Jewel cuts the link in up to three, all to the same place,
  so Tab stops at each and the pointer shows only one at a time.
- **The focus of a link that has only images** is an outline around the first. Jewel's is a background behind them,
  which shows only in the space next to the image.
- **Tab goes to the links with text first** in a paragraph that also has links of only images, and then to
  those. Jewel's goes through them in the order of the source. Rune puts the links in a text before the elements
  inside it ([#820](https://github.com/rock3r/ruwel/issues/820)).
- **A link has the role link and its text as its name** in the accessibility tree. In Jewel's it has
  neither.

## Architecture

The code is in `rune-intui/src/ruwel/markdown/`:

- `parse.rs` turns a source into a `MarkdownDocument`: a list of blocks, each with its text and the
  ranges that are emphasised, strong, code or links. It reads the events of
  [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark), a CommonMark parser. Jewel uses
  commonmark-java.
- `html.rs` reads HTML into a tree, by the rules that [jsoup](https://jsoup.org) follows in Jewel, and `embedded.rs`
  makes blocks and styled text of that tree.
- `edit.rs` finds what an edit changed and parses that part again. It starts a block before the edit and stops after a
  block that is still what it was, or else reads on. Links there can go to definitions elsewhere, so those are read with it.
- `streaming.rs` adds text at the end, through `edit.rs`. Until the document is finished, it changes the end of the source
  that is parsed: it closes spans, and leaves out what says nothing yet. `Edited::arrived` has the source as it came.
- `scroll_sync.rs` finds the line that each block starts on, and where that line is in the editor from a layout of its
  text of its own. When a pane scrolls, it asks Rune which blocks are in view and moves the other pane, in the same or
  the next frame and without running the view. A pane that it moved says so a frame later, which must not move the first
  pane back: `Synced::asked` has which pane was asked, and when.
- `blanks.rs` tells which blank lines make a list loose, by commonmark-java's rules.
- `parse.rs` finds alerts by itself too. The parser's own option takes some that Jewel doesn't, such as `>[!NOTE]`, and
  reads the line after the kind as more of the same text. So `Reading::alerts` looks at the first line of each quote,
  puts spaces in place of the kind, and the source is parsed again.
- `tables.rs` finds tables by commonmark-java's rules, before the parser runs: the parser's own option reads other rows
  and cells. It leaves a short paragraph in a table's place, which `parse.rs` turns into the table.
- `front_matter.rs` reads front matter as Jewel's `FrontMatterBlockParser` does. It is a line reader and no YAML parser.
- `style.rs` has the values of Jewel's `IntUiMarkdownStyling.kt`, `IntUiGitHubAlertStyling.kt` and
  `IntUiGitHubTableStyling.kt`. The icons of alerts
  are in `alerts/`, as `markdown` takes no `Icons` from the app.
- `mod.rs` draws each block as one text with styled spans. It lays a text out once
  to find where its lines start: Compose makes some of the lines that hold code, or the picture of a failed image, taller
  (`wrapping::mixed_growth`), and draws no background or strike on a space that ends a line. An image is
  an inline box in that text, in the place of its source. `wrapping::bottom_boxes` works out how far
  Compose's lines and images are from Rune's.

`highlighting.rs` has `MarkdownHighlighting`, one `Latest` for each code block. A worker writes its result only if no
other work has started for the block since, and wakes the window. When the document changes, `carry_over.rs` finds
which block each one was before, for the images too.

`image/occurrences.rs` has `MarkdownImages`, one `ImageSlot` for each image of the document. A source that
changes waits in Rune's `Latest`, and then gets a new slot. What showed before stays next to it until that
slot has loaded or failed.

### Why Ruwel has its own renderer

Rune's `rune-kit` has a Markdown component, also on pulldown-cmark. Ruwel does not use it, because its
look can't be made Jewel's from outside:

- it lays lines out with Rune's line boxes, where Jewel's text needs Compose's (`wrapping.rs`, which
  trims the first and last lines and rounds each line to pixels);
- its links, code and headings have their own colours, paddings and states, which don't match the
  states of Jewel's `InlinesStyling`;
- it would bring the rest of `rune-kit` into every app that uses Ruwel.

Ruwel's own renderer is small, and it shares the parser. It does these things that `rune-kit` has in its own way:

| `rune-kit` has | Ruwel's way |
| --- | --- |
| A parse cache: a source drawn in the last two commits is not parsed again | None needed. The app keeps the `MarkdownDocument`, so nothing is parsed while drawing |
| Selection across blocks | [#425](https://github.com/rock3r/ruwel/issues/425): Rune's own `El::selectable` and `El::selection_group` on the blocks, which `rune-kit` uses too. Copying as Markdown writes the parsed blocks back (`markdown/write.rs`), so it also works for a part of a block and for interpreted HTML, which have no range of their own in the source |
| Parsing a growing source from its last block, and drawing unfinished syntax as what it will become (`markdown/stream.rs`) | `MarkdownDocument::append`, whose rules follow those of `stream.rs` (`markdown/streaming.rs`) |

### Long documents

`lazy.rs` makes each block a row of Rune's `El::virtual_rows`. A row has half of the space between two blocks at its
top and at its bottom, as in Jewel, so blocks are where `markdown` has them. Rune asks for a copied text with the two
ends of the selection (`El::virtual_document_copy`), and `lazy.rs` answers from the parsed blocks without building them.

Milliseconds for a document of short sections, the median of each of two runs and in brackets the 95th percentile.
Measured without a window, in a view of 320 by 400 points at 2x, on a Mac with an M1 Max and 64 GB, in a release
build at `12909ed`. Opening is the parsing and the first three frames, five times; the others are 60 frames each.

| Lines | Function | Opening | A frame that scrolls | A frame that runs the view again |
|---|---|---|---|---|
| 992 | `markdown` | 22.9, 23.3 | 0.33 (0.40), 0.33 (0.40) | 3.54 (3.93), 3.74 (4.45) |
| 992 | `lazy_markdown` | 3.8, 4.0 | 0.41 (0.92), 0.36 (0.72) | 0.24 (0.37), 0.24 (0.29) |
| 10,000 | `markdown` | 226, 219 | 3.36 (4.02), 2.80 (3.05) | 48.4 (52.4), 44.3 (50.0) |
| 10,000 | `lazy_markdown` | 6.1, 6.2 | 0.35 (0.95), 0.38 (0.95) | 0.23 (0.29), 0.23 (0.29) |
| 100,000 | `lazy_markdown` | 28.0, 28.9 | 0.33 (0.55), 0.33 (0.55) | 0.23 (0.30), 0.23 (0.24) |

At 992 lines, some frames that scroll take longer with `lazy_markdown`, as it builds the blocks that come into view.

A key typed in a paragraph near the start, 60 times, measured in the same way on a Mac with an M1 Max and 32 GB that was
also doing other work. `edit` is new here, and `parse` is `MarkdownDocument::parse_with` on the whole source:

| Lines | Function | `parse` | `edit` | The frame after `parse` | The frame after `edit` |
|---|---|---|---|---|---|
| 989 | `markdown` | 0.56, 0.57 | 0.03, 0.02 | 5.12 (6.00), 5.18 (6.38) | 5.19 (5.94), 5.08 (5.92) |
| 989 | `lazy_markdown` | 0.49, 0.50 | 0.01, 0.01 | 0.40 (0.93), 0.40 (0.71) | 0.34 (0.46), 0.33 (0.65) |
| 10,005 | `markdown` | 5.45, 5.55 | 0.06, 0.06 | 62.2 (69.3), 63.3 (70.5) | 62.2 (68.0), 62.5 (68.9) |
| 10,005 | `lazy_markdown` | 5.19, 4.93 | 0.03, 0.03 | 1.27 (1.98), 1.07 (1.63) | 0.73 (1.14), 0.63 (0.98) |
| 100,004 | `lazy_markdown` | 53.5, 54.8 | 0.23, 0.22 | 6.51 (7.55), 6.60 (7.09) | 4.17 (4.93), 4.00 (4.46) |

`markdown` builds the whole document for each frame that runs the view, so a long preview needs `lazy_markdown`.

An answer that arrives in chunks of 256 bytes, measured in the same way on a Mac with an M1 Max and 32 GB that was
also doing other work: each `append`,
`parse_with` on all that has arrived, all the chunks of the answer, and the memory of the document before and after `finish`:

| The answer | `append` | `parse_with` | All with `append` | All with `parse_with` | Memory, KB |
|---|---|---|---|---|---|
| 1,426 lines, 16 KB | 0.01 (0.03), 0.01 (0.01) | 0.15 (0.30), 0.15 (0.27) | 1.4, 0.8 | 10.0, 9.9 | 317, 285 |
| 14,375 lines, 172 KB | 0.02 (0.03), 0.02 (0.03) | 1.49 (2.86), 1.53 (3.27) | 15.1, 15.1 | 1003, 1101 | 3295, 3032 |
| A paragraph of 30 KB | 0.65 (1.18), 0.47 (0.88) | 0.25 (1.02), 0.21 (0.38) | 75.1, 56.8 | 36.2, 24.2 | 146, 113 |
| 1,000 lines of code, 42 KB | 0.04 (0.07), 0.04 (0.07) | 0.02 (0.04), 0.02 (0.04) | 6.4, 6.2 | 3.3, 3.4 | 151, 85 |
| 10,000 lines of code, 420 KB | 0.33 (0.65), 0.34 (0.64) | 0.18 (0.35), 0.19 (0.35) | 560, 558 | 302, 304 | 1377, 853 |

An append costs what the last block does, as that is read up to three times: to find what is open, to close it, and as
the document. The blocks before keep their layout too. A frame at the bottom of a `lazy_markdown`, after each chunk, takes 1.1 (1.8)
in the answer of 14,375 lines. Code is laid out line by line, so a chunk
costs only the lines it touches: [MARKDOWN_STREAM_BENCH.md](MARKDOWN_STREAM_BENCH.md) has the numbers.

A pair of an editor and a `lazy_markdown` of 200 by 200 points each, with and without `sync_markdown_scrolling`, measured
in the same way on a Mac with an M1 Max and 32 GB: the frame after a key near the start, and the first frame of a scroll
of the editor, 40 times each. After a key, only the lines that it changed are laid out again to find where they are.

| Lines | A key, without | A key, with | A scroll, without | A scroll, with |
|---|---|---|---|---|
| 990 | 2.62 (3.03), 2.52 (2.96) | 2.86 (3.69), 2.98 (3.67) | 0.09 (0.20), 0.08 (0.13) | 0.08 (0.18), 0.09 (0.16) |
| 9,900 | 5.13 (5.69), 5.25 (5.65) | 6.02 (7.26), 5.89 (6.56) | 0.03 (0.17), 0.03 (0.19) | 0.09 (0.26), 0.09 (0.16) |
| 99,000 | 37.9 (42.4), 38.0 (41.5) | 41.6 (46.0), 41.3 (43.2) | 0.55 (0.72), 0.54 (0.71) | 0.65 (0.77), 0.62 (0.69) |

### Fonts

Strong emphasis and code in headings use three more of the faces that Jewel ships, which Ruwel now
embeds: Inter SemiBold Italic, Inter Bold Italic and JetBrains Mono SemiBold, 1.1 MB in all.

### Tests

The `markdown_text`, `markdown_headings`, `markdown_lists`, `markdown_quotes`, `markdown_code`, `markdown_highlighted_code`,
`markdown_html`, `markdown_images`, `markdown_failed_images`, `markdown_strikethrough`, `markdown_alerts`, `markdown_tables`, `markdown_front_matter`, `markdown_autolinks`, `markdown_embedded_html`, `markdown_selection`, `markdown_lazy` and `markdown_editor_preview` fixtures compare the two panes with Jewel's, also with
the pointer and the keyboard on the links and the wheel on a code block (`scenarios/<fixture>/`).
The `markdown_loading` fixture loads images on the scenario's clock, through Jewel's own extension on the other
side. `image/occurrences_tests.rs` checks the same rules without a window, and what a moved image keeps.
The test in `embedded.rs` compares the blocks of about 1,600 pieces of Markdown with HTML with the ones Jewel makes of them,
which `./gradlew dumpMarkdownHtml` in `jewel-oracle` writes to `parity/jewel_markdown_html/blocks.json`.
Another test there does the same with the 662 different sources in Jewel's own parser tests, most of them the examples
of the CommonMark specification. `./gradlew dumpMarkdownSpec` writes `parity/jewel_markdown_spec/blocks.json`.
The tests in `highlighting.rs` check that the UI thread doesn't wait and that an old result doesn't replace a newer one.
The tests in `markdown/mod.rs` check the sizes of blocks against Jewel's, what a click opens and what a selection
copies, those in `markdown/selection.rs` what a right-click selects and copies, those in `markdown/lazy.rs` that a lazy document looks and copies like a whole one, that only new text fades in and that a view at the bottom stays there, those in `parse.rs` check the
parser, those in `scroll_sync.rs` that each pane goes where the other one is, those in `edit.rs` that a document after thousands of random edits is the one that its source gives, those in `streaming.rs` that a finished one is too and that what shows before that stays, and those in `style.rs` check how items are numbered.
