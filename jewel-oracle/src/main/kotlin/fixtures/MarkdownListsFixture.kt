// Markdown lists: numbers and bullets on every level, loose lists, one of them for a link definition, and numbers wider than their column. Rune side: rune-intui/parity/src/fixtures/markdown_lists.rs. Scenarios: scenarios/markdown_lists/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownListsFixture : Fixture {
    override val name = "markdown_lists"
    override val width = 640
    override val height = 644

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "1. One\n" +
        "2. Two, with words that wrap onto the item's second line\n" +
        "   1. Roman\n" +
        "      1. Letter\n" +
        "      2. Letters [link](https://example.com/item)\n" +
        "   2. Second roman\n" +
        "3. Three\n" +
        "\n" +
        "1) Loose\n" +
        "\n" +
        "   Its second paragraph\n" +
        "\n" +
        "2) Loose too\n" +
        "\n" +
        "- Bullet with `code`\n" +
        "  - Hollow\n" +
        "    - Square\n" +
        "\n" +
        "9) Nine\n" +
        "10) Ten\n" +
        "11) Eleven\n" +
        "\n" +
        "5. ### Loose heading\n" +
        "\n" +
        "6. ### Another\n" +
        "\n" +
        "3) Before\n" +
        "4) Loose, for the definition after it\n" +
        "\n" +
        "   [link]: https://example.com\n" +
        "5) After"

    /** The texts under the document, with the keys Ruwel gives them. */
    private val TEXTS = listOf(
        "lists_0_0.marker" to "1.",
        "lists_0_0_0" to "One",
        "lists_0_1.marker" to "2.",
        "lists_0_1_0" to "Two, with words that wrap onto the item's second line",
        "lists_0_1_1_0.marker" to "i.",
        "lists_0_1_1_0_0" to "Roman",
        "lists_0_1_1_0_1_0.marker" to "a.",
        "lists_0_1_1_0_1_0_0" to "Letter",
        "lists_0_1_1_0_1_1.marker" to "b.",
        "lists_0_1_1_0_1_1_0" to "Letters link",
        "lists_0_1_1_1.marker" to "ii.",
        "lists_0_1_1_1_0" to "Second roman",
        "lists_0_2.marker" to "3.",
        "lists_0_2_0" to "Three",
        "lists_1_0.marker" to "1)",
        "lists_1_0_0" to "Loose",
        "lists_1_0_1" to "Its second paragraph",
        "lists_1_1.marker" to "2)",
        "lists_1_1_0" to "Loose too",
        "lists_2_0.marker" to "•",
        "lists_2_0_0" to "Bullet with code",
        "lists_2_0_1_0.marker" to "◦",
        "lists_2_0_1_0_0" to "Hollow",
        "lists_2_0_1_0_1_0.marker" to "▪",
        "lists_2_0_1_0_1_0_0" to "Square",
        "lists_3_0.marker" to "9)",
        "lists_3_0_0" to "Nine",
        "lists_3_1.marker" to "10)",
        "lists_3_1_0" to "Ten",
        "lists_3_2.marker" to "11)",
        "lists_3_2_0" to "Eleven",
        "lists_4_0.marker" to "5.",
        "lists_4_0_0" to "Loose heading",
        "lists_4_1.marker" to "6.",
        "lists_4_1_0" to "Another",
        "lists_5_0.marker" to "3)",
        "lists_5_0_0" to "Before",
        "lists_5_1.marker" to "4)",
        "lists_5_1_0" to "Loose, for the definition after it",
        "lists_5_2.marker" to "5)",
        "lists_5_2_0" to "After",
    )

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        TEXTS.map { (key, text) -> oracle.DerivedKey("$p$key", "${p}lists", "", text) } +
            oracle.DerivedKey("${p}lists_0_1_1_0_1_1_0.link_0", "${p}lists_0_1_1_0_1_1_0", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes { p -> MarkdownDocument("${p}lists", DOCUMENT) { opened += it } }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
