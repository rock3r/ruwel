@file:OptIn(ExperimentalTestApi::class)

package ring

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import fixtures.ButtonsFixture
import fixtures.ControlState
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.*
import oracle.SCALE
import oracle.repoRoot
import oracle.focusedTag
import oracle.runComposeTest
import oracle.WindowFocus
import oracle.windowActive
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.PressInteraction

class StateCheckTest {
    private val controls = mapOf(
        "ok" to Control(16f, 16f, 60f, 24f, disabled = false),
        "cancel" to Control(84f, 16f, 70f, 24f, disabled = false),
        "ok_disabled" to Control(16f, 52f, 60f, 24f, disabled = true),
    )
    private val tracked = controls.keys

    private fun state(hovered: Boolean = false, pressed: Boolean = false) = ControlState().apply {
        if (hovered) record(HoverInteraction.Enter())
        if (pressed) record(PressInteraction.Press(Offset.Zero))
    }

    private fun idle() = tracked.associateWith { state() }

    /**
     * A popup over another popup, such as a dialog's menu over the dialog, hides the dialog's controls
     * under it: with the pointer on the menu, over the dialog's Close button, Close is not hovered.
     * Away from the menu, Close takes the hover again.
     */
    @Test
    fun onlyTheTopmostPopupUnderThePointerTakesTheHover() {
        val dialog = Control(0f, 0f, 200f, 100f, false, popup = true, layer = 0)
        val menu = Control(100f, 40f, 80f, 60f, false, popup = true, layer = 1)
        val inPopups = mapOf(
            "close" to Control(110f, 70f, 60f, 24f, false, popup = true, layer = 0),
            "title" to Control(10f, 10f, 60f, 24f, false, popup = true, layer = 0),
            "item" to Control(104f, 44f, 72f, 20f, false, popup = true, layer = 1),
        )
        val keys = inPopups.keys
        val onClose = inPopups.getValue("close").centre
        assertEquals(emptySet(), expectedState("move", onClose, false, inPopups, keys - "item", false, null, listOf(dialog, menu)).hovered)
        assertEquals(setOf("item"), expectedState("move", inPopups.getValue("item").centre, false, inPopups, keys, false, null, listOf(dialog, menu)).hovered)
        assertEquals(setOf("close"), expectedState("move", onClose, false, inPopups, keys, false, null, listOf(dialog)).hovered)
    }

    @Test
    fun aHoverStepFailsWhenJewelDoesNotShowTheControlHovered() {
        // The step moves to ok's centre, but the pointer really stayed outside: nothing is hovered.
        val expected = expectedState("move", controls.getValue("ok").centre, false, controls, tracked, false, null)
        val wrong = stateMismatches(expected, idle())
        assertEquals(1, wrong.size, wrong.toString())
        assertTrue(wrong[0].startsWith("ok should be hovered"), wrong[0])
    }

    @Test
    fun aHoverStepPassesWhenJewelShowsTheControlHovered() {
        val expected = expectedState("move", controls.getValue("ok").centre, false, controls, tracked, false, null)
        assertEquals(emptyList(), stateMismatches(expected, idle() + ("ok" to state(hovered = true))))
    }

    @Test
    fun aStrayHoverOrPressFails() {
        val outside = expectedState("up", 2 to 2, false, controls, tracked, false, null)
        assertTrue(stateMismatches(outside, idle() + ("cancel" to state(hovered = true))).single().startsWith("cancel should not be hovered"))
        assertTrue(stateMismatches(outside, idle() + ("ok" to state(pressed = true))).single().startsWith("ok should not be pressed"))
    }

    @Test
    fun aDownStepExpectsThePressAndADisabledControlExpectsNothing() {
        val down = expectedState("down", controls.getValue("ok").centre, true, controls, tracked, false, null)
        assertEquals(setOf("ok"), down.pressed)
        assertTrue(stateMismatches(down, idle() + ("ok" to state(hovered = true))).single().startsWith("ok should be pressed"))
        val disabled = expectedState("down", controls.getValue("ok_disabled").centre, true, controls, tracked, false, null)
        assertEquals(emptySet(), disabled.hovered)
        assertEquals(emptySet(), disabled.pressed)
    }

