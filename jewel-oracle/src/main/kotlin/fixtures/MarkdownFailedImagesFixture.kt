// Markdown images that can't be shown (#648), in a light pane and a dark pane: Jewel puts a link in the
// place of each. Rune side: rune-intui/parity/src/fixtures/markdown_failed_images.rs.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownFailedImagesFixture : Fixture {
    override val name = "markdown_failed_images"
    override val width = 640
    override val height = 344

    override val scenes = listOf(Scene("normal"))

    private val PARAGRAPHS = listOf(
        "Text before ![a cat](cat.png \"Cat\") and after.",
        "Without a text: ![](images/dog.png)",
        "*Emphasis ![a cat](cat.png)* and **bold ![a dog](dog.png)**.",
        "All of a link: [![](badge.png)](https://example.com/badge)",
        "In a link: [see ![a badge](badge.png) here](https://example.com/text).",
        "### Heading ![a cat](cat.png)",
        "Next to one: ![](40x24 \"Shown\") ![a cat that did not load, with a text on two lines](cat.png)",
    )
    private const val DISABLED = "Disabled: ![a cat](cat.png)"

    private const val BROKEN = "\uD83D\uDDBC\u00A0"

    /** The paragraphs' texts by the keys Ruwel gives them, and the links, which have no name. */
    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            "Text before ${BROKEN}a cat and after.",
            "Without a text: ${BROKEN}images/dog.png",
            "Emphasis ${BROKEN}a cat and bold ${BROKEN}a dog.",
            "All of a link: ${BROKEN}https://example.com/badge",
            "In a link: see ${BROKEN}a badge here.",
            "Heading ${BROKEN}a cat",
            "Next to one:  ![](40x24 \"Shown\")  ${BROKEN}a cat that did not load, with a text on two lines",
        ).mapIndexed { i, text -> oracle.DerivedKey("${p}failing_$i", "${p}failing", "", text) } +
            listOf("0.image_0" to 0, "1.image_0" to 0, "2.image_0" to 0, "2.image_1" to 1, "3.link_0" to 0, "4.link_0" to 0, "5.image_0" to 0, "6.image_1" to 0)
                .map { (key, n) -> oracle.DerivedKey("${p}failing_$key", "${p}failing_${key.first()}", "", "", unnamed = n) } +
            oracle.DerivedKey("${p}failing_off_0", "${p}failing_off", "", "Disabled: ${BROKEN}a cat")
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(imageKeys = mapOf("Shown" to "failing_6.image_0")) { p ->
        MarkdownDocument("${p}failing", PARAGRAPHS.joinToString("\n\n")) { opened += it }
        MarkdownDocument("${p}failing_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
