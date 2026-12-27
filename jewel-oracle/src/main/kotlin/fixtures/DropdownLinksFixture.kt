// Dropdown links: the harness fixture for Jewel's DropdownLink (#115), a link with a chevron that
// opens a menu, in-window as Jewel draws its popups by default. A light row holds an enabled
// (Sort by) and a disabled (Group by) dropdown link; a dark row below holds the same, labelled
// Filter and Show. The menu's items have derived keys under the menu, whose first item marks it.
// Rune side: rune-intui/parity/src/fixtures/dropdown_links.rs. Scenarios: scenarios/dropdown_links/.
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
import org.jetbrains.jewel.ui.component.DropdownLink
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.separator
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object DropdownLinksFixture : Fixture {
    override val name = "dropdown_links"
    override val width = 360
    override val height = 340

    override val scenes = listOf(Scene("normal"))

    /** A dropdown link by key and text, whether it is enabled, and its menu's items by key and text. */
    private class Drop(val key: String, val text: String, val enabled: Boolean, val items: List<Pair<String, String>>) {
        val menu get() = "${key}_menu"
    }

    private val ROWS = listOf(
        listOf(Drop("dl_sort", "Sort by", true, listOf("dl_sort_name" to "Name", "dl_sort_date" to "Date", "dl_sort_size" to "Size")),
            Drop("dl_group", "Group by", false, emptyList())),
        listOf(Drop("dark_dl_filter", "Filter", true, listOf("dark_dl_filter_all" to "All", "dark_dl_filter_open" to "Open", "dark_dl_filter_closed" to "Closed")),
            Drop("dark_dl_show", "Show", false, emptyList())),
    )
    private val ALL = ROWS.flatten()
    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /** Each enabled dropdown link's menu, anchored to it, and marked by its first item. */
    override val popups = ALL.filter { it.enabled }.map { oracle.PopupSpec(it.menu, anchor = it.key, shadow = shadow, marker = it.items[0].first) }

    /** Each menu's items under the menu. */
    override val derivedKeys = ALL.filter { it.enabled }.flatMap { d -> d.items.map { (k, text) -> oracle.DerivedKey(k, d.menu, "", text, lazy = true) } }

    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()

    @Composable
    private fun Link(d: Drop) {
        DropdownLink(d.text, Modifier.testTag(d.key), enabled = d.enabled) {
            d.items.forEachIndexed { i, (k, text) ->
                if (i == 2) separator()
                selectableItem(selected = false, onClick = { clicked += k }) { Text(text) }
            }
        }
    }

    @Composable
    private fun DropRow(row: List<Drop>, dark: Boolean, modifier: Modifier) {
        IntUiTheme(isDark = dark) {
            Row(modifier.fillMaxWidth().background(JewelTheme.globalColors.panelBackground).padding(16.dp),
                horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                row.forEach { Link(it) }
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            ROWS.forEachIndexed { i, row -> DropRow(row, dark = i == 1, Modifier.weight(1f)) }
        }
    }

    override fun reset() { clicked.clear() }

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
