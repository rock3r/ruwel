// Click timing in parity scenarios (#212). A `{"op": "double_click", ...}` step clicks the primary
// button twice, DOUBLE_CLICK_GAP_MS apart, which Jewel's tree reads as a double click (it takes a
// second click on the same row within 500 ms). Two separate `click` or `double_click` steps never
// make one: every runner starts a click at least CLICK_GAP_MS after the previous click ended.
// Main.kt (headless) and ring/OnScreenOracle.kt run the steps; rune-intui/src/tests.rs and
// scenarios/to_rune_script.py use the same numbers.
package oracle

/** Jewel's double-click delay (`platformDoubleClickDelay`) is 500 ms; separate clicks stay further apart. */
const val CLICK_GAP_MS = 600L

/** The pause between the two clicks of a `double_click` step. */
const val DOUBLE_CLICK_GAP_MS = 100L

/** The steps that click. */
fun clicks(op: String) = op == "click" || op == "double_click"

/** When the last click ended, on the runner's clock in milliseconds, and how long the next one waits. */
class ClickSpacing {
    private var last: Long? = null

    /** How long a click starting at [now] must wait: until [CLICK_GAP_MS] after the last one. */
    fun wait(now: Long): Long = last?.let { (it + CLICK_GAP_MS - now).coerceAtLeast(0) } ?: 0

    /** A click ended at [now]. */
    fun clicked(now: Long) { last = now }
}
