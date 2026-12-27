// Trees: Jewel's LazyTree (jewel-ui) on BasicLazyTree (jewel-foundation), a light block and a dark
// block (#212). Each tree is 200 x 168 dp, so 7 rows show, and starts with src, main and res open:
//
//   src > main > App.kt, Main.kt
//       > test > AppTest.kt
//   res > icon0.svg ... icon9.svg
//   docs > README.md
//   build.gradle
//
// 18 rows show at the start, so the tree scrolls. A row takes no test tag (it merges its text into a
// node with no role), so each one has a lazy derived key from its text. Rune side:
// rune-intui/parity/src/fixtures/trees.rs. Scenarios: scenarios/trees/.
@file:OptIn(org.jetbrains.jewel.foundation.InternalJewelApi::class)

package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.unit.dp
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
import org.jetbrains.jewel.ui.component.LazyTree
import org.jetbrains.jewel.ui.component.Text

object TreesFixture : Fixture {
    override val name = "trees"
    override val width = 224
    override val height = 384

    override val scenes = listOf(Scene("normal"))

    /** Every element, depth first, as (id, label, children): the order the observations list them in. */
    private class Item(val id: String, val label: String, val children: List<Item>? = null)
    private val items = listOf(
        Item("src", "src", listOf(
            Item("main", "main", listOf(Item("app", "App.kt"), Item("mainkt", "Main.kt"))),
            Item("test", "test", listOf(Item("apptest", "AppTest.kt"))),
        )),
        Item("res", "res", (0 until 10).map { Item("icon$it", "icon$it.svg") }),
        Item("docs", "docs", listOf(Item("readme", "README.md"))),
        Item("gradle", "build.gradle"),
    )
    private val initiallyOpen = listOf("src", "main", "res")
    private fun all(list: List<Item> = items): List<Item> = list.flatMap { listOf(it) + all(it.children.orEmpty()) }

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        all().map { oracle.DerivedKey("${p}tree_${it.id}", parent = "${p}tree", role = "", name = it.label, lazy = true) }
    }

    /**
     * Jewel sets the semantics flag `focused` on each tree's anchor row, on the list item
     * (SelectableLazyColumn.kt:582) and on the row (BasicLazyTree.kt:193), whether or not the tree
     * has focus, and a row is `clickable`, so it has `RequestFocus` too: to the oracle it looks
     * focused. Those nodes are the ones with `Selected` under a tree's tag. The real focus is on the
     * tree or a chevron, which have no `Selected`.
     */
    override fun focusFlagOnly(node: androidx.compose.ui.semantics.SemanticsNode): Boolean =
        androidx.compose.ui.semantics.SemanticsProperties.Selected in node.config &&
            generateSequence(node.parent) { it.parent }.any { it.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.TestTag) in TAGS }

    private val TAGS = setOf("tree", "dark_tree")

    /** Each tree's state, clicks and double clicks, by its tag, as the last composition left them. */
    private class Seen(val state: TreeState) { var clicks = 0; var doubles = 0 }
    private val trees = linkedMapOf<String, Seen>()

    private fun ChildrenGeneratorScope<String>.add(prefix: String, item: Item) {
        val id = "${prefix}tree_${item.id}"
        val children = item.children
        if (children == null) addLeaf(item.label, id = id) else addNode(item.label, id = id) { children.forEach { add(prefix, it) } }
    }

    @Composable
    private fun Tree(prefix: String) {
        val tag = "${prefix}tree"
        val tree = remember(prefix) {
            buildTree<String> {
                for (item in items) {
                    val id = "${prefix}tree_${item.id}"
                    val children = item.children
                    if (children == null) addLeaf(item.label, id = id) else addNode(item.label, id = id) { children.forEach { add(prefix, it) } }
                }
            }
        }
        val state = rememberTreeState()
        val seen = remember(state) { state.openNodes(initiallyOpen.map { "${prefix}tree_$it" }); Seen(state) }
        trees[tag] = seen
        LazyTree(
            tree = tree,
            modifier = Modifier.testTag(tag).width(200.dp).height(168.dp),
            treeState = state,
            onElementClick = { seen.clicks++ },
            onElementDoubleClick = { seen.doubles++ },
        ) { Text(it.data) }
    }

    @Composable
    private fun Block(prefix: String) {
        Box(Modifier.fillMaxWidth().height(192.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp)) { Tree(prefix) }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { trees.clear() }

    /**
     * Each tree's selected ids and open ids in tree order, its anchor and first visible row, and how
     * many clicks and double clicks it reported.
     */
    override fun observe(into: JsonObjectBuilder) {
        for ((tag, seen) in trees) {
            val ids = all().map { "${tag}_${it.id}" }
            val list = seen.state.lazyListState
            into.putJsonArray("${tag}_selected") { ids.filter { it in list.selectedKeys }.forEach { add(it) } }
            into.putJsonArray("${tag}_open") { ids.filter { it in seen.state.openNodes }.forEach { add(it) } }
            into.put("${tag}_anchor", list.lastActiveItemIndex ?: -1)
            into.put("${tag}_first", list.firstVisibleItemIndex)
            into.put("${tag}_clicks", seen.clicks)
            into.put("${tag}_double_clicks", seen.doubles)
        }
    }
}