    /** A secondary or middle `down` on a control presses nothing: Compose's controls take the primary button only (#299). */
    @Test
    fun aDownOfAnotherButtonExpectsNoPress() {
        for (b in listOf(oracle.ClickButton.Secondary, oracle.ClickButton.Middle)) {
            val down = expectedState("down", controls.getValue("ok").centre, true, controls, tracked, false, null, button = b)
            assertEquals(setOf("ok"), down.hovered, "$b")
            assertEquals(emptySet(), down.pressed, "$b")
            assertTrue(stateMismatches(down, idle() + ("ok" to state(hovered = true))).isEmpty(), "$b")
        }
    }

    /**
     * An open popup (#206) draws over the window's controls: with the pointer on it, only the popup's
     * controls are under the pointer, and outside it the window's controls are as before.
     */
    @Test
    fun anOpenPopupCoversTheControlsUnderIt() {
        val popupBox = Control(16f, 30f, 80f, 40f, disabled = false, popup = true)
        val withPopup = controls + ("item" to Control(24f, 38f, 60f, 24f, disabled = false, popup = true))
        val keys = tracked + "item"
        // The item overlaps ok's lower half; the pointer is on both.
        val onBoth = 40 to 39
        assertTrue(withPopup.getValue("ok").contains(onBoth) && withPopup.getValue("item").contains(onBoth))
        assertEquals(setOf("item"), expectedState("move", onBoth, false, withPopup, keys, false, null, listOf(popupBox)).hovered)
        // Without the popup's box, both would count, which no real pointer shows.
        assertEquals(setOf("ok", "item"), expectedState("move", onBoth, false, withPopup, keys, false, null).hovered)
        // Outside the popup, the window's controls count.
        assertEquals(setOf("cancel"), expectedState("move", controls.getValue("cancel").centre, false, withPopup, keys, false, null, listOf(popupBox)).hovered)
    }

    /**
     * A focusable popup takes the pointer from the whole window, as Compose's popup layer does: after
     * a click opens it below the button, the pointer is still on the button, but Jewel shows the
     * button not hovered (the on-screen gate of #222). Its own controls still count under the pointer.
     */
    /**
     * While a popup's item has the keys, the window's content keeps its own focus: Jewel shows both
     * the item and the opener focused (#206). The check wants exactly those two, so a wrong focus in
     * the window fails, and so does a missing one.
     */
    @Test
    fun theWindowsFocusIsCheckedBesideThePopupsFocus() {
        val withPopup = controls + ("item" to Control(24f, 54f, 72f, 28f, disabled = false, popup = true))
        val keys = tracked + "item"
        fun focused() = ControlState().apply { record(androidx.compose.foundation.interaction.FocusInteraction.Focus()) }
        val both = idle() + ("item" to focused()) + ("ok" to focused())
        val expected = expectedState("click", null, false, withPopup, keys, true, "item", windowFocus = "ok")
        assertEquals(emptyList(), stateMismatches(expected, both))
        // Without the window's focus, the opener's real focus would fail the golden.
        assertTrue(stateMismatches(expectedState("click", null, false, withPopup, keys, true, "item"), both).single().startsWith("ok should not be focused"))
        // The window keeping focus on the wrong control fails.
        val wrong = idle() + ("item" to focused()) + ("cancel" to focused())
        assertEquals(setOf("cancel should not be focused", "ok should be focused"), stateMismatches(expected, wrong).map { it.substringBefore(", Jewel") }.toSet())
        // So does the window losing its focus.
        assertTrue(stateMismatches(expected, idle() + ("item" to focused())).single().startsWith("ok should be focused"))
    }

