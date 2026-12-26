// Findings in Jewel's Markdown (jewel-markdown-core and its Int UI standalone styling): the dark
// theme's headings and inline code take the light theme's colours, a disabled link loses its colour,
// the keyboard cannot reach a link in a heading, a struck link loses its strike under the pointer, and
// the text of a paragraph has the source of the images drawn in it, edited code shows its old text, a
// hard line break can make a later one hard, the keyboard doesn't change a
// selection, copying next to a drawn image cuts the text short, the standalone styling leaves out its
// Markdown mode, and two blocks on one source line send an editor in step with its preview far away.
@file:OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class, androidx.compose.ui.test.ExperimentalTestApi::class, org.jetbrains.jewel.foundation.ExperimentalJewelApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.awt.datatransfer.DataFlavor
import java.awt.datatransfer.Transferable
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import org.jetbrains.jewel.foundation.code.MimeType
import org.jetbrains.jewel.foundation.code.highlighting.CodeHighlighter
import org.jetbrains.jewel.foundation.code.highlighting.LocalCodeHighlighter
import org.jetbrains.jewel.foundation.layout.BasicTableLayout
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.markdown.standalone.ProvideMarkdownStyling
import org.jetbrains.jewel.intui.markdown.standalone.light
import org.jetbrains.jewel.intui.markdown.standalone.styling.extensions.github.alerts.light
import org.jetbrains.jewel.intui.markdown.standalone.styling.light
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.markdown.InlineMarkdown
import org.jetbrains.jewel.markdown.LazyMarkdown
import org.jetbrains.jewel.markdown.Markdown
import org.jetbrains.jewel.markdown.MarkdownBlock
import org.jetbrains.jewel.markdown.MarkdownMode
import org.jetbrains.jewel.markdown.WithMarkdownMode
import org.jetbrains.jewel.markdown.extensions.ImageRenderResult
import org.jetbrains.jewel.markdown.extensions.ImageRendererExtension
import org.jetbrains.jewel.markdown.extensions.MarkdownRendererExtension
import org.jetbrains.jewel.markdown.extensions.frontmatter.FrontMatterProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.alerts.AlertStyling
import org.jetbrains.jewel.markdown.extensions.github.alerts.GitHubAlert
import org.jetbrains.jewel.markdown.extensions.github.alerts.GitHubAlertProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.alerts.GitHubAlertRendererExtension
import org.jetbrains.jewel.markdown.extensions.github.tables.GitHubTableProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.strikethrough.GitHubStrikethroughProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.strikethrough.GitHubStrikethroughRendererExtension
import org.jetbrains.jewel.markdown.extensions.markdownMode
import org.jetbrains.jewel.markdown.extensions.markdownProcessor
import org.jetbrains.jewel.markdown.extensions.markdownStyling
import org.jetbrains.jewel.markdown.processing.MarkdownProcessor
import org.jetbrains.jewel.markdown.rendering.MarkdownBlockRenderer
import org.jetbrains.jewel.markdown.rendering.InlineMarkdownRenderer
import org.jetbrains.jewel.markdown.rendering.MarkdownStyling
import org.jetbrains.jewel.markdown.rendering.create
import org.jetbrains.jewel.markdown.scrolling.ScrollSyncMarkdownBlockRenderer
import org.jetbrains.jewel.markdown.scrolling.ScrollingSynchronizer
import org.jetbrains.jewel.ui.component.Text

class MarkdownFindingsTest {
    @Composable
    private fun Document(markdown: String, enabled: Boolean = true, onUrlClick: (String) -> Unit = {}) {
        val processor = JewelTheme.markdownProcessor
        val blocks = remember(processor, markdown) { processor.processMarkdownDocument(markdown) }
        Markdown(blocks, markdown, Modifier.testTag("document"), enabled = enabled, onUrlClick = onUrlClick)
    }

    /** The styling that `ProvideMarkdownStyling` gives an app. */
    private fun styling(dark: Boolean): MarkdownStyling {
        lateinit var styling: MarkdownStyling
        renderCompose(10, 10) { IntUiTheme(isDark = dark) { ProvideMarkdownStyling { styling = JewelTheme.markdownStyling; Text("a") } } }
        return styling
    }

