// The wheel step of parity scenarios (#174): {"op": "wheel", "key": K | "at": [x, y], "dy": N, "dx": M}.
// N and M are wheel notches, positive toward the end (down or right), as Compose's scroll delta is.
// One notch scrolls 10 pt: Compose's MacOSCocoaConfig scrolls totalScrollDelta * 10.dp on macOS,
// where the oracle runs. Rune's runner (rune-intui/src/tests.rs) and scenarios/to_rune_script.py
// scroll the same distance.
package oracle

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import kotlin.math.abs

/** How far one wheel notch scrolls, in points. */
const val WHEEL_NOTCH_PT = 10f

/** The notches of a wheel step: across (`dx`) and down (`dy`), 0 when the step leaves one out. */
data class WheelNotches(val dx: Int, val dy: Int)

fun wheelNotches(step: JsonObject): WheelNotches {
    val n = WheelNotches(step["dx"]?.jsonPrimitive?.int ?: 0, step["dy"]?.jsonPrimitive?.int ?: 0)
    require(n.dx != 0 || n.dy != 0) { "a wheel step needs a non-zero \"dx\" or \"dy\"" }
    require(n.dx == 0 || n.dy == 0) { "a wheel step scrolls one axis: give \"dx\" or \"dy\", not both" }
    return n
}

/** A scroll position: the offset and the largest offset, in points. */
data class ScrollAt(val offset: Float, val max: Float)

/**
 * A fixture with scrollable containers. The runners read every container's position before and
 * after a wheel step and check that it scrolled 10 pt a notch ([wheelCalibration]).
 */
interface ScrollProbe {
    /** Each scrollable container's position, by key. */
    fun scrollPositions(): Map<String, ScrollAt>
}

/**
 * Null when every container that a wheel of [n] moved went 10 pt a notch, or to the end it reached
 * first; otherwise what went wrong. A container that did not move is not checked: the pointer may
 * not be over it.
 */
fun wheelCalibration(before: Map<String, ScrollAt>, after: Map<String, ScrollAt>, n: WheelNotches): String? {
    val notches = if (n.dy != 0) n.dy else n.dx
    for ((key, b) in before) {
        val a = after[key] ?: continue
        val moved = a.offset - b.offset
        if (abs(moved) < 0.01f) continue
        val want = (b.offset + notches * WHEEL_NOTCH_PT).coerceIn(0f, b.max) - b.offset
        if (abs(moved - want) > 0.5f) {
            return "the wheel step scrolled $key by $moved pt, not $want pt ($notches notches of $WHEEL_NOTCH_PT pt, " +
                "from ${b.offset} of ${b.max}): one notch does not scroll $WHEEL_NOTCH_PT pt here, so the step " +
                "cannot be compared with Rune's"
        }
    }
    return null
}
