// Indeterminate progress bars: Jewel's IndeterminateHorizontalProgressBar (Int UI standalone), a
// light block and a dark block, each with a bar 240 dp wide. The highlight moves without end, so
// the fixture is clocked (#168, Clock.kt): its scenario draws the bars at fixed times. Rune side:
// rune-intui/parity/src/fixtures/indeterminate_progress_bars.rs.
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
import org.jetbrains.jewel.ui.component.IndeterminateHorizontalProgressBar

object IndeterminateProgressBarsFixture : Fixture {
    override val name = "indeterminate_progress_bars"
    override val width = 264
    override val height = 96
    override val clocked = true

    override val scenes = listOf(Scene("normal"))

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IndeterminateHorizontalProgressBar(Modifier.testTag("${prefix}ipb").width(240.dp))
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
