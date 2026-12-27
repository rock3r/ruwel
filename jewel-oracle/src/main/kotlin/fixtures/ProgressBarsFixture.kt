// Progress bars: Jewel's HorizontalProgressBar (Int UI standalone), a light block and a dark block,
// each with an empty bar, a bar at 30 % and a full bar, 120 dp wide. Rune side:
// rune-intui/parity/src/fixtures/progress_bars.rs. The indeterminate bar animates without end, so this
// fixture does not show it (#155).
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.HorizontalProgressBar

object ProgressBarsFixture : Fixture {
    override val name = "progress_bars"
    override val width = 432
    override val height = 96

    override val scenes = listOf(Scene("normal"))

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HorizontalProgressBar(0f, Modifier.testTag("${prefix}pb_0").width(120.dp))
            HorizontalProgressBar(0.3f, Modifier.testTag("${prefix}pb_30").width(120.dp))
            HorizontalProgressBar(1f, Modifier.testTag("${prefix}pb_100").width(120.dp))
        }
    }

    @Composable
    override fun Content() {
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}
