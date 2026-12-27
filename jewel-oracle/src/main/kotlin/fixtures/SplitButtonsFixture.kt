// Split buttons: the harness fixture for Jewel's DefaultSplitButton and OutlinedSplitButton (#114),
// each with a menu, in-window as Jewel draws its popups by default. A light row holds a default
// (Run) and an outlined (Save) split button, then both disabled; a dark row below holds the same,
// labelled Debug and Export.
// The chevron takes no modifier, so it has a derived key under its button, and the menu's items have
// derived keys under the menu, whose first item marks it.
// Rune side: rune-intui/parity/src/fixtures/split_buttons.rs. Scenarios: scenarios/split_buttons/.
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
import org.jetbrains.jewel.ui.component.DefaultSplitButton
import org.jetbrains.jewel.ui.component.MenuScope
import org.jetbrains.jewel.ui.component.OutlinedSplitButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.separator
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object SplitButtonsFixture : Fixture {
    override val name = "split_buttons"
    override val width = 440
    override val height = 340

    override val scenes = listOf(Scene("normal"))

    /** A split button by key and label, whether it is the default kind, and whether it is enabled. */
    private class Split(val key: String, val label: String, val isDefault: Boolean, val enabled: Boolean) {
        val menu get() = "${key}_menu"
        /** The menu's items, by key and text: two items, a separator, and a third. */
        val items get() = listOf("${key}_one" to "$label with Profiler", "${key}_two" to "$label with Coverage", "${key}_three" to "$label Configurations")
    }

    private val ROWS = listOf(false, true).map { dark ->
        val p = if (dark) "dark_" else ""
        // The dark row has labels of its own, so each menu's first item tells the oracle which it is.
        val (run, save) = if (dark) "Debug" to "Export" else "Run" to "Save"
        listOf(Split("${p}sb_run", run, true, true), Split("${p}sb_save", save, false, true),
            Split("${p}sb_run_off", run, true, false), Split("${p}sb_save_off", save, false, false))
    }
    private val ALL = ROWS.flatten()
    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /** Each enabled split button's menu, anchored to its button, and marked by its first item. */
    override val popups = ALL.filter { it.enabled }.map { oracle.PopupSpec(it.menu, anchor = it.key, shadow = shadow, marker = it.items[0].first) }

    /** Each chevron under its button, and each menu's items under the menu. */
    override val derivedKeys = ALL.map { oracle.DerivedKey("${it.key}_chevron", it.key, "button", "Chevron") } +
        ALL.filter { it.enabled }.flatMap { s -> s.items.map { (k, text) -> oracle.DerivedKey(k, s.menu, "", text, lazy = true) } }

    /** The main clicks, the chevron clicks and the items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()

    private fun MenuScope.items(s: Split) {
        selectableItem(selected = false, onClick = { clicked += s.items[0].first }) { Text(s.items[0].second) }
        selectableItem(selected = false, onClick = { clicked += s.items[1].first }) { Text(s.items[1].second) }
        separator()
        selectableItem(selected = false, onClick = { clicked += s.items[2].first }) { Text(s.items[2].second) }
    }

    @Composable
    private fun SplitButton(s: Split) {
        val m = Modifier.testTag(s.key)
        val onClick = { clicked += s.key }
        val onChevron = { clicked += "${s.key}_chevron" }
        if (s.isDefault) {
            DefaultSplitButton(onClick = onClick, menuContent = { items(s) }, modifier = m, enabled = s.enabled, secondaryOnClick = onChevron, content = { Text(s.label) })
        } else {
            OutlinedSplitButton(onClick = onClick, menuContent = { items(s) }, modifier = m, enabled = s.enabled, secondaryOnClick = onChevron, content = { Text(s.label) })
        }
    }

    @Composable
    private fun SplitRow(row: List<Split>, dark: Boolean, modifier: Modifier) {
        IntUiTheme(isDark = dark) {
            Row(modifier.fillMaxWidth().background(JewelTheme.globalColors.panelBackground).padding(16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                row.forEach { SplitButton(it) }
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            ROWS.forEachIndexed { i, row -> SplitRow(row, dark = i == 1, Modifier.weight(1f)) }
        }
    }

    override fun reset() { clicked.clear() }

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
