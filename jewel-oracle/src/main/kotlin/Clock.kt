// The clock step of parity scenarios (#168): {"op": "clock", "ms": N}. It moves the animation clock
// on by N ms, so a snap shows an animation at a fixed time on every side.
//
// Only a clocked fixture ([Fixture.clocked]) takes clock steps, and its scenarios take nothing else.
// Its runs keep Compose's clock paused (mainClock.autoAdvance = false) and move it one frame first:
// an infinite transition starts on the first frame after its composition, so its play time at a
// capture is the sum of the clock steps before it. Any other step moves the clock 500 ms, which
// would put the animation somewhere else on each side, so a clocked scenario refuses them.
//
// Compose's test clock draws a frame every 16 ms. A step must move it a whole number of frames, so
// the last frame before the capture falls exactly N ms on. Rune's runner draws a clocked fixture at
// 62.5 frames a second, one frame every 16 ms too (rune-intui/parity/src/fixtures/mod.rs), and
// scenarios/to_rune_script.py puts the snap at the same time. The on-screen oracle cannot pause a
// Compose window's clock, so it draws a paused test's scene instead (ring/ClockedScene.kt).
//
// A timed fixture ([Fixture.timed], #282) keeps the clock paused too, for behaviour that waits on
// it, such as a tooltip's show delay. Its scenarios mix clock steps with the steps in [TIMED_OPS],
// and each of those takes two frames ([TIMED_STEP_MS]): its input goes in one frame after the
// step's start ([TIMED_INPUT_MS]), where Compose's mouse input delivers it, after the frame it moves
// the clock by, and the second frame shows what the input changed. So the time of every step is the
// sum of the steps before it, on every side. Steps whose input takes time of its own (a key tap, a
// double click, a wheel's smooth scroll, modifiers around a click) are refused, and so is a click
// within CLICK_GAP_MS of the last one, which would otherwise wait and move the clock on.
package oracle

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

/** One frame of Compose's test clock, in ms. */
const val CLOCK_FRAME_MS = 16L

/** The ms of a clock step: a whole number of frames, 0 or more. */
fun clockMs(step: JsonObject): Long {
    val ms = requireNotNull(step["ms"]?.jsonPrimitive?.longOrNull) { "a clock step needs a whole number of ms in \"ms\"" }
    require(ms >= 0) { "a clock step can't move the clock back: \"ms\" is $ms" }
    require(ms % CLOCK_FRAME_MS == 0L) { "a clock step moves the clock whole frames of $CLOCK_FRAME_MS ms: \"ms\" is $ms" }
    return ms
}

/** When a timed fixture's non-clock step puts its input in, from the step's start: one frame. */
const val TIMED_INPUT_MS = CLOCK_FRAME_MS

/** The clock a timed fixture's non-clock step moves on: the frame before its input, and one that shows it. */
const val TIMED_STEP_MS = 2 * CLOCK_FRAME_MS

/** The steps a timed fixture's scenario takes besides clock steps: none takes time of its own. */
val TIMED_OPS = setOf("move", "down", "up", "click", "window")

/** The ms a step of a timed fixture's scenario moves the clock on: its own for a clock step, else two frames. */
fun timedStepMs(step: JsonObject): Long = if (step["op"]?.jsonPrimitive?.content == "clock") clockMs(step) else TIMED_STEP_MS

/**
 * Fails when [steps] don't fit a fixture that is [clocked], [timed] or neither: a clocked fixture's
 * scenario takes only clock steps, a timed fixture's takes at least one and otherwise only steps in
 * [TIMED_OPS], and another fixture's takes none. Each clock step is checked too.
 */
fun checkClockSteps(fixture: String, clocked: Boolean, steps: JsonArray, timed: Boolean = false) {
    require(!(clocked && timed)) { "$fixture: a fixture is clocked or timed, not both" }
    if (timed) require(steps.any { it.jsonObject["op"]?.jsonPrimitive?.content == "clock" }) {
        "$fixture: a timed fixture's scenario takes at least one clock step, so every runner reads it as timed"
    }
    var now = 0L
    var lastClick: Long? = null
    steps.forEachIndexed { i, el ->
        val step = el.jsonObject
        val op = step["op"]?.jsonPrimitive?.content
        val at = "$fixture, step ${i + 1} ($op)"
        when {
            clocked -> {
                require(op == "clock") { "$at: a clocked fixture's scenario takes only clock steps; any other step moves the clock 500 ms" }
                clockMs(step)
            }
            timed -> {
                if (op != "clock") {
                    require(op in TIMED_OPS) { "$at: a timed fixture's scenario takes clock steps and ${TIMED_OPS.joinToString()} steps only; this one takes time of its own" }
                    if (op in BUTTON_OPS) require(clickButton(step) == ClickButton.Primary) { "$at: a timed fixture's $op is a primary one" }
                    if (op == "click") {
                        require(stepMods(step) == StepMods()) { "$at: a timed fixture's click holds no modifiers" }
                        lastClick?.let { last ->
                            require(now - last >= CLICK_GAP_MS) { "$at: a click ${now - last} ms after the last one; put a clock step between them, so they are $CLICK_GAP_MS ms apart" }
                        }
                        lastClick = now
                    }
                }
                now += timedStepMs(step)
            }
            else -> require(op != "clock") { "$at: only a clocked or timed fixture takes clock steps; its runs keep the clock paused" }
        }
    }
}