    @Test
    fun anOpenFocusablePopupTakesHoverFromTheWindow() {
        val focusable = Control(16f, 46f, 88f, 44f, disabled = false, popup = true, takesPointer = true)
        val withPopup = controls + ("item" to Control(24f, 54f, 72f, 28f, disabled = false, popup = true))
        val keys = tracked + "item"
        val onOk = controls.getValue("ok").centre
        val opened = expectedState("click", onOk, false, withPopup, keys, false, null, listOf(focusable))
        assertEquals(emptySet(), opened.hovered)
        assertTrue(stateMismatches(opened, idle() + ("ok" to state(hovered = true))).single().startsWith("ok should not be hovered"))
        assertEquals(emptyList(), stateMismatches(opened, idle() + ("item" to state())))
        assertEquals(setOf("item"), expectedState("move", withPopup.getValue("item").centre, false, withPopup, keys, false, null, listOf(focusable)).hovered)
        // A popup that is not focusable leaves the window's hover alone outside it.
        val plain = Control(16f, 46f, 88f, 44f, disabled = false, popup = true)
        assertEquals(setOf("ok"), expectedState("click", onOk, false, withPopup, keys, true, "ok", listOf(plain)).hovered)
    }

    @Test
    fun aHeldButtonLeavesThePressUnchecked() {
        val drag = expectedState("move", 2 to 2, true, controls, tracked, false, null)
        assertEquals(null, drag.pressed)
        assertEquals(emptyList(), stateMismatches(drag, idle() + ("ok" to state(pressed = true))))
    }

    @Test
    fun aHeldKeyLeavesThePressUncheckedAndItsReleaseExpectsNone() {
        // The on-screen oracle passes held = pointer held || keys.any, as here.
        val keys = HeldKeyCodes()
        val space = java.awt.event.KeyEvent.VK_SPACE
        fun step(op: String) = expectedState(op, null, keys.any, controls, tracked, false, null)
        val pressedOk = idle() + ("ok" to state(pressed = true))
        // A checkbox shows the press while Space is down: not checked.
        keys.down(space)
        assertEquals(emptyList(), stateMismatches(step("key_down"), pressedOk))
        assertEquals(emptyList(), stateMismatches(step("key_repeat"), pressedOk))
        // A Tab tap while Space is still down: still held, still not checked.
        assertEquals(null, step("key").pressed)
        // After key_up nothing is held, so a press left behind is a bad golden.
        keys.up(space)
        assertTrue(stateMismatches(step("key_up"), pressedOk).single().startsWith("ok should not be pressed"))
        // A key that never went down does not count as held.
        keys.up(java.awt.event.KeyEvent.VK_ENTER)
        assertEquals(emptySet(), step("move").pressed)
    }

    @Test
    fun focusIsCheckedOnlyWhenKnown() {
        val focused = ControlState().apply { record(androidx.compose.foundation.interaction.FocusInteraction.Focus()) }
        val unknown = expectedState("move", 2 to 2, false, controls, tracked, false, null)
        assertEquals(emptyList(), stateMismatches(unknown, idle() + ("ok" to focused)))
        val none = expectedState("move", 2 to 2, false, controls, tracked, true, null)
        assertTrue(stateMismatches(none, idle() + ("ok" to focused)).single().startsWith("ok should not be focused"))
        val ok = expectedState("move", 2 to 2, false, controls, tracked, true, "ok")
        assertEquals(emptyList(), stateMismatches(ok, idle() + ("ok" to focused)))
    }

