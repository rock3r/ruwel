// Markdown whose text can be selected (`selectable` of Jewel's Markdown), in a light pane and a dark pane:
// a heading, a paragraph that wraps with styles, code and a link, a list, a quote and a code block. A right press
// opens Jewel's text menu on it, which has only Copy. The documents get a clipboard in memory, as Copy would
// overwrite the clipboard of the machine that runs the oracle. Rune side:
// rune-intui/parity/src/fixtures/markdown_selection.rs. Scenarios: scenarios/markdown_selection/.
package fixtures

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalClipboard
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object MarkdownSelectionFixture : Fixture {
    override val name = "markdown_selection"
    override val width = 640
    override val height = 360
    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT = "## A heading\n" +
        "\n" +
        "A paragraph wraps onto a second line, with *emphasis*, **strong text**, `code` and [a link](https://example.com).\n" +
        "\n" +
        "1. First item\n" +
        "2. Second item\n" +
        "\n" +
        "> A quote\n" +
        "\n" +
        "```\n" +
        "let a = 1;\n" +
        "let b = 2;\n" +
        "```\n" +
        "\n" +
        "The end"

    /** The light document's menu. The scenarios open none on the dark one, as nothing in a menu tells the two apart. */
    override val popups = listOf(oracle.PopupSpec("selection.menu", anchor = "selection", shadow = PopupContainerMetrics.defaults().shadowSize.value, marker = "selection.copy"))

    override val derivedKeys = listOf(oracle.DerivedKey("selection.copy", "selection.menu", "", "Copy, ⌘C", lazy = true)) + listOf("", "dark_").flatMap { p ->
        listOf(
            "selection_0" to "A heading",
            "selection_1" to "A paragraph wraps onto a second line, with emphasis, strong text, code and a link.",
            "selection_2_0.marker" to "1.",
            "selection_2_0_0" to "First item",
            "selection_2_1.marker" to "2.",
            "selection_2_1_0" to "Second item",
            "selection_3_0" to "A quote",
            "selection_4" to "let a = 1;\nlet b = 2;",
            "selection_5" to "The end",
        ).map { (key, text) -> oracle.DerivedKey("$p$key", "${p}selection", "", text) } +
            oracle.DerivedKey("${p}selection_1.link_0", "${p}selection_1", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = CompositionLocalProvider(LocalClipboard provides clipboard) {
        MarkdownPanes { p -> MarkdownDocument("${p}selection", DOCUMENT, selectable = true) { opened += it } }
    }

    private val clipboard = MemoryClipboard()

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
