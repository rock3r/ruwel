// Markdown with Jewel's GitHub tables extension: a table that is narrower than its document, one that has to wrap its
// cells, one in a quote, and a disabled one. Rune side: rune-intui/parity/src/fixtures/markdown_tables.rs. Scenarios:
// scenarios/markdown_tables/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray

object MarkdownTablesFixture : Fixture {
    override val name = "markdown_tables"
    override val width = 640
    override val height = 640

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "| Left | Middle | Right | |\n" +
        "|:-----|:------:|------:|-|\n" +
        "| a    | b      | c     | d |\n" +
        "| one  | *two*  | `three` |\n" +
        "| 1    | 2      | 3     | 4 |\n" +
        "\n" +
        "| Name and **more** | What it does |\n" +
        "|---|-:|\n" +
        "| [A link](https://example.com/cell) with a few words | Text that is much too long for its column, so it wraps |\n" +
        "| Configurations | End |\n" +
        "\n" +
        "> | Quoted |\n" +
        "> |---|\n" +
        "> | cell |\n" +
        "\n" +
        "Text after it"
    private const val DISABLED = "| Off |\n|---|\n| with `code` |"

    /** The texts of the cells, with the keys Ruwel gives them. */
    private val TEXTS = listOf(
        "tables_0_0_0" to "Left",
        "tables_0_0_1" to "Middle",
        "tables_0_0_2" to "Right",
        "tables_0_1_0" to "a",
        "tables_0_1_1" to "b",
        "tables_0_1_2" to "c",
        "tables_0_1_3" to "d",
        "tables_0_2_0" to "one",
        "tables_0_2_1" to "two",
        "tables_0_2_2" to "three",
        "tables_0_3_0" to "1",
        "tables_0_3_1" to "2",
        "tables_0_3_2" to "3",
        "tables_0_3_3" to "4",
        "tables_1_0_0" to "Name and more",
        "tables_1_0_1" to "What it does",
        "tables_1_1_0" to "A link with a few words",
        "tables_1_1_1" to "Text that is much too long for its column, so it wraps",
        "tables_1_2_0" to "Configurations",
        "tables_1_2_1" to "End",
        "tables_2_0_0_0" to "Quoted",
        "tables_2_0_1_0" to "cell",
        "tables_3" to "Text after it",
        "tables_off_0_0_0" to "Off",
        "tables_off_0_1_0" to "with code",
    )

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        TEXTS.map { (key, text) -> oracle.DerivedKey("$p$key", if (key.startsWith("tables_off")) "${p}tables_off" else "${p}tables", "", text) } +
            oracle.DerivedKey("${p}tables_1_1_0.link_0", "${p}tables_1_1_0", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(tables = true) { p ->
        MarkdownDocument("${p}tables", DOCUMENT) { opened += it }
        MarkdownDocument("${p}tables_off", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