    /**
     * Real Jewel, headless: every step of every buttons scenario and every forced-state scene,
     * driven as the on-screen oracle drives it, leaves the controls in the state the check expects.
     * Then the same hover step, with the pointer left outside the control, fails the check.
     */
    @Test
    fun realJewelButtonsReachTheStatesTheStepsIntend() {
        val fixture = ButtonsFixture
        val scenarios = File(repoRoot(), "scenarios/buttons").listFiles { f -> f.extension == "json" }!!.sortedBy { it.name }
            .map { Json.parseToJsonElement(it.readText()).jsonObject["steps"]!!.jsonArray.map { s -> s.jsonObject } }
        val scenes = fixture.scenes.map { scene ->
            val op = if (scene.press) "down" else "move"
            listOf(buildJsonObject {
                put("op", op)
                scene.key?.let { put("key", it) } ?: putJsonArray("at") { add(2); add(2) }
            }) to scene.key?.takeIf { scene.press }
        }
        val runs = scenarios.map { it to null as String? } + scenes
        for ((index, run) in runs.withIndex()) {
            val (steps, sceneFocus) = run
            runComposeTest(fixture) {
                fixture.reset()
                var windowFocused by mutableStateOf(true)
                setContent { WindowFocus(windowFocused) { fixture.Content() } }
                waitForIdle()
                val controls = fixture.states.snapshot().keys.associateWith { k ->
                    val b = onNodeWithTag(k).fetchSemanticsNode()
                    Control(b.boundsInRoot.left / SCALE, b.boundsInRoot.top / SCALE, b.boundsInRoot.width / SCALE,
                        b.boundsInRoot.height / SCALE, b.config.contains(SemanticsProperties.Disabled))
                }
                var pointer: Pair<Int, Int>? = null
                var held = false
                // Keys from key_down steps, for their repeat timing and for the held state the
                // on-screen oracle passes (pointer held || a key held).
                val keyTiming = oracle.HeldKeys()
                val keysDown = mutableSetOf<String>()
                fun scenarioKey(step: JsonObject) = oracle.composeKey(step["name"]!!.jsonPrimitive.content)
                for ((i, step) in steps.withIndex()) {
                    val op = step["op"]!!.jsonPrimitive.content
                    when (op) {
                        // The pointer stays where it was, as on screen.
                        "window" -> windowFocused = windowActive(step)
                        "move", "down", "up", "click" -> {
                            pointer = step["key"]?.jsonPrimitive?.content?.let { controls.getValue(it).centre }
                                ?: step["at"]!!.jsonArray.let { it[0].jsonPrimitive.int to it[1].jsonPrimitive.int }
                            val p = Offset(pointer.first * SCALE, pointer.second * SCALE)
                            onRoot().performMouseInput {
                                moveTo(p)
                                when (op) { "down" -> press(); "up" -> release(); "click" -> { press(); release() } }
                            }
                            held = when (op) { "down" -> true; "up", "click" -> false; else -> held }
                        }
                        "key" -> { val key = scenarioKey(step); onRoot().performKeyInput { pressKey(key) } }
                        "key_down" -> {
                            val key = scenarioKey(step)
                            onRoot().performKeyInput { keyDown(key) }
                            keyTiming.down(step["name"]!!.jsonPrimitive.content, mainClock.currentTime)
                            keysDown += step["name"]!!.jsonPrimitive.content
                        }
                        "key_repeat" -> {
                            val by = keyTiming.repeat(step["name"]!!.jsonPrimitive.content, step["count"]!!.jsonPrimitive.int, mainClock.currentTime)
                            onRoot().performKeyInput { advanceEventTime(by) }
                        }
                        "key_up" -> {
                            val key = scenarioKey(step)
                            onRoot().performKeyInput { keyUp(key) }
                            keyTiming.up(step["name"]!!.jsonPrimitive.content)
                            keysDown -= step["name"]!!.jsonPrimitive.content
                        }
                        else -> error("unknown op $op")
                    }
                    mainClock.advanceTimeBy(keyTiming.pause(500))
                    waitForIdle()
                    // The headless oracle's own focus observation, as the on-screen oracle reads it.
                    val focus = if (index < scenarios.size) focusedTag() else sceneFocus
                    val expected = expectedState(op, pointer, held || keysDown.isNotEmpty(), controls, controls.keys, true, focus)
                    assertEquals(emptyList(), stateMismatches(expected, fixture.states.snapshot()), "run $index step ${i + 1}: $step")
                }
                // The done condition of issue #23: a step that means to hover ok, while the pointer
                // is really outside it, fails the check.
                onRoot().performMouseInput { moveTo(Offset(2 * SCALE, 2 * SCALE)) }
                mainClock.advanceTimeBy(500)
                waitForIdle()
                val wantHover = expectedState("move", controls.getValue("ok").centre, held, controls, controls.keys, false, null)
                assertTrue(stateMismatches(wantHover, fixture.states.snapshot()).any { it.startsWith("ok should be hovered") })
            }
        }
    }
}
