@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.test.*
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withLink
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.IconActionButton
import org.jetbrains.jewel.ui.component.Link
import org.jetbrains.jewel.ui.icons.AllIconsKeys

/**
 * Derived keys (#170): controls a fixture cannot tag, here two Jewel links and an icon action
 * button inside a tagged row, as a banner builds its actions, get keys from their role and name.
 */
class DerivedKeysTest {
    private val keys = listOf(
        DerivedKey("resume", parent = "banner", role = "button", name = "Resume"),
        DerivedKey("settings", parent = "banner", role = "button", name = "Settings"),
        DerivedKey("close", parent = "banner", role = "button", name = "Close"),
    )

    private fun banner(test: ComposeUiTest, second: String = "Settings", onResume: () -> Unit = {}) = test.setContent {
        IntUiTheme(isDark = false) {
            Row(Modifier.testTag("banner")) {
                Link("Resume", onResume)
                Link(second, {})
                IconActionButton(AllIconsKeys.General.Close, "Close", onClick = {})
            }
        }
    }

    @Test
    fun derivedKeysReachTheTreeDump() = runSkikoComposeUiTest {
        banner(this)
        waitForIdle()
        val sb = StringBuilder()
        onRoot().fetchSemanticsNode().toJson(sb, derivedKeyIds(keys))
        val tree = sb.toString()
        assertTrue("\"key\":\"resume\",\"role\":\"button\",\"text\":\"Resume\"" in tree, tree)
        assertTrue("\"key\":\"settings\",\"role\":\"button\",\"text\":\"Settings\"" in tree, tree)
        assertTrue(Regex("\"key\":\"close\",\"role\":\"button\",\"text\":null,\"description\":\"Close\"").containsMatchIn(tree), tree)
    }

    /**
     * A derived key names a node that Jewel tags itself, the same tag in every instance, as each
     * split button's chevron is tagged `Jewel.SplitButton.SecondaryAction` (#114): the derived key
     * wins, in the tree dump and for a step.
     */
    @Test
    fun aDerivedKeyWinsOverJewelsOwnTag() = runSkikoComposeUiTest {
        val keys = listOf(DerivedKey("first_chevron", parent = "first", role = "button", name = "Chevron"),
            DerivedKey("second_chevron", parent = "second", role = "button", name = "Chevron"))
        setContent {
            IntUiTheme(isDark = false) {
                Row {
                    Row(Modifier.testTag("first")) { IconActionButton(AllIconsKeys.General.ChevronDown, "Chevron", onClick = {}, modifier = Modifier.testTag("Jewel.Shared")) }
                    Row(Modifier.testTag("second")) { IconActionButton(AllIconsKeys.General.ChevronDown, "Chevron", onClick = {}, modifier = Modifier.testTag("Jewel.Shared")) }
                }
            }
        }
        waitForIdle()
        val sb = StringBuilder()
        onRoot().fetchSemanticsNode().toJson(sb, derivedKeyIds(keys))
        val tree = sb.toString()
        assertTrue("\"key\":\"first_chevron\"" in tree && "\"key\":\"second_chevron\"" in tree, tree)
        assertTrue("Jewel.Shared" !in tree, tree)
        assertEquals("second_chevron", nodeWithKey("second_chevron", keys).keyIn(derivedKeyIds(keys)))
    }

    @Test
    fun theFocusNamesTheDerivedKey() = runSkikoComposeUiTest {
        banner(this)
        waitForIdle()
        onRoot().performKeyInput { pressKey(Key.Tab) }
        waitForIdle()
        // Without derived keys the focus is the tagged row around the link.
        assertEquals("banner", focusedTag())
        assertEquals("resume", focusedKey(keys))
        onRoot().performKeyInput { pressKey(Key.Tab) }
        onRoot().performKeyInput { pressKey(Key.Tab) }
        waitForIdle()
        assertEquals("close", focusedKey(keys))
    }

    @Test
    fun aStepFindsTheNodeByItsDerivedKey() = runSkikoComposeUiTest {
        var resumed by mutableStateOf(0)
        banner(this, onResume = { resumed++ })
        waitForIdle()
        val c = nodeWithKey("resume", keys).boundsInRoot.center
        onRoot().performMouseInput { moveTo(c); press(); release() }
        waitForIdle()
        assertEquals(1, resumed)
    }

