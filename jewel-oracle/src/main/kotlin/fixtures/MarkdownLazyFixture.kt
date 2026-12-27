// A long Markdown document that builds only the blocks in view (Jewel's LazyMarkdown), in a light pane and a dark
// pane: 40 parts, each with a heading, a paragraph that wraps, a list, a quote and a code block, in a vertical
// container with an always visible scrollbar. A press on the strip under a pane's document makes the document
// narrower. Rune side: rune-intui/parity/src/fixtures/markdown_lazy.rs. Scenarios: scenarios/markdown_lazy/.
package fixtures

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsDark
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.markdown.LazyMarkdown
import org.jetbrains.jewel.markdown.extensions.markdownProcessor
import org.jetbrains.jewel.ui.component.VerticallyScrollableContainer
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible

object MarkdownLazyFixture : Fixture {
    override val name = "markdown_lazy"
    override val width = 640
    override val height = 360
    override val scenes = listOf(Scene("normal"))

    private const val PARTS = 40
    private const val PARAGRAPH = "wraps onto a second line, with emphasis, code and some more words after them."

    private val DOCUMENT = (1..PARTS).joinToString("\n\n") { n ->
        "## Part $n\n\nParagraph $n wraps onto a second line, with *emphasis*, `code` and some more words after them.\n\n" +
            "$n. Item $n\n\n> Quote $n\n\n```\nlet a = $n;\n```"
    }

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        (0 until PARTS).flatMap { part ->
            val (n, first) = part + 1 to part * 5
            listOf(
                "$first" to "Part $n",
                "${first + 1}" to "Paragraph $n $PARAGRAPH",
                "${first + 2}_0.marker" to "$n.",
                "${first + 2}_0_0" to "Item $n",
                "${first + 3}_0" to "Quote $n",
                "${first + 4}" to "let a = $n;",
            ).map { (key, text) -> oracle.DerivedKey("${p}lazy_$key", "${p}lazy", "", text, lazy = true) }
        }
    }

    private var narrow by mutableStateOf(false)

    override fun reset() { narrow = false }

    override fun observe(into: JsonObjectBuilder) { into.put("narrow", narrow) }

    @OptIn(ExperimentalJewelApi::class)
    @Composable
    override fun Content() = MarkdownPanes { p ->
        val processor = JewelTheme.markdownProcessor
        val blocks = remember(processor) { processor.processMarkdownDocument(DOCUMENT) }
        val state = rememberLazyListState()
        val style = if (JewelTheme.isDark) ScrollbarStyle.macOsDark(scrollbarVisibility = AlwaysVisible.macOs()) else ScrollbarStyle.macOsLight(scrollbarVisibility = AlwaysVisible.macOs())
        VerticallyScrollableContainer(scrollState = state, modifier = Modifier.testTag("${p}lazy_view").size(296.dp, 300.dp), style = style) {
            LazyMarkdown(blocks, Modifier.testTag("${p}lazy").width(if (narrow) 200.dp else 270.dp), state = state, selectable = true)
        }
        Box(Modifier.size(296.dp, 20.dp).pointerInput(Unit) { detectTapGestures { narrow = true } })
    }
}
