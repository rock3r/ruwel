// Info texts: Jewel's InfoText (Int UI standalone), a light block and a dark block, each with a short
// info text and one that wraps in a 160 dp column. Rune side: rune-intui/parity/src/fixtures/info_texts.rs.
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
import org.jetbrains.jewel.ui.component.InfoText

object InfoTextsFixture : Fixture {
    override val name = "info_texts"
    override val width = 396
    override val height = 144

    override val scenes = listOf(Scene("normal"))

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(72.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.Top,
        ) {
            InfoText("Saved 2 minutes ago", Modifier.testTag("${prefix}short"))
            InfoText("Changes apply after the IDE restarts, in every open project.", Modifier.testTag("${prefix}wrapped").width(160.dp))
            InfoText("Configurations", Modifier.testTag("${prefix}word").width(60.dp))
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
