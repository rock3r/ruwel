// Speed search trees (#240): Jewel's SpeedSearchArea around a SpeedSearchableTree, each row a Text
// with its matches highlighted, as Jewel's own sample draws it. The tree is 220 x 240 dp, so 10 of
// its rows show, and starts with src, main and res open:
//
//   src > main > App.kt, Main.kt, Settings.kt, SettingsScreen.kt
//       > test > SettingsTest.kt
//   res > icon0.svg ... icon9.svg
//   docs > settings.md
//   settings.gradle.kts
//   build.gradle.kts
//
// 21 rows show at the start. "set" matches Settings.kt, SettingsScreen.kt and settings.gradle.kts,
// which lies below the rows that show, and also SettingsTest.kt and settings.md, under closed
// nodes. Typing shows the search input, a popup that isn't focusable, above the area: the area
// starts 40 dp down so it fits. An outlined button after the area is where Tab may go from the
// input. A row takes no test tag (it merges its text into a node with no role), so each one has a
// lazy derived key from its text, as in TreesFixture.
// Rune side: rune-intui/parity/src/fixtures/speed_search_trees.rs. Scenarios: scenarios/speed_search_trees/.
@file:OptIn(org.jetbrains.jewel.foundation.InternalJewelApi::class)

package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import kotlin.coroutines.ContinuationInterceptor
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.lazy.tree.ChildrenGeneratorScope
import org.jetbrains.jewel.foundation.lazy.tree.TreeState
import org.jetbrains.jewel.foundation.lazy.tree.buildTree
import org.jetbrains.jewel.foundation.lazy.tree.rememberTreeState
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.SpeedSearchArea
import org.jetbrains.jewel.ui.component.SpeedSearchState
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.rememberSpeedSearchState
import org.jetbrains.jewel.ui.component.search.SpeedSearchableTree
import org.jetbrains.jewel.ui.component.search.highlightSpeedSearchMatches
import org.jetbrains.jewel.ui.component.search.highlightTextSearch

object SpeedSearchTreesFixture : Fixture {
    override val name = "speed_search_trees"
    override val width = 260
    override val height = 332

    override val scenes = listOf(Scene("normal"))

    /** The search input, Jewel's `SpeedSearchArea.Input` in a popup at the top of the area. */
    override val popups = listOf(oracle.PopupSpec("sst_input", anchor = "sst", focusable = false))

    /** Every element, depth first, as (id, label, children): the order the observations list them in. */
    private class Item(val id: String, val label: String, val children: List<Item>? = null)
    private val items = listOf(
        Item("src", "src", listOf(
            Item("main", "main", listOf(
                Item("app", "App.kt"), Item("mainkt", "Main.kt"), Item("settings", "Settings.kt"), Item("screen", "SettingsScreen.kt"),
            )),
            Item("test", "test", listOf(Item("settingstest", "SettingsTest.kt"))),
        )),
        Item("res", "res", (0 until 10).map { Item("icon$it", "icon$it.svg") }),
        Item("docs", "docs", listOf(Item("settingsmd", "settings.md"))),
        Item("gradle", "settings.gradle.kts"),
        Item("build", "build.gradle.kts"),
    )
    private val initiallyOpen = listOf("src", "main", "res")
    private fun all(list: List<Item> = items): List<Item> = list.flatMap { listOf(it) + all(it.children.orEmpty()) }

    override val derivedKeys = all().map { oracle.DerivedKey("sst_${it.id}", parent = "sst", role = "", name = it.label, lazy = true) }

    /** As TreesFixture's: the anchor row carries Compose's `focused` flag without the focus. */
    override fun focusFlagOnly(node: androidx.compose.ui.semantics.SemanticsNode): Boolean =
        androidx.compose.ui.semantics.SemanticsProperties.Selected in node.config &&
            generateSequence(node.parent) { it.parent }.any { it.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.TestTag) == "sst" }

    private var tree: TreeState? = null
    private var search: SpeedSearchState? = null

    private fun ChildrenGeneratorScope<String>.add(item: Item) {
        val id = "sst_${item.id}"
        val children = item.children
        if (children == null) addLeaf(item.label, id = id) else addNode(item.label, id = id) { children.forEach { add(it) } }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(start = 16.dp, top = 40.dp, end = 16.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val elements = remember {
                    buildTree<String> {
                        for (item in items) {
                            val id = "sst_${item.id}"
                            val children = item.children
                            if (children == null) addLeaf(item.label, id = id) else addNode(item.label, id = id) { children.forEach { add(it) } }
                        }
                    }
                }
                val state = rememberTreeState()
                remember(state) { state.openNodes(initiallyOpen.map { "sst_$it" }) }
                val speedSearch = rememberSpeedSearchState()
                // As in SpeedSearchListsFixture: the composition's own dispatcher runs the matching
                // on the test clock, so every step's observation sees its result.
                val dispatcher = rememberCoroutineScope().coroutineContext[ContinuationInterceptor] as CoroutineDispatcher
                tree = state
                search = speedSearch
                SpeedSearchArea(speedSearch, Modifier.testTag("sst_area").width(220.dp).height(240.dp)) {
                    SpeedSearchableTree(
                        tree = elements,
                        nodeText = { it.data },
                        modifier = Modifier.testTag("sst").fillMaxSize(),
                        treeState = state,
                        dispatcher = dispatcher,
                    ) { element ->
                        var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
                        Text(
                            element.data.highlightTextSearch(),
                            Modifier.highlightSpeedSearchMatches(layout),
                            onTextLayout = { layout = it },
                        )
                    }
                }
                OutlinedButton({}, Modifier.testTag("sst_after")) { Text("After") }
            }
        }
    }

    override fun reset() {
        tree = null
        search = null
    }

    /**
     * The selected ids and open ids in tree order, the anchor and the first visible row, and the
     * search: shown, its text, whether it matches.
     */
    override fun observe(into: JsonObjectBuilder) {
        val t = tree ?: return
        val ids = all().map { "sst_${it.id}" }
        val list = t.lazyListState
        into.putJsonArray("sst_selected") { ids.filter { it in list.selectedKeys }.forEach { add(it) } }
        into.putJsonArray("sst_open") { ids.filter { it in t.openNodes }.forEach { add(it) } }
        into.put("sst_anchor", list.lastActiveItemIndex ?: -1)
        into.put("sst_first", list.firstVisibleItemIndex)
        val s = search ?: return
        into.put("sst_search_visible", s.isVisible)
        into.put("sst_search_text", s.searchText)
        into.put("sst_search_matches", s.hasMatches)
    }
}
