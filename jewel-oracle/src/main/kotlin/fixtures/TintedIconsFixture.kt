// Tinted icons: Jewel's Icon(key, contentDescription, tint = ...) (#539), in a light block and a dark
// block: Refresh tinted white on a blue square, Settings tinted red at 24 dp, Refresh tinted a
// half-transparent red, and Add with no tint, which takes the theme's icon colours.
// Rune side: rune-intui/parity/src/fixtures/tinted_icons.rs. Scenarios: scenarios/tinted_icons/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object TintedIconsFixture : Fixture {
    override val name = "tinted_icons"
    override val width = 160
    override val height = 96

    override val scenes = listOf(Scene("normal"))

    @Composable
    private fun Block(p: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(24.dp).background(Color(0xFF3574F0)), contentAlignment = Alignment.Center) {
                Icon(AllIconsKeys.Actions.Refresh, "${p}tint_white", Modifier.testTag("${p}tint_white"), tint = Color.White)
            }
            Icon(AllIconsKeys.General.Settings, "${p}tint_red", Modifier.size(24.dp).testTag("${p}tint_red"), tint = Color(0xFFDB3B4B))
            Icon(AllIconsKeys.Actions.Refresh, "${p}tint_faded", Modifier.testTag("${p}tint_faded"), tint = Color(0x80DB3B4B))
            Icon(AllIconsKeys.General.Add, "${p}tint_none", Modifier.testTag("${p}tint_none"))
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
