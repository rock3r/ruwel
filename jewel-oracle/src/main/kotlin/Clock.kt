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
// 62.5 frames a second, one frame every 16 ms too (rune-intui/src/fixtures/mod.rs), and
// scenarios/to_rune_script.py puts the snap at the same time. The on-screen oracle cannot pause
// Compose's clock, so it skips clocked fixtures, and the comparator takes their goldens from this
// headless run.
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

/**
 * Fails when [steps] don't fit a fixture that is [clocked] or not: a clocked fixture's scenario
 * takes only clock steps, and another fixture's takes none. Each clock step is checked too.
 */
fun checkClockSteps(fixture: String, clocked: Boolean, steps: JsonArray) {
    steps.forEachIndexed { i, el ->
        val step = el.jsonObject
        val op = step["op"]?.jsonPrimitive?.content
        val at = "$fixture, step ${i + 1} ($op)"
        if (clocked) {
            require(op == "clock") { "$at: a clocked fixture's scenario takes only clock steps; any other step moves the clock 500 ms" }
            clockMs(step)
        } else {
            require(op != "clock") { "$at: only a clocked fixture takes clock steps; its runs keep the clock paused" }
        }
    }
}
