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
                fun scenarioKey(step: JsonObject) = when (val n = step["name"]!!.jsonPrimitive.content) {
                    "Tab" -> androidx.compose.ui.input.key.Key.Tab
                    "Space" -> androidx.compose.ui.input.key.Key.Spacebar
                    "Enter" -> androidx.compose.ui.input.key.Key.Enter
                    "Left" -> androidx.compose.ui.input.key.Key.DirectionLeft
                    "Right" -> androidx.compose.ui.input.key.Key.DirectionRight
                    "Up" -> androidx.compose.ui.input.key.Key.DirectionUp
                    "Down" -> androidx.compose.ui.input.key.Key.DirectionDown
                    "Home" -> androidx.compose.ui.input.key.Key.MoveHome
                    "End" -> androidx.compose.ui.input.key.Key.MoveEnd
                    "PageUp" -> androidx.compose.ui.input.key.Key.PageUp
                    "PageDown" -> androidx.compose.ui.input.key.Key.PageDown
                    else -> error("key $n")
                }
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
