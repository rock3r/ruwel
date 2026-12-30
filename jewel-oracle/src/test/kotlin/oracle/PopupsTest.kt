@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import fixtures.PopupsFixture
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.*
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Link
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupContainer
import org.jetbrains.jewel.ui.component.Text

/**
 * In-window popups (#206): in a Compose test each open popup is a semantics root of its own. The
 * oracle dumps it under a synthetic node, aims steps at its nodes, and reads the focus inside it.
 */
class PopupsTest {
    private val spec = PopupSpec("menu", anchor = "opener", shadow = 12f)

    /**
     * A button keyed `opener` with a Jewel popup below it, holding a row with two links. The content
     * fills the window, as a fixture's does: steps send their input through the main root, and Compose
     * refuses a press outside its bounds.
     */
    private fun content(test: ComposeUiTest, open: () -> Boolean, onFirst: () -> Unit = {}, onOpen: () -> Unit = {}) = test.setContent {
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().padding(16.dp)) {
                // The popup's anchor is the box around the button.
                Box {
                    OutlinedButton(onOpen, Modifier.testTag("opener")) { Text("Open") }
                    if (open()) PopupContainer(onDismissRequest = {}, horizontalAlignment = Alignment.Start) {
                        Row(Modifier.testTag("menu_row").padding(8.dp)) {
                            Link("First", onFirst, Modifier.testTag("first"))
                            Link("Second", {})
                        }
                    }
                }
            }
        }
    }

    /** A test at the oracle's density, so the tree's bounds are in dp. */
    private fun test(block: suspend SkikoComposeUiTest.() -> Unit) =
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(480f, 320f), density = Density(SCALE), block = block)

    private fun tree(test: ComposeUiTest, specs: List<PopupSpec>, keys: List<DerivedKey> = emptyList()): JsonObject {
        val sb = StringBuilder()
        val r = test.roots(specs)
        r.main.toJson(sb, test.derivedKeyIds(keys, specs), r.popups)
        return Json.parseToJsonElement(sb.toString()).jsonObject
    }

    private fun JsonObject.find(key: String): JsonObject? =
        if (this["key"]?.jsonPrimitive?.contentOrNull == key) this
        else this["children"]!!.jsonArray.firstNotNullOfOrNull { it.jsonObject.find(key) }

    private fun JsonObject.bounds() = this["bounds"]!!.jsonArray.map { it.jsonPrimitive.float }

    @Test
    fun anOpenPopupIsDumpedUnderANodeThatNamesItAndItsAnchor() = test {
        content(this, open = { true })
        waitForIdle()
        val t = tree(this, listOf(spec))
        // The popup is the main root's last child, with the popup's box in the window as its bounds.
        val popup = t["children"]!!.jsonArray.last().jsonObject
        assertEquals("menu", popup["key"]!!.jsonPrimitive.content)
        assertEquals(JsonNull, popup["role"])
        assertEquals(buildJsonObject { put("anchor", "opener"); put("shadow", 0.0); put("window", "native") }, popup["popup"], "Jewel draws no in-content shadow around a native popup (#388)")
        val opener = t.find("opener")!!.bounds()
        val box = popup.bounds()
        // Jewel's PopupContainer sits below its anchor, 2 dp lower (PopupContainerMetrics.offset).
        assertEquals(opener[0], box[0])
        assertEquals(opener[1] + opener[3] + 2f, box[1])
        // Its nodes are under it, with their bounds in the window: the row lies inside the box.
        val row = popup.find("menu_row")!!.bounds()
        assertTrue(row[0] >= box[0] && row[1] >= box[1] && row[0] + row[2] <= box[0] + box[2] && row[1] + row[3] <= box[1] + box[3], "$row in $box")
        assertNotNull(popup.find("first"))
        assertNull(t["children"]!!.jsonArray.first().jsonObject.find("first"), "the popup's nodes are not in the main content")
    }

    @Test
    fun aClosedPopupLeavesTheTreeAsWithoutPopups() = test {
        content(this, open = { false })
        waitForIdle()
        val withSpecs = tree(this, listOf(spec))
        val sb = StringBuilder()
        onRoot().fetchSemanticsNode().toJson(sb)
        assertEquals(Json.parseToJsonElement(sb.toString()), withSpecs)
    }

    /** #280: an open popup with no node in it, as Jewel's tooltip after its auto-hide, counts as closed. */
    @Test
    fun anEmptyPopupCountsAsClosed() = test {
        setContent { IntUiTheme { Box(Modifier.fillMaxSize()) { Popup { Box(Modifier.size(10.dp)) } } } }
        waitForIdle()
        assertTrue(classifyRoots(allRoots(), listOf(PopupSpec("a", anchor = "x", marker = "m"), PopupSpec("b", anchor = "x", marker = "n"))).popups.isEmpty())
    }

    @Test
    fun aPopupTheFixtureDoesNotDeclareFails() = test {
        content(this, open = { true })
        waitForIdle()
        val e = assertFailsWith<IllegalArgumentException> { roots(emptyList()) }
        assertTrue("declares no popups" in e.message!!, e.message)
    }

    @Test
    fun aStepReachesANodeInThePopupByItsKey() = test {
        var clicks by mutableStateOf(0)
        content(this, open = { true }, onFirst = { clicks++ })
        waitForIdle()
        val c = nodeWithKey("first", emptyList(), listOf(spec)).pointerCentre()
        mainRoot(listOf(spec)).performMouseInput { moveTo(c); press(); release() }
        waitForIdle()
        assertEquals(1, clicks)
        // The popup's key names its box.
        assertTrue(nodeWithKey("menu", emptyList(), listOf(spec)).isPopupBox())
    }

    @Test
    fun theFocusInsideAPopupComesFirst() = test {
        var open by mutableStateOf(false)
        content(this, open = { open }, onOpen = { open = true })
        waitForIdle()
        val opener = nodeWithKey("opener", emptyList(), listOf(spec)).pointerCentre()
        mainRoot(listOf(spec)).performMouseInput { moveTo(opener); press(); release() }
        waitForIdle()
        // The popup opened, and the opener keeps its focus: nothing in the popup has it.
        assertEquals(1, roots(listOf(spec)).popups.size)
        assertEquals("opener", focusedKey(emptyList(), popups = listOf(spec)))
        val first = nodeWithKey("first", emptyList(), listOf(spec)).pointerCentre()
        mainRoot(listOf(spec)).performMouseInput { moveTo(first); press(); release() }
        waitForIdle()
        // Both nodes carry the focus flag; the popup takes the keys, so its node is the focus.
        assertEquals("first", focusedKey(emptyList(), popups = listOf(spec)))
        assertEquals("first", focusedTag())
    }

    /** Jewel's menu items take no interaction source, so their hover comes from the semantics (#744). */
    @Test
    fun aHoveredMenuItemIsReported() {
        val steps = Json.parseToJsonElement("""[{"op": "click", "key": "menu_open"}, {"op": "move", "key": "copy"},
            {"op": "move", "at": [100, 49]}, {"op": "click", "key": "copy"}]""").jsonArray
        val out = kotlin.io.path.createTempDirectory("ruwel-hover").toFile()
        try {
            val hovered = runScenario(fixtures.PopupMenusFixture, steps, out).map { it.jsonObject["hovered"]?.jsonPrimitive?.contentOrNull }
            assertEquals(listOf("menu_open", "copy", null, null), hovered)
        } finally { out.deleteRecursively() }
    }

    @Test
    fun derivedKeysWorkInsideAPopup() = test {
        content(this, open = { true })
        waitForIdle()
        // Under a tagged node inside the popup: the tree dump and the focus name it.
        val underRow = DerivedKey("second", parent = "menu_row", role = "button", name = "Second")
        assertNotNull(tree(this, listOf(spec), listOf(underRow)).find("menu")!!.find("second"))
        // Under the popup itself, by the popup's key.
        val underPopup = DerivedKey("second", parent = "menu", role = "button", name = "Second")
        val node = nodeWithKey("second", listOf(underPopup), listOf(spec))
        assertEquals(nodeWithKey("second", listOf(underRow), listOf(spec)).id, node.id)
        mainRoot(listOf(spec)).performMouseInput { moveTo(node.pointerCentre()); press(); release() }
        waitForIdle()
        assertEquals("second", focusedKey(listOf(underPopup), popups = listOf(spec)))
    }

    @Test
    fun aLazyDerivedKeyUnderAClosedPopupResolvesToNothing() = test {
        content(this, open = { false })
        waitForIdle()
        val lazy = DerivedKey("second", parent = "menu", role = "button", name = "Second", lazy = true)
        assertEquals(emptyMap(), derivedKeyIds(listOf(lazy), listOf(spec)))
        val strict = lazy.copy(lazy = false)
        assertFailsWith<IllegalArgumentException> { derivedKeyIds(listOf(strict), listOf(spec)) }
    }

    /**
     * The popups fixture's scenario, headless: the oracle sees the popup open, its item clicked, the
     * popup closed by a press on the opener, opened again, and closed by a middle press outside it.
     */
    @Test
    fun thePopupsScenarioOpensPicksAndCloses() {
        val sc = Json.parseToJsonElement(java.io.File(repoRoot(), "scenarios/popups/open_and_pick.json").readText()).jsonObject
        val out = kotlin.io.path.createTempDirectory("popups").toFile()
        val popups = mutableListOf<JsonElement>()
        val obs = runScenario(PopupsFixture, sc["steps"]!!.jsonArray, out, popups).map { it.jsonObject }
        assertEquals(listOf(true, true, false, true, false), obs.map { it["popup_shown"]!!.jsonPrimitive.boolean })
        assertEquals(listOf(0, 1, 1, 1, 1), obs.map { it["item_clicks"]!!.jsonPrimitive.int })
        assertEquals(listOf("popup_open", "popup_item", "popup_open", "popup_open", "popup_open"), obs.map { it["focused"]!!.jsonPrimitive.content })
        // The open popups after each step, for the on-screen oracle: one, one, none, one, none.
        assertEquals(listOf(1, 1, 0, 1, 0), popups.map { it.jsonObject["open"]!!.jsonArray.size })
        assertEquals("popup", popups[0].jsonObject["open"]!!.jsonArray[0].jsonObject["key"]!!.jsonPrimitive.content)
        // The window's content keeps the opener's focus while the popup's item has the keys.
        assertEquals(List(5) { "popup_open" }, popups.map { it.jsonObject["window_focused"]!!.jsonPrimitive.content })
        // Each snap's tree holds the popup while it is open.
        val snap = Json.parseToJsonElement(java.io.File(out, "real_popup_open.tree.json").readText()).jsonObject
        assertNotNull(snap.find("popup")?.find("popup_item"))
        val closed = Json.parseToJsonElement(java.io.File(out, "real_popup_closed.tree.json").readText()).jsonObject
        assertNull(closed.find("popup"))
    }

    /**
     * The on-screen state check reads the tracked controls' states. A popup's item leaves them when
     * the popup closes, so its last hover or focus does not count against the next snap.
     */
    @Test
    fun aClosedPopupsControlsLeaveTheTrackedStates() = runComposeTest(PopupsFixture) {
        PopupsFixture.reset()
        setContent { PopupsFixture.Content() }
        waitForIdle()
        fun click(key: String) {
            val c = nodeWithKey(key, emptyList(), PopupsFixture.popups).pointerCentre()
            mainRoot(PopupsFixture.popups).performMouseInput { moveTo(c); press(); release() }
            mainClock.advanceTimeBy(700)
            waitForIdle()
        }
        click("popup_open")
        assertTrue("popup_item" in PopupsFixture.states.snapshot())
        click("popup_open")
        assertEquals(false, PopupsFixture.open)
        assertEquals(setOf("popup_open"), PopupsFixture.states.snapshot().keys)
    }

    /** A fixture with popups whose content does not fill the window fails with a clear message. */
    @Test
    fun contentThatDoesNotFillTheWindowFails() = test {
        setContent {
            IntUiTheme(isDark = false) { Box(Modifier.testTag("small").padding(16.dp)) { OutlinedButton({}) { Text("Open") } } }
        }
        waitForIdle()
        val e = assertFailsWith<IllegalArgumentException> { requireContentFillsWindow("small", 240, 160, listOf(spec)) }
        assertTrue("must fill the window (240×160 dp)" in e.message!!, e.message)
        // Without popups nothing is required.
        requireContentFillsWindow("small", 240, 160, emptyList())
    }

    @Test
    fun contentThatFillsTheWindowPasses() = test {
        content(this, open = { false })
        waitForIdle()
        requireContentFillsWindow("fills", 240, 160, listOf(spec))
    }

    /**
     * Two nested focusable popups, each with a focused node, as a menu and its open submenu (#256).
     * Each popup is a layer with a focus of its own, and Compose gives a key to the topmost: the
     * inner one. The focus the oracle reports is the inner popup's node, whatever order the roots
     * or the declarations come in.
     */
    @Test
    fun theFocusInTheTopmostPopupComesFirst() = test {
        val got = mutableListOf<String>()
        val keys = SceneKeys(this)
        val outer = PopupSpec("outer", anchor = "opener", marker = "outer_item")
        val inner = PopupSpec("inner", anchor = "outer_item", marker = "inner_item")
        @androidx.compose.runtime.Composable
        fun Item(tag: String, content: @androidx.compose.runtime.Composable () -> Unit = {}) {
            val focus = remember { FocusRequester() }
            Box(Modifier.testTag(tag).size(20.dp).focusRequester(focus).focusable()
                .onKeyEvent { if (it.type == KeyEventType.KeyDown) got += tag; true }) { content() }
            LaunchedEffect(Unit) { focus.requestFocus() }
        }
        setContent {
            keys.Window {
                Box(Modifier.fillMaxSize()) {
                    Box(Modifier.testTag("opener").size(20.dp)) {
                        Popup(properties = PopupProperties(focusable = true)) {
                            Item("outer_item") { Popup(offset = IntOffset(60, 0), properties = PopupProperties(focusable = true)) { Item("inner_item") } }
                        }
                    }
                }
            }
        }
        waitForIdle()
        keys.send { tap(Key.A) }
        waitForIdle()
        assertEquals(listOf("inner_item"), got, "the topmost popup takes the key")
        assertEquals("inner_item", focusedKey(emptyList(), popups = listOf(outer, inner)))
        assertEquals("inner_item", focusedKey(emptyList(), popups = listOf(inner, outer)))
    }

    /**
     * A popup whose content takes no tag, as a submenu's, is marked by a derived key under it: the
     * popup holds a node with that key's role and name (#256). Without the derived keys, nothing
     * marks it.
     */
    @Test
    fun aDerivedKeyUnderThePopupMarksIt() = test {
        content(this, open = { true })
        waitForIdle()
        val marked = PopupSpec("menu", anchor = "opener", marker = "second")
        val other = PopupSpec("other", anchor = "opener", marker = "nowhere")
        val second = DerivedKey("second", parent = "menu", role = "button", name = "Second")
        assertEquals(listOf("menu"), roots(listOf(marked, other), listOf(second)).popups.map { it.spec.key })
        assertFailsWith<IllegalArgumentException> { roots(listOf(marked, other)) }
        // A derived key of another popup doesn't mark this one.
        val elsewhere = DerivedKey("second", parent = "other", role = "button", name = "Second")
        assertFailsWith<IllegalArgumentException> { roots(listOf(marked, other), listOf(elsewhere)) }
    }
}
