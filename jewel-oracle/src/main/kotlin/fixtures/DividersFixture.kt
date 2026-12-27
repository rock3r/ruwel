// Dividers: Jewel's Divider (Int UI standalone), a light block and a dark block, each with a
// horizontal divider, a vertical one, one with a start indent, and one with its own thickness and
// colour. Rune side: rune-intui/parity/src/fixtures/dividers.rs.
//
// Jewel hides a divider from accessibility tools, so each divider sits in a tagged Box that wraps
// it exactly: the harness compares the box's bounds and pixels, and the divider has no node of its own.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import org.jetbrains.jewel.ui.Orientation
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Divider

object DividersFixture : Fixture {
    override val name = "dividers"
    override val width = 320
    override val height = 96

    override val scenes = listOf(Scene("normal"))

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.testTag("${prefix}h")) { Divider(Orientation.Horizontal, Modifier.width(64.dp)) }
            Box(Modifier.testTag("${prefix}v")) { Divider(Orientation.Vertical, Modifier.height(24.dp)) }
            Box(Modifier.testTag("${prefix}indent")) { Divider(Orientation.Horizontal, Modifier.width(64.dp), startIndent = 8.dp) }
            Box(Modifier.testTag("${prefix}thick")) {
                Divider(Orientation.Horizontal, Modifier.width(64.dp), color = Color(0xFF3574F0), thickness = 3.dp)
            }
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
