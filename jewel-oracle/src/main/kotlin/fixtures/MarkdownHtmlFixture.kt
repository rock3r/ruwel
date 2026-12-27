// Markdown with HTML tags and images, which Jewel shows as their source by default, and a disabled
// document. Rune side: rune-intui/parity/src/fixtures/markdown_html.rs. Scenarios: scenarios/markdown_html/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownHtmlFixture : Fixture {
    override val name = "markdown_html"
    override val width = 640
    override val height = 322

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "Press <kbd>Enter</kbd>, **<u>strong</u>** or *<i>italic</i>*.\n" +
        "\n" +
        "<div>A block</div>\n" +
        "\n" +
        "An ![ image *here* ](cat.png \"Cat\").\n" +
        "\n" +
        "A link: [![](dog.png)](https://example.com/dog).\n" +
        "\n" +
        "[A <b>tag</b> and `code`](https://example.com/tag) in a link.\n" +
        "\n" +
        "### A <b>heading</b>"
    private const val DISABLED = "Off: <kbd>Enter</kbd> and ![an image](cat.png)."

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            oracle.DerivedKey("${p}html_0", "${p}html", "", "Press <kbd>Enter</kbd>, <u>strong</u> or <i>italic</i>."),
            oracle.DerivedKey("${p}html_1", "${p}html", "", "An  ![image here](cat.png \"Cat\") ."),
            oracle.DerivedKey("${p}html_2", "${p}html", "", "A link:  ![](dog.png) ."),
            oracle.DerivedKey("${p}html_2.link_0", "${p}html_2", "", "", unnamed = 0),
            oracle.DerivedKey("${p}html_3", "${p}html", "", "A <b>tag</b> and code in a link."),
            oracle.DerivedKey("${p}html_3.link_0", "${p}html_3", "", "", unnamed = 0),
            oracle.DerivedKey("${p}html_4", "${p}html", "", "A <b>heading</b>"),
            oracle.DerivedKey("${p}html_off_0", "${p}html_off", "", "Off: <kbd>Enter</kbd> and  ![an image](cat.png) ."),
        )
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes { p ->
        MarkdownDocument("${p}html", DOCUMENT) { opened += it }
        MarkdownDocument("${p}html_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
