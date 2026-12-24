// Findings in Jewel's Markdown (jewel-markdown-core and its Int UI standalone styling): the dark
// theme's headings and inline code take the light theme's colours, a disabled link loses its colour,
// the keyboard cannot reach a link in a heading, a struck link loses its strike under the pointer, and
// the text of a paragraph has the source of the images drawn in it, edited code shows its old text, and a
// hard line break can make a later one hard.
@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class, org.jetbrains.jewel.foundation.ExperimentalJewelApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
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
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.sp
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import org.jetbrains.jewel.foundation.code.MimeType
import org.jetbrains.jewel.foundation.code.highlighting.CodeHighlighter
import org.jetbrains.jewel.foundation.code.highlighting.LocalCodeHighlighter
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.markdown.standalone.ProvideMarkdownStyling
import org.jetbrains.jewel.intui.markdown.standalone.light
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.markdown.InlineMarkdown
import org.jetbrains.jewel.markdown.Markdown
import org.jetbrains.jewel.markdown.MarkdownBlock
import org.jetbrains.jewel.markdown.extensions.ImageRenderResult
import org.jetbrains.jewel.markdown.extensions.ImageRendererExtension
import org.jetbrains.jewel.markdown.extensions.MarkdownRendererExtension
import org.jetbrains.jewel.markdown.extensions.github.strikethrough.GitHubStrikethroughProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.strikethrough.GitHubStrikethroughRendererExtension
import org.jetbrains.jewel.markdown.extensions.markdownProcessor
import org.jetbrains.jewel.markdown.extensions.markdownStyling
import org.jetbrains.jewel.markdown.processing.MarkdownProcessor
import org.jetbrains.jewel.markdown.rendering.MarkdownBlockRenderer
import org.jetbrains.jewel.markdown.rendering.MarkdownStyling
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

    @Test
    fun aDrawnImageLeavesItsSourceInTheText() = evidence("45-markdown-image-source.txt",
        "Finding: the accessible text of a Markdown paragraph has the source of the images drawn in it") {
        // Every image is a box with a name of its own, as the images of Jewel's Coil extension have.
        val images = object : MarkdownRendererExtension {
            override val imageRendererExtension = object : ImageRendererExtension {
                @Composable
                override fun renderImage(image: InlineMarkdown.Image): ImageRenderResult = ImageRenderResult.Success(
                    InlineTextContent(Placeholder(32.sp, 20.sp, PlaceholderVerticalAlign.Bottom)) {
                        Box(Modifier.fillMaxSize().semantics { contentDescription = image.title.orEmpty() })
                    },
                )
            }
        }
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
}
