// Markdown with Jewel's GitHub alerts extension: an alert of each kind, a quote that is no alert, and a disabled
// document. Rune side: rune-intui/parity/src/fixtures/markdown_alerts.rs. Scenarios: scenarios/markdown_alerts/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownAlertsFixture : Fixture {
    override val name = "markdown_alerts"
    override val width = 640
    override val height = 700

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "> [!NOTE]\n" +
        "> A note with `code` and [a link](https://example.com/note) that wraps onto a second line.\n" +
        "\n" +
        "> [!tip]\n" +
        "> 1. One\n" +
        "> 2. Two\n" +
        "\n" +
        "> [!IMPORTANT]\n" +
        ">\n" +
        "> ### Heading\n" +
        "> Text\n" +
        "\n" +
        "> [!WARNING]\n" +
        "> > A quote\n" +
        "\n" +
        "> [!CAUTION]\n" +
        "> ```\n" +
        "> let a = 1;\n" +
        "> ```\n" +
        "\n" +
        ">[!NOTE]\n" +
        "> Not an alert"
    private const val DISABLED = "> [!NOTE]\n> Off, with `code`"

    /** The texts under the documents, with the keys Ruwel gives them. */
    private val TEXTS = listOf(
        "alerts_0.title" to "Note",
        "alerts_0_0" to "A note with code and a link that wraps onto a second line.",
        "alerts_1.title" to "Tip",
        "alerts_1_0_0.marker" to "1.",
        "alerts_1_0_0_0" to "One",
        "alerts_1_0_1.marker" to "2.",
        "alerts_1_0_1_0" to "Two",
        "alerts_2.title" to "Important",
        "alerts_2_0" to "Heading",
        "alerts_2_1" to "Text",
        "alerts_3.title" to "Warning",
        "alerts_3_0_0" to "A quote",
        "alerts_4.title" to "Caution",
        "alerts_4_0" to "let a = 1;",
        "alerts_5_0" to "[!NOTE] Not an alert",
        "alerts_off_0.title" to "Note",
        "alerts_off_0_0" to "Off, with code",
    )

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        TEXTS.map { (key, text) -> oracle.DerivedKey("$p$key", if (key.startsWith("alerts_off")) "${p}alerts_off" else "${p}alerts", "", text) } +
            oracle.DerivedKey("${p}alerts_0_0.link_0", "${p}alerts_0_0", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(alerts = true) { p ->
        MarkdownDocument("${p}alerts", DOCUMENT) { opened += it }
        MarkdownDocument("${p}alerts_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
