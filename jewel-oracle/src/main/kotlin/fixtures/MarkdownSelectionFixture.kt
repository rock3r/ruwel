// Markdown whose text can be selected (`selectable` of Jewel's Markdown), in a light pane and a dark pane:
// a heading, a paragraph that wraps with styles, code and a link, a list, a quote and a code block. Rune side:
// rune-intui/src/fixtures/markdown_selection.rs. Scenarios: scenarios/markdown_selection/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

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

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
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
    override fun Content() = MarkdownPanes { p -> MarkdownDocument("${p}selection", DOCUMENT, selectable = true) { opened += it } }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
