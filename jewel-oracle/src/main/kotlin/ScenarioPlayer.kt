// Plays the steps of a parity scenario on a fixture in a Compose test (#282). The headless oracle
// (runScenario in Main.kt) and the on-screen oracle's paused scene (ring/ClockedScene.kt) both play
// steps here, so a clocked or timed fixture gets the same input at the same times on both.
@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.ScrollWheel
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performMouseInput
import fixtures.Fixture
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.float
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive

/**
 * Plays scenario steps on [fixture] in [test]: [check] the steps, [setContent], [startClock], then
 * [perform] each step. A fixture with a paused clock ([Fixture.pausedClock]) keeps it paused: a
 * clock step moves it by its own ms, and a timed fixture's other steps by two frames (Clock.kt).
 * Any other fixture's step moves the clock on 500 ms, so its animations end before the capture.
 * [wholePointPopups]: see [HeadlessPopups].
 */
class ScenarioPlayer(private val test: SkikoComposeUiTest, private val fixture: Fixture, private val wholePointPopups: Boolean = false) {
    /** The window activation the scenario asks for so far, which the content reads ([WindowFocus]). */
    var windowFocused by mutableStateOf(true)
        private set

    // Keys go to the scene as a desktop window sends them, so Escape closes a popup (#233).
    private val keys = SceneKeys(test)
    private val held = HeldKeys()
    private val spacing = ClickSpacing()
    private var played = 0

    /** Where a timed fixture's clock must be after the steps so far: their sum (Clock.kt). */
    private var due: Long? = null

    /** Fails when [steps] don't fit the fixture: its clock steps, and the keys and buttons they hold. */
    fun check(steps: JsonArray) {
        checkClockSteps(fixture.name, fixture.clocked, steps, fixture.timed)
        checkHeldKeys(steps)
        checkHeldButtons(steps)
    }

    /** The step's button, as Compose's test input names it. */
    private fun mouseButton(step: JsonObject) = when (clickButton(step)) {
        ClickButton.Primary -> androidx.compose.ui.test.MouseButton.Primary
        ClickButton.Secondary -> androidx.compose.ui.test.MouseButton.Secondary
        ClickButton.Middle -> androidx.compose.ui.test.MouseButton.Tertiary
    }

    /** Composes the fixture, as a window shows it, and waits until it is idle. */
    fun setContent() {
        if (fixture.pausedClock) test.mainClock.autoAdvance = false
        test.setContent { HeadlessPopups(fixture.width, fixture.height, wholePointPopups) { keys.Window { WindowFocus(windowFocused) { NoCaretBlink { fixture.Content() } } } } }
        test.waitForIdle()
    }

    /** For a paused clock, draws its first frame (Main.kt startClock); the steps' times count from here. */
    fun startClock() {
        if (!fixture.pausedClock) return
        test.startClock()
        if (fixture.timed) due = test.mainClock.currentTime
    }

    // Pointer steps send their input through the main root, which enters the scene's input
    // handler as scene.sendPointerEvent does: the popup layers get it too (SceneKeys.kt).
    private fun root() = test.mainRoot(fixture.popups)

    private fun point(step: JsonObject): Offset {
        step["key"]?.jsonPrimitive?.content?.let { k ->
            return requireInScene(test.nodeWithKey(k, fixture.derivedKeys, fixture.popups).pointerCentre(), step)
        }
        val a = step["at"]!!.jsonArray
        return Offset(a[0].jsonPrimitive.float * SCALE, a[1].jsonPrimitive.float * SCALE)
    }

    private fun scenarioKey(step: JsonObject) = composeKey(step["name"]!!.jsonPrimitive.content)

    /**
     * Fails unless [p] (px) lies in the scene: Compose's test input refuses a gesture outside it. A
     * native popup can reach past the window's right and bottom edges, where the scene of a fixture
     * with popups has room ([sceneSize]); it cannot go past the left or top edge.
     */
    private fun requireInScene(p: Offset, step: JsonObject): Offset {
        val (w, h) = sceneSize(fixture)
        require(p.x >= 0 && p.y >= 0 && p.x < w * SCALE && p.y < h * SCALE) {
            "${fixture.name}, step $played: ${step["key"] ?: step["at"]} is at (${p.x / SCALE}, ${p.y / SCALE}) dp, outside the headless scene " +
                "(${w} x ${h} dp): a native popup past the window's left or top edge cannot be reached headless"
        }
        return p
    }

