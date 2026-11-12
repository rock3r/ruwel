@file:OptIn(ExperimentalTestApi::class)

package fixtures

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import oracle.focusedKey
import oracle.focusedTag
import oracle.runComposeTest
import org.jetbrains.jewel.foundation.lazy.tree.buildTree
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.LazyTree
import org.jetbrains.jewel.ui.component.Text

/**
 * Jewel flags each tree's anchor row `focused` whether or not the tree has focus (#212). The
 * oracle skips those rows (TreesFixture.focusFlagOnly), so it reports the real focus.
 */
class TreesFocusTest {
    private val flagOnly = TreesFixture::focusFlagOnly

    /** Fails without the hook: the light tree's anchor row would be reported while the dark tree has focus. */
    @Test
    fun theFocusIsTheDarkTreeNotTheLightTreesAnchorRow() = runComposeTest(TreesFixture) {
        setContent { TreesFixture.Content() }
        waitForIdle()
        // A press on App.kt in the light tree (row 2), then on src in the dark one (row 0).
        onRoot().performMouseInput { click(Offset(90f * 2, 72f * 2)) }
        mainClock.advanceTimeBy(600); waitForIdle()
        onRoot().performMouseInput { click(Offset(70f * 2, 216f * 2)) }
        mainClock.advanceTimeBy(600); waitForIdle()
        assertEquals("tree_app", focusedKey(TreesFixture.derivedKeys), "without the hook: the light tree's anchor row")
        assertEquals("dark_tree", focusedKey(TreesFixture.derivedKeys, flagOnly))
    }

    /** The real focus on another control next to a tree that has an anchor is still reported. */
    @Test
    fun aControlNextToTheTreeIsReported() = runComposeUiTestWithTree {
        onRoot().performMouseInput { click(Offset(30f, 24f)) }
        mainClock.advanceTimeBy(600); waitForIdle()
        assertEquals("tree", focusedTag(flagOnly))
        onNodeWithTag("other").performSemanticsAction(SemanticsActions.RequestFocus)
        waitForIdle()
        assertEquals("tree", focusedTag(), "without the hook: the anchor row's tree")
        assertEquals("other", focusedTag(flagOnly))
    }

    private fun runComposeUiTestWithTree(block: ComposeUiTest.() -> Unit) = runComposeTest(TreesFixture) {
        val tree = buildTree { addLeaf("A", id = "a"); addLeaf("B", id = "b") }
        setContent {
            IntUiTheme(isDark = false) {
                Column {
                    LazyTree(tree, Modifier.testTag("tree").size(200.dp, 60.dp)) { Text(it.data) }
                    androidx.compose.foundation.layout.Box(Modifier.testTag("other").size(20.dp).focusable())
                }
            }
        }
        waitForIdle()
        block()
    }
}