    @Test
    fun aKeyThatMatchesTwoNodesFails() = runSkikoComposeUiTest {
        banner(this, second = "Resume")
        waitForIdle()
        val e = assertFailsWith<IllegalArgumentException> { derivedKeyIds(keys.take(1)) }
        assertTrue("2 nodes under banner have role button and name \"Resume\"" in e.message!!, e.message)
    }

    @Test
    fun aKeyThatMatchesNoNodeFails() = runSkikoComposeUiTest {
        banner(this)
        waitForIdle()
        val e = assertFailsWith<IllegalArgumentException> {
            derivedKeyIds(listOf(DerivedKey("help", parent = "banner", role = "button", name = "Help")))
        }
        assertTrue("0 nodes under banner" in e.message!!, e.message)
        val p = assertFailsWith<IllegalArgumentException> {
            derivedKeyIds(listOf(DerivedKey("help", parent = "missing", role = "button", name = "Resume")))
        }
        assertTrue("its parent missing is no test tag, popup or derived key" in p.message!!, p.message)
    }

    /** A node with no role, as a Jewel tree's row, takes a key with role "": "" never matches a role. */
    @Test
    fun anEmptyRoleNamesANodeWithNoRole() = runSkikoComposeUiTest {
        setContent {
            IntUiTheme(isDark = false) {
                Row(Modifier.testTag("tree")) {
                    Row(Modifier.semantics(mergeDescendants = true) {}) { org.jetbrains.jewel.ui.component.Text("Alpha") }
                    Link("Bravo", {})
                }
            }
        }
        waitForIdle()
        val sb = StringBuilder()
        onRoot().fetchSemanticsNode().toJson(sb, derivedKeyIds(listOf(DerivedKey("alpha", parent = "tree", role = "", name = "Alpha"))))
        assertTrue("\"key\":\"alpha\",\"role\":null,\"text\":\"Alpha\"" in sb.toString(), sb.toString())
        val e = assertFailsWith<IllegalArgumentException> { derivedKeyIds(listOf(DerivedKey("bravo", parent = "tree", role = "", name = "Bravo"))) }
        assertTrue("0 nodes under tree have role  and name \"Bravo\"" in e.message!!, e.message)
    }

    /**
     * The links in a text have nodes of their own with no name, as Compose gives each
     * `LinkAnnotation` one: a key names each by its place under the text, the first from 0.
     */
    @Test
    fun anUnnamedNodeIsNamedByItsPlace() = runSkikoComposeUiTest {
        setContent {
            IntUiTheme(isDark = false) {
                val text = buildAnnotatedString {
                    append("Go to ")
                    withLink(LinkAnnotation.Clickable("first") {}) { append("the first") }
                    append(" or ")
                    withLink(LinkAnnotation.Clickable("second") {}) { append("the second") }
                    append(".")
                }
                org.jetbrains.jewel.ui.component.Text(text, Modifier.testTag("text"))
            }
        }
        waitForIdle()
        val keys = listOf(DerivedKey("first", parent = "text", role = "", name = "", unnamed = 0),
            DerivedKey("second", parent = "text", role = "", name = "", unnamed = 1))
        val ids = derivedKeyIds(keys)
        val all = onRoot().fetchSemanticsNode().selfAndDescendants().associateBy { it.id }
        val (first, second) = listOf("first", "second").map { k -> all.getValue(ids.entries.single { it.value == k }.key) }
        assertTrue(first.boundsInRoot.left < second.boundsInRoot.left, "the first link is left of the second: ${first.boundsInRoot} ${second.boundsInRoot}")
        assertEquals(null, first.accessibleName())
        val e = assertFailsWith<IllegalArgumentException> { derivedKeyIds(listOf(DerivedKey("third", parent = "text", role = "", name = "", unnamed = 2))) }
        assertTrue("no node 2 with role  and no name" in e.message!!, e.message)
        val named = assertFailsWith<IllegalArgumentException> { derivedKeyIds(listOf(DerivedKey("x", parent = "text", role = "", name = "first", unnamed = 0))) }
        assertTrue("names an unnamed node by its place" in named.message!!, named.message)
    }

