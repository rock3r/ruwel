// HTML in Markdown with Jewel's `parseEmbeddedHtml`: aligned blocks, lists in lists, code, inline tags, an
// image and empty texts. Rune side: rune-intui/parity/src/fixtures/markdown_embedded_html.rs. Scenarios:
// scenarios/markdown_embedded_html/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownEmbeddedHtmlFixture : Fixture {
    override val name = "markdown_embedded_html"
    override val width = 640
    override val height = 960

    override val scenes = listOf(Scene("normal"))

    private val DOCUMENT = listOf(
        "<h1 align=\"center\">Centred</h1>",
        "<p align=\"center\">A paragraph with <b>strong</b>, <i>emphasised</i> and <code>code</code> text, which wraps in its pane.</p>",
        "<h3 align=\"right\">At the end</h3>",
        "<p align=\"center\">An image <img src=\"64x40\" title=\"Picture\"> in it</p>",
        "",
        "An <a href=\"https://example.com/html\">HTML link</a>, <strong>strong with *both*</strong>,<br>a break and <kbd>Esc</kbd>.",
        "",
        "<ol>",
        "  <li>One</li>",
        "  <li>Two",
        "    <ul>",
        "      <li>Nested <em>item</em></li>",
        "    </ul>",
        "  </li>",
        "  <li><p>A paragraph</p><p>and another</p></li>",
        "</ol>",
        "<pre>",
        "  let a = 1;",
        "    let b = 2;",
        "</pre>",
    ).joinToString("\n")

    private val MORE = listOf(
        "- Markdown",
        "  <ol><li>HTML in it</li></ol>",
        "",
        "<pre align=\"right\">code",
        "at the right</pre>",
        "",
        "<li>Alone</li>",
        "",
        "#",
        "",
        "After an empty heading",
    ).joinToString("\n")

    private val DISABLED = listOf(
        "<p align=\"center\">Off, with <a href=\"https://example.com/off\">a link</a></p>",
        "",
        "<b></b>",
        "",
        "<div>Left out</div>",
        "<p>After an empty paragraph</p>",
    ).joinToString("\n")

    /** The texts under each document, with the keys Ruwel gives them. An empty one has a line of its own. */
    private val TEXTS = mapOf(
        "embedded" to listOf(
            "0" to "Centred",
            "1" to "A paragraph with strong, emphasised and code text, which wraps in its pane.",
            "2" to "At the end",
            "3" to "An image  ![](64x40 \"Picture\")  in it",
            "4" to "An HTML link, strong with both,\na break and <kbd>Esc</kbd>.",
            "5_0.marker" to "1.",
            "5_0_0" to "One",
            "5_1.marker" to "2.",
            "5_1_0" to "Two",
            "5_1_1_0.marker" to "◦",
            "5_1_1_0_0" to "Nested item",
            "5_1_2" to "",
            "5_2.marker" to "3.",
            "5_2_0" to "A paragraph",
            "5_2_1" to "and another",
            "6" to "let a = 1;\n  let b = 2;",
        ),
        "embedded_more" to listOf(
            "0_0.marker" to "•",
            "0_0_0" to "Markdown",
            "0_0_1_0.marker" to "1.",
            "0_0_1_0_0" to "HTML in it",
            "1" to "code\nat the right",
            "2_0" to "Alone",
            "3" to "",
            "4" to "After an empty heading",
        ),
        "embedded_off" to listOf("0" to "Off, with a link", "1" to "", "2" to "After an empty paragraph"),
    )

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        TEXTS.flatMap { (document, texts) -> texts.map { (key, text) -> oracle.DerivedKey("$p${document}_$key", "$p$document", "", text) } } +
            oracle.DerivedKey("${p}embedded_4.link_0", "${p}embedded_4", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(embeddedHtml = true, imageKeys = mapOf("Picture" to "embedded_3.image_0")) { p ->
        MarkdownDocument("${p}embedded", DOCUMENT) { opened += it }
        MarkdownDocument("${p}embedded_more", MORE) { opened += it }
        MarkdownDocument("${p}embedded_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
