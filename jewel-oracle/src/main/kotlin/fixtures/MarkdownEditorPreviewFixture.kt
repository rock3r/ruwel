// An editor and the preview of its Markdown that scroll together (Jewel's MarkdownMode.EditorPreview, with
// ContinuousScrollingSynchronizer.syncScrolling), in a light pane and a dark pane: a text area over a LazyMarkdown in a
// vertical container, both with an always visible scrollbar. Rune side:
// rune-intui/parity/src/fixtures/markdown_editor_preview.rs. Scenarios: scenarios/markdown_editor_preview/.
package fixtures

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.markdown.standalone.ProvideMarkdownStyling
import org.jetbrains.jewel.intui.markdown.standalone.styling.dark
import org.jetbrains.jewel.intui.markdown.standalone.styling.light
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsDark
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.markdown.LazyMarkdown
import org.jetbrains.jewel.markdown.MarkdownMode
import org.jetbrains.jewel.markdown.WithMarkdownMode
import org.jetbrains.jewel.markdown.processing.MarkdownProcessor
import org.jetbrains.jewel.markdown.rendering.InlineMarkdownRenderer
import org.jetbrains.jewel.markdown.rendering.MarkdownStyling
import org.jetbrains.jewel.markdown.rendering.create
import org.jetbrains.jewel.markdown.scrolling.ScrollSyncMarkdownBlockRenderer
import org.jetbrains.jewel.markdown.scrolling.ScrollingSynchronizer
import org.jetbrains.jewel.markdown.scrolling.sourceLineOffsets
import org.jetbrains.jewel.markdown.scrolling.syncScrolling
import org.jetbrains.jewel.ui.component.TextArea
import org.jetbrains.jewel.ui.component.VerticallyScrollableContainer
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

object MarkdownEditorPreviewFixture : Fixture {
    override val name = "markdown_editor_preview"
    override val width = 640
    override val height = 360
    override val scenes = listOf(Scene("normal"))

    private const val PARTS = 20
    private const val WORDS = "These words are on one line of the source, and on several lines on both sides."

    private val DOCUMENT = (1..PARTS).joinToString("\n\n") { n ->
        "## Part $n\n\nParagraph $n. $WORDS\n\n```\nlet a = $n;\nlet b = $n;\n```\n\n\n\nThe end of part $n."
    }

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        (0 until PARTS).flatMap { part ->
            val (n, first) = part + 1 to part * 4
            listOf(
                "$first" to "Part $n",
                "${first + 1}" to "Paragraph $n. $WORDS",
                "${first + 2}" to "let a = $n;\nlet b = $n;",
                "${first + 3}" to "The end of part $n.",
            ).map { (key, text) -> oracle.DerivedKey("${p}pair_$key", "${p}pair", "", text, lazy = true) }
        }
    }

    private val panes = listOf("", "dark_")
    private var texts = panes.associateWith { TextFieldState(DOCUMENT) }
    private val scrolls = mutableMapOf<String, ScrollState>()
    private var density = 1f

    override fun reset() { texts = panes.associateWith { TextFieldState(DOCUMENT) } }

    override fun observe(into: JsonObjectBuilder) {
        for (p in panes) {
            into.put("${p}pair_length", texts.getValue(p).text.length)
            into.put("${p}pair_editor_offset", (scrolls[p]?.value ?: 0) / density)
        }
    }

    @OptIn(ExperimentalJewelApi::class)
    @Composable
    override fun Content() {
        remember { reset() }
        MarkdownPanes { p -> Pair(p) }
    }

    @OptIn(ExperimentalJewelApi::class)
    @Composable
    private fun Pair(p: String) {
        val dark = JewelTheme.isDark
        density = LocalDensity.current.density
        val text = texts.getValue(p)
        val editor = rememberScrollState().also { scrolls[p] = it }
        val preview = rememberLazyListState()
        val synchronizer = remember(preview) { ScrollingSynchronizer.createContinuous(preview)!! }
        val mode = remember(synchronizer) { MarkdownMode.EditorPreview(synchronizer) }
        var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
        val offsets by remember { derivedStateOf { layout?.sourceLineOffsets() ?: { _: Int -> null } } }
        LaunchedEffect(synchronizer) { synchronizer.syncScrolling(editor) { offsets } }

        val styling = remember(dark) { if (dark) MarkdownStyling.dark() else MarkdownStyling.light() }
        val renderer = remember(styling) { ScrollSyncMarkdownBlockRenderer(styling, emptyList(), InlineMarkdownRenderer.create(emptyList())) }
        val processor = remember(mode) { MarkdownProcessor(emptyList(), mode) }
        val source = text.text.toString()
        val blocks = remember(source) { processor.processMarkdownDocument(source) }
        val bar = if (dark) {
            ScrollbarStyle.macOsDark(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = AlwaysVisible.macOs())
        } else {
            ScrollbarStyle.macOsLight(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = AlwaysVisible.macOs())
        }
        TextArea(
            text,
            Modifier.size(296.dp, 160.dp).testTag("${p}pair_editor"),
            scrollState = editor,
            scrollbarStyle = bar,
            onTextLayout = { result -> result()?.let { layout = it } },
        )
        ProvideMarkdownStyling(markdownStyling = styling, markdownBlockRenderer = renderer, markdownMode = mode, markdownProcessor = processor) {
            // ProvideMarkdownStyling doesn't pass its mode on (finding 57).
            WithMarkdownMode(mode) {
                VerticallyScrollableContainer(scrollState = preview, modifier = Modifier.testTag("${p}pair_view").size(296.dp, 160.dp), style = bar) {
                    LazyMarkdown(blocks, Modifier.testTag("${p}pair").width(270.dp), state = preview, selectable = true)
                }
            }
        }
    }
}
