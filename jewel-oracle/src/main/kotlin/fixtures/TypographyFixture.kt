// Typography: Jewel's showcase Typography page (samples/showcase/components/Typography.kt at
// 38b420a), light theme only. A "Long text" checkbox, a divider, then one row per text style of
// JewelTheme.typography: a 64 dp label in the info colour, aligned to its end, and a sample in that
// style, both aligned by first baseline (#556); a divider, and InfoText. The page's scrollable
// container is left out, and the window is tall enough for the long text. Each label is tagged
// `ty_<style>_name` and each sample `ty_<style>`.
// Rune side: rune-intui/parity/src/fixtures/typography.rs. Scenarios: scenarios/typography/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.Orientation
import org.jetbrains.jewel.ui.component.CheckboxRow
import org.jetbrains.jewel.ui.component.Divider
import org.jetbrains.jewel.ui.component.InfoText
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.typography

private const val SHORT_TEXT = "The quick brown fox jumps over the lazy dog"
private const val LONG_TEXT =
    "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor " +
        "incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco " +
        "laboris nisi ut aliquip ex ea commodo consequat."

object TypographyFixture : Fixture {
    override val name = "typography"
    override val width = 900
    override val height = 880

    override val scenes = listOf(Scene("normal"))

    private var long by mutableStateOf(false)

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(12.dp)) {
                CheckboxRow("Long text", long, { long = it }, Modifier.testTag("ty_long"))
                Divider(Orientation.Horizontal, Modifier.fillMaxWidth())
                val blurb = if (long) LONG_TEXT else SHORT_TEXT
                Column(Modifier.padding(vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val typography = JewelTheme.typography
                    TextShowcase("ty_h0", "H0", blurb, typography.h0TextStyle)
                    TextShowcase("ty_h1", "H1", blurb, typography.h1TextStyle)
                    TextShowcase("ty_h2", "H2", blurb, typography.h2TextStyle)
                    TextShowcase("ty_h3", "H3", blurb, typography.h3TextStyle)
                    TextShowcase("ty_h4", "H4", blurb, typography.h4TextStyle)
                    TextShowcase("ty_label", "Label", blurb, typography.labelTextStyle)
                    TextShowcase("ty_regular", "Regular", blurb, typography.regular)
                    TextShowcase("ty_medium", "Medium", blurb, typography.medium)
                    TextShowcase("ty_small", "Small", blurb, typography.small)
                    TextShowcase("ty_editor", "Editor", blurb, typography.editorTextStyle)
                    TextShowcase("ty_console", "Console", blurb, typography.consoleTextStyle)

                    Divider(Orientation.Horizontal, Modifier.fillMaxWidth())

                    TextShowcase("ty_info", "Info") { InfoText(blurb, Modifier.testTag("ty_info")) }
                }
            }
        }
    }

    @Composable
    private fun TextShowcase(key: String, name: String, blurb: String, textStyle: TextStyle) {
        TextShowcase(key, name) { Text(blurb, Modifier.testTag(key), style = textStyle) }
    }

    @Composable
    private fun TextShowcase(key: String, name: String, content: @Composable () -> Unit) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                name,
                modifier = Modifier.testTag("${key}_name").width(64.dp).alignByBaseline(),
                color = JewelTheme.globalColors.text.info,
                textAlign = TextAlign.End,
            )
            Box(Modifier.weight(1f).alignByBaseline()) { content() }
        }
    }

    override fun reset() {
        long = false
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("long", long)
    }
}