    private fun Color.show() = hex(toArgb())

    @Test
    fun darkHeadingsHaveTheLightStyle() = evidence("40-markdown-dark-headings.txt",
        "Finding: Markdown headings in the dark theme have the light theme's link and underline colours") {
        val (light, dark) = styling(false) to styling(true)
        fun links(s: MarkdownStyling) = with(s.heading) { listOf(h1.inlinesStyling, h2.inlinesStyling, h3.inlinesStyling, h4.inlinesStyling, h5.inlinesStyling, h6.inlinesStyling) }
            .map { it.textLinkStyles.style!!.color.show() }
        line("Colours of ProvideMarkdownStyling, as ARGB.")
        line()
        line("Link in H1 to H6, light: ${links(light)}")
        line("Link in H1 to H6, dark:  ${links(dark)}")
        val paragraph = dark.paragraph.inlinesStyling.textLinkStyles.style!!.color.show()
        line("Link in a paragraph, dark: $paragraph")
        line("Underline of H1 and H2, light: ${light.heading.h1.underlineColor.show()}, ${light.heading.h2.underlineColor.show()}")
        line("Underline of H1 and H2, dark:  ${dark.heading.h1.underlineColor.show()}, ${dark.heading.h2.underlineColor.show()}")
        assertEquals(links(light), links(dark), "a dark heading's link has the light colour")
        assertNotEquals(paragraph, links(dark).first(), "a dark paragraph's link has a colour of its own")
        assertEquals(light.heading.h1.underlineColor, dark.heading.h1.underlineColor)
        assertEquals(light.heading.h2.underlineColor, dark.heading.h2.underlineColor)
        line()
        line("Result: every level of the dark headings has the light colours. Reproduced.")
    }

    @Test
    fun darkInlineCodeHasTheLightBackground() = evidence("41-markdown-dark-inline-code.txt",
        "Finding: Markdown's inline code in the dark theme has the light theme's background") {
        val (light, dark) = listOf(false, true).map { styling(it).paragraph.inlinesStyling.inlineCode.background.show() }
        line("Inline code's background in a paragraph, from ProvideMarkdownStyling, as ARGB.")
        line()
        line("Light: $light")
        line("Dark:  $dark")
        assertEquals(light, dark)
        assertNotEquals(0x19, dark.removePrefix("#").take(2).toInt(16), "inlineCodeBackgroundColorDark has an alpha of 25")
        line()
        line("Result: the dark theme's is the light theme's. The source has an inlineCodeBackgroundColorDark")
        line("with an alpha of 25, not 63. Reproduced.")
    }

    @Test
    fun aDisabledLinkLooksLikeText() = evidence("42-markdown-disabled-link.txt",
        "Finding: a disabled Markdown link has the text's colour, not the disabled link's") {
        fun draw(markdown: String) = renderCompose(200, 40, 2f) { IntUiTheme(isDark = false) { ProvideMarkdownStyling { Document(markdown, enabled = false) } } }
        val link = draw("Read [the guide](https://example.com)")
        val text = draw("Read the guide")
        val differing = (0 until link.height).sumOf { y -> (0 until link.width).count { x -> link.getRGB(x, y) != text.getRGB(x, y) } }
        val inlines = styling(false).paragraph.inlinesStyling
        line("The same words with and without a link, in a Markdown(enabled = false), light theme.")
        line()
        line("Text colour: ${inlines.textStyle.color.show()}, linkDisabled's colour: ${inlines.linkDisabled.color.show()}")
        line("Pixels that differ: $differing")
        assertNotEquals(inlines.textStyle.color, inlines.linkDisabled.color)
        assertEquals(0, differing)
        line()
        line("Result: linkDisabled's colour never shows. Reproduced.")
    }

