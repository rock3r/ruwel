// Markdown headings: Jewel's Markdown headings, H1 to H6, in a light pane and a dark pane side by
// side. H2 has inline code and H3 a link, whose colours are the heading's own. Rune side:
// rune-intui/parity/src/fixtures/markdown_headings.rs.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownHeadingsFixture : Fixture {
    override val name = "markdown_headings"
    override val width = 640
    override val height = 496

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT = "# Heading one\n\n## Two with `code`\n\n### Three with [a link](https://example.com)\n\n" +
        "#### Heading four\n\n##### Heading five\n\n###### Heading six"

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf("Heading one", "Two with code", "Three with a link", "Heading four", "Heading five", "Heading six")
            .mapIndexed { i, text -> oracle.DerivedKey("${p}headings_$i", "${p}headings", "", text) } +
            oracle.DerivedKey("${p}headings_2.link_0", "${p}headings_2", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes { p -> MarkdownDocument("${p}headings", DOCUMENT) { opened += it } }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
