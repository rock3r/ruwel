// Banner "More": Jewel's banners with more than three link actions (#486), which show the first
// two and a "More" dropdown link whose menu holds the rest. A light block and a dark block, each
// with a default information banner with four link actions and an inline warning banner with five.
// Rune side: rune-intui/parity/src/fixtures/banner_more.rs. Scenarios: scenarios/banner_more/.
//
// Jewel's banner actions and the More link take no test tag, so the fixture gives them derived keys
// (#170), and the menus' items derived keys under their menus.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultInformationBanner
import org.jetbrains.jewel.ui.component.InlineWarningBanner
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object BannerMoreFixture : Fixture {
    override val name = "banner_more"
    override val width = 480
    override val height = 520

    override val scenes = listOf(Scene("normal"))

    /** A banner by key, its More link's key and its link actions by key and text. */
    private class Banner(val key: String, val more: String, val links: List<Pair<String, String>>) {
        val menu get() = "${more}_menu"
        /** The link actions in the More menu: all but the first two. */
        val hidden get() = links.drop(2)
    }

    // The dark block's first hidden items have other texts than the light block's, which tells the
    // menus apart by their markers.
    private fun banners(p: String) = listOf(
        Banner("${p}bm_banner_info", "${p}bm_info_more",
            listOf("${p}bm_info_resume" to "Resume", "${p}bm_info_settings" to "Settings",
                "${p}bm_info_logs" to if (p.isEmpty()) "Logs" else "Errors", "${p}bm_info_help" to "Help")),
        Banner("${p}bm_inline_warning", "${p}bm_warning_more",
            listOf("${p}bm_warning_update" to "Update", "${p}bm_warning_skip" to "Skip",
                "${p}bm_warning_later" to if (p.isEmpty()) "Later" else "Remind", "${p}bm_warning_notes" to "Notes", "${p}bm_warning_ignore" to "Ignore")),
    )

    private val ALL = listOf("", "dark_").flatMap { banners(it) }
    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /** Each banner's More menu, anchored to its More link, and marked by its first item. */
    override val popups = ALL.map { oracle.PopupSpec(it.menu, anchor = it.more, shadow = shadow, marker = it.hidden[0].first) }

    override val derivedKeys = ALL.flatMap { b ->
        b.links.take(2).map { (k, text) -> oracle.DerivedKey(k, b.key, "button", text) } +
            oracle.DerivedKey(b.more, b.key, "button", "More") +
            b.hidden.map { (k, text) -> oracle.DerivedKey(k, b.menu, "", text, lazy = true) }
    }

    /** The link actions run, in order, by key. */
    private val clicked = mutableListOf<String>()

    @Composable
    private fun Block(prefix: String) {
        val (info, warning) = banners(prefix)
        Column(
            Modifier.fillMaxWidth().height(260.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            DefaultInformationBanner(
                "Indexing is paused.",
                Modifier.testTag(info.key).fillMaxWidth(),
                linkActions = { info.links.forEach { (k, text) -> action(text) { clicked += k } } },
            )
            InlineWarningBanner(
                "The SDK is out of date.",
                Modifier.testTag(warning.key).fillMaxWidth(),
                linkActions = { warning.links.forEach { (k, text) -> action(text) { clicked += k } } },
            )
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

    override fun reset() { clicked.clear() }

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
