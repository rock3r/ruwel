// Markdown with Jewel's front matter extension: a document whose front matter has texts and lists, some too long for
// their column, and a disabled one. Rune side: rune-intui/parity/src/fixtures/markdown_front_matter.rs. Scenario:
// scenarios/markdown_front_matter/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownFrontMatterFixture : Fixture {
    override val name = "markdown_front_matter"
    override val width = 640
    override val height = 640

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "---\n" +
        "title: Front matter # and more\n" +
        "tags: [one, 'two, three']\n" +
        "empty:\n" +
        "steps:\n" +
        "  - First\n" +
        "  - A step with more words than its column has room for\n" +
        "summary: >\n" +
        "  Folded lines\n" +
        "  with words that wrap\n" +
        "\n" +
        "  and a second paragraph\n" +
        "code: |-\n" +
        "  a\n" +
        "    b\n" +
        "home: https://example.com\n" +
        "---\n" +
        "\n" +
        "Text after it"
    private const val DISABLED = "---\nauthor: Nobody\n---"

    /** The texts, with the keys Ruwel gives them. */
    private val TEXTS = listOf(
        "fm_0_0_0" to "title",
        "fm_0_0_1" to "Front matter # and more",
        "fm_0_1_0" to "tags",
        "fm_0_1_1_0_0" to "one",
        "fm_0_1_1_1_0" to "two, three",
        "fm_0_2_0" to "empty",
        "fm_0_3_0" to "steps",
        "fm_0_3_1_0_0" to "First",
        "fm_0_3_1_1_0" to "A step with more words than its column has room for",
        "fm_0_4_0" to "summary",
        "fm_0_4_1" to "Folded lines with words that wrap\n\nand a second paragraph\n",
        "fm_0_5_0" to "code",
        "fm_0_5_1" to "a\n  b",
        "fm_0_6_0" to "home",
        "fm_0_6_1" to "https://example.com",
        "fm_1" to "Text after it",
        "fm_off_0_0_0" to "author",
        "fm_off_0_0_1" to "Nobody",
    )

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        TEXTS.map { (key, text) -> oracle.DerivedKey("$p$key", if (key.startsWith("fm_off")) "${p}fm_off" else "${p}fm", "", text) }
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(frontMatter = true) { p ->
        MarkdownDocument("${p}fm", DOCUMENT) { opened += it }
        MarkdownDocument("${p}fm_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