    /** Plays [step] and waits until the test is idle, so the next capture shows it. */
    fun perform(step: JsonObject) {
        played++
        val op = step["op"]!!.jsonPrimitive.content
        val scrollsBefore = (fixture as? ScrollProbe)?.scrollPositions().orEmpty()
        // A click waits until CLICK_GAP_MS after the last one, so two click steps never make a
        // double click. Moving the clock on would repeat a held key, so a held key refuses it. A
        // timed fixture's clicks are that far apart already, from each step's start (Clock.kt), so
        // they never wait: the wait would move its clock past the steps' sum.
        if (clicks(op) && due == null) spacing.wait(test.mainClock.currentTime).takeIf { it > 0 }?.let { w ->
            require(held.pause(w) == w) { "${fixture.name}, step $played: a click within ${CLICK_GAP_MS} ms of the last one while a key is held would read as a double click; use a double_click step" }
            test.mainClock.advanceTimeBy(w)
        }
        // A timed fixture's input goes in one frame after the step's start: Compose's mouse input
        // moves the clock that frame itself and then delivers the events, so a window step waits
        // the frame first.
        val d = due
        if (d != null && op == "window") test.mainClock.advanceTimeBy(TIMED_INPUT_MS, ignoreFrameDuration = true)
        when (op) {
            "move" -> { val p = point(step); root().performMouseInput { moveTo(p) } }
            "down" -> { val p = point(step); val b = mouseButton(step); root().performMouseInput { moveTo(p); press(b) } }
            "up" -> { val p = point(step); val b = mouseButton(step); root().performMouseInput { moveTo(p); release(b) } }
            "click" -> {
                val p = point(step)
                val button = mouseButton(step)
                // The step's modifier keys go down before the click and up after it, also when it fails.
                val mods = modifierKeys(stepMods(step))
                if (mods.isNotEmpty()) keys.send { mods.forEach { keyDown(it) } }
                try {
                    root().performMouseInput { moveTo(p); press(button); release(button) }
                } finally {
                    if (mods.isNotEmpty()) keys.send { mods.reversed().forEach { keyUp(it) } }
                }
            }
            // Two primary clicks DOUBLE_CLICK_GAP_MS apart, at one point.
            "double_click" -> {
                val p = point(step)
                root().performMouseInput { moveTo(p); click(p); advanceEventTime(DOUBLE_CLICK_GAP_MS); click(p) }
            }
            "key" -> {
                val key = scenarioKey(step)
                val mods = modifierKeys(stepMods(step))
                keys.send {
                    mods.forEach { keyDown(it) }
                    try { tap(key) } finally { mods.reversed().forEach { keyUp(it) } }
                }
            }
            "key_down" -> {
                val key = scenarioKey(step)
                keys.send { keyDown(key) }
                held.down(step["name"]!!.jsonPrimitive.content, test.mainClock.currentTime)
            }
            // Each repeat is another key down, at the time a keyboard would send it.
            "key_repeat" -> {
                val name = step["name"]!!.jsonPrimitive.content
                val key = scenarioKey(step)
                val times = held.repeats(name, step["count"]!!.jsonPrimitive.int)
                keys.send { times.forEach { repeat(key, it) } }
            }
            "key_up" -> {
                val key = scenarioKey(step)
                keys.send { keyUp(key) }
                held.up(step["name"]!!.jsonPrimitive.content)
            }
            "window" -> windowFocused = windowActive(step)
            // Compose's smooth scroll runs to its end in the wait below.
            "wheel" -> {
                val p = point(step)
                val n = wheelNotches(step)
                root().performMouseInput {
                    moveTo(p)
                    if (n.dy != 0) scroll(n.dy.toFloat(), ScrollWheel.Vertical)
                    if (n.dx != 0) scroll(n.dx.toFloat(), ScrollWheel.Horizontal)
                }
            }
            // Exactly the step's ms, which is whole frames (Clock.kt).
            "clock" -> test.mainClock.advanceTimeBy(clockMs(step), ignoreFrameDuration = true)
            else -> error("unknown op $op")
        }
        if (clicks(op)) spacing.clicked(test.mainClock.currentTime)
        // A clock step moves the clock only by its own ms. A timed fixture's other steps have put
        // their input in one frame after their start, and one more frame shows it.
        when {
            op == "clock" -> {}
            d != null -> {
                check(test.mainClock.currentTime == d + TIMED_INPUT_MS) { "${fixture.name}, step $played ($op): the input went in at ${test.mainClock.currentTime - d} ms into the step, not $TIMED_INPUT_MS ms" }
                test.mainClock.advanceTimeBy(TIMED_STEP_MS - TIMED_INPUT_MS, ignoreFrameDuration = true)
            }
            else -> test.mainClock.advanceTimeBy(held.pause(500))
        }
        test.waitForIdle()
        if (d != null) {
            val now = d + timedStepMs(step)
            check(test.mainClock.currentTime == now) { "${fixture.name}, step $played ($op): the clock is at ${test.mainClock.currentTime} ms, not $now ms; a timed fixture's step must move it by ${timedStepMs(step)} ms only" }
            due = now
        }
        if (op == "wheel") {
            wheelCalibration(scrollsBefore, (fixture as? ScrollProbe)?.scrollPositions().orEmpty(), wheelNotches(step))
                ?.let { error("${fixture.name}, step $played: $it") }
        }
    }
}

/** The keys that hold [m] down in Compose's test input: the left Shift, Control, Meta (⌘) and Alt. */
private fun modifierKeys(m: StepMods): List<androidx.compose.ui.input.key.Key> = buildList {
    if (m.shift) add(androidx.compose.ui.input.key.Key.ShiftLeft)
    if (m.ctrl) add(androidx.compose.ui.input.key.Key.CtrlLeft)
    if (m.meta) add(androidx.compose.ui.input.key.Key.MetaLeft)
    if (m.alt) add(androidx.compose.ui.input.key.Key.AltLeft)
}
