// The state check of the on-screen oracle. Before it captures a `snap` step, the oracle works out
// which tracked controls the step means to leave hovered, pressed and focused, and compares that
// with the state Jewel really reached (fixtures/ControlStates.kt). Any difference is a bad golden.
package ring

import fixtures.ControlState

/**
 * A control from the headless semantics tree: bounds in dp, and whether it is disabled. [popup] is
 * true for a control inside an in-window popup, or the popup itself (#206). [takesPointer] is true
 * for the box of an open focusable popup, which takes the pointer from the whole window.
 */
class Control(val x: Float, val y: Float, val w: Float, val h: Float, val disabled: Boolean, val popup: Boolean = false,
    val takesPointer: Boolean = false,
    /** For a popup's box and the controls in it: the popup's place among the open popups, in the order they opened. */
    val layer: Int = -1) {
    val centre get() = (x + w / 2).toInt() to (y + h / 2).toInt()
    fun contains(p: Pair<Int, Int>) = p.first >= x && p.first < x + w && p.second >= y && p.second < y + h
}

/**
 * The state a step intends. A null [pressed] is not checked; [focus] is checked only when
 * [focusKnown] is true, and then a null [focus] means no tracked control has focus.
 */
class Expected(val hovered: Set<String>, val pressed: Set<String>?, val focusKnown: Boolean, val focus: String?, val windowFocus: String? = null) {
    /** The tracked controls that show focus: the one with the keys, and the one the window keeps. */
    val focused: Set<String> get() = setOfNotNull(focus, windowFocus)
}

/**
 * What a step intends, from its op, the pointer position after it (null before the first pointer
 * event), and whether the pointer button or a key is still held from an earlier `down` or `key_down`.
 *
 * - Hovered: the enabled tracked controls under the pointer. A step at a control's key puts the
 *   pointer on its centre, so that control must be hovered. A step at a point outside every
 *   control leaves none hovered.
 * - Pressed: after a primary `down`, the enabled tracked controls under the pointer; after a
 *   `down` of another [button], none, as Compose's controls take only the primary button (#299,
 *   measured on the buttons fixture's `secondary_press`). After `up` and `click`,
 *   none. After any other step with nothing held, none. While the pointer button or a key from
 *   `key_down` is held ([held] is true), it is not checked: whether Jewel shows a press then (for
 *   example a checkbox while Space is down) is behaviour, not intent.
 * - Focus: [focus] from the headless run of the same step, or a rule for forced-state scenes.
 *   While a popup is open, the window's content keeps its own focus as well: [windowFocus], from
 *   the headless run too (#206). Both must show focus, and no other control.
 *
 * [covers] are the boxes of the popups open after the step (#206). A popup draws over the window's
 * controls, so with the pointer on one, only the popup's controls are under it. A focusable popup
 * ([Control.takesPointer]) takes the pointer outside it too, as Compose's popup layer does: while
 * one is open, no control of the window's content is hovered or pressed, wherever the pointer is.
 */
fun expectedState(
    op: String,
    pointer: Pair<Int, Int>?,
    held: Boolean,
    controls: Map<String, Control>,
    tracked: Set<String>,
    focusKnown: Boolean,
    focus: String?,
    covers: List<Control> = emptyList(),
    windowFocus: String? = null,
    button: oracle.ClickButton = oracle.ClickButton.Primary,
    disabledNow: Set<String> = emptySet(),
): Expected {
    val onPopup = pointer != null && covers.any { it.takesPointer || it.contains(pointer) }
    // A popup over another popup, such as a dialog's menu, hides the controls of the one under it:
    // only the topmost popup under the pointer takes the hover.
    val top = if (pointer == null) null else covers.filter { it.contains(pointer) }.maxOfOrNull { it.layer }
    val under = if (pointer == null) emptySet() else
        tracked.filter { k -> k !in disabledNow && controls[k]?.let { !it.disabled && it.contains(pointer) && (it.popup || !onPopup) &&
            (!it.popup || top == null || it.layer == top) } == true }.toSet()
    val pressed = when (op) {
        "down" -> if (button == oracle.ClickButton.Primary) under else emptySet()
        "up", "click", "double_click" -> emptySet()
        else -> if (held) null else emptySet()
    }
    return Expected(under, pressed, focusKnown, focus?.takeIf { it in tracked }, windowFocus?.takeIf { it in tracked })
}

/**
 * The keys a scenario holds down: added by `key_down`, removed by `key_up`. A `key` tap goes down
 * and up in one step, so it never stays here. While any key is held, [expectedState] gets
 * `held = true` and leaves the press unchecked.
 */
class HeldKeyCodes {
    private val down = mutableSetOf<Int>()
    val any get() = down.isNotEmpty()
    fun down(code: Int) { down += code }
    fun up(code: Int) { down -= code }
}

/** Each way the real [actual] states differ from [expected], one line per control and state. */
fun stateMismatches(expected: Expected, actual: Map<String, ControlState>): List<String> {
    val out = mutableListOf<String>()
    for ((key, s) in actual.toSortedMap()) {
        if (s.hovered != (key in expected.hovered)) out += "$key ${want(key in expected.hovered)} hovered, Jewel has $s"
        expected.pressed?.let { p -> if (s.pressed != (key in p)) out += "$key ${want(key in p)} pressed, Jewel has $s" }
        if (expected.focusKnown && s.focused != (key in expected.focused)) out += "$key ${want(key in expected.focused)} focused, Jewel has $s"
    }
    return out
}

private fun want(on: Boolean) = if (on) "should be" else "should not be"