    @Test
    fun theKeyboardSkipsALinkInAHeading() = evidence("43-markdown-heading-link.txt",
        "Finding: the keyboard cannot reach a link in a Markdown heading") {
        val opened = mutableListOf<String>()
        runSkikoComposeUiTest(size = Size(400f, 300f), density = Density(1f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    ProvideMarkdownStyling { Column { Document("### [heading](heading)\n\n[paragraph](paragraph)") { opened += it } } }
                }
            }
            waitForIdle()
            onRoot().performKeyInput { pressKey(Key.Tab); pressKey(Key.Enter) }
            waitForIdle()
            line("A heading that is a link, then a paragraph that is a link.")
            line()
            line("Opened by Tab and Enter: $opened")
            assertEquals(listOf("paragraph"), opened, "the first Tab goes past the heading's link")
            opened.clear()
            // 24 dp above the heading's text.
            onNodeWithTag("document").performMouseInput { click(Offset(20f, 34f)) }
            waitForIdle()
            line("Opened by a click on the heading's link: $opened")
            assertEquals(listOf("heading"), opened, "a click opens it")
        }
        line()
        line("Result: only the pointer can open a heading's link. Reproduced.")
    }

    @Test
    fun aStruckLinkLosesItsStrikeUnderThePointer() = evidence("44-markdown-struck-link.txt",
        "Finding: a struck Markdown link loses its strike under the pointer") {
        /** The pixels of [markdown] at rest and with the pointer on its link. */
        fun draw(markdown: String): Pair<List<Color>, List<Color>> {
            lateinit var frames: Pair<List<Color>, List<Color>>
            runSkikoComposeUiTest(size = Size(200f, 40f), density = Density(2f)) {
                fun pixels() = onRoot().captureToImage().toPixelMap().let { map -> (0 until map.height).flatMap { y -> (0 until map.width).map { x -> map[x, y] } } }
                setContent {
                    IntUiTheme(isDark = false) {
                        val processor = remember { MarkdownProcessor(listOf(GitHubStrikethroughProcessorExtension())) }
                        val renderer = remember { MarkdownBlockRenderer.light(rendererExtensions = listOf(GitHubStrikethroughRendererExtension)) }
                        ProvideMarkdownStyling(markdownProcessor = processor, markdownBlockRenderer = renderer) { Document(markdown) }
                    }
                }
                waitForIdle()
                val rest = pixels()
                onNodeWithTag("document").performMouseInput { moveTo(Offset(20f, 16f)) }
                waitForIdle()
                frames = rest to pixels()
            }
            return frames
        }
        val (struck, struckHovered) = draw("~~[the guide](https://example.com)~~")
        val (plain, plainHovered) = draw("[the guide](https://example.com)")
        fun differing(a: List<Color>, b: List<Color>) = a.zip(b).count { (x, y) -> x != y }
        line("The same link with and without ~~ around it, with the GitHub strikethrough extension.")
        line()
        line("Pixels that differ at rest: ${differing(struck, plain)}")
        line("Pixels that differ under the pointer: ${differing(struckHovered, plainHovered)}")
        assertNotEquals(struck, plain, "the strike shows at rest")
        assertNotEquals(plain, plainHovered, "the pointer is on the link")
        assertEquals(plainHovered, struckHovered, "the strike is gone under the pointer")
        line()
        line("Result: under the pointer a struck link looks like one that is not struck. Reproduced.")
    }

    @Test
    fun editedCodeShowsTheOldCodeUntilItsColoursCome() = evidence("46-markdown-edited-code.txt",
        "Finding: code in a Markdown document shows its old text after an edit, until the highlighter has the new colours") {
        // A highlighter whose results the test lets out one by one.
        val open = mapOf("old" to CompletableDeferred<Unit>(), "new" to CompletableDeferred())
        val highlighter = object : CodeHighlighter {
            @Deprecated("Jewel's old way in")
            override fun highlight(code: String, mimeType: MimeType?) = flowOf(AnnotatedString(code))
            override fun highlight(code: String, language: String) = flow { open.getValue(code).await(); emit(AnnotatedString(code)) }
        }
        runSkikoComposeUiTest(size = Size(200f, 100f)) {
            var code by mutableStateOf("old")
            setContent {
                IntUiTheme { ProvideMarkdownStyling { CompositionLocalProvider(LocalCodeHighlighter provides highlighter) { Document("```kotlin\n$code\n```") } } }
            }
            fun shown(): String {
                waitForIdle()
                return listOf("old", "new").filter { onAllNodes(hasText(it), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty() }.joinToString()
            }
            line("A document with a Kotlin block, and a highlighter that gives its results late.")
            line()
            line("Before the first result: ${shown()}")
            assertEquals("old", shown(), "a new block shows its code before the colours")
            open.getValue("old").complete(Unit)
            shown()
            code = "new"
            val waiting = shown()
            line("The document's code is now \"new\", without a result: $waiting")
            assertEquals("old", waiting)
            open.getValue("new").complete(Unit)
            line("With the result: ${shown()}")
            assertEquals("new", shown())
        }
        line()
        line("Result: the block shows code that is no longer in the document. Reproduced.")
    }

    // Every image is a box with a name of its own, as the images of Jewel's Coil extension have.
    private val images = object : MarkdownRendererExtension {
        override val imageRendererExtension = object : ImageRendererExtension {
            @Composable
            override fun renderImage(image: InlineMarkdown.Image): ImageRenderResult = ImageRenderResult.Success(
                InlineTextContent(Placeholder(32.sp, 20.sp, PlaceholderVerticalAlign.Bottom)) {
                    Box(Modifier.fillMaxSize().semantics { contentDescription = image.title.orEmpty() })
                },
            )
        }
    }

    @Test
    fun aDrawnImageLeavesItsSourceInTheText() = evidence("45-markdown-image-source.txt",
        "Finding: the accessible text of a Markdown paragraph has the source of the images drawn in it") {
        runSkikoComposeUiTest(size = Size(400f, 100f), density = Density(1f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    val renderer = remember { MarkdownBlockRenderer.light(rendererExtensions = listOf(images)) }
                    ProvideMarkdownStyling(markdownBlockRenderer = renderer) { Document("Text before ![a cat](cat.png \"Cat\") and after.") }
                }
            }
            waitForIdle()
            val text = onNode(hasText("Text before", substring = true)).fetchSemanticsNode().config[SemanticsProperties.Text].joinToString("") { it.text }
            onNode(hasContentDescription("Cat")).fetchSemanticsNode()
            line("A paragraph with an image that an ImageRendererExtension draws, with the name Cat.")
            line()
            line("The paragraph's text in the semantics tree: $text")
            line("The image's own node: Cat")
            assertEquals("Text before  ![a cat](cat.png \"Cat\")  and after.", text)
        }
        line()
        line("Result: the image's Markdown source is in the text next to the drawn image. Reproduced.")
    }

    @Test
    fun aHardBreakMakesLaterOnesHard() = evidence("47-markdown-hard-breaks.txt",
        "Finding: after a line that ends with two spaces, a later line break of the same paragraph can be hard too") {
        val processor = MarkdownProcessor()
        fun text(markdown: String): String {
            fun List<InlineMarkdown>.text(): String = joinToString("") {
                when (it) {
                    is InlineMarkdown.Text -> it.content
                    is InlineMarkdown.Code -> it.content
                    is InlineMarkdown.StrongEmphasis -> it.inlineContent.text()
                    is InlineMarkdown.Link -> it.inlineContent.text()
                    InlineMarkdown.HardLineBreak -> " | "
                    InlineMarkdown.SoftLineBreak -> " "
                    else -> error("$it")
                }
            }
            return (processor.processMarkdownDocument(markdown).single() as MarkdownBlock.Paragraph).inlineContent.text()
        }
        line("Each paragraph has three lines, and only the first ends with two spaces. | is a hard line break.")
        line()
        for ((second, plain) in listOf("Second" to "Second", "**Second**" to "Second", "`code`" to "code", "See [a link](u)" to "See a link", "Tom &amp;" to "Tom &")) {
            val text = text("First  \n$second\nthird")
            line("Second line ${second.padEnd(16)} $text")
            assertEquals("First | $plain${if (second == plain) " " else " | "}third", text)
        }
        line()
        line("Result: after a second line that does not end with plain text, the next break is hard. Reproduced.")
    }

    @Test
    fun anAlertsTitleIsNotInTheThemesFont() = evidence("50-markdown-alert-title.txt",
        "Finding: the title of a GitHub alert is in the system's font, not in the theme's") {
        fun style(text: String): TextStyle {
            val results = mutableListOf<TextLayoutResult>()
            runSkikoComposeUiTest(size = Size(300f, 100f), density = Density(1f)) {
                setContent {
                    IntUiTheme(isDark = false) {
                        val processor = remember { MarkdownProcessor(listOf(GitHubAlertProcessorExtension)) }
                        val renderer = remember { MarkdownBlockRenderer.light(rendererExtensions = listOf(GitHubAlertRendererExtension(AlertStyling.light(), MarkdownStyling.light()))) }
                        ProvideMarkdownStyling(markdownProcessor = processor, markdownBlockRenderer = renderer) { Document("> [!NOTE]\n> Text") }
                    }
                }
                onNodeWithText(text).fetchSemanticsNode().config[SemanticsActions.GetTextLayoutResult].action!!(results)
            }
            return results.single().layoutInput.style
        }
        val (title, content) = style("Note") to style("Text")
        line("The styles that the two texts of an alert are laid out with, in IntUiTheme(isDark = false).")
        line()
        line("Text:  ${content.fontSize}, a font family of its own: ${content.fontFamily != null}")
        line("Title: ${title.fontSize}, a font family of its own: ${title.fontFamily != null}")
        assertNotEquals(null, content.fontFamily)
        assertEquals(null, title.fontFamily)
        line()
        line("Result: the title has no font family, so Compose takes the system's default font. Reproduced.")
    }

    @Test
    fun anAlertInAnAlertIsPutAfterIt() = evidence("51-markdown-nested-alert.txt",
        "Finding: an alert directly in an alert ends the outer one, and its content is a quote") {
        val processor = MarkdownProcessor(listOf(GitHubAlertProcessorExtension))
        fun List<MarkdownBlock>.outline(): String = joinToString(" ") {
            when (it) {
                is GitHubAlert -> "${it::class.simpleName}(${it.content.outline()})"
                is MarkdownBlock.BlockQuote -> "Quote(${it.children.outline()})"
                is MarkdownBlock.Paragraph -> it.inlineContent.joinToString("") { i -> (i as InlineMarkdown.Text).content }
                else -> error("$it")
            }
        }
        fun outline(markdown: String) = processor.processMarkdownDocument(markdown).outline()
        val quote = outline("> [!NOTE]\n> a\n>\n> > b\n>\n> c")
        val alert = outline("> [!NOTE]\n> a\n>\n> > [!TIP]\n> > b\n>\n> c")
        line("A quote in an alert:  $quote")
        line("An alert in an alert: $alert")
        assertEquals("Note(a Quote(b) c)", quote)
        assertEquals("Note(a) Tip(Quote(b) c)", alert)
        line()
        line("Result: the inner alert is after the outer one, and has a quote and the rest of the outer one. Reproduced.")
    }

    @Test
    fun anHtmlTableLosesItsHead() = evidence("52-markdown-html-table-head.txt",
        "Finding: an HTML table loses the rows of its thead") {
        val processor = MarkdownProcessor(listOf(GitHubTableProcessorExtension), parseEmbeddedHtml = true)
        // The classes of a table are internal, so this reads what they print.
        fun cells(markdown: String) = Regex("content='([^']*)'").findAll(processor.processMarkdownDocument(markdown).single().toString()).map { it.groupValues[1] }.toList()
        val rows = cells("<table><tr><th>Name</th></tr><tr><td>one</td></tr></table>")
        val head = cells("<table><thead><tr><th>Name</th></tr></thead><tbody><tr><td>one</td></tr></tbody></table>")
        line("The cells of a table with a row for the names and one under it:")
        line()
        line("Without a thead: ${rows.joinToString()}")
        line("With a thead:    ${head.joinToString()}")
        assertEquals(listOf("Name", "one"), rows)
        assertEquals(listOf("one"), head)
        line()
        line("Result: the row in the thead is gone, and the first one of the tbody is the header. Reproduced.")
    }

    @Test
    fun frontMatterThatNothingClosesIsGone() = evidence("54-markdown-unclosed-front-matter.txt",
        "Finding: a rule at the start of a document hides the lines after it that look like front matter") {
        val markdown = "---\nNote: read this\n\nText"
        fun texts(processor: MarkdownProcessor) = processor.processMarkdownDocument(markdown).joinToString {
            when (it) {
                is MarkdownBlock.Paragraph -> it.inlineContent.joinToString("") { i -> (i as InlineMarkdown.Text).content }
                is MarkdownBlock.ThematicBreak -> "a rule"
                else -> error("$it")
            }
        }
        val without = texts(MarkdownProcessor())
        val with = texts(MarkdownProcessor(listOf(FrontMatterProcessorExtension)))
        line("What shows of a rule, 'Note: read this', an empty line and 'Text':")
        line()
        line("Without the front matter extension: $without")
        line("With it:                            $with")
        assertEquals("a rule, Note: read this, Text", without)
        assertEquals("Text", with)
        line()
        line("Result: the rule and the line after it are gone. Reproduced.")
    }

    @Test
    fun aTableThatShrinksIsTooWide() = evidence("53-table-too-wide.txt",
        "Finding: a table without room for its columns is wider than its room, and starts to the left of it") {
        runSkikoComposeUiTest(size = Size(400f, 100f), density = Density(1f)) {
            setContent {
                Box(Modifier.padding(start = 50.dp).width(200.dp)) {
                    val cell: @Composable () -> Unit = { Box(Modifier.size(110.dp, 10.dp)) }
                    BasicTableLayout(rowCount = 1, columnCount = 9, cellBorderColor = Color.Black, modifier = Modifier.testTag("table"), rows = listOf(List(9) { cell }))
                }
            }
            val node = onNodeWithTag("table").fetchSemanticsNode()
            val (left, width) = node.positionInRoot.x to node.size.width
            line("A table of nine columns, each 110 wide, with borders of 1, in a room from 50 that is 200 wide.")
            line()
            line("The table starts at $left and is $width wide.")
            assertEquals(208, width)
            assertEquals(46f, left)
            line()
        }
        line("Result: the table is wider than its room. Reproduced.")
    }

    /** A clipboard in memory, in place of the system's. */
    private class MemoryClipboard : Clipboard {
        var entry: ClipEntry? = null
        override suspend fun getClipEntry(): ClipEntry? = entry
        override suspend fun setClipEntry(clipEntry: ClipEntry?) { entry = clipEntry }
        @Deprecated("Use platform-specific extension to get platform reference")
        override val nativeClipboard: Any = java.awt.datatransfer.Clipboard("markdown_selection")
    }

    /** What Cmd+C copies after [act] on a selectable document tagged `document`, whose images are drawn. */
    private fun copied(markdown: String, act: SkikoComposeUiTest.() -> Unit): String? {
        var copied: String? = null
        runSkikoComposeUiTest(size = Size(300f, 100f), density = Density(1f)) {
            val clipboard = MemoryClipboard()
            setContent {
                IntUiTheme(isDark = false) {
                    val renderer = remember { MarkdownBlockRenderer.light(rendererExtensions = listOf(images)) }
                    ProvideMarkdownStyling(markdownBlockRenderer = renderer) {
                        CompositionLocalProvider(LocalClipboard provides clipboard) {
                            val processor = JewelTheme.markdownProcessor
                            Markdown(remember { processor.processMarkdownDocument(markdown) }, markdown, Modifier.testTag("document"), selectable = true)
                        }
                    }
                }
            }
            waitForIdle()
            act()
            waitForIdle()
            onAllNodes(isRoot())[0].performKeyInput { withKeyDown(Key.MetaLeft) { pressKey(Key.C) } }
            waitForIdle()
            copied = (clipboard.entry?.nativeClipEntry as? Transferable)?.getTransferData(DataFlavor.stringFlavor) as String?
        }
        return copied
    }

    private fun SkikoComposeUiTest.drag(from: Offset, to: Offset) {
        onNodeWithTag("document").performMouseInput { moveTo(from); press(); moveTo((from + to) / 2f); moveTo(to); release() }
        waitForIdle()
    }

    @Test
    fun onlyAPointerSelectsAndNotFromALink() = evidence("48-markdown-selection.txt",
        "Finding: in selectable Markdown the keyboard does not change the selection, and a drag from a link selects nothing") {
        val document = "One two three\n\n[A link](u) and text"
        val first = Offset(1f, 8f)
        fun SkikoComposeUiTest.dragOne() = drag(first, Offset(24f, 8f))
        fun SkikoComposeUiTest.press(key: Key, with: Key? = null) {
            onRoot().performKeyInput { if (with == null) pressKey(key) else withKeyDown(with) { pressKey(key) } }
            waitForIdle()
        }
        line("Two paragraphs, \"One two three\" and \"A link and text\". What Cmd+C copies after:")
        line()
        fun measure(what: String, act: SkikoComposeUiTest.() -> Unit) = copied(document, act).also { line("${what.padEnd(30)} ${it?.replace("\n", " / ")}") }
        assertEquals("One", measure("a drag over One") { dragOne() })
        val keys = listOf(
            measure("the drag, then Cmd+A") { dragOne(); press(Key.A, Key.MetaLeft) },
            measure("the drag, then Shift+Right") { dragOne(); press(Key.DirectionRight, Key.ShiftLeft) },
            measure("the drag, then Shift+Down") { dragOne(); press(Key.DirectionDown, Key.ShiftLeft) },
        )
        val clicked = measure("a click in One, then Cmd+A") { onNodeWithTag("document").performMouseInput { click(Offset(8f, 8f)) }; waitForIdle(); press(Key.A, Key.MetaLeft) }
        val fromText = measure("a drag from and text to One") { drag(Offset(70f, 40f), first) }
        val fromLink = measure("a drag from the link to One") { drag(Offset(15f, 40f), first) }
        assertEquals(List(3) { "One" }, keys)
        assertEquals(null, clicked)
        assertEquals("One two three\nA link and t", fromText)
        assertEquals(null, fromLink)
        line()
        line("Result: none of these keys changes the selection, and the drag from the link selects nothing. Reproduced.")
    }

    @Test
    fun copyingNextToADrawnImageIsCutShort() = evidence("49-markdown-copied-images.txt",
        "Finding: a selection that starts or ends in a paragraph with a drawn image copies the wrong part of it") {
        val (start, end) = Offset(1f, 8f) to Offset(299f, 12f)
        val alone = copied("a ![cat](u) b") { drag(start, end) }
        val between = copied("One\n\na ![cat](u) b\n\nTwo") { drag(start, Offset(299f, 70f)) }
        line("What Cmd+C copies after a drag over the whole document, with an image that an ImageRendererExtension draws:")
        line()
        line("One paragraph, a ![cat](u) b                 $alone")
        line("The same paragraph between One and Two       ${between?.replace("\n", " / ")}")
        assertEquals("a  ![", alone)
        assertEquals("One\na  ![cat](u)  b\nTwo", between)
        line()
        line("Result: the paragraph is cut short when the selection ends in it. Reproduced.")
    }

    @Test
    fun anEditorPreviewShowsOtherBlocksThanItsText() = evidence("56-markdown-edits.txt",
        "Finding: after some edits, a processor for an editor's preview gives other blocks than the new text has") {
        fun text(inlines: List<InlineMarkdown>): String = inlines.joinToString("") {
            when (it) {
                is InlineMarkdown.Text -> it.content
                is InlineMarkdown.SoftLineBreak -> " "
                is InlineMarkdown.Link -> "${text(it.inlineContent)} (to ${it.destination})"
                else -> error("$it")
            }
        }
        fun shown(blocks: List<MarkdownBlock>) = blocks.joinToString(", ") {
            when (it) {
                is MarkdownBlock.Paragraph -> "'${text(it.inlineContent)}'"
                is MarkdownBlock.CodeBlock.FencedCodeBlock -> "code '${it.content.replace("\n", "\\n")}'"
                else -> error("$it")
            }
        }
        fun measure(what: String, before: String, after: String): Pair<String, String> {
            val editor = MarkdownProcessor(markdownMode = MarkdownMode.EditorPreview(null))
            editor.processMarkdownDocument(before)
            val blocks = shown(editor.processMarkdownDocument(after)) to shown(MarkdownProcessor().processMarkdownDocument(after))
            line(what)
            line("  the edited document: ${blocks.first}")
            line("  the new text parsed: ${blocks.second}")
            return blocks
        }
        val fence = measure("A new fence before 'one' and 'two':", "one\n\ntwo", "```\none\n\ntwo")
        val heading = measure("'# two' under 'one' without its space:", "one\n# two", "one\n#two")
        val link = measure("Another destination for the link 'one':", "[one]\n\n[one]: a\n\ntwo", "[one]\n\n[one]: b\n\ntwo")
        assertEquals("code 'one', 'two'" to "code 'one\\n\\ntwo'", fence)
        assertEquals("'one', '#two'" to "'one #two'", heading)
        assertEquals("'one (to a)', 'two'" to "'one (to b)', 'two'", link)
        line()
        line("Result: the blocks around the edit are the old ones, also where the edit changes them. Reproduced.")
    }

    @Test
    fun provideMarkdownStylingLeavesItsModeOut() = evidence("57-markdown-mode.txt",
        "Finding: the standalone ProvideMarkdownStyling does not provide the MarkdownMode that it is given") {
        val preview = MarkdownMode.EditorPreview(null)
        fun name(mode: MarkdownMode) = if (mode === preview) "the given EditorPreview" else mode::class.simpleName!!
        var styled: MarkdownMode? = null
        var wrapped: MarkdownMode? = null
        runSkikoComposeUiTest(size = Size(100f, 100f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    ProvideMarkdownStyling(markdownMode = preview) {
                        styled = JewelTheme.markdownMode
                        WithMarkdownMode(preview) { wrapped = JewelTheme.markdownMode }
                    }
                }
            }
        }
        line("JewelTheme.markdownMode in ProvideMarkdownStyling(markdownMode = preview): ${name(styled!!)}")
        line("The same in WithMarkdownMode(preview): ${name(wrapped!!)}")
        assertEquals<MarkdownMode?>(MarkdownMode.Standalone, styled)
        assertEquals<MarkdownMode?>(preview, wrapped)
        line()
        line("Result: LazyMarkdown takes its scrolling synchronizer from this mode, so the panes don't scroll together. Reproduced.")
    }

    @Test
    fun blocksOnOneLineSendTheEditorAway() = evidence("58-blocks-on-one-line.txt",
        "Finding: with two blocks on one source line, a scroll of the preview moves its editor far away and back") {
        // Every source line is 20 pixels high in the editor.
        fun offsets(first: String): List<Pair<String, Int>> {
            val found = mutableListOf<Pair<String, Int>>()
            runSkikoComposeUiTest(size = Size(300f, 200f)) {
                val state = LazyListState()
                val synchronizer = ScrollingSynchronizer.createContinuous(state)!!
                val mode = MarkdownMode.EditorPreview(synchronizer)
                val processor = MarkdownProcessor(emptyList(), mode, parseEmbeddedHtml = true)
                val styling = MarkdownStyling.light()
                val renderer = ScrollSyncMarkdownBlockRenderer(styling, emptyList(), InlineMarkdownRenderer.create(emptyList()))
                val source = first + "\n\n" + (1..50).joinToString("\n\n") { "Paragraph $it" }
                val blocks = processor.processMarkdownDocument(source)
                setContent {
                    IntUiTheme(isDark = false) {
                        ProvideMarkdownStyling(markdownStyling = styling, markdownBlockRenderer = renderer, markdownMode = mode, markdownProcessor = processor) {
                            WithMarkdownMode(mode) { LazyMarkdown(blocks, Modifier.size(300.dp, 200.dp), state = state, selectable = true) }
                        }
                    }
                }
                waitForIdle()
                repeat(16) {
                    runOnIdle {
                        found += "${state.firstVisibleItemIndex}+${state.firstVisibleItemScrollOffset}" to
                            synchronizer.editorOffsetAtPreview(1900) { it * 20 }
                        state.dispatchRawDelta(5f)
                    }
                    waitForIdle()
                }
            }
            return found
        }
        for (first in listOf("<p>a</p><p>b</p>", "<p>a</p>\n<p>b</p>")) {
            line("The preview of '${first.replace("\n", "\\n")}' and 50 paragraphs, 5 pixels at a time: the block at its top, how far that one is scrolled, and the editor's offset")
            val found = offsets(first)
            line(found.joinToString { (at, editor) -> "$at: $editor" })
            // The editor can scroll 1900 pixels, and the two blocks are at its start.
            assertEquals(1583, found.single { it.first == "0+20" }.second)
            assertEquals(true, found.single { it.first == "1+1" }.second < 5)
        }
        line()
        line("Result: in the first of the two blocks the editor goes through its whole text, and in the second one it is back. Reproduced.")
    }
}
