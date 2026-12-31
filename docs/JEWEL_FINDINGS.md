# Jewel findings

This is one running list of bugs and test gaps that Ruwel work found in Jewel itself, not in Ruwel.
Jewel is Ruwel's oracle, so a bug in Jewel can hide a bug in Ruwel. Every entry says how sure we are.

Add an entry when you find one. Do not remove entries: mark them fixed and link the fix instead. An
entry that a review shows to be wrong is the exception: remove it, and say why in the PR.

Most entries have a headless reproduction in `jewel-oracle/src/findings/` (and
`jewel-oracle/src/unaligned/` for the coroutines one). `./gradlew findingsTest` in `jewel-oracle/`
runs them against the Jewel the oracle runs on (`jewel-oracle/jewel.properties`) and the IntelliJ
Platform 263.9005.84 artifacts. Each test passes while its finding holds and fails once Jewel or
the platform changes. The test of a fixed finding checks that it stays fixed. Each test writes what
it measured, with the Jewel and Compose versions, to `docs/jewel-findings/`.

Most findings were found on Jewel 0.42.0-263.7307.200. On 2026-11-21 (#472) every headless
reproduction ran again on Jewel 0.43.0, built from intellij-community `38b420a718f5`, with Compose
1.13.0-beta01. All of them still reproduce, except the coroutines one, which cannot run on Jewel
built from source (see its entry).

On 2026-12-22 (#798) they all ran again on Jewel 0.45.0, built from intellij-community
`dfcf42c94bb9`, with Compose 1.13.0. Nine findings are fixed there: the slider's track, and the eight
of the combined icon issue IJPL-263404. The others still reproduce. A finding's "Minimal repro" names
its test and output file. The on-screen findings (macOS full screen, the software ring, the radio
glyphs) need captures on a 2x display instead, and were not checked on 0.45.

On 2026-11-29 the owner reviewed every entry. The "Decision (2026-11-29)" line under an entry's
status records what happens to it next:

| Decision | Entries | Status |
| --- | --- | --- |
| File on YouTrack | 22 | Filed upstream, one JEWEL issue per entry |
| File in one IntelliJ Platform (IJPL) issue on the new icon pipeline | 8 | Filed upstream as IJPL-263404 (combined issue), all fixed in Jewel 0.45 |
| File against IJPL's SVG loading | 1 | Filed upstream as IJPL-263403 |
| Report to Compose Multiplatform | 2 | Filed upstream as CMP-11199 and CMP-11200 |
| Hold, to file with other bugs in the same code | 11 | Filed upstream as JEWEL-1516, one combined issue |
| Do not file | 1 | "won't file: …" |
| Not a Jewel bug | 2 | "not a Jewel bug" |
| Already upstream, no change | 4 | "filed upstream as …" or "tracked upstream as …" |
| No change (not a Jewel bug, found before) | 2 | "not a Jewel bug (kept here …)" |

## How to write an entry

Copy this template under "Findings", newest first.

```markdown
### <short title>

- **Status:** open | reported upstream (link) | fixed in Jewel <version> (link) | not a Jewel bug
- **Decision (<date>):** <optional: what the owner decided in a review, and why>
- **Found:** <date>, while working on <issue or PR link>
- **Jewel version:** <for example 0.42.0-263.7307.200>
- **Source:** <path under platform/jewel/ in JetBrains/intellij-community, with line, if known>
- **Certainty:** measured (a test or harness run shows it) | read in source | believed, not checked

**What happens.** One or two sentences.

**What should happen.** One or two sentences, with the reason.

**How we found it.** The check, scenario or review that showed it.

**Minimal repro.** The smallest Compose code or harness scenario that shows it, and the command to run.

**Effect on Ruwel.** What Ruwel does about it: an allowed difference, a workaround, or nothing.
```

## Findings

### A split button's arrow is named "Chevron" for a screen reader

- **Status:** open
- **Found:** 2026-12-30, while working on [#984](https://github.com/rock3r/ruwel/issues/984)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Button.kt`, the `contentDescription` of the arrow's icon. It
  is a fixed English text, so an app can't translate it.
- **Certainty:** measured with a headless Compose test

**What happens.** The arrow, which opens the button's menu, has the description "Chevron".

**What should happen.** The description says what the arrow does, in the app's language.

**How we found it.** We listed the fixed texts of Ruwel's components, which had this one from Jewel.

**Minimal repro.** `SplitButtonFindingsTest.theArrowIsNamedAfterItsShape` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/63-split-button-arrow.txt`.

**Effect on Ruwel.** A difference: the arrow is named "Show menu", and an app can translate it.

### A pressed link's underline keeps the hovered colour

- **Status:** open
- **Found:** 2026-12-30, while working on [#1002](https://github.com/rock3r/ruwel/issues/1002)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Link.kt`, `LinkImpl`, which gives `BasicText` a style with the new
  colour. The cause may be in Compose: we didn't look for it.
- **Certainty:** measured with a headless Compose test

**What happens.** With a `LinkStyle` whose hovered and pressed colours differ, a press changes the colour of the text, but the
underline keeps the hovered one. The built-in themes use one colour for both, so it doesn't show there.

**What should happen.** The underline has the colour of the text.

**How we found it.** The picture of the pressed link in the `links` fixture's `visited` scenario.

**Minimal repro.** `LinkFindingsTest.thePressedLinksUnderlineKeepsTheHoveredColour` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/62-link-underline.txt`.

**Effect on Ruwel.** A difference: the underline has the colour of the text.

### A press on a text area's scrollbar moves the caret

- **Status:** open
- **Found:** 2026-12-29, while working on [#1001](https://github.com/rock3r/ruwel/issues/1001)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/TextArea.kt`: the scrollbar is inside the text field's decoration
- **Certainty:** measured with a headless Compose test

**What happens.** A press on the scrollbar is also a press on the text. A click on the track scrolls, and the
caret goes to the line beside the pointer. A click on the thumb, which should change nothing, scrolls back to the caret's
line.

**What should happen.** The scrollbar only scrolls, and the caret and the selection stay as they are.

**How we found it.** The `text_areas` fixture's `scrollbar` scenario typed Return after a click on the track, and Jewel added
the line somewhere else.

**Minimal repro.** `TextAreaFindingsTest.aPressOnTheScrollbarMovesTheCaret` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/61-text-area-scrollbar.txt`.

**Effect on Ruwel.** A difference: the press focuses the area, as in Jewel, but the caret stays.

### A popup with a height limit draws Compose's plain scrollbar

- **Status:** open
- **Found:** 2026-12-29, while working on [#1005](https://github.com/rock3r/ruwel/issues/1005)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/PopupContainer.kt`, line 3 imports
  `androidx.compose.foundation.VerticalScrollbar`, and line 369 draws it
- **Certainty:** measured on Linux with the `combo_box_heights` fixture, drawn without a window

**What happens.** A `PopupContainer` with `useIntrinsicWidth` and a `maxHeight` shows Compose's own scrollbar when its
content is higher. It is a rounded thumb, 8 points wide, black at 12 percent opacity in both themes. On a dark popup it is
almost invisible.

**What should happen.** The popup draws Jewel's `VerticalScrollbar` with `JewelTheme.scrollbarStyle`, as Jewel's other
components that scroll do.

**How we found it.** The pictures of the fixture showed a rounded thumb in Jewel and Int UI's in Ruwel.

**Minimal repro.** In `IntUiTheme(isDark = true)`, open a `ComboBox` with `useIntrinsicPopupWidth = true`,
`maxPopupHeight = 96.dp` and six rows of 24 points.

**Effect on Ruwel.** A difference: Ruwel draws Int UI's scrollbar. The fixture gives Compose's scrollbar the looks of
Int UI's, so that the rest can be compared.

### The keyboard doesn't get to the controls of a Got It tooltip

- **Status:** open
- **Found:** 2026-12-29, while working on [#982](https://github.com/rock3r/ruwel/issues/982)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/gotit/GotItTooltip.kt`, the `Popup` with `focusable = false`
- **Certainty:** measured with a headless Compose test, where the popup is drawn in the window

**What happens.** While a Got It tooltip with a link and two buttons shows, Tab goes round the window's own controls.
It never gets to the link, to "Got it" or to "Skip". Escape on the anchor closes the tooltip, and nothing else in it works
without a mouse.

**What should happen.** Tab gets to the tooltip's controls as well. The tooltip needn't take the focus when it opens.

**How we found it.** The accessibility check of #410 reported the controls of Ruwel's tooltip, which Tab didn't reach either.

**Minimal repro.** `GotItFindingsTest.tabDoesNotGetToTheTooltip` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/60-got-it-tab.txt`.

**Effect on Ruwel.** A difference: Tab goes from the window's controls to the tooltip's, and back.

### A banner doesn't tell a screen reader which kind it is

- **Status:** open
- **Found:** 2026-12-28, while working on [#410](https://github.com/rock3r/ruwel/issues/410)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/DefaultBanner.kt` and `InlineBanner.kt`, the default
  value of `icon`: `Icon(AllIconsKeys.General.BalloonError, null)` and its siblings
- **Certainty:** measured with a headless Compose test

**What happens.** The icon of a default or an inline banner has no content description. The semantics nodes of an error
banner have its message and nothing else, as those of an information banner.

**What should happen.** The icon says "Error", "Warning", "Success" or "Information". Without it, the kind is only to
see: "The download stopped" sounds the same as an error and as information.

**How we found it.** The accessibility check of #410 reported the icons in Ruwel's banners, which had no name either.

**Minimal repro.** `BannerFindingsTest.aBannerDoesNotSayItsKind` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/59-banner-kind.txt`.

**Effect on Ruwel.** A difference: the icon in Ruwel's banners has the kind as its name.

### Two blocks on one source line send a Markdown editor far away

- **Status:** open
- **Found:** 2026-12-26, while working on [#864](https://github.com/rock3r/ruwel/issues/864)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/core/src/main/kotlin/org/jetbrains/jewel/markdown/scrolling/ScrollingSynchronizer.kt`, `nextItemTop`
- **Certainty:** measured with a headless Compose test

**What happens.** With `parseEmbeddedHtml`, `<p>a</p><p>b</p>` gives two blocks with the same first line. While the
preview scrolls through the first one, `ContinuousScrollingSynchronizer` moves the editor through its whole text, and
back when the second one gets to the top: 0, 396, 792, 1188, 1583 and then 1, in steps of 5 pixels. `nextItemTop` takes
the next block only if it starts further down, and without a next block the first one goes on to the end of the editor.
It is the same with the two paragraphs on lines of their own in one HTML block.

**What should happen.** The editor stays at the line until the preview is through the first block.

**How we found it.** A review of `sync_markdown_scrolling`, which did the same.

**Minimal repro.** `MarkdownFindingsTest.blocksOnOneLineSendTheEditorAway` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/58-blocks-on-one-line.txt`.

**Effect on Ruwel.** A difference: Ruwel's editor stays at the line.

### The standalone `ProvideMarkdownStyling` leaves out its Markdown mode

- **Status:** open
- **Found:** 2026-12-26, while working on [#864](https://github.com/rock3r/ruwel/issues/864)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/int-ui-standalone-styling/src/main/kotlin/org/jetbrains/jewel/intui/markdown/standalone/IntUiProvideMarkdownStyling.kt`
- **Certainty:** measured with a headless Compose test

**What happens.** `ProvideMarkdownStyling(markdownMode = …)` gives the mode to its Markdown processor only, and
`JewelTheme.markdownMode` stays `Standalone`. `LazyMarkdown` takes its scrolling synchronizer from there, so an editor
and its preview don't scroll together, and nothing says why.

**What should happen.** It provides the mode, as the same function for the IDE does (`BridgeProvideMarkdownStyling.kt`).

**How we found it.** The preview of the first `markdown_editor_preview` page didn't move.

**Minimal repro.** `MarkdownFindingsTest.provideMarkdownStylingLeavesItsModeOut` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/57-markdown-mode.txt`.

**Effect on Ruwel.** None: `sync_markdown_scrolling` is a call of its own. The oracle's page has a `WithMarkdownMode`
around the preview, as Jewel's sample does.

### An editor's Markdown preview shows other blocks than its text has

- **Status:** open
- **Found:** 2026-12-26, while working on [#863](https://github.com/rock3r/ruwel/issues/863)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/core/src/main/kotlin/org/jetbrains/jewel/markdown/processing/MarkdownProcessor.kt`, `findChangedBlocks`
- **Certainty:** measured with a headless test of `MarkdownProcessor`

**What happens.** With `MarkdownMode.EditorPreview`, a new fence takes in only the paragraph after it, and not the rest of
the document. A heading that becomes text under a paragraph isn't joined to it. A link keeps its old destination when
its definition changes. The blocks stay wrong until an edit near them.

**What should happen.** The blocks that parsing the new text gives.

**How we found it.** Read in the source: it parses the text up to the first block after the edit, and doesn't look
whether that changes the blocks on either side. Then tested.

**Minimal repro.** `MarkdownFindingsTest.anEditorPreviewShowsOtherBlocksThanItsText` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/56-markdown-edits.txt`.

**Effect on Ruwel.** None: `MarkdownDocument::edit` gives the blocks of the new text. `docs/markdown.md` has the difference.

### An always visible scroll indicator keeps a lazy list laying out on macOS

- **Status:** open
- **Found:** 2026-12-25, while working on [#801](https://github.com/rock3r/ruwel/issues/801)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/ScrollIndicator.kt`
- **Certainty:** measured with a headless Compose test on macOS. The cause is believed, not checked: the indicator reads
  whether the list can scroll while it measures the list, to keep room for itself.

**What happens.** A `LazyColumn` with `Modifier.scrollIndicator` in macOS's always visible style is laid out again and
again, with nothing changing. The test stopped it after 500 times. With a when-scrolling style it is laid out once, and
a `Column` with `verticalScroll` and the always visible style twice.

**What should happen.** The list is laid out until its size is known, and then the page rests. As it is, the page never
rests, and a Compose test that waits for it hangs.

**How we found it.** The first capture of the `scroll_indicators` page never ended.

**Minimal repro.** `ScrollIndicatorFindingsTest.anAlwaysVisibleIndicatorKeepsALazyListLayingOut`, with
`./gradlew findingsTest` in `jewel-oracle/`. It writes `docs/jewel-findings/55-scroll-indicator-lazy-list.txt`.

**Effect on Ruwel.** None: Ruwel's indicator rests on a virtual list too. The `scroll_indicators` page has a
when-scrolling indicator on its lazy list, so the always visible one there can't be compared with Jewel.

### A `---` that nothing closes makes the lines after it disappear

- **Status:** open
- **Found:** 2026-12-25, while working on [#423](https://github.com/rock3r/ruwel/issues/423)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/extensions/front-matter/src/main/kotlin/org/jetbrains/jewel/markdown/extensions/frontmatter/FrontMatterProcessorExtension.kt`, `processMarkdownBlock`
- **Certainty:** measured with a headless test of `MarkdownProcessor`

**What happens.** With the front matter extension, a document that starts with a rule and a line such as `Note: read
this` shows neither. The parser takes lines as front matter until one can't be, and when no `---` closed it the block is
dropped with the lines in it.

**What should happen.** The lines show as Markdown, as they do without the extension. The documentation of
`FrontMatterProcessorExtension` says that such content "is not treated as front matter".

**How we found it.** Read in the source, and then tested.

**Minimal repro.** `MarkdownFindingsTest.frontMatterThatNothingClosesIsGone` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/54-markdown-unclosed-front-matter.txt`.

**Effect on Ruwel.** Ruwel does the same, so that a document shows the same in both.

### An HTML table in Markdown loses the rows of its `<thead>`

- **Status:** open
- **Found:** 2026-12-25, while working on [#423](https://github.com/rock3r/ruwel/issues/423)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Certainty:** measured with a headless test of `MarkdownProcessor`

**What happens.** With HTML and the GitHub tables extension on, a `<table>` with a `<thead>` and a `<tbody>` shows only
the rows of the `<tbody>`, and the first of them is drawn as the header. The rows of a second `<tbody>` are gone too.

**What should happen.** The row in the `<thead>` is the header, and all the others are under it.

**How we found it.** Ruwel's reading of HTML tables was compared with Jewel's.

**Minimal repro.** `MarkdownFindingsTest.anHtmlTableLosesItsHead` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/52-markdown-html-table-head.txt`.

**Effect on Ruwel.** Ruwel does the same, so that a document shows the same in both.

### A table that has to shrink is wider than its room

- **Status:** open
- **Found:** 2026-12-25, while working on [#423](https://github.com/rock3r/ruwel/issues/423)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `foundation/src/main/kotlin/org/jetbrains/jewel/foundation/layout/BasicTableLayout.kt`
- **Certainty:** measured with a headless Compose test

**What happens.** When the columns of a `BasicTableLayout` need more room than there is, they shrink by the room divided
by the table's width with its borders. The borders themselves don't shrink, so the table stays too wide, and Compose
centres it on its room: nine columns with borders of 1 in 200 are 208 wide, and start 4 to the left.

**What should happen.** The borders are taken from the room first, and the columns share the rest.

**How we found it.** The wide table of the `markdown_tables` fixture starts half a point to the left of the others.

**Minimal repro.** `MarkdownFindingsTest.aTableThatShrinksIsTooWide` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/53-table-too-wide.txt`.

**Effect on Ruwel.** Ruwel draws the table where Jewel does.

### The title of a GitHub alert is not in the theme's font

- **Status:** open
- **Found:** 2026-12-25, while working on [#423](https://github.com/rock3r/ruwel/issues/423)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/extensions/gfm-alerts/src/main/kotlin/org/jetbrains/jewel/markdown/extensions/github/alerts/GitHubAlertBlockRenderer.kt`, `Alert`
- **Certainty:** measured with a headless Compose test on macOS


**What happens.** The title ("Note", "Tip" and so on) is laid out with no font family and no size, so Compose takes its
defaults: the system's font, San Francisco on macOS, at 14 sp. The text under it is in Inter at 13 sp. The title's style
has only a weight and a colour, and `Text` gets it in place of the theme's.

**What should happen.** The title is in the theme's font, like the rest of the document. The style that an app gives
should be merged with the theme's (`JewelTheme.defaultTextStyle`).

**How we found it.** The titles were wider than Ruwel's, by San Francisco's widths.

**Minimal repro.** `MarkdownFindingsTest.anAlertsTitleIsNotInTheThemesFont` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/50-markdown-alert-title.txt`.

**Effect on Ruwel.** Ruwel's title is in the theme's font, with the size and the row height that Jewel's has.

### An alert directly in an alert ends the outer one

- **Status:** open
- **Found:** 2026-12-25, while working on [#423](https://github.com/rock3r/ruwel/issues/423)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Certainty:** measured with a headless test of `MarkdownProcessor`


**What happens.** In `> [!NOTE]`, `> a`, `>`, `> > [!TIP]`, `> > b`, `>`, `> c`, the note has only `a`. The tip is after it, with
`b` in a quote and then `c`, which is the note's.

**What should happen.** The note has `a`, the tip and `c`, as it has with a quote in place of the tip.

**How we found it.** Read in the source of `GitHubAlertProcessorExtension`, and then tested.

**Minimal repro.** `MarkdownFindingsTest.anAlertInAnAlertIsPutAfterIt` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/51-markdown-nested-alert.txt`.

**Effect on Ruwel.** Ruwel keeps the inner alert in the outer one.

### Copying a part of a Markdown paragraph with a drawn image gives the wrong text

- **Status:** open
- **Found:** 2026-12-24, while working on [#425](https://github.com/rock3r/ruwel/issues/425)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Certainty:** measured with a headless Compose test on macOS. The cause is likely, not confirmed: a drawn image is one character in the text that is laid out, and its whole Markdown source in the text that is copied, so the ends of the selection fall in the wrong place.

**What happens.** In a `Markdown` with `selectable = true` and an `ImageRendererExtension`, a selection that ends in a
paragraph with a drawn image copies too little of it. All of `a ![cat](u) b` copies as `a  ![`. When the selection
goes on into the next paragraph, the text is right.

**What should happen.** The paragraph copies whole: `a  ![cat](u)  b`.

**How we found it.** Ruwel's copied text was compared with Jewel's.

**Minimal repro.** `MarkdownFindingsTest.copyingNextToADrawnImageIsCutShort` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/49-markdown-copied-images.txt`.

**Effect on Ruwel.** Ruwel copies the image's source, and doesn't cut the text.

### The keyboard doesn't change a selection of Markdown text, and a drag from a link selects nothing

- **Status:** open
- **Found:** 2026-12-24, while working on [#425](https://github.com/rock3r/ruwel/issues/425)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Certainty:** measured with a headless Compose test on macOS; the cause was not looked for

**What happens.** In a `Markdown` with `selectable = true`:

- After a drag selects a word, Cmd+A, Shift+Right and Shift+Down leave the selection as it is. After a click in the
  text, Cmd+A selects nothing. Cmd+C does copy the selection.
- A drag that starts on a link selects nothing. The same drag from the text next to the link selects.

**What should happen.** Cmd+A selects the document and Shift with an arrow key moves the selection's end, as in other
read-only text on macOS, so that people who don't use a pointer can copy too. A drag selects wherever it starts.

**How we found it.** Ruwel's selection was compared with Jewel's.

**Minimal repro.** `MarkdownFindingsTest.onlyAPointerSelectsAndNotFromALink` (`./gradlew findingsTest` in
`jewel-oracle/`), output `docs/jewel-findings/48-markdown-selection.txt`.

**Effect on Ruwel.** Ruwel differs in both, on purpose ([markdown.md](markdown.md)).

### A hard line break in a paragraph can make a later one hard

- **Status:** open
- **Found:** 2026-12-24, while testing [#829](https://github.com/rock3r/ruwel/pull/829) ([#830](https://github.com/rock3r/ruwel/issues/830))
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with commonmark-java 0.24.0 and Compose 1.13.0
- **Source:** commonmark-java's `InlineParserImpl`: `parseText` keeps the number of spaces at the end of a line in `trailingSpaces`, and `parseLineBreak` makes a hard break when that is two or more. Only `parseText` and the start of a new block set it, so it stays when a line ends with something else.
- **Certainty:** measured with `MarkdownProcessor`; the cause is read in the library's bytecode

**What happens.** A paragraph has a line that ends with two spaces. A later line of it ends with strong text, code, a
link or a character reference. The break after that line is hard too, and so on until a line ends with plain text.

**What should happen.** A break is hard only after two spaces or a backslash on its own line, as CommonMark says.

**How we found it.** Ruwel's reader was compared with Jewel's on random pieces of Markdown.

**Minimal repro.** `MarkdownFindingsTest.aHardBreakMakesLaterOnesHard` (`./gradlew findingsTest` in `jewel-oracle/`),
output `docs/jewel-findings/47-markdown-hard-breaks.txt`.

**Effect on Ruwel.** Ruwel does the same, so that a document has the same lines as in Jewel.

### `parseEmbeddedHtml` loses images, items and emphasis

- **Status:** open
- **Found:** 2026-12-24, while working on [#810](https://github.com/rock3r/ruwel/issues/810)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/core/src/main/kotlin/org/jetbrains/jewel/markdown/processing/html/HtmlElementConverter.kt`: `processToInlines` keeps only blocks that are `WithInlineMarkdown`, and an element with attributes becomes an `HtmlBlockWithAttributes`, which is neither that nor a `ListItem`
- **Certainty:** measured with `MarkdownProcessor`; the cause is read in source

**What happens.** With `parseEmbeddedHtml = true`:

- `<p align="center"><img src="a.png"></p>`, which many READMEs start with, is an empty paragraph. With a text next
  to the image, it shows.
- `<ul><li align="center">a</li></ul>` is an empty list. Any attribute of an `li` does this.
- A list in an item gets an empty line below it when the source has line breaks between the tags.
- `<code>*a* b</code>` in a text shows ` b`.

**What should happen.** The image, the item and the text show, and white space between two blocks adds nothing.

**How we found it.** Ruwel's reader was compared with Jewel's on the same pieces of Markdown.

**Minimal repro.** The sources above are in `parity/jewel_markdown_html/samples.txt`. `./gradlew dumpMarkdownHtml` in
`jewel-oracle/` writes what Jewel makes of each to `blocks.json` in the same folder, and `MarkdownHtmlDumpTest` fails
when that changes.

**Effect on Ruwel.** Ruwel does the same with the same sources.

### Moving the pointer over a scrollable container doesn't keep its overlay scrollbar

- **Status:** open
- **Found:** 2026-12-24, while working on [#825](https://github.com/rock3r/ruwel/issues/825)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Scrollbar.kt`, line 289: `isActive` is a `derivedStateOf` in a `remember` without keys, and it reads `keepVisible`, which is a plain parameter. So it reads the value the scrollbar was first composed with, which is `false`.
- **Certainty:** measured in the `overlay_scrollbars` parity fixture; the cause is read in source

**What happens.** A scrollbar in the `WhenScrolling` style goes when its linger time ends, also while the
pointer moves over the container.

**What should happen.** Each scrollable container sets `keepVisible` while the pointer moves over it, and for
the linger time after (`Modifier.withKeepVisible` in `ScrollableContainer.kt`), so a scrollbar that shows
should stay for that time and its own linger time after it.

**How we found it.** Ruwel first did what the source means to do, and stayed longer than the oracle.

**Minimal repro.** `scenarios/overlay_scrollbars/move_over_content.json`: the pointer goes from the scrollbar to
the content and moves there again 336 ms later. The scrollbar goes 700 ms after the pointer left it, not
1,736 ms after.

**Effect on Ruwel.** Ruwel matches what Jewel does: a move over the content doesn't keep the scrollbar.

### Edited code in a Markdown document shows its old text until its new colours are there

- **Status:** open
- **Found:** 2026-12-24, while working on #424 (colours for Markdown code)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/core/src/main/kotlin/org/jetbrains/jewel/markdown/rendering/DefaultMarkdownBlockRenderer.kt`: `RenderCodeWithLanguage` collects the highlighter's flow with `collectAsState(AnnotatedString(content))`. The initial value counts only the first time, so with a new flow the state keeps the last result of the old one.
- **Certainty:** measured in a headless Compose test on macOS, with a highlighter that gives its results late.

**What happens.** When the code between two fences changes, the block shows the code from before the change until the
highlighter has finished the new one. With `SimpleCodeHighlighter`, which works on another thread, that takes longer
for long code.

**What should happen.** The block shows the document's code at once, plain or with the colours that still hold, and
the new colours when they are there.

**How we found it.** Reading the source for #424, and then the test below.

**Minimal repro.** `MarkdownFindingsTest.editedCodeShowsTheOldCodeUntilItsColoursCome` (`./gradlew findingsTest`
in `jewel-oracle/`), output `docs/jewel-findings/46-markdown-edited-code.txt`.

**Effect on Ruwel.** Ruwel does not copy it: `MarkdownHighlighting` shows the new code at once, with the colours of the
part before the change.

### A Markdown image that moves shows another image until its own has loaded

- **Status:** known to Jewel, as JEWEL-1364
- **Found:** 2026-12-23, while working on #644 (loading Markdown images). A comment in Jewel's source describes it.
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/extensions/images/src/main/kotlin/org/jetbrains/jewel/markdown/extensions/images/Coil3ImageRendererExtensionImpl.kt`: `renderImage` keeps the source, the image and the failure in `remember`, which goes by the call's place and not by the image.
- **Certainty:** measured in a headless Compose test on macOS.

**What happens.** With a blue image, one that fails and a red one, a new image inserted before them shows the blue
one, the blue one shows as failed, and the failed one shows the red. Each loads its own after 300 ms without another
change, also those that had loaded already, and the failed one is fetched again. The same happens when images are
sorted. So for that time a picture stands next to another one's text.

**What should happen.** An image that only moved keeps showing itself, and a new one shows a loading indicator.

**How we found it.** The comment, and then the `occurrences` scenario of the oracle's `markdown_loading` fixture.

**Minimal repro.** `scenarios/markdown_loading/occurrences.json`: three images load, then a fourth is inserted before
them, and then they are sorted.

**Effect on Ruwel.** Ruwel does not copy it: `MarkdownImages` finds each image by its source. The difference is
recorded in `parity/allowed/markdown_loading.json`.

### The text of a Markdown paragraph has the source of its images

- **Status:** open
- **Found:** 2026-12-23, while working on #423 (images in Markdown paragraphs)
- **Jewel version:** 0.45.0, built from source at `dfcf42c94bb9`, with Compose 1.13.0
- **Source:** `markdown/core/src/main/kotlin/org/jetbrains/jewel/markdown/rendering/DefaultInlineMarkdownRenderer.kt`: `renderImage` (line 207) gives `appendInlineContent` the image's raw Markdown as its alternate text, which stays the paragraph's text when an image is drawn there.
- **Certainty:** measured in a headless Compose test on macOS. What a screen reader says was not checked.

**What happens.** With an extension that draws images, the semantics tree has ` ![a cat](cat.png "Cat") ` in the
paragraph's text, and next to it the drawn image's own node with its name.

**What should happen.** Once the image is drawn, the text should not have its source: the image has a name
already, and a URL in the middle of a sentence is hard to listen to.

**How we found it.** The semantics tree of the oracle's `markdown_images` fixture.

**Minimal repro.** `MarkdownFindingsTest.aDrawnImageLeavesItsSourceInTheText` (`./gradlew findingsTest`
in `jewel-oracle/`), output `docs/jewel-findings/45-markdown-image-source.txt`.

**Effect on Ruwel.** Ruwel does not copy it: a paragraph's name leaves out the images it draws. The
difference is recorded in `parity/allowed/markdown_images.json`.

### A struck Markdown link loses its strike under the pointer

- **Status:** open
- **Found:** 2026-12-22, while working on #423 (Markdown strikethrough)
- **Jewel version:** 0.43.0, built from source at `38b420a7`, with Compose 1.13.0-beta01
- **Source:** `markdown/extensions/gfm-strikethrough/src/main/kotlin/org/jetbrains/jewel/markdown/extensions/github/strikethrough/GitHubStrikethroughInlineRendererExtension.kt`: the strike is the span's `textDecoration`, and the underline of a hovered, focused or pressed link is one too, so the inner of the two replaces the other.
- **Certainty:** measured in a headless Compose test on macOS.

**What happens.** `~~[text](url)~~` shows a struck link. With the pointer or the focus on it, the link is
underlined and no longer struck. In `[some ~~text~~](url)` the struck words stay struck, and
get no underline.

**What should happen.** The link should have both lines, as `TextDecoration.combine` draws them: the
strike says that the text no longer holds, also while the reader is about to open the link.

**How we found it.** The `link` scenario of the oracle's `markdown_strikethrough` fixture.

**Minimal repro.** `MarkdownFindingsTest.aStruckLinkLosesItsStrikeUnderThePointer` (`./gradlew findingsTest`
in `jewel-oracle/`), output `docs/jewel-findings/44-markdown-struck-link.txt`. Under the pointer, a
struck link and the same link without the strike have the same pixels.

**Effect on Ruwel.** Ruwel does not copy it: a struck link keeps its strike and gets the underline.

### Markdown headings in the dark theme have the light theme's link and line colours

- **Status:** filed upstream as [JEWEL-1534](https://youtrack.jetbrains.com/issue/JEWEL-1534)
- **Found:** 2026-12-22, while working on #422 (Markdown text and headings)
- **Jewel version:** 0.43.0, built from source at `38b420a7`, with Compose 1.13.0-beta01
- **Source:** `markdown/int-ui-standalone-styling/src/main/kotlin/org/jetbrains/jewel/intui/markdown/standalone/styling/IntUiMarkdownStyling.kt`: `Heading.Companion.dark` (line 158) builds `h1` to `h6` with `Heading.H1.light` to `Heading.H6.light`.
- **Certainty:** measured in a headless Compose test on macOS.

**What happens.** In the dark theme, a link in a heading has the light theme's blue, which is hard to
read on the dark background, and the line under H1 and H2 has the light theme's light grey.

**What should happen.** A dark heading should have the dark link colour that dark paragraphs have, and a line
that suits the dark background. `Heading.Companion.dark` should call the `dark` builders.

**How we found it.** The dark pane of the oracle's `markdown_headings` fixture.

**Minimal repro.** `MarkdownFindingsTest.darkHeadingsHaveTheLightStyle` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/40-markdown-dark-headings.txt`. It reads both themes' colours from
`ProvideMarkdownStyling`.

**Effect on Ruwel.** Ruwel copies it (`HeadingStyle::new` in `rune-intui/src/ruwel/markdown/style.rs`).

### Inline code in dark Markdown has the light theme's background

- **Status:** filed upstream as [JEWEL-1535](https://youtrack.jetbrains.com/issue/JEWEL-1535)
- **Found:** 2026-12-22, while working on #422 (Markdown text and headings)
- **Jewel version:** 0.43.0, built from source at `38b420a7`, with Compose 1.13.0-beta01
- **Source:** `markdown/int-ui-standalone-styling/src/main/kotlin/org/jetbrains/jewel/intui/markdown/standalone/styling/IntUiMarkdownStyling.kt`: `InlinesStyling.Companion.dark` (line 972) uses `inlineCodeBackgroundColorLight`. `inlineCodeBackgroundColorDark` (line 1061) is used only by an overload that is deprecated and hidden (line 1018).
- **Certainty:** measured in a headless Compose test on macOS.

**What happens.** In the dark theme the background of inline code has the light theme's alpha, 63 of
255, and stands out more than the dark constant, whose alpha is 25, would.

**What should happen.** The dark styling should use `inlineCodeBackgroundColorDark`, which exists for it.

**How we found it.** The dark pane of the oracle's `markdown_text` fixture.

**Minimal repro.** `MarkdownFindingsTest.darkInlineCodeHasTheLightBackground` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/41-markdown-dark-inline-code.txt`. It reads both themes' backgrounds
from `ProvideMarkdownStyling`.

**Effect on Ruwel.** Ruwel copies it (`InlineStyle::new` in `rune-intui/src/ruwel/markdown/style.rs`).

### A disabled Markdown link looks like the text around it

- **Status:** not a Jewel bug: intended
- **Decision (2026-12-24):** Do not file. [JEWEL-772](https://youtrack.jetbrains.com/issue/JEWEL-772) asks for disabled links to be grey like the text around them, and the documentation of `smartMerge` says that it drops the colour of disabled text.
- **Found:** 2026-12-22, while working on #422 (Markdown text and headings)
- **Jewel version:** 0.43.0, built from source at `38b420a7`, with Compose 1.13.0-beta01
- **Source:** `markdown/core/src/main/kotlin/org/jetbrains/jewel/markdown/rendering/DefaultInlineMarkdownRenderer.kt`: a disabled link merges `linkDisabled` with `smartMerge(…, enabled = false)` (line 162), which drops the colour of every span in disabled text.
- **Certainty:** measured in a headless Compose test on macOS.

**What happens.** In a `Markdown(enabled = false)`, a link is drawn in the text's colour. The grey of
`InlinesStyling.linkDisabled` never shows.

**What should happen.** This, as the decision says. What is left is that `linkDisabled` has a colour that
nothing uses.

**How we found it.** The disabled document of the oracle's `markdown_text` fixture.

**Minimal repro.** `MarkdownFindingsTest.aDisabledLinkLooksLikeText` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/42-markdown-disabled-link.txt`. A disabled text with a link
and the same text without one have the same pixels.

**Effect on Ruwel.** Ruwel copies it: a disabled document draws its links as text.

### The keyboard cannot reach a link in a Markdown heading

- **Status:** filed upstream as [JEWEL-1536](https://youtrack.jetbrains.com/issue/JEWEL-1536)
- **Found:** 2026-12-22, while working on #422 (Markdown text and headings)
- **Jewel version:** 0.43.0, built from source at `38b420a7`, with Compose 1.13.0-beta01
- **Source:** `markdown/core/src/main/kotlin/org/jetbrains/jewel/markdown/rendering/DefaultMarkdownBlockRenderer.kt`: the text of a heading has `Modifier.focusProperties { canFocus = false }`.
- **Certainty:** measured in a headless Compose test on macOS.

**What happens.** The first Tab goes past a link in a heading and stops at the link in the next paragraph. A
click opens the heading's link. A full Tab and Shift+Tab cycle was not measured.

**What should happen.** Tab should stop at a link in a heading as it does at one in a paragraph: a control that
works with the pointer should work with the keyboard too (WCAG 2.1.1). A heading without a link should not get a Tab stop.

**How we found it.** The `tab` scenario of the oracle's `markdown_headings` fixture.

**Minimal repro.** `MarkdownFindingsTest.theKeyboardSkipsALinkInAHeading` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/43-markdown-heading-link.txt`. A heading that is a
link comes before a paragraph that is one. Tab and Enter open the paragraph's, and a click opens the
heading's.

**Effect on Ruwel.** Ruwel does not copy it: Tab stops at a heading's links. The difference is recorded in
`parity/allowed/markdown_headings.json`.

### A tooltip that a press hid comes back while the pointer rests

- **Status:** filed upstream as [JEWEL-1537](https://youtrack.jetbrains.com/issue/JEWEL-1537)
- **Found:** 2026-12-22, while working on #482 (a text field's tooltip shows again after a press)
- **Jewel version:** 0.43.0, built from source at `38b420a7`, with Compose 1.13.0-beta01. `TooltipArea.kt` is the same on intellij-community master on 2026-12-22.
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/TooltipArea.kt`: `JewelTooltipArea` starts its wait on every `PointerEventType.Move` with no button held, and doesn't check that the position changed.
- **Certainty:** measured in a headless Compose test on macOS. Measured too with a real mouse (`java.awt.Robot`) in a real window on Linux under X11: the tooltip came back in 5 of 5 rounds, for a click in an empty `TextField` and for one on a `Text` when a component below it then changed its height. Not measured with a real mouse on macOS or Windows.

**What happens.** A press on the content hides its tooltip. After a layout change in the window,
Compose can send the resting pointer another Move at the position it already has. The tooltip area takes
it for a pointer that moved, waits its 500 ms, and shows the tooltip again. A click in an empty
`TextField` is enough: the field takes the focus on the release, which changes the layout, and the
tooltip comes back while the user is about to type.

**What should happen.** A tooltip that a press hid should stay hidden until the pointer moves. The area
could ignore a Move whose position is the last one it saw. It should compare positions in the window,
because a layout change can move the area under a still pointer.

**How we found it.** The headless oracle's `field_press` scenario of the `tooltip_text_field` fixture
changed with the update to Jewel 0.43 and Compose 1.13 (#478): `field_released` shows the tooltip, which
Jewel 0.42 on Compose 1.12.1 did not. In `field_shown_again` the tooltip is then still open at the press's
position, x 80, where Jewel 0.42 opened it at the moved pointer, x 88.

**Minimal repro.** `Finding39TooltipAfterPressTest` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/39-tooltip-after-press.txt`. The pointer moves once and clicks. Over an empty
`TextField`, the release brings the tooltip back. Over a `Text`, it doesn't, but a sibling that then
grows by 6 dp does. The area gets only Moves at the unchanged position.

**Effect on Ruwel.** Ruwel does not copy it: its tooltip area starts a wait only when the pointer moves or
comes in (`rune-intui/src/ruwel/tooltip.rs`). `parity/allowed/tooltip_text_field.json` holds the
differences.

### A submenu closes when the pointer crosses another item on the way to it

- **Status:** filed upstream as [JEWEL-1507](https://youtrack.jetbrains.com/issue/JEWEL-1507)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-28, while filing #683 (keep a submenu open while the pointer moves toward it)
- **Jewel version:** 0.43.0, built from source
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Menu.kt`: every plain item deselects the open submenu as soon as it is hovered, `LaunchedEffect(it.isHovered) { if (it.isHovered) deselectSubmenu() }` (lines 567 and 582), and a submenu item selects its own submenu the same way (line 598). Nothing checks where the pointer is going.
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `Finding28SubmenuPathTest` opens a `PopupMenu` in-window, hovers its submenu item and moves the pointer in 1 px steps toward the submenu's last item. The submenu closes as soon as the pointer is over the next parent item (`docs/jewel-findings/28-submenu-path.txt`). Not measured with native popups or on screen.

**What happens.** When a submenu is open and the pointer moves diagonally toward an item lower down in
it, the pointer crosses other items of the parent menu. The first of those items that the pointer
hovers closes the submenu. If that item has a submenu of its own, that submenu opens instead.

**What should happen.** While the pointer moves toward the open submenu, the items it crosses should not
take the hover, and the submenu should stay open. This is the "safe triangle" rule of macOS menus and
most web menu libraries. The IntelliJ Platform's own Swing popups follow it: in `ListPopupImpl`
(`platform/platform-impl/src/com/intellij/ui/popup/list/ListPopupImpl.java`), `mouseMoved` changes the
selection only when `!isMovingToSubmenu(e)`. `isMovingToSubmenu` asks `MouseMovementTracker`
(`platform/util/ui/src/com/intellij/ui/MouseMovementTracker.java`), which keeps the last 4 pointer
positions and ignores moves under 2 px, and `ScreenUtil.isMovementTowards` then checks whether the
line from the previous position through the current one hits the child popup's bounds. So Jewel menus
behave differently from the IDE's own popup menus.

**How we found it.** A review of menu behaviour against the safe triangle rule, then a reading of
`Menu.kt` and of the IntelliJ Platform's `ListPopupImpl`.

**Minimal repro.** `Finding28SubmenuPathTest` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/28-submenu-path.txt`. A `PopupMenu` has New (a submenu of File, Folder and
Template), Open and Close. The test hovers New, then moves the pointer in a straight line toward the
middle of Template. The submenu closes with the pointer at (49, 49), over Open, 43 px before the
submenu's left edge.

**Effect on Ruwel.** Ruwel matches Jewel today (`rune-intui/src/ruwel/menu.rs`). #683 adds the IntelliJ
Platform's direction check to Ruwel before Jewel has it, and records that as an allowed difference until
Jewel fixes this.

### The slider uses the thumb's width for a height, and its height for a width

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [JEWEL-1483](https://youtrack.jetbrains.com/issue/JEWEL-1483)
- **Found:** 2026-11-21, by an external audit of Ruwel (#491)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Slider.kt`, line 295 (`trackYPx`) and line 154 (`requiredSizeIn(minWidth = ...)`)
- **Certainty:** read in source. Not measured, because Int UI's thumb is square.

**What happens.** Line 295 computes the vertical centre of the track as `trackYPx = thumbSize.width / 2 + thumbBorderWidth`. A vertical position should use `thumbSize.height`. Line 154 gives the slider a minimum width of `thumbSize.height * 2`, where a width should use `thumbSize.width`. Int UI's thumb is 14 × 14 dp, so neither mix-up shows. With a thumb that is not square, the track is not on the thumb's centre line, and the minimum width follows the wrong side.

**What should happen.** `trackYPx` should be `thumbSize.height / 2 + thumbBorderWidth`, and the minimum width should be `thumbSize.width * 2`.

**How we found it.** An external audit of Ruwel compared `slider.rs` with `Slider.kt`. The lines were then read in the Jewel sources.

**Minimal repro.** Give `Slider` a style whose `SliderMetrics.thumbSize` is `DpSize(14.dp, 28.dp)`. `SliderThumb` places the thumb at `top = thumbBorderWidth` (line 355), so the thumb's centre is at `14.dp + thumbBorderWidth`. The track's centre is at `7.dp + thumbBorderWidth`, so the track runs 7 dp above the thumb's centre.

**In 0.45.** Both lines use the right side of the thumb (read in source).

**Effect on Ruwel.** Ruwel takes the track's position from the thumb's height too (`slider.rs`). Ruwel has only Jewel's outer minimum width of 100 points (`SliderMinWidth`). Int UI's thumb is square, so neither change shows.

### The light slider's thumb border gets fainter on hover

- **Status:** filed upstream as [JEWEL-1494](https://youtrack.jetbrains.com/issue/JEWEL-1494)
- **Decision (2026-11-29):** File on YouTrack. The fix should make the hover border one step darker than the rest border, and still different from the pressed border (`#818594`).
- **Found:** 2026-11-21, by an external audit of Ruwel (#491)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `int-ui/int-ui-standalone/src/main/kotlin/org/jetbrains/jewel/intui/standalone/styling/IntUiSliderStyling.kt`, lines 41 and 45 (`SliderColors.light`), and lines 77 and 81 (`SliderColors.dark`)
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `Finding29SliderHoverTest` draws a `Slider`, hovers its thumb and drags it, and reads the border's pixels (`docs/jewel-findings/29-slider-hover.txt`). Whether the light value is the dark index copied by mistake is believed, not checked.

**What happens.** The light theme's thumb border is `gray(8)`, `#A8ADBD`, at rest and `gray(9)`, `#C9CCD6`, on hover. In the light ramp a higher index is lighter, so on the white thumb the border gets fainter when the pointer moves over it. The pressed border, `gray(7)`, `#818594`, is darker than both. In the dark theme the border is `gray(7)`, `#6F737A`, at rest and `gray(9)`, `#9DA0A8`, on hover, so it gets stronger on hover.

**What should happen.** Hover should make the border stronger in both themes, as it does in dark. In the light theme that is an index lower than 8, not higher. The light value looks like the dark index copied to the light ramp, but this is not confirmed.

**How we found it.** An external audit of Ruwel compared the light and dark slider colours. The values were then read in the Jewel sources and in the styling dump.

**Minimal repro.** `Finding29SliderHoverTest` (`./gradlew findingsTest` in `jewel-oracle/`), output `docs/jewel-findings/29-slider-hover.txt`. It draws a `Slider` at density 4 and reads the border 2 px outside the thumb's fill on all four sides. In light, the border is `#A8ADBD` at rest, `#C9CCD6` with the pointer over the thumb, and `#818594` while the thumb is dragged. In dark, it is `#6F737A`, `#9DA0A8` and `#868A91`.

**Effect on Ruwel.** Ruwel keeps Jewel's values: `theme/components.rs` sets `thumb_border_hovered` to `gray(9)` in both themes, and `cargo test` compares it with the dump. Nothing changes in Ruwel unless Jewel changes.

### A split layout never gets idle while its divider is held at a pane minimum

- **Status:** filed upstream as [JEWEL-1495](https://youtrack.jetbrains.com/issue/JEWEL-1495)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-21, while working on #472
- **Jewel version:** 0.43.0 (intellij-community `38b420a718f5`) with Compose 1.13.0-beta01; also
  0.42.0-263.7307.200 with Compose 1.13.0-beta01
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/SplitLayout.kt`: the drag callback
  writes `state.dividerPosition` at line 197, and `doLayout` writes it again at line 372
- **Certainty:** measured

**What happens.** While the mouse holds the divider at the first pane's minimum, Jewel writes the
divider position again in every frame, with two values that differ in the last bit of the `Float`
(`0.19277106` and `0.19277108`). So Compose never gets idle, and the app redraws without end until
the mouse button is released. In a Compose test, `waitForIdle` never returns.

**What should happen.** A divider that does not move should not change the state, and the layout
should get idle.

**How we found it.** The headless oracle ran for 7 hours at full CPU in the `split_layouts`
fixture, scenario `drag`, after the step that holds the divider far left. A write observer showed
the two writers in turn: the drag callback (`position / size`, with `position = size *
dividerPosition + dragOffset`) and the measure pass (`adjustedFirstSize / availableSpace`). The two
formulas do not round to the same `Float`. Each measure changes the layout, so Compose 1.13 sends a
synthetic move to the held pointer after it, and the draggable passes that move on as a drag of
zero, which writes again. Jewel 0.42 on Compose 1.12.1 settles in the same scenario; Jewel 0.42 on
Compose 1.13.0-beta01 hangs too. So Compose 1.13 starts the loop, and Jewel's two formulas keep it
going. At the second pane's minimum the two formulas happen to agree, and that hold settles.

**Minimal repro.** `Finding27SplitHoldLoopTest` (`./gradlew findingsTest` in `jewel-oracle/`),
output `docs/jewel-findings/27-split-hold-loop.txt`. It sends the press and moves to the scene
directly and steps the clock itself: 30 frames held at the minimum give 60 writes of the two
values, and the release stops them.

**Effect on Ruwel.** Ruwel's split layout has no such loop. The `drag` scenario of `split_layouts`
now drags far left and releases in one `up` step, so the oracle never waits for idle with the
divider held at the first minimum. The step it replaced observed the same pane size as the release
(160 px). The oracle also stops any scenario that runs longer than `oracle.scenarioTimeout` seconds
(900 by default), naming the fixture, scenario and step, instead of running for hours.

### Native popups have no border, where the IntelliJ Platform draws one

- **Status:** filed upstream as [JEWEL-1481](https://youtrack.jetbrains.com/issue/JEWEL-1481), for macOS dark, Windows and Linux. On macOS with a light theme this matches the IntelliJ Platform and is not a bug.
- **Found:** 2026-11-19, while working on the oracle's native popups (#388)
- **Jewel version:** intellij-community master `6002879340ab` (after the 0.43 changes), also 0.42.0-263.7307.200
- **Source:** Jewel: `ui/src/main/kotlin/org/jetbrains/jewel/ui/PopupShadowAndBorder.kt`, `popupShadowAndBorder`, which returns the modifier unchanged when `JewelFlags.useCustomPopupRenderer` is on. `JDialogRenderer.applyRoundedCorners` gives JBR only a corner radius, with no border colour. IntelliJ Platform: `platform/util/ui/src/com/intellij/ui/PopupBorder.java` line 39, `platform/platform-impl/src/com/intellij/ui/popup/AbstractPopup.java` lines 1301–1316, `platform/platform-impl/src/com/intellij/ui/WindowRoundedCornersManager.java`, and the `Popup` keys in `intellijlaf.theme.json`, `expUI/expUI_light.theme.json` and `expUI/expUI_dark.theme.json`
- **Certainty:** Jewel's side was measured on screen with a Spectre test (JBR 25.0.4.1, macOS 27.2.1, light theme) and read in source. The IntelliJ Platform's side was read in source only, not measured in a running IDE.

**What happens.** With the native popup renderer (`JDialogRenderer`, `-Djewel.customPopupRender=true`), menus, popup containers, tooltips and Got It balloons have no border on any OS or theme. The same modifier drops the drop shadow and the border together. On the light theme on macOS, the six outermost pixels on the left and top edges of a `PopupMenu` window are all `#FFFFFF`.

**What the IntelliJ Platform does.** Its New UI popups (`AbstractPopup`, so `JBPopupFactory` menus and lists) draw a 1 px border everywhere except on macOS with a light theme. A shadowed popup on macOS hides `PopupBorder` unless `Popup.paintBorder` is true (`PopupBorder.java:39`).

| OS and theme | IntelliJ Platform border | Drawn by |
|---|---|---|
| macOS, light | None. Only the OS window shadow. | `intellijlaf.theme.json` sets `Popup.paintBorder` for Linux and Windows only. |
| macOS, dark | 1 px, `Popup.borderColor` = `Gray4` `#43454A` | JBR rounded corners with a border colour (`AbstractPopup.java:1307`) |
| Windows 11 | 1 px. Light: `#B9BDC9` (`windowsPopupBorder`). Dark: `#43454A`. | JBR rounded corners with a border colour |
| Windows 10 | 1 px, same colours | `PopupBorder` (`Popup.paintBorder` is true on Windows) |
| Linux, X11 | 1 px, same colours | `PopupBorder` (`Popup.paintBorder` is true on Linux) |
| Linux, Wayland | 1 px, same colours | JBR rounded corners with a border colour |

**What should happen.** A native Jewel popup should draw the border where the IntelliJ Platform draws one: on macOS with a dark theme, on Windows and on Linux. On macOS with a light theme, no border matches the platform.

**How we found it.** A source study of the native popup mode for #388, then a Spectre test on Jewel master that reads the edge pixels of a `PopupMenu` window. The IntelliJ Platform's popup code and New UI themes were then read to see what the platform does.

**Minimal repro.** Run a standalone Jewel app with `-Djewel.customPopupRender=true` and a dark theme on macOS, open a `PopupMenu`, and look at its edge. There is no 1 px `#43454A` border. An IDE popup on the same Mac has one.

**Effect on Ruwel.** Ruwel's native popups should follow the IntelliJ Platform's table above. Where the oracle renders with native popups, the missing border on macOS dark, Windows and Linux should be an allowed difference that names #388 and this entry. On macOS light, the oracle and the platform agree.

### Dropdown and DropdownLink do not reopen after a click closes them, with native popups

- **Status:** filed upstream as [JEWEL-1482](https://youtrack.jetbrains.com/issue/JEWEL-1482)
- **Found:** 2026-11-19, while working on the oracle's native popups (#388)
- **Jewel version:** intellij-community master `6002879340ab` (after the 0.43 changes)
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Dropdown.kt` and `Link.kt` (`DropdownLink`): both set `skipNextClick` in `onDismissRequest` when the trigger is hovered
- **Certainty:** measured with Spectre tests (synthetic in-process input), with a control run on the in-window renderer

**What happens.** With the native popup renderer, a click on the trigger opens the menu, and a second click closes it. A third click does nothing. With the native renderer, the dismissal arrives after the click on the trigger, so `skipNextClick` stays set and swallows the next click. This happens with `Dropdown` and with `DropdownLink`.

**What should happen.** Each click on the trigger toggles the menu, so the third click opens it again. The control run with the in-window renderer does this.

**How we found it.** A source study of the native popup mode for #388, then Spectre tests on Jewel master: open, close and open again by clicking the trigger, with the flag on and with it off.

**Minimal repro.** `DropdownLink("Open menu") { selectableItem(selected = false, onClick = {}) { Text("Item") } }`, run with `-Djewel.customPopupRender=true`. Click the link three times. The menu does not open on the third click.

**Still in 0.43.** Read again in the sources of Jewel 0.43.0 (`38b420a718f5`): `Link.kt` line 349 and `Dropdown.kt` line 191 still set `skipNextClick` on a `Touch` dismissal while the trigger is hovered, and `JDialogRenderer` still dismisses a focusable popup in `invokeLater` after the release. In the headless oracle, which follows `JDialogRenderer`'s dismissal rules, `dropdown_links/pointer` in its old order (open, close by a click on the link, click again) found no Date item after the third click. That was measured on 0.42, not run again on 0.43.

**Effect on Ruwel.** Ruwel's dropdowns should toggle on every click. One scenario closed a dropdown link by clicking it and then clicked it again: `dropdown_links/pointer`. For #388 it now closes the menu with a click on the link only as its last click on the link, so the swallowed click is not in any scenario and needs no allowed difference. A new scenario that clicks a trigger again after closing its menu with a click needs an allowed difference that names #388 and this entry.

### A link in a text has no role or name in the semantics tree

- **Status:** filed upstream as [CMP-11199](https://youtrack.jetbrains.com/issue/CMP-11199)
- **Decision (2026-11-29):** Report to Compose Multiplatform (CMP), not to Jewel. Read in source: the androidx common link node (`TextLinkScope.kt:219-245`) has no role, by design. Android, iOS and web add one in their accessibility layers. CMP desktop's `ComposeAccessible.kt:450-473` has no case for a link.
- **Found:** 2026-11-17, while working on the Got It tooltip's rich body (#343)
- **Jewel version:** 0.42.0-263.7307.200, with Compose 1.12.1
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/gotit/GotItTooltipBody.kt`, `buildBodyAnnotatedString`, which wraps a link in `withLink(LinkAnnotation.Clickable(...))`
- **Certainty:** measured in the merged semantics tree the oracle reads; how a screen reader reads it was not checked

**What happens.** Compose gives each `LinkAnnotation` in a `Text` a semantics node of its own under the text's node. In the tree the oracle reads, that node has no role and no text: only its bounds, over the link's glyphs. The link's text is part of the parent text's.

**What should happen.** A link's node should say it is a link and carry its text as its name, so an accessibility tool can list the links in a text and say what each one is. Compose has no `Role.Link`. Jewel's `Link` composable uses `Role.Button`, so it does not show a link role either. On Android, iOS and the web, Compose's accessibility layers give a text link a link role. Compose Multiplatform desktop does not (read in source, see the decision above), so the fix belongs there and not in Jewel.

**How we found it.** The `got_it_body` fixture keys each body's link by its place (`DerivedKey(..., unnamed = 0)`, #341), and the tree check compares it with Ruwel's link, which has the role "link" and its text.

**Minimal repro.** `Text(buildAnnotatedString { append("Go to "); withLink(LinkAnnotation.Clickable("x") {}) { append("the docs") } })` inside `IntUiTheme`, and its tree dump: the link's node has role null and text null.

**Effect on Ruwel.** Ruwel keeps its named link. The allowed differences for the links' role and name in `got_it_body` name #343.

### A link after inline content has its node away from its text

- **Status:** filed upstream as [CMP-11200](https://youtrack.jetbrains.com/issue/CMP-11200)
- **Decision (2026-11-29):** Report to Compose Multiplatform (CMP), not to Jewel. Read in source: CMP's Skiko `SkikoParagraphBuilder.nonAndroid.kt:466-482` adds placeholders without their alternate text, and `SkikoParagraph.nonAndroid.kt:165-182` passes `AnnotatedString` offsets on unchanged. That gives the measured shift of 13 characters: (12 − 1) + (3 − 1).
- **Found:** 2026-11-17, while working on the Got It tooltip's inline content (#349, #350)
- **Jewel version:** 0.42.0-263.7307.200, with Compose 1.12.1
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/gotit/GotItTooltipBody.kt`, `buildBodyAnnotatedString`, which adds code and icons with `appendInlineContent(id, alternateText)` and a browser link with `withLink(LinkAnnotation.Url(...))`
- **Certainty:** measured in the merged semantics tree the headless oracle reads; the cause is inferred from the size of the shift

**What happens.** In the `got_it_inline` fixture's body, "Run [gradle build] [Run icon] or read the
guide ↗", the link's text draws from x 214.8 to 303.6, but the link's node is at x 296, 24 pt wide,
at the end of the line. The shift, about 81 pt, is what 13 characters of the body's text take: the
code's alternate text "gradle build" and the icon's "Run" are 15 characters, and their placeholders
take the place of 2. The node is clipped where the line ends.

**What should happen.** The link's node should cover the link's glyphs, as it does in a text with no
inline content (`got_it_body`).

**How we found it.** The fixture keys the link by its place under the body's node
(`DerivedKey(..., unnamed = 1)`, after the code's placeholder), and the tree check compared its
bounds with Ruwel's link, which sits on its glyphs.

**Minimal repro.** `Text(buildAnnotatedString { appendInlineContent("c", "gradle build"); append(" or "); withLink(LinkAnnotation.Url("https://example.com")) { append("the docs") } }, inlineContent = mapOf("c" to InlineTextContent(Placeholder(5.em, 1.em, PlaceholderVerticalAlign.TextCenter)) {}))` inside `IntUiTheme`, and its tree dump: the link's node starts past the link's glyphs.

**Effect on Ruwel.** Ruwel's link keeps its bounds on its glyphs. The allowed difference for the
link's bounds in `got_it_inline` names #350.

### An `Inside` border bleeds above the top edge of the Got It balloon's outline

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File it together with the other bugs in `BorderWithAlignmentNode`.
- **Filed with:** the ten border bugs in the entries below, in one combined issue, [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516).
- **Found:** 2026-11-17, while working on the Got It tooltip's balloon (#330, #329)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `jewel-foundation`, `org.jetbrains.jewel.foundation.modifier.BorderWithAlignmentNode.drawGenericBorder` (read in the 0.42.0 bytecode: for an `Outline.Generic` it strokes the path at twice the border's width into an offscreen bitmap and keeps the part inside the path); the outline is `createBalloonOutline` in `ui/component/gotit/GotItTooltipBalloonInternals.kt`
- **Certainty:** measured, in the headless oracle (Skia's software rasteriser) and on screen at 2x (the gate's on-screen goldens, run 44015631162)

**What happens.** `Modifier.border(Stroke.Alignment.Inside, 1.dp, color, shape)` on the Got It
balloon's outline, the rounded rectangle unioned with the arrow, draws ink outside the shape: the
row just above the top edge, away from the arrow, is about 37% covered. On a rounded rectangle, as
a `RoundedCornerShape` or as a `GenericShape` path, and on `createBalloonOutline` without its arrow,
the same border adds nothing outside the edge.

**What should happen.** An `Inside` border should stay inside the outline, whatever the outline's
kind, as it does for rectangles and rounded rectangles.

**How we found it.** The `got_it_balloon` fixture failed its chrome check by 3.9% to 4.8%, almost all
on the row above the balloon's top edge. Scratch fixtures in the oracle took the balloon apart:
only the border on the outline with the arrow darkens that row.

**Minimal repro.** In an oracle fixture at density 2, on `#F7F8FA`, a 165 by 48 dp `Box` with
`.dropShadow(shape, Shadow(1.dp, Color(0xFF27282E), DpOffset(0.dp, 0.5.dp)))`, then
`.border(Stroke.Alignment.Inside, 1.dp, Color(0xFF27282E), shape)` and `.background(Color(0xFF27282E), shape)`, where
`shape` returns `createBalloonOutline(size, layoutDirection, density, 16.dp, 8.dp, 8.dp, GotItBalloonPosition.BELOW, 24.dp)`.
The pixel 1 px above the top edge, away from the arrow, has red 170; without the border it is 212,
as it is with the border and an arrow height of 0.

**Effect on Ruwel.** Ruwel draws the balloon's body as an element with Rune's rounded rectangle,
shadow and border, and its arrow as a triangle over it, so it has no bleed; its shadow matches
Jewel's there. The difference is recorded as allowed differences in `got_it_balloon`, owned by #329.

### A generic outline with `expand` throws `NotImplementedError`

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `foundation/src/main/kotlin/org/jetbrains/jewel/foundation/modifier/Border.kt`, `drawGenericBorder`: `TODO("Not implemented for generic border")` (line 362 in the checkout we read).
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-expand-crash.txt`), and read in source

`Inside` without `expand` delegates to Compose's own border. So the border bugs below sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** `Modifier.border(alignment, width, color, shape, expand)` with a generic outline (a `GenericShape`, a cut corner, the Got It balloon) and a non-zero `expand` throws `NotImplementedError` ("Not implemented for generic border") in some cases, and the composition fails. We measured three cases on a 40 dp element with a 4 dp border: `Center` with `expand` +1 dp, `Inside` with +1 dp, and `Outside` with -1 dp. The same three calls with a `RoundedCornerShape` draw. `Outside` with `expand` +1 dp on a generic outline draws.

**What should happen.** A generic outline should draw with any `expand`, as a rounded rectangle does. If it cannot, Jewel should say so in its documentation and not fail at draw time.

**How we found it.** We measured every alignment and `expand` on a path outline, after the Got It balloon showed that the generic path has its own code.

**Minimal repro.** `genericBorderWithExpandThrowsNotImplemented` in `jewel-oracle/src/findings/kotlin/findings/BorderBreakTest.kt`. Run it with `./gradlew findingsTest -x findingsCoroutines --tests 'findings.BorderBreak*'` in `jewel-oracle/`. Output: `docs/jewel-findings/border-break-expand-crash.txt`.

| Left: a generic outline throws (blank); right: the rounded rectangle, which draws |
| --- |
| ![Generic outline throws](jewel-findings/img/border_expand-crash.png) |

**Effect on Ruwel.** Ruwel does not use `expand` on a generic outline. No allowed difference is needed.

### A semi-transparent colour on an `Outside` border of a generic outline is drawn at alpha squared

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, `drawGenericBorder`: the offscreen bitmap is `Alpha8` for a solid colour, and the colour's alpha is applied twice (once into the mask, once by the tint). Read in source (lines 338 to 399).
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-alpha.txt`); the cause is read in source and not separately tested

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** An `Outside` border of 4 dp in red with alpha 0.5, on a generic outline, draws `#FFFFBFBF` on a white page. The same border on `RectangleShape` draws `#FFFF7F7F`. Red at alpha 0.5 on white is `#FF7F7F`, so the generic path is wrong. The cover is alpha squared: at alpha 0.2 it is 0.039 and at alpha 0.8 it is 0.639.

**What should happen.** The border should have the alpha of its colour, as it has on a rectangle.

**How we found it.** We drew the same border on a rectangle and on a path with the same outline, and compared pixels.

**Minimal repro.** `semiTransparentGenericOutsideBorderIsAlphaSquared` in `BorderBreakTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-alpha.txt`.

| Left: generic outline; right: rectangle |
| --- |
| ![Alpha squared](jewel-findings/img/border_alpha-squared.png) |

**Effect on Ruwel.** Ruwel matches the rectangle's colour. A fixture on a generic outline with a semi-transparent border would need an allowed difference.

### A wider `Outside` border on a generic outline is cut off by a stale bitmap cache

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, `BorderCache.drawBorderCache`: the offscreen bitmap is reused when the element's `size` fits it (lines 419 to 437), but its size comes from the path bounds plus the border. Read in source.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-stale-cache.txt`)

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** On a 40 dp element with an `Outside` border on a generic outline, we change the width from 2 dp to 20 dp. The new border draws into the old, smaller bitmap. The ink is 44 by 44 px. A fresh 20 dp border on the same element has 80 by 80 px of ink (40 dp plus 20 dp on each side).

**What should happen.** The bitmap should be made again when the border needs more room. The border should look the same as one drawn fresh.

**How we found it.** A scratch test changed the width of a live border and compared it with a new one.

**Minimal repro.** `widerOutsideBorderOnGenericIsCutByStaleBitmap` in `BorderBreakTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-stale-cache.txt`.

| Left: after the change from 2 dp to 20 dp; right: a fresh 20 dp border |
| --- |
| ![Stale cache](jewel-findings/img/border_stale-cache.png) |

**Effect on Ruwel.** Ruwel draws the full width. A fixture that changes a generic border's width at run time would need an allowed difference.

### `Center` and `Outside` widths are clamped to half the element's smaller side

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, the draw cache (line 223): `min(width.toPx(), size.minDimension / 2).coerceAtLeast(1f)`, for every alignment. Read in source.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-width-clamp.txt`)

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** The clamp is right for `Inside`, where the border cannot be wider than half the element. `Center` and `Outside` do not need that room, but they are cut as well. On a 20 dp element with a 20 dp border at density 1, `Outside` draws 40 px of ink where 60 px is expected (20 px of element plus 20 px on each side). `Center` draws 30 px where 40 px is expected.

**What should happen.** Only `Inside` should clamp the width.

**How we found it.** We compared the border with `Modifier.border` of Compose on a bigger rectangle that has the expected ink.

**Minimal repro.** `outsideAndCenterWidthIsClampedToHalfTheElement` in `BorderBreakTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-width-clamp.txt`.

| Left: Jewel's `Outside` border; right: the expected one |
| --- |
| ![Width clamp](jewel-findings/img/border_width-clamp.png) |

**Effect on Ruwel.** Ruwel does not clamp `Center` or `Outside`. A fixture with a border wider than half the element would need an allowed difference.

### `Outside` rounds a corner that has a zero radius

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, `drawRoundedBorder`: `grow(expandWidthPx + halfStroke)` adds half the width to every radius, including a radius of 0 (lines 293 to 297). Read in source.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-zero-radius.txt`)

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** `Outside` with 8 dp on `RoundedCornerShape(0.dp)` draws a rounded outer corner. At the pixel 1 px inside the square corner, (13, 13) on an 80 dp page, the rectangle gives red and `RoundedCornerShape(0.dp)` gives white. 88 pixels differ, up to 255 per channel. A single zero among other radii, `RoundedCornerShape(0.dp, 12.dp, 12.dp, 12.dp)`, also gets a rounded top-left corner.

**What should happen.** A square corner should stay square, as it does for `RectangleShape`.

**How we found it.** We compared `RoundedCornerShape(0.dp)` with `RectangleShape` in all alignments.

**Minimal repro.** `zeroRadiusCornerIsRoundedOnOutside` in `BorderBreakTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-zero-radius.txt`.

| Left: `RoundedCornerShape(0.dp)`; right: `RectangleShape` |
| --- |
| ![Zero radius](jewel-findings/img/border_zero-radius-outside.png) |

**Effect on Ruwel.** Ruwel keeps square corners. Showcase and fixtures use `RectangleShape` for square corners.

### `Inside` and `Center` with `expand` differ between `RoundedCornerShape(0.dp)` and `RectangleShape`

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, `drawRoundedBorder`: `grow` with a negative amount makes a zero radius negative (lines 293 to 297). Read in source.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-zero-radius.txt`, the same file as the entry above)

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** With `expand` 2 dp and a 4 dp border on a 40 dp element, `RoundedCornerShape(0.dp)` and `RectangleShape` should look the same. They do not. For `Inside`, 12 pixels differ, up to 171 per channel. For `Center`, 28 pixels differ, up to 255. The radius becomes negative when the rectangle shrinks.

**What should happen.** A negative radius should be clamped to 0. Both shapes should draw the same.

**How we found it.** Same comparison as in the entry above, with `expand` set.

**Minimal repro.** The `Inside` and `Center` loop in `zeroRadiusCornerIsRoundedOnOutside` in `BorderBreakTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-zero-radius.txt`.

**Effect on Ruwel.** Ruwel clamps the radius at 0. A fixture with `expand` and a zero radius would need an allowed difference.

### The same `width` gives a different border thickness for each alignment

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Inside` without `expand` delegates to Compose's `Modifier.border`, which rounds the width up to whole pixels. `Center` and `Outside` use the width as it is (`Border.kt` in `jewel-foundation`). Read in source.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-fractional-width.txt`)

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** At density 1.5, a 1 dp border is 1.5 px wide. `Inside` draws 2.00 px, `Center` 1.51 px and `Outside` 1.50 px. The numbers are the same on a rectangle and on a 6 dp rounded rectangle.

**What should happen.** The same `width` should draw the same thickness for every alignment.

**How we found it.** We measured the coverage of a row across the border for each alignment.

**Minimal repro.** `fractionalWidthDiffersBetweenInsideAndOtherAlignments` in `BorderBreakTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-fractional-width.txt`.

| Left: `Inside`; right: `Outside` |
| --- |
| ![Fractional width](jewel-findings/img/border_fractional-width.png) |

**Effect on Ruwel.** Ruwel follows each alignment as Jewel draws it. The difference only shows at fractional densities.

### A gradient on a generic outline is sized to the offscreen bitmap, not to the element

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, `drawGenericBorder`: the brush is drawn into an offscreen bitmap that has the size of the path bounds plus the border. Read in source.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-gradient.txt`)

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** A red-to-blue linear gradient on an `Outside` 4 dp border of a 60 dp element gives different pixels for a path and for a rectangle. 907 pixels differ, up to 255 per channel. At the bottom-right border pixel (81, 81), the path gives `#FF1800E7` and the rectangle gives `#FF0000FF`.

**What should happen.** The gradient should be sized to the element, as on a rectangle.

**How we found it.** We drew the same gradient on a path and on `RoundedCornerShape(0.dp)` and compared pixels.

**Minimal repro.** `gradientOnGenericOutlineIsSizedToTheBitmap` in `BorderBreakTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-gradient.txt`.

| Left: generic outline; right: rectangle |
| --- |
| ![Gradient size](jewel-findings/img/border_gradient-bitmap-size.png) |

**Effect on Ruwel.** Ruwel sizes the gradient to the element. A fixture with a gradient border on a path would need an allowed difference.

### `Outside` on a generic path is smeared at fractional densities

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, `drawGenericBorder`: `translate(pathBounds.left, pathBounds.top) { drawImage(...) }` (line 399). For `Outside`, `pathBounds.left` is the element's edge minus the border width, which is a fractional pixel offset at a fractional density. Read in source; the measured fractions below agree.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-resample.txt`)

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** We compared an `Outside` 3 dp border on a path with an exact reference drawn without a bitmap. The reference first matches Jewel's rectangle and rounded rectangle at densities 1 and 2. At densities 1.25, 1.5 and 1.75 the path differs by up to 111 per channel (at density 1.5, 480 pixels differ on a rectangular path). The bitmap origin has a fraction of 0.25, 0.5 and 0.75 pixels there. At densities 1, 2 and 3 the rectangular path is exact. The rounded path also differs a little at those densities (up to 47), which the offset does not explain.

**What should happen.** The bitmap should be drawn at a whole pixel, or the border should be drawn without a bitmap, so the result does not depend on the density.

**How we found it.** We ran the same border at six densities against an exact reference.

**Minimal repro.** `genericOutsideBorderIsSmearedAtFractionalDensity` in `jewel-oracle/src/findings/kotlin/findings/BorderBreakResampleTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-resample.txt`.

| Left: Jewel at density 1.5; right: the exact border |
| --- |
| ![Resampling](jewel-findings/img/border_resample.png) |

**Effect on Ruwel.** Ruwel draws at the pixel grid. A fixture with a generic `Outside` border at a fractional density would need an allowed difference.

### `Outside` cuts a spike's miter tip, because the bitmap is sized to the path bounds plus the border

- **Status:** filed upstream as [JEWEL-1516](https://youtrack.jetbrains.com/issue/JEWEL-1516) (combined issue)
- **Decision (2026-11-29):** Hold. File all border bugs in one issue.
- **Found:** 2026-11-29, while measuring the border modifier after the Got It balloon entry above (#330)
- **Jewel version:** 0.43.0, built from source (intellij-community `38b420a718f5`), with Compose 1.13.0-beta01
- **Source:** `Border.kt` in `jewel-foundation`, `drawGenericBorder`: the offscreen bitmap has the size of the path bounds plus the border width. A miter join at a sharp corner reaches further than the border width, so the tip leaves the bitmap. Read in source; the measured rows below agree.
- **Certainty:** measured headless on Jewel 0.43.0 (`docs/jewel-findings/border-break-spike.txt`); the cause is read in source and not separately tested

`Inside` without `expand` delegates to Compose's own border. So the border bugs sit in `Center`, `Outside`, and `Inside` with `expand`.

**What happens.** On the Got It balloon's arrow tip, with `Outside` at 4 dp, the topmost ink row of the tip is 22, 44 and 66 at densities 1, 2 and 3. The exact rows are 21, 41 and 62. The tip is cut. 29, 65 and 90 pixels differ from the exact border, with a channel difference of up to 247, 255 and 255.

**What should happen.** The tip should reach its full miter length, as it does when the border is drawn without a bitmap.

**How we found it.** We compared Jewel's border on the arrow with an exact reference, after a prototype without the bitmap drew the tip further out than Jewel did.

**Minimal repro.** `spikeTipIsCutByTheBitmap` in `jewel-oracle/src/findings/kotlin/findings/BorderBreakPrototypeTest.kt` (same command as above). Output: `docs/jewel-findings/border-break-spike.txt`.

| Jewel (left) cuts the tip; the exact border (right) does not |
| --- |
| ![Spike tip](jewel-findings/img/border_spike-tip.png) |

**Effect on Ruwel.** Ruwel draws the balloon's arrow as its own triangle, so the tip is not cut. A fixture that draws a sharp generic outline with `Outside` would need an allowed difference.

## A border without the offscreen bitmap (prototype)

**Result.** The prototype `BorderNoBitmapPrototype.kt` fixes all ten border bugs above, and the Got It bleed. It is evidence for the upstream issue. It is not Ruwel code, and Ruwel does not use it.

**Where it is.** `jewel-oracle/src/findings/kotlin/findings/BorderNoBitmapPrototype.kt`. The test `BorderBreakPrototypeTest.kt` runs each bug case against it. Run it with `./gradlew findingsTest -x findingsCoroutines --tests 'findings.BorderBreak*'` in `jewel-oracle/`. All 15 tests pass.

### What the prototype changes

The numbers come from `docs/jewel-findings/border-proto-bugs.txt` and `border-break-spike.txt`.

| Bug | Jewel | Prototype |
| --- | --- | --- |
| 1. A generic outline with `expand` | Throws in three of four cases | Draws, and equals Jewel's rounded rectangle (0 px differ) |
| 2. Alpha 0.5 on `Outside` | `#FFFFBFBF` | `#FFFF7F7F`, the exact colour |
| 3. Width from 2 dp to 20 dp | Ink 44 x 44 px | Ink 80 x 80 px, as a fresh border |
| 4. Width clamp, 20 dp border on 20 dp | `Outside` 40 px, `Center` 30 px | `Outside` 60 px, `Center` 40 px, as expected |
| 5. Zero radius with `Outside` | Rounded: pixel (13, 13) is white | Square: pixel (13, 13) is red, 0 px differ from `RectangleShape` |
| 6. Zero radius with `expand` | `Inside` 12 px differ, `Center` 28 px | 0 px differ for both |
| 7. 1 dp at density 1.5 | `Inside` 2.00, `Center` 1.51, `Outside` 1.50 px | 2.00 px for all three |
| 8. Gradient on a generic outline | 907 px differ from a rectangle | 0 px differ from the prototype's own rectangle |
| 9. `Outside` at fractional densities | Up to 111 per channel | Rectangular path exact (0 px differ); rounded path up to 47 (see below) |
| 10. Spike tip, density 1, 2, 3 | Tip row 22, 44, 66 (exact 21, 41, 62) | Tip row 21, 41, 62, 0 px differ |
| Got It bleed, density 1 and 2 | Pixel above the top edge is `#FFCACACB` | `#FFFFFFFF`, as with no border |

On bug 7 the prototype uses Compose's width rounding for every alignment: `Dp.Hairline` gives 1 px, and any other width gives `ceil(width.toPx())`. `Inside` in Jewel already does this.

### How it works

- **Rectangles and rounded rectangles:** one exact stroke, drawn straight on the canvas.
- **Generic outlines:** a clip, plus a stroke of twice the width. The clip keeps the half that belongs to the chosen alignment.
- **`expand`:** a `Path.op` difference, so a generic outline works with `expand`.
- **Width:** one rule for all alignments. There is no clamp for `Center` and `Outside`.
- **No bitmap:** nothing is cached at a size, so bugs 3, 8, 9 and 10 cannot happen.

![The prototype with expand](jewel-findings/img/border_proto-expand.png)

![The Got It balloon with the prototype](jewel-findings/img/border_proto-gotit.png)

### Where it is worse

The prototype has more antialiasing error on generic curves than a path drawn exactly. Measured in `border-proto-bugs.txt` (bug 9): on a rounded path the difference from an exact border is 88 pixels and up to 47 of 255 at density 1. Jewel's own rounded path has about the same error at those densities (up to 47, bug 9 above), so this is not a regression. On a headless Metal surface, the prototype is within 13/255 of an exact circle (`border-proto-parity.txt`, density 1 `Inside`), where Jewel is exact.

### Mixed radii: Jewel was right, and the prototype was fixed

For radii of 0, 12, 4 and 8 dp, Jewel's `Inside` is exact. Its `Center` and `Outside` are not: at density 2, `Outside` differs from an exact ring by 97 px, up to 255. The prototype first did not match the exact ring here. We fixed it with a centre-line stroke when all corners have the same radius and a fill (outer minus inner) otherwise. The test `mixedRadiiAgainstExactRing` now shows 0 px differ from the exact ring for all three alignments at density 1 and 2 (`docs/jewel-findings/border-break-mixed-radii.txt`).

### Rough cost

The prototype was cheaper to repaint in both runs. We measured headless, with `captureToImage` in each render (1200 renders, a 120 x 120 dp page at density 2). The border cost is the median minus a baseline with no border. The numbers move from run to run, so treat them as an order of magnitude.

| Run | Jewel repaint | Prototype repaint | Jewel width change | Prototype width change |
| --- | --- | --- | --- | --- |
| Committed (`border-proto-cost.txt`) | 104 us | 76 us | 132 us | 80 us |
| A second run on the same machine | 208 us | 112 us | 147 us | 163 us |

On repaint, Jewel needs about 105 to 210 us and the prototype about 75 to 110 us. When the width changes at every render, the prototype was faster in one run and slower in the other, so we do not claim a difference there. This is a headless test and not a profile of a real window.

### Bare `Checkbox` and `TriStateCheckbox` expose no accessible name

- **Status:** not a Jewel bug
- **Decision (2026-11-29):** Not a Jewel bug. This entry is now a usage note.
- **Found:** 2026-11-16, while working on #314 (runtime accessibility and painter lint checks)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Checkbox.kt`, `Checkbox` (lines 86 to 115), `TriStateCheckbox` (lines 146 to 175), and `CheckboxImpl`'s `content == null` branch (lines 487 to 501)
- **Certainty:** read in source and measured in the `checkboxes` parity fixture

**What happens.** `Checkbox` and `TriStateCheckbox`, the checkbox overloads without a row label, take no `contentDescription` parameter. In `CheckboxImpl`, the `content == null` branch wraps `CheckBoxImage` and the focus outline in `Box(modifier = toggleableModifier.then(checkboxBoxModifier))`, where `toggleableModifier` attaches `triStateToggleable(..., role = Role.Checkbox)` with no `contentDescription` and no text child. Unless the caller manually chains `Modifier.semantics { contentDescription = ... }`, accessibility tools see a focusable checkbox with no name.

**Usage note.** This is how Jewel is meant to work. A bare checkbox is a building block, not a full control. The control that puts it in a row with its content must give that row its accessible name, for example with `Modifier.semantics { contentDescription = ... }` or with a text child. `CheckboxRow` does this with its label.

**How we found it.** Ruwel's layout linter (`a11y-unnamed-control` rule, #314) flagged `cb_bare`, `cb_bare_tri`, `dark_cb_bare`, and `dark_cb_bare_tri` in the `checkboxes` parity fixture as enabled checkboxes with empty accessible names.

**Minimal repro.** Draw `Checkbox(checked = false, onCheckedChange = {}, modifier = Modifier.testTag("cb_bare"))` inside `IntUiTheme`, or inspect `cb_bare` in `CheckboxesFixture.kt`. The semantics node has `Role.Checkbox` and `ToggleableState.Off`, with neither `ContentDescription` nor `Text`.

**Effect on Ruwel.** Ruwel's `bare_checkbox` and `bare_tri_state_checkbox` (`rune-intui/src/ruwel/checkbox.rs`) take a `label: &'static str` argument for accessibility, which showcase callers set. The `checkboxes` parity fixture (`rune-intui/parity/src/fixtures/checkboxes.rs`) passes `""` so its accessibility tree matches `CheckboxesFixture.kt`, and `parity/allowed_lint.json` records `checkboxes-bare-unnamed` under owner #323.

### A slider at its minimum draws its filled track 2 dp past the left edge

- **Status:** filed upstream as [JEWEL-1508](https://youtrack.jetbrains.com/issue/JEWEL-1508)
- **Decision (2026-11-29):** File on YouTrack, narrowed to the filled track's round cap at the minimum. Measured headless at density 2 on a 200 dp slider.
- **Found:** 2026-11-15, while working on #278 (layout linter, PR #288)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Slider.kt`, the `Canvas` block in `SliderImpl`: `activeTrackStart` and `activeTrackEnd` (lines 317 to 330)
- **Certainty:** read in source, measured in the `sliders` parity fixture, and measured headless at density 2 on a 200 dp slider (2026-11-29)

**What happens.** `SliderImpl` starts its filled track at `trackStart.x` (`thumbWidthPx / 2`, 7 dp in Int UI) and ends it at `trackStart.x + (trackEnd.x - trackStart.x) * positionFractionEnd - thumbWidthPx / 2`. At `positionFractionEnd = 0`, `activeTrackEnd.x` is 0 dp, so `drawLine` runs backwards from 7 dp to 0 dp with `StrokeCap.Round` and a 4 dp stroke. Because `Canvas(modifier)` does not clip to its bounds, the round cap at 0 dp extends 2 dp past the slider's left edge, to `x = -2 dp`. This happens at the minimum only.

Two other overhangs are not part of this finding. At the maximum, the filled track ends 14 dp before the right edge, so it stays inside. The thumb's 1 dp border overhangs the slider at both ends. That is intended: Jewel draws some things outside a component's bounds for visual alignment, as it does for focus rings.

**What should happen.** When the thumb's inner edge has not passed `trackStart.x`, the filled segment has zero length and should not draw backwards past the start of the track.

**How we found it.** Ruwel's layout linter (`escape` rule, #278) flagged the filled track of `sl` at value 0 in the `sliders` fixture (`real_sl_*` scenes) as extending 2 pt past the left edge of its slider box.

**Minimal repro.** Draw `Slider(value = 0f, onValueChange = {}, modifier = Modifier.width(200.dp))` inside `IntUiTheme` with `16.dp` horizontal padding so the overhang sits inside the window, or inspect `real_sl_home` in `scenarios/sliders/keyboard.json`. At `value = 0f`, `activeTrackStart.x` is `7.dp` and `activeTrackEnd.x` is `0.dp`, with a `2.dp` round cap at `[-2.dp, 0.dp]`.

**Effect on Ruwel.** Ruwel copies Jewel, the parity oracle: `slider` in `rune-intui/src/ruwel/slider.rs` draws the same backwards line (`{key}_fill`), and `parity/allowed_lint.json` records the 2 pt `escape` on `sliders` (`sliders-zero-cap-overhang`, owner #290). If Jewel fixes this, Ruwel clamps the filled line and removes the allowance.

### The indeterminate progress bar's highlight is 140 pixels wide on every display

- **Status:** filed upstream as [JEWEL-1496](https://youtrack.jetbrains.com/issue/JEWEL-1496)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-14, while working on #168 (animations at fixed times)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/LinearProgressBar.kt`, `IndeterminateHorizontalProgressBar`: the draw scope computes `x = highlightWidth.value * animatedProgress` and draws the gradient from `x` to `x + highlightWidth.value` (lines 119 to 128)
- **Certainty:** `Finding26HighlightPixelsTest` measures this, and the parity run of #168 shows it at 2x

**What happens.** The bar takes the style's `indeterminateHighlightWidth`, 140 dp, but its draw
scope uses the number 140 as pixels. On a 1x display the highlight is 140 dp wide, as the style
says. On a 2x display it is 140 pixels, which is 70 dp, and it moves half as far in dp in each
cycle.

**What should happen.** The draw scope should convert the width with `highlightWidth.toPx()`, so
the highlight is 140 dp wide and moves 280 dp a cycle on every display, as the style describes.

**How we found it.** The parity run of #168 compares the bar at fixed times. Ruwel's highlight, drawn
140 points wide, was twice as wide as Jewel's on the 2x oracle.

**Minimal repro.** `Finding26HighlightPixelsTest` in `jewel-oracle/src/findings/`, output
`docs/jewel-findings/26-highlight-pixels.txt`. It draws a 400 dp bar at density 1 and at density 2
on its first frame and finds the darkest column, where the highlight colour is. It is 140 pixels in
at both densities: 140 dp at 1x and 70 dp at 2x.

**Effect on Ruwel.** Ruwel copies Jewel, the parity oracle: `indeterminate_stops` in
`rune-intui/src/ruwel/progress_bar.rs` divides the width by the display scale, so the highlight is
140 pixels wide too. If Jewel fixes this, that division goes.

### Speed search: an off-screen match stops the headless test when matching runs on `Dispatchers.Default`

- **Status:** filed upstream as [JEWEL-1509](https://youtrack.jetbrains.com/issue/JEWEL-1509)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-12, while working on #239 (speed search on a list)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/search/SpeedSearchableLazyColumn.kt`: the `dispatcher` parameter (default `Dispatchers.Default`, line 133), and the scroll effect, whose upstream flows run with `flowOn(dispatcher)` and which calls `scrollToItem` (lines 353-446)
- **Certainty:** measured in the headless oracle only

**What happens.** In the headless oracle (`runComposeUiTest`), typing a text whose only match lies
below the rows that show stops the test with "multithreaded access to SnapshotStateObserver" when the
list matches on its default dispatcher. A match among the visible rows doesn't, because the effect
then only changes the selection and doesn't scroll.

**What should happen.** The scroll should run on the composition's thread whichever dispatcher the
matching uses. In a real window the effect collects on the composition's dispatcher, so the call to
`scrollToItem` may well be safe there, and the headless test clock may be what lets a background
thread reach it.

**How we found it.** The `off_screen` scenario of the `speed_search_lists` fixture typed "url",
whose one match, `UrlUtils.kt`, lies below the 10 rows that show, and the oracle crashed at that
step.

**Minimal repro.** In `jewel-oracle/src/main/kotlin/fixtures/SpeedSearchListsFixture.kt`, drop the
`dispatcher = dispatcher` argument and run the oracle on the `off_screen` scenario.

**Effect on Ruwel.** None on Ruwel itself, which matches on the window's thread. The fixture passes
the composition's own dispatcher to `SpeedSearchableLazyColumn`, so the matching runs on the test
clock and every step's observation sees its result. To settle whether Jewel is at fault, the same
scenario has to run in a real window with the default dispatcher.

### The speed-search matcher's documentation gives inclusive ranges, but it returns half-open ones

- **Status:** filed upstream as [JEWEL-1497](https://youtrack.jetbrains.com/issue/JEWEL-1497)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-12, while working on #221 (the speed-search matcher)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `foundation/src/main/kotlin/org/jetbrains/jewel/foundation/search/SpeedSearchMatcher.kt`, the KDoc of `exactSubstringMatcher` and `patternMatcher`
- **Certainty:** measured. Jewel's matcher returns `0 until 3` for the first example, as its tests expect.

**What happens.** The KDoc says that `exactSubstringMatcher("foo")` gives `[0..3]` for "foobar", and that `patternMatcher("foo")` gives `[0..2, 3..4]` for "foboar". In Kotlin, `0..3` includes 3, so it would cover four characters. The code returns `0 until 3`, three characters, and Jewel's tests expect that.

**What should happen.** The examples should say `0 until 3` (or `[0, 3)`), so that a reader who highlights the ranges doesn't take one character too many.

**How we found it.** While we ported the matcher to Rust (#221), we found that the examples disagree with Jewel's tests and with the dump of Jewel's own results.

**Minimal repro.** `SpeedSearchMatcher.exactSubstringMatcher("foo").matches("foobar")` returns `Match(ranges=[0..2])`, which Kotlin prints for `0 until 3`.

**Effect on Ruwel.** None: Ruwel follows the code and returns `0..3` as a Rust range, which excludes 3.

### Tab cannot leave a lazy tree without visiting every node's chevron

- **Status:** filed upstream as [JEWEL-1510](https://youtrack.jetbrains.com/issue/JEWEL-1510)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-12, while working on #212 (lazy trees)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `foundation/src/main/kotlin/org/jetbrains/jewel/foundation/lazy/tree/BasicLazyTree.kt`, the chevron's `Modifier.clickable` (lines 218-227)
- **Certainty:** measured headless with Compose's test input. A real keyboard should behave the same way, but this was not tested.

**What happens.** A node's chevron is a `clickable`, and on the desktop a `clickable` takes keyboard focus. After Tab focuses a `LazyTree`, each further Tab moves to the next node's chevron, in tree order, scrolling the tree to reach chevrons out of view; only after the last one does focus leave the tree. Nothing shows which chevron has focus (`indication = null`), the tree draws its selection as inactive meanwhile, and Space or Enter on a focused chevron opens or closes its node and calls `onElementDoubleClick`. A row's text is not a Tab stop, because the list's item sets `canFocus = false`.

**What should happen.** Almost certainly, Tab should leave the tree in one step, as it leaves a list, with the arrow keys moving inside it: a tree of a hundred nodes takes a hundred Tabs to get past, with no visible focus on the way. The chevron could set `focusProperties { canFocus = false }`, as the list's items do.

**How we found it.** In the first version of the `trees` keyboard scenario, Tab was meant to move the focus from the light tree to the dark one. Jewel kept the focus inside the light tree instead, and the next Right moved the light tree's selection. We then pressed Tab six times in a headless run, and the focus went to the chevrons of src, main, test, res and docs in turn. When we pressed Space twice on the last chevron, Jewel reported two double clicks.

**Minimal repro.** A `LazyTree` of a few open nodes in `IntUiTheme`. Press Tab, then Tab again, and read the focused semantics node: the first node's chevron, 16 by 16 points. The scenario is `scenarios/trees/keyboard.json`.

**Effect on Ruwel.** Ruwel follows Jewel: each chevron is a Tab stop with no ring, and Space or Enter on it toggles and reports a double click (`rune-intui/src/ruwel/lazy_tree.rs`). Jewel's chevron has no name, so a screen reader says nothing useful there. Ruwel's is called "Expand" or "Collapse" (#410). Rune's Tab reaches only the rows it has built (the viewport and up to two viewports either side), while Jewel's lazy column composes rows further on to find the next chevron. docs/lists.md says so, and the scenario's Tab steps stay on rows that show.

### A tree row that can open is named "expanded" or "collapsed" for a screen reader

- **Status:** not filed
- **Found:** 2026-12-29, while working on #520 (the names of merged nodes)
- **Jewel version:** 0.45.0
- **Source:** `foundation/src/main/kotlin/org/jetbrains/jewel/foundation/lazy/tree/BasicLazyTree.kt`: a row that can open sets the content description "expanded" or "collapsed" on itself (line 189), and merges the text inside it.
- **Certainty:** the row's text and description were measured in the `trees` and `speed_search_trees` parity fixtures. Which of the two a screen reader gets was read in the source of Compose for desktop, and not heard in a real screen reader.

**What happens.** A row that can open has both a text, such as "main", and the content description "expanded" or
"collapsed". Compose for desktop gives a node's content description as its name, and its text only when there is no
description (`getAccessibleName` in `ComposeAccessible.kt`). So the name of the row is "collapsed", and the folder's own
name is not in it. Rows that cannot open have no description, and keep their name.

**What should happen.** The name should be the row's text, and expanded or collapsed should be its state.

**Minimal repro.** Draw a `LazyTree` with one folder and read the row's semantics: `Text` is the folder's name and
`ContentDescription` is "collapsed".

**Effect on Ruwel.** None. Ruwel names a row by its text. The oracle takes a node's text before its description, so that
the comparison expects that name.

### A selectable list's key actions can index past the end after its rows change

- **Status:** filed upstream as [JEWEL-1498](https://youtrack.jetbrains.com/issue/JEWEL-1498)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-12, while working on #207 (selectable lists, PR #209)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `foundation/src/main/kotlin/org/jetbrains/jewel/foundation/lazy/SelectableLazyColumn.kt`, the `LaunchedEffect(container, state.selectedKeys)` (lines 288-311), and `SelectableColumnOnKeyEvent.kt` (lines 32, 106, 163, 173 and 194)
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29) for Shift+Up in a `SelectableLazyColumn`: `Finding30ListAnchorTest` throws `IndexOutOfBoundsException` (`docs/jewel-findings/30-list-anchor.txt`). The other key actions and the lazy tree are read in source only.

**What happens.** When the app removes rows from a `SelectableLazyColumn` and none of the selected rows is left, the list keeps its keyboard anchor (`lastActiveItemIndex`) where it was, which can be past the end of the shorter list. The next Shift+Up or Shift+Home reads `keys[index]` at that index (lines 106 and 32), and Page Up reads `keys[targetIndex]` (line 163), which throw `IndexOutOfBoundsException`. Shift+Page Up and Shift+Page Down call `keys.subList` with that index (lines 173 and 194), which throws too. A lazy tree inherits this: Left and Right read `keys[state.lastActiveItemIndex ?: 0]` (`foundation/.../lazy/tree/DefaultTreeViewOnKeyEvent.kt`, lines 12 and 26), so after its visible rows shrink, for example when the app gives it a smaller tree, they throw the same way. This was found while porting the tree (#212) and is read in source only.

**What should happen.** The anchor should move to a row that is still in the list, or be cleared, when the rows change, so that every key action starts from a valid index.

**How we found it.** A review of Ruwel's port (PR #209) noted that its anchor could outlive a shorter list. Jewel's effect on the key-to-index map moves an anchor that isn't selected to the first selected row, but it does nothing when no selected row is left. The actions above then index with the old anchor; plain Up and Down use `getOrNull` and are safe.

**Minimal repro.** `Finding30ListAnchorTest` (`./gradlew findingsTest` in `jewel-oracle/`), output `docs/jewel-findings/30-list-anchor.txt`. A `SelectableLazyColumn` of 20 rows: click the last row, then reduce the rows to 5 and clear `state.selectedKeys`. `lastActiveItemIndex` stays 19. Plain Up does nothing wrong. Shift+Up throws `IndexOutOfBoundsException: Index 18 out of bounds for length 5` in `onExtendSelectionWithPreviousItem` (`SelectableColumnOnKeyEvent.kt:106`).

**Effect on Ruwel.** Ruwel applies Jewel's effect when the rows or the selection change, and also drops an anchor past the end of the list, so the next key starts from the first row (`reconcile_anchor` in `rune-intui/src/ruwel/list_selection.rs`; docs/lists.md). Ruwel's tree reconciles its anchor the same way before Left and Right (`rune-intui/src/ruwel/lazy_tree.rs`).

### Focusing a selectable list with Tab sets its anchor but selects nothing

- **Status:** filed upstream as [JEWEL-1499](https://youtrack.jetbrains.com/issue/JEWEL-1499)
- **Decision (2026-11-29):** File on YouTrack, with what was measured against a Swing `JList` (below).
- **Found:** 2026-11-12, while working on #207 (selectable lists, PR #209)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `foundation/src/main/kotlin/org/jetbrains/jewel/foundation/lazy/SelectableLazyColumn.kt`: the `onPreviewKeyEvent` handler (around line 437 in 0.42.0, line 434 in the current tree) and `LaunchedEffect(isFocused)` (lines 314-321)
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29): `Finding17FirstKeyTest` for Jewel and a small Swing program for `JList`. Also measured on screen with synthetic AWT key events. Believed, not checked, for a real keyboard. That focus without Tab behaves the same is read in source only.

**What happens.** When Tab moves focus into a `SelectableLazyColumn` that has nothing selected, the list sets its keyboard anchor (lead) to row 0 but selects no row. So the first key after the Tab does not behave as in a Swing `JList`. In a list of 10 rows with nothing selected, focused by Tab:

| First key | Jewel selects | Swing `JList` selects |
| --- | --- | --- |
| Down | row 1 | row 0 |
| Up | nothing | row 9 |
| Shift+Down | row 1 (multiple selection), nothing (single selection) | row 0 |
| Shift+Up | nothing | rows 0 to 9 (multiple selection), row 9 (single selection) |
| Home | row 0 | row 0 |
| End | row 9 | row 9 |
| Space | nothing | nothing |

Swing sets no anchor on focus: its lead and anchor stay at −1 until the first key. Jewel's lead is 0 after the Tab, so Down moves past row 0, and Up has nowhere to go.

Read in source only: Jewel's key handler also sets the anchor on the first key press when no anchor is set. So a list that gets focus without Tab, and then gets a key, likely behaves the same.

**What should happen.** The first key after focus should behave as in a Swing `JList`: Down selects row 0 and Up selects the last row. Focus alone should not set an anchor.

**How we found it.** The on-screen parity golden `selectable_lists/multi_focused` showed no selection after a Tab, while the headless oracle and Ruwel showed Row 0 selected. A diagnostic run logged the order of events. An AWT Tab is three events: KEY_PRESSED, KEY_TYPED `'\t'` and KEY_RELEASED. The KEY_PRESSED moves focus to the list. The KEY_TYPED then reaches the focused list, and Compose reports it with key `Unknown`. The handler returns early only for `event.key == Key.Tab`, so this event passes. It runs `if (state.lastActiveItemIndex == null) state.lastActiveItemIndex = firstSelectable`. When `LaunchedEffect(isFocused)` runs, `lastActiveItemIndex` is no longer null, so it skips `onSelectFirstItem`. Compose's test input (`performKeyInput`) sends no KEY_TYPED event, so the headless test selects the row.

**Minimal repro.** `Finding17FirstKeyTest` (`./gradlew findingsTest` in `jewel-oracle/`), output `docs/jewel-findings/38-first-key.txt`. It focuses a list of 10 rows as a Tab does (a focus move, then the KEY_TYPED `'\t'` event), presses one key from a fresh start, and prints the selection and the lead. It also runs without the KEY_TYPED event as a control: then focus selects row 0. The Swing side is `docs/jewel-findings/38-first-key-swing.java`, output `38-first-key-swing.txt`. Run it from the repository root with `java -Djava.awt.headless=true docs/jewel-findings/38-first-key-swing.java`. It gives a `JList` (Metal look and feel) a focus-gained event, then runs one `BasicListUI` key action.

On screen: a `SelectableLazyColumn` with a few rows and a focusable element before it, in a real window. Send the AWT events of a Tab (KEY_PRESSED, KEY_TYPED `'\t'`, KEY_RELEASED) to move focus into the list, then read `state.selectedKeys` (empty) and `state.lastActiveItemIndex` (0). The on-screen run is `ORACLE_ONLY=selectable_lists ./capture_goldens.sh` on PR #209. A real keyboard on macOS also produces the KEY_TYPED event through the same path, so we believe users see the same result, but we did not test it with real key presses.

**Effect on Ruwel.** Ruwel follows Jewel as users see it: when Tab brings focus to a list, Ruwel sets the anchor to the first selectable row and selects nothing; when focus arrives another way, Ruwel selects the first row. The headless oracle sends no KEY_TYPED event, so the first step of the `keyboard` scenario is a recorded behaviour difference against it (owner #9).

### A split layout without pane minimums cannot be dragged

- **Status:** filed upstream as [JEWEL-1500](https://youtrack.jetbrains.com/issue/JEWEL-1500)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-11, while working on #160
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/SplitLayout.kt`, `SplitLayoutImpl`'s `draggableState`
- **Certainty:** measured

**What happens.** Dragging the divider of a `HorizontalSplitLayout` or `VerticalSplitLayout` whose
`firstPaneMinWidth` and `secondPaneMinWidth` keep their default, `Dp.Unspecified`, does not move it.

**What should happen.** The divider should follow the pointer, as it does when both minimums are
`0.dp`: the default means no minimum.

**How we found it.** The first version of the `split_layouts` parity scenario dragged the divider of
a vertical split that had no minimums. Rune's divider moved with the pointer, while Jewel's stayed
where it was, at half the height.

**Minimal repro.** `Finding25SplitDragTest` drags a 400 dp split 60 dp right, once with the default
minimums and once with `0.dp`, and writes `docs/jewel-findings/25-split-drag.txt`. The drag checks
`minFirstPositionPx + minSecondPositionPx <= size`, and `Dp.Unspecified.toPx()` is NaN, so the
check is false and every delta is dropped.

**Effect on Ruwel.** Ruwel does not copy the bug: its split layouts can be dragged when they have no
minimums, and a Rune unit test checks that they can. The parity fixture gives every split minimums,
so that Jewel's dividers move too and the two can be compared.

### A radio button without a label takes no input and drops its modifier

- **Status:** filed upstream as [JEWEL-1501](https://youtrack.jetbrains.com/issue/JEWEL-1501)
- **Decision (2026-11-29):** File on YouTrack. The fix should make a radio button without a label behave like a checkbox without a label.
- **Found:** 2026-11-09, while working on #105
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/component/RadioButton.kt`, `RadioButtonImpl`, the branch where `content` is null
- **Certainty:** read in source and in the 0.42.0 bytecode, and measured (the oracle's tree)

**What happens.** `RadioButton`, the radio button without a label, draws its glyph but ignores the
`modifier` it is given and never applies `selectable`. `RadioButtonImpl` builds one modifier from the
caller's `modifier`, `selectable(...)` and the merged semantics, but uses it only in the `Row` of the
labelled branch. The branch without content draws only `Box(radioButtonBoxModifier)`, which holds the
size. So the radio button cannot be clicked, takes no focus and no keys, has no role or state for
accessibility tools, and a `testTag` on it never reaches the semantics tree.

**What should happen.** The branch without content should use the same modifier as the labelled
branch, as `Checkbox` without a label does, so the radio button can be selected with the pointer
and the keyboard.

**How we found it.** In the `radios` fixture, a forced press on a `RadioButton` tagged `r_bare_a`
failed with "could not find any node that satisfies: (TestTag = 'r_bare_a')", although the glyph was
drawn. The oracle's tree has no node for it, and Tab skips it.

**Minimal repro.** `RadioButton(false, { println("selected") }, Modifier.testTag("r"))` in a Jewel
window: clicking it prints nothing, Tab never focuses it, and `onNodeWithTag("r")` finds no node.

**Effect on Ruwel.** Ruwel's `bare_radio` works as the labelled radio button does: the pointer and
Space or Enter select it, and it takes focus. The `radios` fixture wraps each Jewel `RadioButton`
in a tagged `Box`, so the parity run still compares its bounds and pixels. Its missing role and
name, and the Tab order that skips it in Jewel, are recorded in `parity/allowed/radios.json`,
owned by #105.

### macOS full screen: the in-bar window buttons keep the old colour after a theme switch

- **Status:** filed upstream as [JEWEL-1502](https://youtrack.jetbrains.com/issue/JEWEL-1502)
- **Decision (2026-11-29):** File on YouTrack. The cause is now measured: Jewel makes the native call on the wrong thread (below).
- **Found:** 2026-11-08, while working on #71
- **Jewel version:** 0.42.0-263.7307.200, on JetBrains Runtime 25 (`jbrsdk_jcef-25.0.3-b329.124`)
- **Source:** `decorated-window/src/main/kotlin/org/jetbrains/jewel/window/TitleBar.MacOS.kt:76-86` (`newFullscreenControls`)
- **Certainty:** measured

**What happens.** With `Modifier.newFullscreenControls()`, a window in macOS full screen shows the
three window buttons as grey dots in Jewel's title bar. After a switch between the light and dark
theme, the bar shows the new colour in the first capture (0.36 s after the switch), but the dots
keep the old colour (`#7A7B80` or `#575A5C`). They still have it about 3 s later. They take the new
colour only after the pointer passes over them. Within 12 ms of the switch, Jewel sets the JetBrains
Runtime property `apple.awt.newFullScreenControls.background` and calls its platform service's
`updateColors`. So the dots stay stale although Jewel asks for the update at once.

**Cause.** Measured on screen on JetBrains Runtime 25, two runs in each mode (2026-11-29). Jewel's
`MacPlatformServices.updateColors` (`MacPlatformServices.kt:76-87`) calls the JetBrains Runtime's
native selector from `SwingUtilities.invokeLater`, so the call runs on the AWT event dispatch thread
(EDT). On that thread, `[NSThread isMainThread]` is false. The dots then keep `#7A7B80` until at least
6 s after the switch to dark. The IntelliJ Platform's `MacFullScreenControlsManager.updateColors`
makes the same call on the AppKit main thread instead. When the probe does that, the dots turn dark
(`#585A5C`, or `#565A5C` in some captures) by the first capture, 0.3 s after the switch. The run
logs are not committed; `02-fullscreen-controls.txt` is still the log of the first probe.

| Crop 3 s after the switch to dark | |
| --- | --- |
| Native call on the EDT, as Jewel does it | ![Dots stay light](jewel-findings/img/fullscreen_dark_3s_edt.png) |
| Native call on the AppKit main thread | ![Dots turn dark](jewel-findings/img/fullscreen_dark_3s_main.png) |

**What should happen.** The dots repaint with the new `fullscreenControlButtonsBackground` at the
same time as the bar, because they are part of the bar. The fix is in Jewel: make the native call
on the AppKit main thread, as `MacFullScreenControlsManager` does, not on the EDT.

**How we found it.** A minimal `DecoratedWindow` app switched theme from a control file while in
full screen. Crops of the top of the screen were taken at 0.3 s and 1 s after the switch, with the
pointer away from the dots, and then again after the pointer passed over them. An on-screen probe
then logged the property and every `updateColors` call next to timed crops of the window's own
title bar.

**Minimal repro.** `./gradlew fullscreenEvidence` in `jewel-oracle/` (on screen, on the JetBrains
Runtime; it takes focus and a full-screen Space). Output and crops: `docs/jewel-findings/02-fullscreen-controls.txt`
and `docs/jewel-findings/img/fullscreen_*.png`. The probe is a `DecoratedWindow` whose `TitleBar`
has `Modifier.newFullscreenControls()`; it enters full screen, switches from the light to the dark
Int UI theme, and does not move the pointer. `-Pmode=edt` (the default) uses Jewel's
`updateColors`. `-Pmode=main` makes the same native call, `-[delegate updateColors]`, on the AppKit
main thread with `performSelectorOnMainThread:withObject:waitUntilDone:`. The probe logs the most
common colours of the left 160 × 80 px of the bar at 0.3 s, 1 s, 3 s and 6 s after the switch. The
crops above are `img/fullscreen_dark_3s_edt.png` and `img/fullscreen_dark_3s_main.png`.

**Effect on Ruwel.** None yet: Ruwel cannot draw this style until Rune supports it (proposal 7 in
`docs/FINDING-window-chrome.md`). When it does, Ruwel repaints the dots with the bar, and records
that as an allowed difference from Jewel.

### SVG patcher: path filters are never applied, by Jewel or by the platform

- **Status:** won't file: the new icon pipeline replaces this code
- **Decision (2026-11-29):** Do not file: the new icon pipeline replaces this code. Read in source: on IJPL master, path filters are still ignored in both frontends (`SvgPatcherDesigner.kt:50`, `ComposeImageResourceProvider.kt:79`, `Convertors.kt:80-84`).
- **Found:** 2026-11-07, while working on #30
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/ComposeImageResourceProvider.kt` (`DefaultSvgPatcher.patch`); in the platform, `platform/icons-impl/intellij/src/com/intellij/platform/icons/impl/intellij/rendering/Convertors.kt` (`ProxySvgAttributePatcher`)
- **Certainty:** `SvgPatcherFindingsTest` measures this. It draws the same patched SVG in Jewel and in the platform's Swing frontend.

**What happens.** `SvgPatcherDesigner.filter(path) { ... }` records its operations only in
`DefaultSvgPatcher.filteredOperations`. Jewel's `DefaultSvgPatcher.patch` applies only
`operations`, visiting the root and its descendants, so Jewel does not support filtered patches.
The platform's Swing frontend, `ProxySvgAttributePatcher`, also reads only `operations`. With
`filter("rect")`, `filter("svg/rect")`, `filter("/svg/rect[1]")` or `filter("*")`, both draw the
icon unchanged, while the same operation without a filter recolours it in both. A scan of the
263.7307.200 IDE distribution found no direct call to `filter`; tests and calls through reflection
were not checked. Nothing this run
can see defines which elements a path selects.

**What should happen.** The selection a `path` makes, and the order in which filtered and
unfiltered operations apply, should be defined before either frontend implements filters. Removing
`filter` from the API is not necessarily the compatible fix; documenting or deprecating it until both
frontends support it may be safer.

**How we found it.** We read every user of `filteredOperations` while writing #30's reference.
For #147, a test then drew the same patched SVG through both frontends.

**Minimal repro.** `SvgPatcherFindingsTest.pathFiltersAreNeverApplied` in
`jewel-oracle/src/findings/`, output `docs/jewel-findings/03-path-filters.txt`. The scan for
callers is `docs/jewel-findings/03-path-filters-callers.txt`.

**Effect on Ruwel.** Ruwel's `SvgPatcher::filter` records the operations and does not apply them,
like the platform (`docs/icons.md`).

### SVG patcher: `set` never overwrites, because the designer records it as `add`

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline. A check of IJPL master `f300060e1e81` and of the open icon pull requests (read in source) found it still on master.
- **Found:** 2026-11-07, while working on #30
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/icons-impl/src/com/intellij/platform/icons/impl/patchers/SvgPatcherDesigner.kt`, `DefaultSvgPatcherDesigner.set`
- **Certainty:** `Finding04SetIsAddTest` measures this. It draws the same patched SVG in Jewel and in the platform's Swing frontend.

**What happens.** `set(name, value)` adds an operation of kind `Add`, exactly as `add(name, value)`
does. Both Jewel and the Swing frontend apply `Add` only to elements that do not have the
attribute, so `set` cannot change a value an element already has. The `Set` operation kind, which
both frontends apply unconditionally, is never created.

**What should happen.** `set` most likely should record a `Set` operation, so that it writes the
value whether or not the attribute is there, as its name says.

**How we found it.** We read `DefaultSvgPatcherDesigner` while writing #30's reference.

**Minimal repro.** `Finding04SetIsAddTest` in `jewel-oracle/src/findings/`, output
`docs/jewel-findings/04-set-is-add.txt`. Through the public `svgPatcher { set(...) }`, `set`
records `Operation.Add`, the same operation as `add`. On an SVG with one rectangle that has a fill
and one that has none, `set("fill", "#FF0000")` turns only the second red, in Jewel and in Swing,
exactly as `add` does; `replace` turns the first red too.

**In 0.45.** `set` records a `Set` operation. `Finding04SetIsAddTest` measures that it overwrites an existing
fill, in Jewel and in Swing.

**Effect on Ruwel.** Ruwel's `SvgPatcher::set` overwrites the value too.

### Icon palette by colour: short hex colours read each digit as a whole channel

- **Status:** filed upstream as [JEWEL-1511](https://youtrack.jetbrains.com/issue/JEWEL-1511). It is assigned to Nebojsa Vuksic and linked to [IJPL-250996](https://youtrack.jetbrains.com/issue/IJPL-250996).
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-07, while working on #28
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/painter/hints/ColorBasedPaletteReplacement.kt`, `fromHexOrNull`
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `IconPaletteFindingsTest.shortHexColoursReadEachDigitAsAChannel` draws an `Icon` with `ColorBasedPaletteReplacement` and reads its pixels (`docs/jewel-findings/31-short-hex.txt`). The short alpha digit is read in source only.

**What happens.** Jewel's colour-based palette parser does not expand short hex digits: `#fff`
becomes red, green and blue 15 rather than 255, and a short alpha digit is not expanded either
unless an explicit opacity overrides it. So a short colour other than black does not match the
palette entry for the same colour written in full. `#000` is not affected, because 0 expands to 0.

**What should happen.** `#fff` should read as `#ffffff`, as in CSS and SVG, and match the entry:
multiply each short channel, and a short alpha, by 17, and keep the explicit opacity handling. The
parser is private, so a reproduction has to go through the public palette hint on an SVG element.

**How we found it.** While we wrote the palette patching for #28, we read how `ColorBasedPaletteReplacement` parses an SVG colour.

**Minimal repro.** `IconPaletteFindingsTest.shortHexColoursReadEachDigitAsAChannel` (`./gradlew findingsTest` in `jewel-oracle/`), output `docs/jewel-findings/31-short-hex.txt`. With the hint `ColorBasedPaletteReplacement(mapOf(Color.White to Color.Red))`, a rect with `fill="#ffffff"` turns red and a rect with `fill="#fff"` stays white. With a map from `rgb(15, 15, 15)` to red, the `#fff` rect turns red.

**Effect on Ruwel.** Ruwel reads short colours the same way when it patches by colour. The default
palette does have a colour that can be written short, `Checkbox.Background.Default` `#FFFFFF`
(`StandalonePainterHintsProvider.intellijColorPalette`), so an icon that spells it `#fff` would keep
it; which shipped icons do that has not been checked. If Jewel fixes it, Ruwel follows.

### Icon palette: the `Tree.iconColor` key itself is never applied

- **Status:** filed upstream as [JEWEL-1503](https://youtrack.jetbrains.com/issue/JEWEL-1503)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-07, while working on #28
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/painter/PalettePainterHintsProvider.kt`, `selectMap`
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `IconPaletteFindingsTest.theTreeIconColorKeyIsNeverApplied` draws tree arrows through `Icon(key = ...)` with a theme icon palette and reads their pixels (`docs/jewel-findings/32-tree-icon-color.txt`). The arrows are test SVGs filled with one colour, at a path that Jewel sends to the tree palette, not the shipped arrows.

**What happens.** `selectMap` sends a palette key to the tree arrows' palette only when it starts
with `Tree.iconColor.` (with the dot), so the exact key `Tree.iconColor`, which the IntelliJ default
palette defines, is rejected and a theme that sets it changes nothing. A suffixed key passes this
check, but it produces a replacement only if it then resolves through the default palette, which
`Tree.iconColor.Dark` does: it maps the dark source colour `#AFB1B3`. So `Tree.iconColor.Dark` is
not a way to recolour a light arrow, which uses `#808080`.

**What should happen.** The exact `Tree.iconColor` key should be accepted alongside the suffixed
ones, keeping the dark-source lookup, so that it recolours the light arrows' `#808080`. A fix should
be tested separately on light and on dark artwork.

**How we found it.** While we wrote the palette patching for #28, we read how `PalettePainterHintsProvider` sorts palette keys.

**Minimal repro.** `IconPaletteFindingsTest.theTreeIconColorKeyIsNeverApplied` (`./gradlew findingsTest` in `jewel-oracle/`),
output `docs/jewel-findings/32-tree-icon-color.txt`. With the icon palette
`"Tree.iconColor": "#FF0000"`, a `treeCollapsed.svg` filled with `#808080` keeps its colour. With
`"Tree.iconColor.Dark": "#FF0000"`, it still keeps its colour, and a `treeExpanded.svg` filled with
`#AFB1B3` turns red, also in the light theme.

**Effect on Ruwel.** Ruwel selects palettes the same way. Int UI's own palette has no tree keys,
so Int UI is not affected. If Jewel fixes it, Ruwel follows.

### Icon palette: keys written as colours are accepted but never applied

- **Status:** filed upstream as [JEWEL-1504](https://youtrack.jetbrains.com/issue/JEWEL-1504)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-07, while working on #28 (raised in the review of PR #61)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/painter/PalettePainterHintsProvider.kt`, `selectMap` and `resolveKeyColor`
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `IconPaletteFindingsTest.keysWrittenAsColoursAreNeverApplied` draws icons through `Icon(key = ...)` with a theme icon palette and reads their pixels (`docs/jewel-findings/33-hex-keys.txt`). The Swing side's behaviour is read in source only.

**What happens.** In Jewel's painter-hints pipeline, the one `Icon(key = ...)` uses, `selectMap`
sends a palette key that starts with `#` to the palette for ordinary icons. `resolveKeyColor` then
looks the key up in IntelliJ's default palette, which has only names such as `Actions.Red`, and
`registerColorBasedReplacement` in `StandalonePainterHintsProvider` drops the entry when that
lookup fails. So `#6C707E` is never replaced. The new descriptor-based `Icon { ... }` uses a
different rendering path, which this does not describe.

**What should happen.** A literal key should be parsed as a colour, before the named lookup or as
its fallback, so that `"#6C707E": "Blue4"` recolours every `#6C707E` in an icon. The IntelliJ
Platform's Swing side is said to do this (`UITheme.toColorString` in
`platform/platform-impl/src/com/intellij/ide/ui/UITheme.kt` returns the key when no palette has an
entry, and `UiThemePaletteScopeManager` puts `#` keys in the palette for ordinary icons), but that
has not been checked independently.

**How we found it.** Codex's review of PR #61 asked why Ruwel drops these keys, and we traced the
drop to Jewel's `resolveKeyColor`.

**Minimal repro.** `IconPaletteFindingsTest.keysWrittenAsColoursAreNeverApplied` (`./gradlew findingsTest` in `jewel-oracle/`),
output `docs/jewel-findings/33-hex-keys.txt`. With the icon palette `"#6C707E": "#3574F0"`,
`expui/general/settings.svg` drawn by `Icon(key = ...)` keeps its only opaque colour, `#6C707E`, and a
rect filled with `#6C707E` stays grey. As a control, `"Actions.Red": "#3574F0"` turns a rect filled
with `#DB5860` blue.

**Effect on Ruwel.** Ruwel drops these keys in the same way, and a unit test in
`rune-intui/src/ruwel/icons/theme_data.rs` pins the behaviour. Int UI's palette has no such keys,
so Int UI is not affected. If Jewel fixes it, Ruwel follows.

### New-API icons crash on dispose in a standalone app: two coroutines libraries on the classpath

- **Status:** tracked upstream as [JEWEL-1384](https://youtrack.jetbrains.com/issue/JEWEL-1384) (fix in JetBrains/intellij-community#3595, blocked until the icon modules build against stock coroutines)
- **Decision (2026-11-29):** Nothing to file: JEWEL-1384 tracks it.
- **Found:** 2026-11-06, while working on #27
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** the published POM of `com.jetbrains.intellij.platform:icons-api:263.7307.200`, which
  `jewel-ui` and `jewel-int-ui-standalone` depend on
- **Certainty:** measured

**What happens.** `icons-api` depends on IntelliJ's fork of coroutines,
`org.jetbrains.intellij.deps.kotlinx:kotlinx-coroutines-core-jvm:1.11.0-intellij-1`. Compose for
Desktop depends on `org.jetbrains.kotlinx:kotlinx-coroutines-core` 1.9.0. The two have different
group IDs, so Gradle keeps both on the classpath, and the 1.9 classes win. When a new-API `Icon`
leaves the composition, `IconRenderNode.onDetach` (`RendererBasedIconPainter.kt:64`) throws
`NoSuchMethodError: Job.cancel$default`.

**What should happen.** A standalone Jewel app should get one coroutines library that Jewel's
icon renderer works with, without manual version alignment.

**How we found it.** We ran the `icons` fixture through the headless oracle. Rendering worked,
and disposing the composition at the end of the run crashed.

**Minimal repro.** `./gradlew findingsCoroutines` in `jewel-oracle/` (`findingsTest` runs it
first), output `docs/jewel-findings/08-coroutines.txt`. The `unaligned` source set has the oracle's
own dependencies (Jewel standalone and Compose for Desktop among them) without the alignment. On it, the classpath holds
`kotlinx-coroutines-core-jvm` 1.9.0 and IntelliJ's 1.11.0-intellij-1, `Job` loads from the 1.9.0 JAR,
which has no `Job.cancel$default`, and disposing one new-API `Icon` throws that `NoSuchMethodError`
from `IconRenderNode.onDetach`. The control, `08-coroutines-aligned.txt`, shows the same `Icon`
disposing cleanly on the aligned classpath. That shows the aligned classpath works, not that
changing the coroutines versions alone is enough in every app.

**Effect on Ruwel.** None on Ruwel itself. The oracle's `build.gradle.kts` aligns every
`org.jetbrains.kotlinx:kotlinx-coroutines-*` dependency with 1.11.0, and replaces IntelliJ's fork
with that upstream JAR, so the oracle has one coroutines library: the control shows `Job` loading
from it. With the fork next to the upstream JAR, each class loaded from whichever JAR came first,
and the mix crashed the on-screen oracle at random (#192). Nothing on the oracle's classpath uses
the classes only the fork has, and `CoroutinesClasspathTest` fails if a second coroutines JAR comes
back. That is still a workaround for the oracle: a real fix needs one supported coroutines provider
for standalone Jewel and a dispose test.

**On Jewel 0.43 built from source (#472).** Not checked. The finding is about the published POMs:
`icons-api` 263.7307.200 depends on IntelliJ's fork. The oracle now builds `icons-api` from source,
and that Gradle build depends on plain `kotlinx-coroutines-core`, so the unaligned classpath has only
`kotlinx-coroutines-core-jvm` 1.11.0, and the `Icon` disposes without an error (measured on
2026-11-21). That says nothing about the published 0.43. `findingsCoroutines` is skipped while Jewel
comes from source, and `08-coroutines.txt` stays the 0.42 evidence. Run it again when the oracle
uses a published Jewel.

### New-API icons: no @2x or size variants, and a missing dark file fails

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline. A check of IJPL master `f300060e1e81` and of the open icon pull requests (read in source) found it still on master.
- **Found:** 2026-11-06, while working on #27
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/PathImageResourceLocation.kt`, `resolve`
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29) for `@2x` files and the dark fallback: `Finding34IconVariantsTest` draws PNGs through the new-API `Icon` (`docs/jewel-findings/34-icon-variants.txt`). Size variants are read in source only, because nothing in Jewel's new API asks for a size, and so is the `_stroke` fallback. The IntelliJ Platform's resolver was not run.

**What happens.** Jewel's new-API path resolver never selects a HiDPI (`@2x`) or size variant (such
as `@20x20`) by itself, because it is not given a density or a requested size to choose with. An explicit path to
a variant still loads. An ordinary dark request selects the `_dark` path and throws "Resource not
found" when there is no such file, instead of falling back to the base file. A missing authored
`_stroke` variant does fall back to the base artwork.

**What should happen.** Dark-to-base fallback is a small change in the resolver. Selecting `@2x`
and size variants automatically, as the IntelliJ Platform's
`platform/util/ui/src/com/intellij/ui/icons/ImageDescriptor.kt` is said to do, needs the density
and requested size carried through the loading pipeline. The platform resolver was not compared
independently.

**How we found it.** We read both resolvers while writing #27's reference list of candidate files.

**Minimal repro.** `Finding34IconVariantsTest` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/34-icon-variants.txt`. Next to a red `icons/icon.png`, a blue `icons/icon@2x.png`
is never drawn at density 2: Jewel draws the red 1x file. An explicit path to `icon@2x.png` loads it.
In the dark theme, `icons/with_dark.png` draws its `_dark` file, and `icons/only.png`, which has no
`_dark` file, throws `IllegalStateException: Resource not found: icons/only_dark.png`.

**In 0.45.** Jewel draws the `@2x` file at density 2, and the base file when a dark one is missing.
`Finding34IconVariantsTest` measures both. Jewel also picks a size variant such as `@20x20` when an
icon is drawn at that size.

**Effect on Ruwel.** Ruwel's laid-out and layered icons pick the same size variant. `Icons::icon` still
uses one only through `Icons::icon_sized` (`docs/icons.md`, "Differences from Jewel").

### Title bar icon buttons swap the hovered and pressed backgrounds

- **Status:** filed upstream as [JEWEL-1505](https://youtrack.jetbrains.com/issue/JEWEL-1505)
- **Decision (2026-11-29):** File on YouTrack.
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `decorated-window/src/main/kotlin/org/jetbrains/jewel/intui/window/styling/IntUiTitleBarStyling.kt`, `titleBarIconButtonStyle`, lines 211 and 212
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `TitleBarFindingsTest.hoveredAndPressedBackgroundsAreSwapped` draws Jewel's `IconButton` with the title bar's styles, hovers and presses it, and reads its pixels (`docs/jewel-findings/35-title-bar-swap.txt`). A real `TitleBar` needs a window, so the test uses the styles that `TitleBar` passes to its buttons.

**What happens.** `titleBarIconButtonStyle(hoveredBackground, pressedBackground, …)` sets
`backgroundPressed = hoveredBackground` and `backgroundHovered = pressedBackground`. With the light
header, a hovered title bar icon button is `#DFE1E5` and a pressed one is `#EBECF0`, the opposite of
`TitleBarColors.iconButtonHoveredBackground` (`#EBECF0`) and `iconButtonPressedBackground` (`#DFE1E5`).
The pane buttons (minimize, maximize, close) have the same swap: a hovered close button is
`#F1707A` and a pressed one is `#E81123`.

**What should happen.** Hovered should use the hovered colour and pressed the pressed colour.

**How we found it.** The token comparison (#19): `titleBar.iconButtonStyle.colors.backgroundHovered`
differs from `titleBar.colors.iconButtonHoveredBackground` in `styling_light_header.json`.

**Minimal repro.** `TitleBarFindingsTest.hoveredAndPressedBackgroundsAreSwapped` (`./gradlew findingsTest` in `jewel-oracle/`),
output `docs/jewel-findings/35-title-bar-swap.txt`. An `IconButton` with
`TitleBarStyle.lightWithLightHeader().iconButtonStyle` draws `#DFE1E5` when hovered and `#EBECF0` when
pressed. With `paneCloseButtonStyle`, it draws `#F1707A` when hovered and `#E81123` when pressed.

**Effect on Ruwel.** Ruwel keeps the swap (`theme/window.rs`), because Jewel is the oracle. The
showcase's theme button follows it.

### Dark title bar icon buttons use the light palette

- **Status:** filed upstream as [JEWEL-1512](https://youtrack.jetbrains.com/issue/JEWEL-1512)
- **Decision (2026-11-29):** File on YouTrack.
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `IntUiTitleBarStyling.kt`, `TitleBarColors.dark()`, lines 317 and 318
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `TitleBarFindingsTest.darkIconButtonsUseTheLightPalette` draws Jewel's `IconButton` with `TitleBarStyle.dark().iconButtonStyle`, hovers and presses it, and reads its pixels (`docs/jewel-findings/36-dark-title-bar.txt`). That the dark palette was meant is believed, not checked.

**What happens.** `iconButtonHoveredBackground` and `iconButtonPressedBackground` default to
`IntUiLightTheme.colors.gray(3)` (`#383A42`) in the dark title bar colours.

**What should happen.** The value should be `IntUiDarkTheme.colors.gray(3)` (`#393B40`), as every other
dark default uses the dark palette.

**How we found it.** We wrote Ruwel's dark title bar from the Kotlin source and saw that `#383A42`
is not in the dark palette.

**Minimal repro.** `TitleBarFindingsTest.darkIconButtonsUseTheLightPalette` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/36-dark-title-bar.txt`. In the dark `IntUiTheme`, an `IconButton` with
`TitleBarStyle.dark().iconButtonStyle` draws `#383A42` when hovered and when pressed.

**Effect on Ruwel.** Ruwel uses the light palette's gray 3 here too.

### The editor line height is computed from Inter, not JetBrains Mono

- **Status:** filed upstream as [JEWEL-1513](https://youtrack.jetbrains.com/issue/JEWEL-1513)
- **Decision (2026-11-29):** File on YouTrack.
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `int-ui/int-ui-standalone/src/main/kotlin/org/jetbrains/jewel/intui/standalone/theme/TextStyles.kt`, `computeJetBrainsMonoLineHeightPx`, line 427
- **Certainty:** measured headless on Jewel 0.43.0 (2026-11-29). `Finding37EditorLineHeightTest` calls `JewelTheme.createEditorTextStyle` from 10 to 20 sp and draws editor text (`docs/jewel-findings/37-editor-line-height.txt`). Which height the Swing editor has was not measured.

**What happens.** `computeJetBrainsMonoLineHeightPx`, which the editor line height comes from,
loads `fonts/inter/Inter-Regular.ttf`, the same file as the Inter function, so the editor and the
console (which reuses the editor style) compute their line height from the wrong face. The function
also applies a compensation factor, `EDITOR_LINE_HEIGHT_FACTOR = 0.87`, described as calibrated to
match Swing, and the editor style multiplies the result by a further 1.2.

**What should happen.** It should load the JetBrains Mono file, as its name says. That alone does
not give the right height: the 0.87 and 1.2 factors and the rounding were calibrated with Inter, so
they have to be checked again against JetBrains Mono's metrics and the Swing editor. Neither the
current calibration nor any replacement height has been verified.

**How we found it.** We checked where the dump's `editorTextStyle.lineHeight` (18) comes from.

**Minimal repro.** `Finding37EditorLineHeightTest` (`./gradlew findingsTest` in `jewel-oracle/`), output
`docs/jewel-findings/37-editor-line-height.txt`. At every size from 10 to 20 sp, the style's line
height equals `round(Font.computeLineHeightPx() * 0.87) * 1.2` on Inter, and differs from the same
formula on JetBrains Mono. At 13 sp it is 18 sp, where JetBrains Mono gives 19.2. The Swing editor's
line height at 13 is 22 px. We did not measure this in a running editor. We ran `EditorView`'s own
arithmetic, `ceil(fm.getHeight() * 1.2)`, headless on JBR 25.0.4.1 with JetBrains Mono. Drawn text
follows Jewel's value: a fourth line adds 18 px at density 1.

**Effect on Ruwel.** None yet. Ruwel's editor text style has Jewel's value (18 sp).

### Int UI standalone defaults that differ from the IDE theme

- **Status:** filed upstream as [JEWEL-1506](https://youtrack.jetbrains.com/issue/JEWEL-1506)
- **Decision (2026-11-29):** File on YouTrack. Ask JetBrains to update the standalone Int UI values to the IDE's current values.
- **Found by:** the cloud session for #19 (theme tokens), 2026-11-06
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `IntUiGlobalColors.kt`, `IntUiButtonStyling.kt` and `IntUiCheckboxStyling.kt` in
  `int-ui/int-ui-standalone/`; the IDE values are in `platform/platform-resources/src/themes/expUI/`
- **Certainty:** measured for the tokens. A test compares what the IDE code that reads each key returns with Jewel's live value. It does not paint the IDE components.

**What happens.** These Jewel defaults differ from `expUI_light.theme.json` and
`expUI_dark.theme.json`, from which Jewel generates its palettes:

| Value | Jewel | IDE theme |
| --- | --- | --- |
| `globalColors.text.warning`, light | text normal, `#000000` | `Label.warningForeground` Yellow1, `#A46704` |
| `globalColors.text.warning`, dark | text normal, `#DFE1E5` | `Label.warningForeground` Yellow5, `#BA9752` |
| `globalColors.outlines.focusedError`, dark | red 4, `#7A4343` | `Component.errorFocusColor` Red5, `#9C4E4E` |
| `globalColors.outlines.error`, dark | red 2, `#472B2B` | `Component.inactiveErrorFocusColor` Red3, `#5E3838` |
| `button.outlined.colors.borderFocused`, light | blue 4, `#3574F0` | `Button.focusedBorderColor` Gray14, `#FFFFFF` |
| `checkbox.metrics.iconContentGap` | 5 dp | `CheckBox.textIconGap` 4 |

The dark outlined button's focused border matches the IDE (`Gray2`), so light and dark disagree
with each other too.

**What should happen.** The same values as the IDE, or a recorded reason for each difference.

**How we found it.** A script that maps each IDE key to its dump key and compares the resolved
colours (described in rock3r/ruwel#19's PR).

**Minimal repro.** `ThemeFindingsTest.standaloneDefaultsDifferFromTheIdeTheme` in
`jewel-oracle/src/findings/`, output `docs/jewel-findings/13-standalone-defaults.txt`. It reads the
two theme files from `com.jetbrains.intellij.platform:resources:263.7307.200` with their parent
theme (Darcula for dark) and named colours, puts each key into `UIManager`, and calls the IDE getter
that reads it: `JBUI.CurrentTheme.Label.warningForeground()`, `Focus.errorColor(true)` and
`(false)`, `Button.focusBorderColor(false)`, and `CheckBox.textIconGap`, which
`DarculaCheckBoxUI.textIconGap` reads. The six rows above differ as listed, the gap in both themes,
and the other rows agree. A token difference is a difference in what that component is given; how
each IDE component draws it was not checked.

**Effect on Ruwel.** Ruwel follows Jewel for every value in the table.

### Dark outlined button background differs from the IDE theme

- **Status:** not a Jewel bug: intended, matches the Figma specs
- **Decision (2026-11-29):** Not a Jewel bug. The transparent background is intended and matches the Figma specs.
- **Found by:** the cloud session for #18 (styling dump), 2026-11-06, in rock3r/ruwel#36
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** `IntUiButtonStyling.kt`, outlined `dark()` at line 183. The IDE value is in
  `platform/platform-resources/src/themes/expUI/expUI_dark.theme.json`, `Button.startBackground`.
- **Certainty:** measured. A test renders Jewel's button and reads the IDE token through the getter that the IDE's painter calls. It does not paint the IDE button.

**What happens.** Jewel's dark outlined button background is `Color.Transparent`. The IDE's dark
theme sets `Button.startBackground` and `endBackground` to `Gray2` (`#2B2D30`).

**What should happen.** Either the same colour as the IDE, or a recorded reason for transparent.
On the default panel background (also `#2B2D30`) both look the same; on any other background they do
not.

**How we found it.** We compared the styling dump with `expUI_dark.theme.json`.

**Minimal repro.** `ThemeFindingsTest.darkOutlinedButtonBackgroundDiffersFromTheIde` in
`jewel-oracle/src/findings/`, output `docs/jewel-findings/15-dark-outlined-background.txt`. In the
263.7307.200 dark theme, `JBUI.CurrentTheme.Button.buttonColorStart()` and `buttonColorEnd()` return
an opaque `#2B2D30`; `DarculaButtonUI.paintDecorations` fills a button with a gradient between the
two (read in the bytecode). Jewel's dark `OutlinedButton` drawn on red has a red interior, and on
`#2B2D30` a `#2B2D30` one. Replacing transparent with gray 2 would stop the button showing the
surface behind it, so it needs a design decision as well.

**Effect on Ruwel.** Ruwel follows Jewel (transparent), because Jewel is the oracle. If Jewel
changes, the token comparison (#19) shows it.

### Focus ring corners gain extra pixels under Skia's software rasteriser

- **Status:** not a Jewel bug (kept here so nobody files it again)
- **Found by:** the spike's ring gate, 2026-11, before this list existed (see `docs/FINDING-on-screen-goldens.md`)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** Jewel's border drawing is not involved; a plain Compose canvas shows the same pixels.
- **Certainty:** measured

**What happens.** A focused button rendered by Skia in software has 24 pixels in the focus ring
corners that are more than 16/255 off the exact ring (worst channel difference 33). 20 of them hold
extra pale-blue ink and 4 hold too little.

**What should happen.** The ring should stay as close to its exact geometry as on the GPU (Metal) path, where no corner pixel is more than 16/255 off.

**How we found it.** `tools/ring_ideal.py` scored 880 corner pixels per render. The test runner
(`runSkikoComposeUiTest`) and a window forced to Skia's software renderer show the extra pixels. The
same window on Metal shows none.

**Minimal repro.** `./gradlew rasterEvidence -Pmode=ring -PrenderApi=SOFTWARE` and
`-PrenderApi=METAL` in `jewel-oracle/` (on screen, no focus), scored by `tools/ring_ideal.py`:
`docs/jewel-findings/16-focus-ring-software.txt`. The probe draws a 2 dp stroke on a rounded
rectangle grown by 1.5 dp in a plain Compose canvas, with no Jewel code, in the same window
position at density 2. Against a reference that has converged (16 to 128 samples per pixel side),
software puts 24 of 880 corner pixels more than 16/255 off, worst 33: 20 with extra ink and 4 with
missing ink. Metal puts none there, worst 9 to 10.

**Effect on Ruwel.** All pixel goldens are captures of real Jewel windows on the GPU path
(`capture_goldens.sh`), never test-runner renders.

### Radio button glyphs are not symmetric top to bottom on screen

- **Status:** not a Jewel bug (kept here so nobody files it again)
- **Found:** 2026-11-07, in the on-screen run of #66 (part of #28)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** software rasterization of the SVG. Compose's SVG painter renders into a cached CPU bitmap, even in a Metal window.
- **Certainty:** measured

**What happens.** On screen at 2x, Jewel's focused radio glyphs (`radioFocused.svg` and
`radioSelectedFocused.svg`) are not symmetric top to bottom, although they are circles. In the
parity run, the `radios` fixture's glyph check failed on the focused radios only.

An on-screen probe found the cause. Jewel draws `themes/expUI/icons/dark/radioFocused.svg` (and the
selected one) after Int UI's palette hints patch its colours. In a 2x light-theme probe, Jewel's
glyphs match those exact patched bytes drawn through plain Compose, so the asymmetry does not come
from Jewel's own painting. The patched SVG draws the same pixels in a Metal and a software window,
and the focused glyph matches the same circle drawn on a canvas by Skia's software rasterizer. The
canvas circle drawn by Metal is symmetric. Compose's SVG painter renders into a cached CPU bitmap
(Compose resources' `SvgPainter` uses an ARGB8888 `DrawCache`), so the SVG is rasterized in
software whatever the window uses. The focus ring corners entry above also comes from the software
rasterizer; whether it is the same Skia defect was not isolated.

**What should happen.** A symmetric SVG should rasterize symmetrically.

**How we found it.** The `radios` fixture's glyph check (image rule, budget 1.0) failed only on
the focused radios: 1.02 to 1.03 unselected and 1.68 to 1.69 selected. So we compared each glyph
with its mirror image.

**Minimal repro.** `./gradlew rasterEvidence -Pmode=radio` in `jewel-oracle/` (on screen, no
focus, `-PrenderApi=METAL` or `SOFTWARE`), scored by `tools/glyph_mirror.py`:
`docs/jewel-findings/17-radio-glyph-asymmetry.txt`. The probe captures the SVG Jewel patches
(`ring/CapturingLogManager.kt`) and draws each focused radio through Jewel's `Icon`, through
Compose's SVG loader from those patched bytes, and as plain canvas circles.

**Effect on Ruwel.** Ruwel draws the glyphs symmetrically, as the SVGs describe. The eight focused
radio cells in the parity run are recorded in `parity/allowed/radios.json`, owned by #5.

### Icon layout: fill area shrinks the icon instead of filling the area

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline. A check of IJPL master `f300060e1e81` and of the open icon pull requests (read in source) found it still on master.
- **Found:** 2026-11-07, while working on #67 (part of #31)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform, `platform/icons-impl/src/com/intellij/platform/icons/impl/design/DefaultScale.kt` at `idea/263.7307.200`, `DefaultFillAreaScale.toFactor`, line 76 (`val widthFactor = originalWidth / realWidth`) and the height factor below it
- **Certainty:** `IconLayoutFindingsTest` measures this. It calls the platform's own `toFactor` and checks what Jewel draws.

**What happens.** `DefaultFitAreaScale` computes its factor as the area divided by the icon,
`realWidth / originalWidth`, and takes the smaller one. `DefaultFillAreaScale` divides the other
way, `originalWidth / realWidth`, and takes the larger one. So a 16 pt icon with
`fillArea(24.dp, 20.dp)` at 2x gets the factor max(32/48, 32/40) = 0.8 and Jewel draws the image
26 px square, smaller than the 48 x 40 px area it should fill. A 16 x 8 pt image gets 0.67 instead
of 2.5, and Jewel draws it 21 x 11 px. An area smaller than the icon enlarges it instead: for the
16 x 16 pt icon, `toFactor` of `fillArea(8.dp, 4.dp)` is 4 instead of 0.5 (computed, not drawn).

**What should happen.** A fill area should scale the icon by the larger of `realWidth / originalWidth`
and `realHeight / originalHeight`, so that it covers the area: 1.5 in this example.

**How we found it.** While we ported the layout modifiers, we saw the inverted division in
`DefaultScale.kt`. The icons fixture's `light_layout_fill` cell then showed Jewel drawing the
gear's ink about 22 px across (its image is 26 px) in a 48 x 40 px area.

**Minimal repro.** Run `IconLayoutFindingsTest.fillAreaCoversTheArea` in `jewel-oracle/src/findings/`.
It writes `docs/jewel-findings/18-fill-area.txt`, which lists the factors that `fillArea(...).toFactor`
returns and the size of solid square and rectangular images that Jewel's `Icon` draws with `fillArea`.

**In 0.45.** The factor is the area divided by the icon. The image is centred in the area and cut at it.
`IconLayoutFindingsTest` measures both.

**Effect on Ruwel.** Ruwel computes the factor the same way, and cuts the icon at the area.
Tests in `rune-intui/src/ruwel/icons/layout.rs` pin it.

### Icon tint: Jewel and the IntelliJ Platform's Swing renderer paint different colours

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline. A check of IJPL master `f300060e1e81` and of the open icon pull requests (read in source) found it still on master.
- **Found:** 2026-11-07, while working on #68 (part of #31)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** Jewel's `ComposeLayerPaintingContext` and `IconUtils.toCompose()`; the IntelliJ Platform's `AwtColorFilter` in `platform/icons-impl/intellij/.../rendering/Convertors.kt` at `idea/263.7307.200`
- **Certainty:** measured. A test tints the same pixels in Jewel and with the platform's `AwtColorFilter`.

**What happens.** The platform's `ColorFilter.tint(color, blendMode)` reaches two renderers, and
they disagree. Jewel maps the blend mode one to one onto Compose's `BlendMode`, which Skia applies
with the W3C compositing formulas. In every mode but `SrcIn`, that also blends the tint into the
transparent pixels, so the icon's whole box takes the tint colour. The IDE's Swing renderer uses
`AwtColorFilter` instead. It keeps each pixel's alpha and works in HSB: it takes the tint's hue,
`Hue` also takes its saturation and brightness, and `Saturation` takes its saturation. The other
four modes all paint the same colours there. On four test pixels (opaque grey, opaque white, grey at
50 % and transparent) the two disagree in 23 of the 24 mode and pixel pairs, and Jewel colours the
transparent pixel in five modes.

**What should happen.** Both renderers should paint the same colours for the same modifier. Which
one should change depends on what the API promises: compositing, under which colouring a
transparent pixel is valid, or alpha-preserving recolouring. That is not defined anywhere we found.

**How we found it.** In the icons fixture's paint rows, Ruwel matched Jewel exactly on solid pixels
in every mode, and in both the tint filled each cell's box. We then read the Swing renderer to see
whether the IDE fills the box too, and found that it uses an HSB filter instead.

**Minimal repro.** `Finding19TintTest` in `jewel-oracle/src/findings/`, output
`docs/jewel-findings/19-tint.txt`. Jewel draws a four-colour strip with `tintColor(#DB3B4B, mode)`
in each of the six modes; the Swing side runs `AwtColorFilter.fromColorAndBlendMode` (what
`toAwtFilter` builds) over the pixels the platform's SVG loader draws for the same strip.

**In 0.45.** The platform defines the tint of a pixel in one class, `TintBlend`: the W3C blend formulas, with
the pixel's own alpha. `Finding19TintTest` measures that Jewel paints those colours. The Swing
renderer calls the same class (read in source).

**Effect on Ruwel.** Ruwel paints the same colours: a tint keeps each pixel's alpha. Tests in
`rune-intui/src/ruwel/icons/paint.rs` pin it.

### Icon layers: a scaled row or column moves its children by their unscaled size

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline. A check of IJPL master `f300060e1e81` and of the open icon pull requests (read in source) found it still on master. JetBrains/intellij-community#3783 and #3720 (commit `91cb85c`) fix it, but they are not merged yet. Their test scales by 2 and not by 0.5, and the combined issue records that gap.
- **Found:** 2026-11-07, while working on #73 (part of #32)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform, `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/LayoutIconLayerRenderer.kt` at `idea/263.7307.200`, `render`, lines 49 (row) and 63 (column): each child is drawn in a context scaled by the layout's factor (`scale = base.scale`, lines 46 and 60), but the offset grows by `nestedRenderer.layout.consumedSpace(paintingContext.scaling)`, which is measured in the parent's context
- **Certainty:** `IconLayoutFindingsTest` measures this in the pixels that Jewel draws.

**What happens.** A row with `scale(factor(0.5))` draws its children at half their size, but it
moves each next child right by the space the previous child takes at full size. Take two 16 pt
icons in such a row, which is 16 pt wide. Jewel draws the first icon 8 pt wide at 0, and the second
one starts at 16 pt, which is outside the row. Jewel's `Icon` node is as large as the icon and paints into a save layer of that size, so the
second icon is cut off and not drawn at all. A column does the same downwards. With three icons in
a 24 pt row, the second is drawn at 16 pt and the third is cut off.

**What should happen.** The offset should be measured with the child's effective scale, so that the
second icon sits at 8 pt, right after the first. Margins, absolute area scales and rounding have to
be counted the same way.

**How we found it.** We read the renderer while porting layouts. The icons fixture's
`light_layers_scaled_row` cell then showed Jewel drawing only the first, shrunken icon.

**Minimal repro.** `IconLayoutFindingsTest.aScaledRowOrColumnMovesItsChildrenByTheirScaledSize`
in `jewel-oracle/src/findings/`, output `docs/jewel-findings/20-scaled-layout.txt`: a half-scale
row and column of two solid 16 pt images, and a row of three.

**In 0.45.** Each child is measured at the scale it is drawn at, so the second icon starts at 8 pt.
`IconLayoutFindingsTest` measures this in a row and in a column.

**Effect on Ruwel.** Ruwel measures the children at their own scale too. A test in
`rune-intui/src/ruwel/icons/layers.rs` pins it.

### Icon shapes: a shape's scale modifier changes its space but not its size

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline. A check of IJPL master `f300060e1e81` and of the open icon pull requests (read in source) found it still on master.
- **Found:** 2026-11-07, while working on #74 (part of #32)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform, `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/ShapeIconLayerRenderer.kt` at `idea/263.7307.200`, `render`: the shape is placed with `layout.placement(paintingContext)` (line 31), which applies the scale modifier, but the circle's radius (line 35) and the rectangle's sides (lines 56 and 57) are measured from the shape itself at the context's scaling, and `placement.scale` is never used
- **Certainty:** `IconLayoutFindingsTest` measures this in the pixels that Jewel draws.

**What happens.** `shape(color, rectangle(4.dp, 4.dp), IconModifier.scale(factor(2f)))` takes
8 pt of space in its icon or row, but the rectangle is painted 4 pt square in the corner of that
space. A circle of radius 2 dp with the same modifier also takes 8 pt and is painted 4 pt across.

**What should happen.** Either the shape is painted at its scaled size, as an image is, or the
scale does not change the space it takes. Painting it scaled is more consistent with images; the
circle's centre and the cutout would then have to scale with it.

**How we found it.** We read the renderer while porting shape layers.

**Minimal repro.** `IconLayoutFindingsTest.aShapeScaleChangesItsSpaceAndItsSize` in
`jewel-oracle/src/findings/`, output `docs/jewel-findings/21-shape-scale.txt`. In
`row { shape(red, rectangle(4.dp, 4.dp), IconModifier.scale(factor(2f))); image(blue 8 pt) }` the
red ink is 4 x 4 px and blue starts at 8 px (4 px without the scale); a circle of radius 2 dp gives
the same. An 8 pt image with the same
modifier in the same row is painted 16 x 16 px. The icons fixture's `scaled_badge` scales the whole
icon, so it does not show this.

**In 0.45.** A shape is painted at its scaled size, as an image is. `IconLayoutFindingsTest` measures a
rectangle and a circle.

**Effect on Ruwel.** Ruwel paints the shape at its scaled size too. A test in
`rune-intui/src/ruwel/icons/layers.rs` pins it.

### Icon shapes: an image ignores its cutout margin

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline. A check of IJPL master `f300060e1e81` and of the open icon pull requests (read in source) found it still on master.
- **Found:** 2026-11-07, while working on #74 (part of #32)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform at `idea/263.7307.200`. `platform/icons-impl/src/com/intellij/platform/icons/impl/modifiers/CutoutMarginModifier.kt`, lines 9 and 10, says that image layers support a cutout margin and clear a rectangle around the image. But `BaseImageIconLayerRenderer.render` in `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/ImageIconLayerRenderer.kt` (lines 31 to 42) only draws the image and never reads `layout.cutoutMargin`. Only `ShapeIconLayerRenderer` clears anything.
- **Certainty:** `IconLayoutFindingsTest` measures this in the pixels that Jewel draws.

**What happens.** `image(path, IconModifier.cutoutMargin(2.dp))` draws the image as if the margin
were not there. The layers under it are not cleared. A shape with the same modifier clears its
ring.

**What should happen.** As the modifier's documentation says, the image should first clear a
rectangle that is `size` larger than the image on each side, inside the icon's own layer so that it
clears the icon's earlier layers and not the content behind the icon. Changing the documentation to
say only shapes have a cutout would narrow the contract instead.

**How we found it.** We read the renderers while porting `cutoutMargin`.

**Minimal repro.** `IconLayoutFindingsTest.anImageClearsItsCutoutMargin` in
`jewel-oracle/src/findings/`, output `docs/jewel-findings/22-image-cutout.txt`: a solid blue image
under a centred red image with `cutoutMargin(2.dp)` keeps its blue ring, exactly as with no margin,
while a red shape with the same modifier clears it. The icons fixture's cutout cells use shapes, so
they do not show this.

**In 0.45.** An image first clears a rectangle that is its margin larger on each side, as a shape does.
`IconLayoutFindingsTest` measures it.

**Effect on Ruwel.** Ruwel clears the cutout of an image too. A test in
`rune-intui/src/ruwel/icons/layers.rs` pins it.

### Icon animation: a fading frame loses its slot, and its nested layers lose the fade

- **Status:** fixed in Jewel 0.45.0 (intellij-community `dfcf42c94bb9`). It was filed upstream as [IJPL-263404](https://youtrack.jetbrains.com/issue/IJPL-263404) (combined issue)
- **Decision (2026-11-29):** Keep for one combined IntelliJ Platform (IJPL) issue on the new icon pipeline, for the lost slot only. A check of IJPL master `f300060e1e81` (read in source) found that master fixes the lost nested fade in `95e4b6e372e0` (JEWEL-1449). That fix is not in 263.7307.200 yet. The lost slot (`AnimatedIconLayerRenderer.kt:113`) is not fixed.
- **Found:** 2026-11-08, while working on #33 (part of #11)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform at `idea/263.7307.200`. `FadingAnimatedIconFrameRenderer.render` in `platform/icons-impl/src/com/intellij/platform/icons/impl/rendering/layers/AnimatedIconLayerRenderer.kt` (line 113) calls `createNestedLayer(alpha = alpha)`. `ComposeLayerPaintingContext.createNestedLayer` in `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/ComposeLayerPaintingContext.kt` (lines 53 to 71) passes the slot width, slot height and alpha it is given, which default to null, null and 1. `LayoutIconLayerRenderer` and `NestedIconLayerRenderer` create their nested layers without an alpha.
- **Certainty:** `Finding23FadeTest` measures this. It draws the fade in Jewel at fixed points in time.

**What happens.** While a frame fades in or out, its layers are drawn in a nested layer that has
no slot, so a layer with `align` sits at the frame's corner during the fade and jumps to its
aligned place when the frame stops fading. The fade's alpha reaches only the frame's own layers:
a row, column, box or nested icon in the frame creates nested layers at alpha 1, so its children
do not fade.

**What should happen.** The fade's nested layer should keep the slot of the frame, and a nested
layer should multiply its alpha by its parent's. That still fades each drawing operation on its
own, not the frame as one image: where two opaque layers overlap at alpha 0.5, the overlap is drawn
at about 0.75 (alpha 191 or 192 of 255: the test sets the fade time to within a millisecond, which moves the last digit), as Jewel already does for a frame's direct layers. Fading a frame as a whole needs a layer
with group opacity.

**How we found it.** While we ported animated icons, we read `AnimatedIconLayerRenderer` and
`ComposeLayerPaintingContext` to see how a fade reaches the layers of a frame.

**Minimal repro.** `Finding23FadeTest` in `jewel-oracle/src/findings/`, output
`docs/jewel-findings/23-fade.txt`. The animator reads the wall clock, so the test draws each icon as
Jewel's `Icon` does but sets the animated renderer's frame state first, to pick the fade-out at 0 ms
(alpha 1) or at half its length (alpha 0.5). A red 8 pt square aligned `BottomRight` in a 16 pt
frame sits at (8, 8) in the plain frame and at (0, 0) during the fade. At alpha 0.5, a red image in
the frame is drawn at alpha 128 and the same image inside a `box` at 255.

**In 0.45.** A fading frame keeps its slot, and its fade reaches every layer inside it. `Finding23FadeTest`
measures both. Each layer still fades on its own, not the frame as one image.

**Effect on Ruwel.** Ruwel keeps the slot and passes the fade down too. Tests in
`rune-intui/src/ruwel/icons/layers.rs` and `rune-intui/src/ruwel/icons.rs` pin both.

### SVG patcher: the IDE's Swing side does not patch the root `<svg>` element, and Jewel does

- **Status:** filed upstream as [IJPL-263403](https://youtrack.jetbrains.com/issue/IJPL-263403)
- **Decision (2026-11-29):** Reclassified as an IntelliJ Platform (IJPL) bug. Read in source: on IJPL master the IDE's Swing side still passes `attributeMutator = null` for the root (`JSvgDocumentFactory.kt:82`), and Jewel patches `documentElement`. Jewel keeps its behaviour, and Ruwel follows Jewel.
- **Found:** 2026-11-08, while working on #56 (part of #11)
- **Jewel version:** 0.42.0-263.7307.200
- **Source:** IntelliJ Platform at `idea/263.7307.200`. `pushRootElement` in `platform/util/ui/src/com/intellij/ui/svg/JSvgDocumentFactory.kt` reads the root's attributes with `attributeMutator = null`, so the colour patcher sees only the root's descendants. Jewel's `DefaultSvgPatcher.patch` in `platform/jewel/ui/src/main/kotlin/org/jetbrains/jewel/ui/icon/ComposeImageResourceProvider.kt` starts at `document.documentElement`, the root.
- **Certainty:** `SvgPatcherFindingsTest` measures this. It draws the same SVG with a live Jewel `Icon` and with the platform's own Swing patcher and SVG loader.

**What happens.** A patch that changes an attribute of the root `<svg>` element works in Jewel and
does nothing in the IDE's Swing side. Most new-UI icons set `fill="none"` on the root, so
`remove("fill")` alone shows the difference: Jewel removes it from the root and from the path, and
the path is drawn in SVG's default black. The IDE removes it from the path only, the path inherits
the root's `none`, and nothing is drawn.

**What should happen.** Both frontends should patch the same elements, so that an icon patched for
a plugin looks the same in Swing and in Compose. The owner's decision (2026-11-29) is that Jewel's
behaviour is the right one: the IDE's Swing side should patch the root too. The Swing loader's
comment says it skips the root to keep an older contract, so the IJPL issue has to address that
contract.

**How we found it.** We read the Swing loader to learn how it hands attributes to a patcher, and
saw that it skips the root. To confirm it, we drew `settings.svg` with a plain `remove("fill")`
through that loader. Both the light and the dark file came out empty.

**Minimal repro.** `SvgPatcherFindingsTest.theSwingSideDoesNotPatchTheRootSvgElementAndJewelDoes`
in `jewel-oracle/src/findings/`, output `docs/jewel-findings/24-root-patching.txt`. An SVG whose
root has `fill="#00FF00"` and whose one rect inherits it: with `remove("fill")` Jewel draws the rect
black and Swing green, and with `replace("fill", "#FF0000")` Jewel red and Swing green. Swing here
is the platform's `ProxySvgPatcher` and `loadSvg`, not a copy.

**Effect on Ruwel.** Ruwel follows Jewel, the parity oracle, and patches the root. The five patched
cells of the icons fixture do not depend on the root, so Ruwel matches the Swing side on all of
them. `rune-intui/tests/jsvg_patched.rs` compares Ruwel with saved output of the oracle's
`renderJsvg` task, which uses the platform's loader with a local copy of the patcher, so it shows a
change in Ruwel but not one in Jewel or in the platform; the reproduction above does. Jewel keeps
its behaviour, so Ruwel keeps patching the root.

### A checkbox's content slot is top-aligned, and a radio button's is spread out and centred

- **Status:** filed upstream as [JEWEL-1514](https://youtrack.jetbrains.com/issue/JEWEL-1514)
- **Decision (2026-11-29):** File on YouTrack. Ask for one rule for both controls: the first line of the content is vertically centred on the checkbox or radio button icon.
- **Found:** 2026-11-22, while working on #513 (content slots for checkboxes and radio buttons)
- **Jewel version:** 0.43.0, built from source at `38b420a7`
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/Checkbox.kt`, `CheckboxImpl` (from line 581): the slot goes in `Row(contentModifier) { content() }` (line 670). `RadioButton.kt`, `RadioButtonImpl` (from line 286): `content()` is called straight in the row that holds the circle (lines 358 to 377).
- **Certainty:** read in source and measured in the `checkbox_slots` parity fixture

**What happens.** `CheckboxRow { content }` and `RadioButtonRow { content }` lay out the same slot in two
ways. A checkbox wraps the slot in a `Row` of its own, with the default `Alignment.Top` and no spacing, so
a 16 dp icon beside a 15.5 dp line of text sits half a point higher than the text's centre, whatever the
row's `verticalAlignment` says. A radio button calls `content()` straight in its own row, so each child of
the slot is spaced `iconContentGap` (4 dp) from the next and centred by `verticalAlignment`: the same
content is 4 dp wider per child in a radio button, and centred.

**What should happen.** Both should lay out the slot alike, as the `RowScope` they pass suggests: in the
control's row, aligned by `verticalAlignment`, with the spacing the caller gives.

**How we found it.** The `checkbox_slots` fixture puts an icon beside a label in both. Laid out as one
row, Ruwel's radio buttons were 4 points narrower than Jewel's, and Ruwel's checkbox icons half a point
lower, until the fixture copied each of Jewel's layouts.

**Minimal repro.** Inside `IntUiTheme`, draw
`CheckboxRow(true, {}) { Icon(AllIconsKeys.General.Add, null, Modifier.padding(end = 4.dp)); Text("Add") }`
and the same content in `RadioButtonRow(true, {})`. The radio button is 4 dp wider, and its icon is
centred on the text where the checkbox's is aligned to the top.

**Sizes in Int UI.** The Int UI theme sets an icon size of 24 and a gap of 4 for both controls. In
Swing, the text starts at x 28 in both. Jewel standalone's checkbox gap is 5 dp, not 4 dp.

**Effect on Ruwel.** `checkbox_with` and `radio_with` place the slot's one element after the box or the
circle, `icon_content_gap` away, centred in the row. An app that needs Jewel's exact layout writes it in
the slot: `rune-intui/parity/src/fixtures/checkbox_slots.rs` aligns a checkbox's slot row to the top and adds
`icon_content_gap` to a radio button's gap.

### A disabled search field's clear button stays enabled and empties the field

- **Status:** filed upstream as [JEWEL-1515](https://youtrack.jetbrains.com/issue/JEWEL-1515)
- **Decision (2026-11-29):** File on YouTrack.
- **Found:** 2026-11-22, while working on #537 (a public search text field)
- **Jewel version:** 0.43.0, built from source at `38b420a7`
- **Source:** `ui/src/main/kotlin/org/jetbrains/jewel/ui/component/SearchTextField.kt`: `SearchTextField` passes its `enabled` to the `TextField` (line 149) but not to the trailing icon, `ClearIconButton(state, style, textFieldStyle.iconButtonStyle, allowClear)` (line 162). `ClearIconButton` (from line 341) draws an `IconButton` with no `enabled`, so the button is enabled whatever the field is, and its `onClick` empties the field's state (line 349).
- **Certainty:** read in source and measured in the `search_text_fields` parity fixture

**What happens.** A disabled `SearchTextField` that holds text shows its clear button enabled: its icon
isn't greyed, it is in the accessibility tree without the disabled state, Tab reaches it, and a click on
it empties the field. The field itself takes no focus and no input.

**What should happen.** The clear button should follow the field's `enabled`: it ignores clicks, takes
no focus, and leaves the text as it is. In the Swing source, the clear button stays visible on a
disabled field, but it ignores clicks and takes no focus. We read this in source and did not run it.
The history button has the same gap (line 319).

**How we found it.** The `search_text_fields` fixture has a disabled field holding "Disabled". In the
oracle's tree its clear button (derived key `search_disabled.clear`) has no disabled state, the `focus`
scenario's Tab lands on it, and the `clear_and_escape` scenario's click on it empties the field.

**Minimal repro.** Inside `IntUiTheme`, draw
`SearchTextField(rememberSearchTextFieldState("Disabled"), enabled = false)` and click the clear button
at the field's end. The field empties.

**Effect on Ruwel.** `SearchTextField` (`rune-intui/src/ruwel/search_text_field.rs`) matches Jewel: the
clear button of a disabled field stays enabled and empties it. An app that doesn't want that sets
`allow_clear(false)` on a disabled field.
