// Badges: Jewel's Badge (Int UI standalone), a light block and a dark block, each with a clickable
// badge in the default style (blueSecondary), one in each other style that is not clickable, and a
// disabled clickable badge. Rune side: rune-intui/parity/src/fixtures/badges.rs. Scenarios: scenarios/badges/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Badge
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.theme.badgeStyle

object BadgesFixture : Fixture {
    override val name = "badges"
    override val width = 420
    override val height = 96

    override val scenes = listOf(
        Scene("normal"),
        Scene("new_hovered", "b_new"),
        Scene("new_pressed", "b_new", press = true),
        Scene("dark_new_hovered", "dark_b_new"),
    )

    override val states = ControlStates()

    // Clicks on each block's clickable badge. The disabled badge counts nothing.
    private var clicked by mutableStateOf(0)

    @Composable
    private fun Block(prefix: String) {
        val styles = JewelTheme.badgeStyle
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Badge(Modifier.testTag("${prefix}b_new"), onClick = { clicked++ }, interactionSource = states.source("${prefix}b_new")) { Text("New") }
            Badge(Modifier.testTag("${prefix}b_blue"), style = styles.blue) { Text("Blue") }
            Badge(Modifier.testTag("${prefix}b_green"), style = styles.green) { Text("Green") }
            Badge(Modifier.testTag("${prefix}b_green2"), style = styles.greenSecondary) { Text("Done") }
            Badge(Modifier.testTag("${prefix}b_purple2"), style = styles.purpleSecondary) { Text("Beta") }
            Badge(Modifier.testTag("${prefix}b_gray2"), style = styles.graySecondary) { Text("Old") }
            Badge(Modifier.testTag("${prefix}b_off"), onClick = {}, enabled = false, interactionSource = states.source("${prefix}b_off")) { Text("Off") }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { clicked = 0 }

    override fun observe(into: JsonObjectBuilder) { into.put("clicked", clicked) }
}
