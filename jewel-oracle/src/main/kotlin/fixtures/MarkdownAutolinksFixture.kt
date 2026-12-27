// Markdown with Jewel's autolink extension, and a disabled document. Rune side:
// rune-intui/parity/src/fixtures/markdown_autolinks.rs. Scenarios: scenarios/markdown_autolinks/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownAutolinksFixture : Fixture {
    override val name = "markdown_autolinks"
    override val width = 640
    override val height = 320

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "See https://example.com/docs.\n\n" +
        "In brackets (https://example.com/a_(b)), then text.\n\n" +
        "Write to me@example.com.\n\n" +
        "Not www.example.com or `https://example.com`.\n\n" +
        "[https://example.com/text](https://example.com/opened)\n\n" +
        "**https://example.com/a?b=c&amp;d=e**\n\n" +
        "A long one wraps: https://example.com/getting-started-with-the-renderer"
    private const val DISABLED = "Off: https://example.com"

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            oracle.DerivedKey("${p}auto_0", "${p}auto", "", "See https://example.com/docs."),
            oracle.DerivedKey("${p}auto_0.link_0", "${p}auto_0", "", "", unnamed = 0),
            oracle.DerivedKey("${p}auto_1", "${p}auto", "", "In brackets (https://example.com/a_(b)), then text."),
            oracle.DerivedKey("${p}auto_1.link_0", "${p}auto_1", "", "", unnamed = 0),
            oracle.DerivedKey("${p}auto_2", "${p}auto", "", "Write to me@example.com."),
            oracle.DerivedKey("${p}auto_2.link_0", "${p}auto_2", "", "", unnamed = 0),
            oracle.DerivedKey("${p}auto_3", "${p}auto", "", "Not www.example.com or https://example.com."),
            oracle.DerivedKey("${p}auto_4", "${p}auto", "", "https://example.com/text"),
            oracle.DerivedKey("${p}auto_4.link_0", "${p}auto_4", "", "", unnamed = 0),
            oracle.DerivedKey("${p}auto_5", "${p}auto", "", "https://example.com/a?b=c&d=e"),
            oracle.DerivedKey("${p}auto_5.link_0", "${p}auto_5", "", "", unnamed = 0),
            oracle.DerivedKey("${p}auto_6", "${p}auto", "", "A long one wraps: https://example.com/getting-started-with-the-renderer"),
            oracle.DerivedKey("${p}auto_6.link_0", "${p}auto_6", "", "", unnamed = 0),
            oracle.DerivedKey("${p}auto_off_0", "${p}auto_off", "", "Off: https://example.com"),
        )
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(autolinks = true) { p ->
        MarkdownDocument("${p}auto", DOCUMENT) { opened += it }
        MarkdownDocument("${p}auto_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