    /** The texts of a merged node have ", " between them, as Compose for desktop gives them to a screen reader (#520), and so have its descriptions. */
    @Test
    fun theTextsOfAMergedNodeAreJoinedAsForAScreenReader() = runSkikoComposeUiTest {
        setContent {
            Column {
                Column(Modifier.testTag("texts").semantics(mergeDescendants = true) {}) {
                    BasicText("Notify me about")
                    BasicText("beta builds")
                }
                Column(Modifier.testTag("described").semantics(mergeDescendants = true) {}) {
                    Box(Modifier.semantics { contentDescription = "Volume" })
                    Box(Modifier.semantics { contentDescription = "Music" })
                }
            }
        }
        waitForIdle()
        assertEquals("Notify me about, beta builds", onNodeWithTag("texts").fetchSemanticsNode().accessibleName())
        assertEquals("Volume, Music", onNodeWithTag("described").fetchSemanticsNode().accessibleName())
    }

    /** A lazy row that isn't composed has no node: its key may match none, but not two. */
    @Test
    fun aLazyKeyMayMatchNoNode() = runSkikoComposeUiTest {
        banner(this, second = "Resume")
        waitForIdle()
        assertEquals(emptyMap(), derivedKeyIds(listOf(DerivedKey("help", parent = "banner", role = "button", name = "Help", lazy = true))))
        val e = assertFailsWith<IllegalArgumentException> { derivedKeyIds(listOf(DerivedKey("resume", parent = "banner", role = "button", name = "Resume", lazy = true))) }
        assertTrue("2 nodes under banner" in e.message!!, e.message)
    }

    /** Two tabs, each a node with role Tab holding its text and a close button, as Jewel's TabImpl builds a tab. */
    private fun tabs(test: ComposeUiTest) = test.setContent {
        IntUiTheme(isDark = false) {
            Row(Modifier.testTag("strip")) {
                for (n in 1..2) Row(Modifier.semantics(mergeDescendants = true) { role = androidx.compose.ui.semantics.Role.Tab }) {
                    org.jetbrains.jewel.ui.component.Text("Tab $n")
                    IconActionButton(AllIconsKeys.General.Close, "Close tab", onClick = {})
                }
            }
        }
    }

    /** #196: a derived key's parent can be another derived key, resolved first, even when declared after. */
    @Test
    fun aDerivedKeyCanSitUnderAnotherDerivedKey() = runSkikoComposeUiTest {
        tabs(this)
        waitForIdle()
        val nested = listOf(
            DerivedKey("tab_2_close", parent = "tab_2", role = "button", name = "Close tab"),
            DerivedKey("tab_2", parent = "strip", role = "tab", name = "Tab 2"),
        )
        // Under the strip, two buttons are named "Close tab", so only the nested key picks one out.
        assertFailsWith<IllegalArgumentException> { derivedKeyIds(listOf(DerivedKey("close", "strip", "button", "Close tab"))) }
        val ids = derivedKeyIds(nested)
        assertEquals(setOf("tab_2", "tab_2_close"), ids.values.toSet())
        assertEquals("tab_2_close", onRoot().fetchSemanticsNode().selfAndDescendants().first { it.id == ids.entries.first { e -> e.value == "tab_2_close" }.key }.let { it.keyIn(ids) })
    }

    @Test
    fun parentsComeBeforeTheirChildrenAndACycleFails() {
        val a = DerivedKey("a", parent = "b", role = "", name = "A")
        val b = DerivedKey("b", parent = "tag", role = "", name = "B")
        assertEquals(listOf("b", "a"), parentsFirst(listOf(a, b)).map { it.key })
        val e = assertFailsWith<IllegalArgumentException> { parentsFirst(listOf(a, b.copy(parent = "a"))) }
        assertTrue("cycle: a -> b -> a" in e.message!!, e.message)
    }

    @Test
    fun aParentThatIsNoTagPopupOrDerivedKeyFails() = runSkikoComposeUiTest {
        tabs(this)
        waitForIdle()
        val e = assertFailsWith<IllegalArgumentException> { derivedKeyIds(listOf(DerivedKey("x", parent = "nowhere", role = "tab", name = "Tab 1"))) }
        assertTrue("its parent nowhere is no test tag, popup or derived key" in e.message!!, e.message)
    }
}
