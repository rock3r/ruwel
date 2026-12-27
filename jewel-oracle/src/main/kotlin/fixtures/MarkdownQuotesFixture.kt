// Markdown quotes: text, a list with a quote in it, a nested quote and headings in a quote. Rune side: rune-intui/parity/src/fixtures/markdown_quotes.rs. Scenarios: scenarios/markdown_quotes/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownQuotesFixture : Fixture {
    override val name = "markdown_quotes"
    override val width = 640
    override val height = 364

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "> A quote with **strong** text, `code` and [a link](https://example.com/quote) wraps like any paragraph.\n" +
        ">\n" +
        "> - An item\n" +
        ">   > A quote in it\n" +
        ">\n" +
        "> > Nested\n" +
        ">\n" +
        "> ### Heading\n" +
        "> ###### Heading six\n" +
        "\n" +
        "After\n"

    /** The texts under the document, with the keys Ruwel gives them. */
    private val TEXTS = listOf(
        "quotes_0_0" to "A quote with strong text, code and a link wraps like any paragraph.",
        "quotes_0_1_0.marker" to "•",
        "quotes_0_1_0_0" to "An item",
        "quotes_0_1_0_1_0" to "A quote in it",
        "quotes_0_2_0" to "Nested",
        "quotes_0_3" to "Heading",
        "quotes_0_4" to "Heading six",
        "quotes_1" to "After",
    )

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        TEXTS.map { (key, text) -> oracle.DerivedKey("$p$key", "${p}quotes", "", text) } +
            oracle.DerivedKey("${p}quotes_0_0.link_0", "${p}quotes_0_0", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes { p -> MarkdownDocument("${p}quotes", DOCUMENT) { opened += it } }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
