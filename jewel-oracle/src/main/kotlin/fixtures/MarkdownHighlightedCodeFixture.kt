// Markdown code in the colours of its language (#424), in a light pane and a dark pane: two languages, one
// with more after its name, one that the highlighter doesn't know, indented code, and a disabled document.
// The JSON is wider than its pane. Rune side: rune-intui/parity/src/fixtures/markdown_highlighted_code.rs.
// Scenarios: scenarios/markdown_highlighted_code/.
package fixtures

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import kotlinx.coroutines.Dispatchers
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.code.highlighting.LocalCodeHighlighter
import org.jetbrains.jewel.intui.standalone.code.highlighting.SimpleCodeHighlighter
import org.jetbrains.jewel.intui.standalone.code.highlighting.SyntaxHighlightColors

object MarkdownHighlightedCodeFixture : Fixture {
    override val name = "markdown_highlighted_code"
    override val width = 640
    override val height = 464

    override val scenes = listOf(Scene("normal"))

    private const val KOTLIN = "// A greeting\n" +
        "fun greet(n: Int = 42): String {\n" +
        "    val ok = n != 0 && true\n" +
        "    val f = { a: Int -> a >= 1 }\n" +
        "    return \"Hi, \$n\"\n" +
        "}"
    private const val JSON = "{ \"width\": 12.5, \"on\": null, \"more\": [true, -2e3] }"
    private const val PLAIN = "val plain = 1 // a comment"
    private const val PYTHON = "@cached\ndef half(x):\n    return x / 2  # half"
    private const val DOCUMENT = "```kotlin\n$KOTLIN\n```\n\n```json title=\"sizes.json\"\n$JSON\n```\n\n```klingon\n$PLAIN\n```\n\n    val indented = 2"

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(KOTLIN, JSON, PLAIN, "val indented = 2").mapIndexed { i, text -> oracle.DerivedKey("${p}colored_$i", "${p}colored", "", text) } +
            oracle.DerivedKey("${p}colored_off_0", "${p}colored_off", "", PYTHON)
    }

    @OptIn(ExperimentalJewelApi::class)
    @Composable
    override fun Content() = MarkdownPanes { p ->
        // On the composition's own thread, so that the first frame has the colours.
        val highlighter = remember {
            SimpleCodeHighlighter(if (p.isEmpty()) SyntaxHighlightColors.light() else SyntaxHighlightColors.dark(), emptyList(), Dispatchers.Unconfined)
        }
        CompositionLocalProvider(LocalCodeHighlighter provides highlighter) {
            MarkdownDocument("${p}colored", DOCUMENT)
            MarkdownDocument("${p}colored_off", "```python\n$PYTHON\n```", enabled = false)
        }
    }

    override fun reset() {}
    override fun observe(into: JsonObjectBuilder) {}
}
