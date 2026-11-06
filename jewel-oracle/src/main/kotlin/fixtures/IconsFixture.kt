// Icons: Jewel's new-API Icon drawing IntelliJ Platform icons from the pinned icons JAR, in a light
// row and a dark row. Rune side: rune-intui/src/fixtures/icons.rs. Scenarios: scenarios/icons/.
//
// Jewel's standalone renderer resolves only the base file and its _dark sibling: it never reads
// @2x files or size variants (docs/JEWEL_FINDINGS.md). So Jewel is the oracle for the
// "settings16" cells only. The other cells use the same requests, and the differences Jewel's
// renderer causes there are recorded in parity/allowed_differences.json. Ruwel checks those cells
// against explicit expected files in rune-intui/tests/icons_render.rs.
package fixtures

import com.intellij.platform.icons.scale.factor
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
import org.jetbrains.jewel.ui.component.Icon

object IconsFixture : Fixture {
    override val name = "icons"
    override val width = 200
    override val height = 96

    override val scenes = listOf(Scene("normal"))

    private const val SETTINGS = "expui/general/settings.svg"
    private const val ADD = "expui/general/add.svg"
    private const val BITMAP = "expui/remoteServers/resumeScaled.png"

    /** Key suffix, path and size in dp, in the same order as the Rune fixture's CELLS. */
    private val cells = listOf(
        Triple("settings16", SETTINGS, 16),
        Triple("settings20", SETTINGS, 20),
        Triple("sized20", SETTINGS, 20),
        Triple("add20", ADD, 20),
        Triple("bitmap", BITMAP, 16),
    )

    @Composable
    private fun Cells(theme: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((suffix, path, size) in cells) {
                val key = "${theme}_$suffix"
                Box(Modifier.size(24.dp), contentAlignment = Alignment.Center) {
                    // The new-API Icon sizes itself from the icon (every icon here is 16 dp), so a
                    // larger cell scales it by a factor rather than through Modifier.size.
                    Icon(contentDescription = key, modifier = Modifier.testTag(key), scale = factor(size / 16f)) {
                        image(path, IconsFixture::class.java.classLoader)
                    }
                }
            }
        }
    }

    @Composable
    override fun Content() {
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Cells("light") }
            IntUiTheme(isDark = true) { Cells("dark") }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}
