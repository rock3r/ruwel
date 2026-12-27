// Circular progress indicators: Jewel's CircularProgressIndicator (16 dp) and
// CircularProgressIndicatorBig (32 dp), Int UI standalone, in a light block and a dark block. They
// turn without end, so the fixture is clocked (#168, Clock.kt): its scenario draws them at fixed
// times. Rune side: rune-intui/parity/src/fixtures/circular_progress_indicators.rs.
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
import org.jetbrains.jewel.ui.component.CircularProgressIndicator
import org.jetbrains.jewel.ui.component.CircularProgressIndicatorBig

object CircularProgressIndicatorsFixture : Fixture {
    override val name = "circular_progress_indicators"
    override val width = 96
    override val height = 112
    override val clocked = true

    override val scenes = listOf(Scene("normal"))

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CircularProgressIndicator(Modifier.testTag("${prefix}cpi"))
            CircularProgressIndicatorBig(Modifier.testTag("${prefix}cpi_big"))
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
