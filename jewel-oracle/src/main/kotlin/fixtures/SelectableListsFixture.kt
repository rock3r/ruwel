// Selectable lists: Jewel's SelectableLazyColumn (jewel-foundation) with SimpleListItem rows, a light
// block and a dark block (#207). Each has a multiple-selection list of 40 rows, 168 dp tall so that
// 7 rows show and Jewel's scrollToItem margins act, whose rows 5 and 9 can't be selected, and a
// single-selection list of 10 rows, 96 dp tall. Rune side: rune-intui/parity/src/fixtures/selectable_lists.rs.
// Scenarios: scenarios/selectable_lists/.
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
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.lazy.SelectableLazyColumn
import org.jetbrains.jewel.foundation.lazy.SelectableLazyListState
import org.jetbrains.jewel.foundation.lazy.SelectionMode
import org.jetbrains.jewel.foundation.lazy.rememberSelectableLazyListState
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.SimpleListItem

object SelectableListsFixture : Fixture {
    override val name = "selectable_lists"
    override val width = 440
    override val height = 384

    override val scenes = listOf(Scene("normal"))

    /** Each list's name (its tag), its row count, its rows that can't be selected, its mode and height. */
    private data class Spec(val name: String, val rows: Int, val fixed: Set<Int>, val mode: SelectionMode, val height: Int)
    private val specs = listOf(
        Spec("multi", 40, setOf(5, 9), SelectionMode.Multiple, 168),
        Spec("single", 10, emptySet(), SelectionMode.Single, 96),
    )

    /** Each list's state, by its tag, as the last composition left it. */
    private val lists = linkedMapOf<String, SelectableLazyListState>()

    @Composable
    private fun List(prefix: String, spec: Spec) {
        val tag = prefix + spec.name
        val state = rememberSelectableLazyListState(selectionMode = spec.mode)
        lists[tag] = state
        SelectableLazyColumn(
            modifier = Modifier.testTag(tag).width(200.dp).height(spec.height.dp),
            selectionMode = spec.mode,
            state = state,
        ) {
            items(spec.rows, key = { "${tag}_r$it" }, selectable = { it !in spec.fixed }) { i ->
                SimpleListItem(
                    text = "Row $i",
                    selected = isSelected,
                    active = isActive,
                    modifier = Modifier.testTag("${tag}_r$i"),
                )
            }
        }
    }

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(192.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            for (spec in specs) List(prefix, spec)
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

    override fun reset() { lists.clear() }

    /** Each list's selected keys in list order, its anchor, and its first visible row. */
    override fun observe(into: JsonObjectBuilder) {
        for ((tag, state) in lists) {
            val rows = specs.first { tag.endsWith(it.name) }.rows
            into.putJsonArray("${tag}_selected") { for (i in 0 until rows) if ("${tag}_r$i" in state.selectedKeys) add("${tag}_r$i") }
            into.put("${tag}_anchor", state.lastActiveItemIndex ?: -1)
            into.put("${tag}_first", state.firstVisibleItemIndex)
        }
    }
}
