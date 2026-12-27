// Markdown code blocks, with one wider than its pane, and rules, and a disabled document. Rune side:
// rune-intui/parity/src/fixtures/markdown_code.rs. Scenarios: scenarios/markdown_code/.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder

object MarkdownCodeFixture : Fixture {
    override val name = "markdown_code"
    override val width = 640
    override val height = 600

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT =
        "Before\n" +
        "\n" +
        "```text\n" +
        "fun main() {\n" +
        "    println(\"Hello\")\n" +
        "}\n" +
        "```\n" +
        "\n" +
        "    let indented = \"a line of code that is wider than its pane\";\n" +
        "    let short = 1;\n" +
        "\n" +
        "***\n" +
        "\n" +
        "- In an item\n" +
        "\n" +
        "  ```\n" +
        "  code\n" +
        "  ```\n" +
        "  ---\n" +
        "\n" +
        "> ```\n" +
        "> quoted\n" +
        "> ```\n"
    private const val DISABLED = "```\nlet disabled = true;\n```\n\n---"

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            "code_0" to "Before",
            "code_1" to "fun main() {\n    println(\"Hello\")\n}",
            "code_2" to "let indented = \"a line of code that is wider than its pane\";\nlet short = 1;",
            "code_4_0.marker" to "•",
            "code_4_0_0" to "In an item",
            "code_4_0_1" to "code",
            "code_5_0" to "quoted",
            "code_off_0" to "let disabled = true;",
        ).map { (key, text) -> oracle.DerivedKey("$p$key", p + if (key == "code_off_0") "code_off" else "code", "", text) }
    }

    @Composable
    override fun Content() = MarkdownPanes { p ->
        MarkdownDocument("${p}code", DOCUMENT)
        MarkdownDocument("${p}code_off", DISABLED, enabled = false)
    }

    override fun reset() {}
    override fun observe(into: JsonObjectBuilder) {}
}
