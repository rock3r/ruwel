// Markdown with Jewel's GitHub strikethrough extension, and a disabled document. Rune side:
// rune-intui/parity/src/fixtures/markdown_strikethrough.rs. Scenarios: scenarios/markdown_strikethrough/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownStrikethroughFixture : Fixture {
    override val name = "markdown_strikethrough"
    override val width = 640
    override val height = 260

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "Some ~~struck~~ and ~single~ words, ~~**strong** and `code`~~.\n" +
        "\n" +
        "A text ~~is struck on both of the lines that it wraps onto in its pane~~.\n" +
        "\n" +
        "A ~~[struck](https://example.com/struck)~~ link and [a ~~half~~ one](https://example.com/half).\n" +
        "\n" +
        "### A ~~heading~~"
    private const val DISABLED = "Off: ~~struck~~"

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            oracle.DerivedKey("${p}struck_0", "${p}struck", "", "Some struck and single words, strong and code."),
            oracle.DerivedKey("${p}struck_1", "${p}struck", "", "A text is struck on both of the lines that it wraps onto in its pane."),
            oracle.DerivedKey("${p}struck_2", "${p}struck", "", "A struck link and a half one."),
            oracle.DerivedKey("${p}struck_2.link_0", "${p}struck_2", "", "", unnamed = 0),
            oracle.DerivedKey("${p}struck_2.link_1", "${p}struck_2", "", "", unnamed = 1),
            oracle.DerivedKey("${p}struck_3", "${p}struck", "", "A heading"),
            oracle.DerivedKey("${p}struck_off_0", "${p}struck_off", "", "Off: struck"),
        )
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(strikethrough = true) { p ->
        MarkdownDocument("${p}struck", DOCUMENT) { opened += it }
        MarkdownDocument("${p}struck_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
