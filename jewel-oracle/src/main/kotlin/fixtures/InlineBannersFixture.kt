// Inline banners: Jewel's inline banners (Int UI standalone), a light block and a dark block, each
// with an information banner with a title, two link actions and a close icon action, an error
// banner with one link action, and a success banner without actions. Rune side:
// rune-intui/parity/src/fixtures/inline_banners.rs. Scenarios: scenarios/inline_banners/.
//
// Jewel's banner actions take no test tag, so the fixture gives them derived keys (#170).
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.InlineErrorBanner
import org.jetbrains.jewel.ui.component.InlineInformationBanner
import org.jetbrains.jewel.ui.component.InlineSuccessBanner
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object InlineBannersFixture : Fixture {
    override val name = "inline_banners"
    override val width = 440
    override val height = 680

    override val scenes = listOf(Scene("normal"))

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            oracle.DerivedKey("${p}inline_update", "${p}inline_info", "button", "Update"),
            oracle.DerivedKey("${p}inline_later", "${p}inline_info", "button", "Later"),
            oracle.DerivedKey("${p}inline_close", "${p}inline_info", "button", "Close"),
            oracle.DerivedKey("${p}inline_details", "${p}inline_error", "button", "Details"),
        )
    }

    // Activations of each block's actions: Update, Later, the close icon, and Details.
    private var updated by mutableStateOf(0)
    private var later by mutableStateOf(0)
    private var closed by mutableStateOf(0)
    private var details by mutableStateOf(0)

    @Composable
    private fun Block(prefix: String) {
        Column(
            Modifier.fillMaxWidth().height(340.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            InlineInformationBanner(
                "Version 2.4 is ready to install.",
                Modifier.testTag("${prefix}inline_info").fillMaxWidth(),
                title = "Update available",
                linkActions = { action("Update") { updated++ }; action("Later") { later++ } },
                iconActions = { iconAction(AllIconsKeys.General.Close, "Close") { closed++ } },
            )
            InlineErrorBanner(
                "The connection was refused.",
                Modifier.testTag("${prefix}inline_error").fillMaxWidth(),
                linkActions = { action("Details") { details++ } },
            )
            InlineSuccessBanner("All tests passed.", Modifier.testTag("${prefix}inline_success").fillMaxWidth())
            InlineSuccessBanner("Internationalization", Modifier.testTag("${prefix}inline_word").width(120.dp), title = "Configurations")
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

    override fun reset() { updated = 0; later = 0; closed = 0; details = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("updated", updated)
        into.put("later", later)
        into.put("closed", closed)
        into.put("details", details)
    }
}
