// On-screen oracle: for every fixture in fixtures/Registry.kt, plays each shared scenario and each
// forced-state scene in a real Jewel window (Compose's normal GPU path, Metal on macOS) and
// captures every `snap` step from the screen. Input is synthetic AWT events dispatched into the
// window, as Spectre's SyntheticRobotAdapter does, so the user's mouse and keyboard are never
// touched. Element centres come from Jewel's own semantics tree (<jewel out>/<fixture>/normal.tree.json).
// Before each capture it checks that the fixture's tracked controls are hovered, pressed and focused
// as the step intends (StateCheck.kt), and fails with "bad golden" when they are not.
// Captures hold exactly the pixels Skia drew, with no colour conversion (ScreenCapture.kt). A first
// window checks this: it draws known colours and fails with "bad capture" unless it reads them back.
// The oracle runs in one of two focus modes (FocusMode.kt, issue #97), chosen by the system property
// `oracle.focus`:
// - "none" (the default) takes no OS focus. The oracle is an accessory app, its windows cannot take
//   the focus, and a `{"op": "window"}` step changes only the activation that Compose sees
//   (LocalWindowInfo, as in the headless oracle). NoFocusGuard fails the run with "bad golden" if
//   the oracle became active or the frontmost app anyway.
// - "real" changes the real OS focus. A window step makes the oracle window inactive (a separate
//   helper app, FocusHelper.kt, takes the focus) or active again (WindowFocusDriver). Every scenario
//   first activates the oracle window, which brings this process to the front, and each snap checks
//   the activation again. The oracle asks macOS to activate it, so it takes the front back even when
//   a person switched to another app meanwhile (issue #88).
// Usage: onScreenOracle <out> <scenarios> <jewel out>. Writes <out>/<fixture>/<snap>.png.
// The system property `oracle.only` (`-PoracleOnly=a,b`, from tools/golden_cache.py) limits the run
// to those fixtures. The provenance record then lists only them, so nothing takes the capture for a
// full one.
package ring

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.WindowPosition
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import java.awt.Component
import java.awt.event.InputEvent
import java.awt.event.KeyEvent
import java.awt.event.MouseEvent
import java.io.File
import javax.imageio.ImageIO
import javax.swing.SwingUtilities
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.*
import fixtures.FIXTURES
import fixtures.Fixture
import oracle.scenarioFiles
import oracle.requireCurrentHeadlessRun
import oracle.writeProvenance

/** The AWT key code and character of a scenario step's key ([oracle.awtKey]). */
/** A step's key, with the character a letter types with the step's modifier keys (`letterChar`). */
private fun awtKey(step: kotlinx.serialization.json.JsonObject): Pair<Int, Char> =
    oracle.awtKey(step["name"]!!.jsonPrimitive.content, oracle.stepMods(step))

/**
 * A native popup window that pointer events can reach (#388): its content [root], at ([x], [y]) pt
 * from the main window's content.
 */
internal class PopupTarget(val root: java.awt.Container, val x: Int, val y: Int)

/**
 * The synthetic input of one window. Pointer positions are in pt from [root], the main window's
 * content. A position inside one of the open native popups ([popups], topmost last) goes to that
 * popup's window, as the window server sends a real pointer event to the window under it. Keys go
 * to the main window, which holds the focus while a popup is open: Jewel's native popup takes no
 * focus, and JDialogRenderer passes the main window's keys to the popup's key handlers.
 */
internal class Synthetic(private val root: java.awt.Container, private val popups: () -> List<PopupTarget> = { emptyList() }) : PrimaryMouse {
    var x = 0; var y = 0
    /** Where the pointer is after the last pointer event, or null before the first one. */
    var pointer: Pair<Int, Int>? = null; private set
    val held get() = grab != null
    /** Whether a key from a `key_down` is still down (no `key_up` yet). */
    val keyHeld get() = keysDown.any
    private val keysDown = HeldKeyCodes()
    private var grab: Hit? = null
    private var pressAt: Pair<Int, Int>? = null
    /** The down mask of the button a `down` holds, which every drag until its release carries. */
    private var buttonMask = InputEvent.BUTTON1_DOWN_MASK
    /** The component under a point, and the window content it is in, at ([dx], [dy]) pt from [root]. */
    private class Hit(val c: Component, val base: java.awt.Container, val dx: Int, val dy: Int)
    private fun target(px: Int, py: Int): Hit {
        for (t in popups().asReversed()) {
            val (lx, ly) = px - t.x to py - t.y
            if (lx >= 0 && ly >= 0 && lx < t.root.width && ly < t.root.height)
                return Hit(SwingUtilities.getDeepestComponentAt(t.root, lx, ly) ?: t.root, t.root, t.x, t.y)
        }
        return Hit(SwingUtilities.getDeepestComponentAt(root, px, py) ?: root, root, 0, 0)
    }
    private fun send(h: Hit, id: Int, px: Int, py: Int, mods: Int, button: Int, clicks: Int = 0) {
        val p = SwingUtilities.convertPoint(h.base, px - h.dx, py - h.dy, h.c)
        h.c.dispatchEvent(MouseEvent(h.c, id, System.currentTimeMillis(), mods or heldMask, p.x, p.y, clicks, false, button))
    }

    /** The modifier flags of the keys [holdMods] holds down, which every event carries meanwhile. */
    private var heldMask = 0

    /** The AWT key codes and flags of [m]'s modifiers, in the order they go down. */
    private fun modifierKeys(m: oracle.StepMods): List<Pair<Int, Int>> = buildList {
        if (m.shift) add(KeyEvent.VK_SHIFT to InputEvent.SHIFT_DOWN_MASK)
        if (m.ctrl) add(KeyEvent.VK_CONTROL to InputEvent.CTRL_DOWN_MASK)
        if (m.meta) add(KeyEvent.VK_META to InputEvent.META_DOWN_MASK)
        if (m.alt) add(KeyEvent.VK_ALT to InputEvent.ALT_DOWN_MASK)
    }

    /** [m]'s modifier keys go down, each as a real key press, and later events carry their flags. */
    private fun holdModsNow(m: oracle.StepMods) {
        for ((code, mask) in modifierKeys(m)) {
            heldMask = heldMask or mask
            val (kfm, c, t) = keyContext()
            kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_PRESSED, t, heldMask, code, KeyEvent.CHAR_UNDEFINED, KeyEvent.KEY_LOCATION_LEFT))
        }
    }

    /** [m]'s modifier keys come up, in the reverse order, each as a real key release. */
    private fun releaseModsNow(m: oracle.StepMods) {
        for ((code, mask) in modifierKeys(m).reversed()) {
            heldMask = heldMask and mask.inv()
            val (kfm, c, t) = keyContext()
            kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_RELEASED, t, heldMask, code, KeyEvent.CHAR_UNDEFINED, KeyEvent.KEY_LOCATION_LEFT))
        }
    }
    private fun moveNow(px: Int, py: Int) {
        val moved = pointer != (px to py)
        x = px; y = py; pointer = px to py
        val g = grab
        // A held button drags only when the pointer moves: a real mouse sends no MOUSE_DRAGGED for a
        // pointer that stays put. Compose passes a drag that does not move on as an event of type
        // Unknown, and when a press outside a popup has closed the popup before it, that event
        // reaches the control under the pointer as a press, so the release clicks it (#233).
        if (g != null) { if (moved) send(g, MouseEvent.MOUSE_DRAGGED, px, py, buttonMask, MouseEvent.NOBUTTON) }
        else {
            val h = target(px, py)
            crossWindows(h, px, py)
            send(h, MouseEvent.MOUSE_MOVED, px, py, 0, MouseEvent.NOBUTTON)
        }
    }
    /** The window content that the last pointer event without a held button went to, and its component. */
    private var lastHover: Hit? = null
    /**
     * Posts, through AWT's event queue, the MOUSE_EXITED a real pointer sends when it leaves the
     * component under the synthetic pointer, and returns once AWT has handled it. [RealPointerFilter]
     * must drop it (#619): the oracle checks that, and its state check and capture then show that the
     * control keeps its hover and an open popup stays open. Returns whether there was a component.
     */
    suspend fun postRealExit(post: (MouseEvent) -> Unit): Boolean {
        val h = onOwnEdtEvent { lastHover } ?: return false
        post(MouseEvent(h.c, MouseEvent.MOUSE_EXITED, System.currentTimeMillis(), 0, -1, -1, 0, false, MouseEvent.NOBUTTON))
        onOwnEdtEvent { }
        return true
    }
    /**
     * When the pointer moves from one window to another, such as from the main window into a native
     * popup (#388), the window it leaves gets MOUSE_EXITED and the window it enters MOUSE_ENTERED, as
     * AWT sends them for a real pointer. Without them the control under the pointer in the main window
     * would stay hovered while the pointer is over a popup. A window that has closed gets nothing.
     */
    private fun crossWindows(h: Hit, px: Int, py: Int) {
        val last = lastHover
        lastHover = h
        if (last == null || last.base === h.base) return
        if (last.base === root || popups().any { it.root === last.base }) send(last, MouseEvent.MOUSE_EXITED, px, py, 0, MouseEvent.NOBUTTON)
        send(h, MouseEvent.MOUSE_ENTERED, px, py, 0, MouseEvent.NOBUTTON)
    }
    /** [count] is AWT's click count: 2 for the second click of a double click. */
    private fun downNow(px: Int, py: Int, count: Int, button: oracle.ClickButton = oracle.ClickButton.Primary) {
        moveNow(px, py)
        val c = target(px, py); grab = c; pressAt = px to py
        val (mask, awt) = awtButton(button)
        buttonMask = mask
        send(c, MouseEvent.MOUSE_PRESSED, px, py, mask, awt, count)
    }
    private fun upNow(px: Int, py: Int, count: Int, button: oracle.ClickButton = oracle.ClickButton.Primary) {
        moveNow(px, py)
        val c = grab ?: target(px, py)
        val awt = awtButton(button).second
        send(c, MouseEvent.MOUSE_RELEASED, px, py, 0, awt, count)
        if (pressAt == (px to py)) send(c, MouseEvent.MOUSE_CLICKED, px, py, 0, awt, count)
        grab = null; pressAt = null; buttonMask = InputEvent.BUTTON1_DOWN_MASK
    }
    /** AWT's down mask and button number for a scenario's button: the secondary one is AWT's BUTTON3. */
    private fun awtButton(button: oracle.ClickButton) = when (button) {
        oracle.ClickButton.Primary -> InputEvent.BUTTON1_DOWN_MASK to MouseEvent.BUTTON1
        oracle.ClickButton.Secondary -> InputEvent.BUTTON3_DOWN_MASK to MouseEvent.BUTTON3
        oracle.ClickButton.Middle -> InputEvent.BUTTON2_DOWN_MASK to MouseEvent.BUTTON2
    }
    /** A click of the middle button (AWT's BUTTON2, Compose's tertiary button) where the pointer rests. */
    private fun middleClickNow(px: Int, py: Int) {
        moveNow(px, py)
        val c = target(px, py)
        send(c, MouseEvent.MOUSE_PRESSED, px, py, InputEvent.BUTTON2_DOWN_MASK, MouseEvent.BUTTON2, 1)
        send(c, MouseEvent.MOUSE_RELEASED, px, py, 0, MouseEvent.BUTTON2, 1)
        send(c, MouseEvent.MOUSE_CLICKED, px, py, 0, MouseEvent.BUTTON2, 1)
    }
    /**
     * The component that takes key events when AWT has no focus owner: the first one with a key
     * listener, from the component under the pointer up to the window. That is Compose's content
     * component, which also holds the AWT focus when the window is active. With no OS focus
     * (FocusMode.NONE) AWT never has a focus owner, but Compose still has its own focus.
     */
    private fun keyTarget(): Component {
        val under = SwingUtilities.getDeepestComponentAt(root, x, y) ?: root
        var c: Component? = under
        while (c != null) { if (c.keyListeners.isNotEmpty()) return c; c = c.parent }
        return under
    }
    private fun keyNow(code: Int, ch: Char) { keyDownNow(code, ch); keyUpNow(code, ch) }

    /**
     * A wheel of [n] notches at (px, py): an AWT mouse wheel event of line units, as a notched
     * mouse sends, dispatched to the component under the pointer like the other synthetic events,
     * so it never reaches another app. Compose reads a wheel event with Shift as horizontal; here
     * Shift is only the event's modifier flag, and no key goes anywhere. A wheel while a button is
     * held says so, as AWT's does on macOS: Compose reads the buttons from each event, so without it
     * the wheel would release the button and end a drag.
     */
    private fun wheelNow(px: Int, py: Int, n: oracle.WheelNotches) {
        moveNow(px, py)
        val h = target(px, py)
        val c = h.c
        val p = SwingUtilities.convertPoint(h.base, px - h.dx, py - h.dy, c)
        val (mods, notches) = if (n.dy != 0) 0 to n.dy else InputEvent.SHIFT_DOWN_MASK to n.dx
        val held = if (grab != null) buttonMask else 0
        c.dispatchEvent(java.awt.event.MouseWheelEvent(c, MouseEvent.MOUSE_WHEEL, System.currentTimeMillis(), mods or held, p.x, p.y,
            px, py, 0, false, java.awt.event.MouseWheelEvent.WHEEL_UNIT_SCROLL, 1, notches, notches.toDouble()))
    }

    /** The key goes down: a press, and the character it types. AWT sends both again for each repeat. */
    private fun keyDownNow(code: Int, ch: Char) {
        keysDown.down(code)
        // As Spectre's SyntheticRobotAdapter: redispatch through the focus manager so a key reaches
        // the component even when AWT has no focus owner (dispatchEvent can redirect or drop it).
        val (kfm, c, t) = keyContext()
        kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_PRESSED, t, heldMask, code, ch))
        if (ch != KeyEvent.CHAR_UNDEFINED) kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_TYPED, t, heldMask, KeyEvent.VK_UNDEFINED, ch))
    }

    private fun keyUpNow(code: Int, ch: Char) {
        keysDown.up(code)
        val (kfm, c, t) = keyContext()
        kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_RELEASED, t, heldMask, code, ch))
    }

    private fun keyContext(): Triple<java.awt.KeyboardFocusManager, Component, Long> {
        val kfm = java.awt.KeyboardFocusManager.getCurrentKeyboardFocusManager()
        return Triple(kfm, kfm.focusOwner ?: keyTarget(), System.currentTimeMillis())
    }

    // Each step's events go out as one AWT event of their own, never inside the Compose flush that
    // runs the step loop (OwnEdtEvent.kt, #192).
    suspend fun holdMods(m: oracle.StepMods) = onOwnEdtEvent { holdModsNow(m) }
    suspend fun releaseMods(m: oracle.StepMods) = onOwnEdtEvent { releaseModsNow(m) }
    suspend fun move(px: Int, py: Int) = onOwnEdtEvent { moveNow(px, py) }
    override suspend fun down(px: Int, py: Int, count: Int) = onOwnEdtEvent { downNow(px, py, count) }
    override suspend fun up(px: Int, py: Int, count: Int) = onOwnEdtEvent { upNow(px, py, count) }
    /** A press of [button] that goes down or comes up, for a down or up step with a "button". */
    suspend fun buttonDown(px: Int, py: Int, button: oracle.ClickButton) = onOwnEdtEvent { downNow(px, py, 1, button) }
    suspend fun buttonUp(px: Int, py: Int, button: oracle.ClickButton) = onOwnEdtEvent { upNow(px, py, 1, button) }
    suspend fun middleClick(px: Int, py: Int) = onOwnEdtEvent { middleClickNow(px, py) }
    suspend fun key(code: Int, ch: Char) = onOwnEdtEvent { keyNow(code, ch) }
    suspend fun wheel(px: Int, py: Int, n: oracle.WheelNotches) = onOwnEdtEvent { wheelNow(px, py, n) }
    suspend fun keyDown(code: Int, ch: Char) = onOwnEdtEvent { keyDownNow(code, ch) }
    suspend fun keyUp(code: Int, ch: Char) = onOwnEdtEvent { keyUpNow(code, ch) }

}

/**
 * Makes the oracle window inactive and active again, for `{"op": "window"}` steps, as a person
 * switching to another app and back does. A separate helper app (FocusHelper.kt) takes the focus,
 * then the oracle brings itself to the front again. AWT reports both to the oracle window's content
 * as temporary focus changes, so Compose keeps its focus owner. A window of this process could not
 * do it: AWT reports a focus move between windows of one app as permanent, and Compose then clears
 * its focus. Each change waits until AWT reports it, and exits with "bad golden" when it does not
 * happen. Only FocusMode.REAL uses it: it takes the OS focus from the person at the desktop.
 */
internal class WindowFocusDriver(
    private val window: java.awt.Window,
    /** Reports a change that did not happen. The oracle exits with "bad golden"; a test throws. */
    private val fail: (String) -> Nothing = { System.err.println("bad golden $it"); kotlin.system.exitProcess(2) },
) {
    private var helper: Process? = null
    private val hook = Thread { helper?.destroyForcibly() }.also { Runtime.getRuntime().addShutdownHook(it) }

    /**
     * Brings the oracle app to the front: before every scenario, for a step that
     * activates it again, and before a snap that needs it active. No component asks for the focus.
     * AWT gives it to the window's last focus owner, as when a person switches to the app.
     * (`window.requestFocus()` would move the AWT focus from Compose's canvas to the frame. That is a
     * permanent focus loss, and Compose then clears its focus.)
     */
    suspend fun activate(what: String) {
        stopHelper()
        // `toFront` alone works only when macOS gives the front back to this app after the helper
        // quits. macOS does that only if this app was active before the helper. When a person
        // switched to another app meanwhile, that app stays in front (issue #88). So the oracle
        // asks macOS to activate it (Desktop.requestForeground, which calls NSApplication's
        // activateIgnoringOtherApps). It tries a few times, because another app can take the front
        // back at the same moment.
        repeat(ACTIVATION_ATTEMPTS) { attempt ->
            if (window.isFocused) return settle()
            if (attempt > 0) println("$what: the oracle window is not active yet; activation attempt ${attempt + 1}")
            foreground?.requestForeground(true)
            window.toFront()
            repeat(20) { if (window.isFocused) return settle(); delay(50) }
        }
        fail("$what: the oracle window did not become active after $ACTIVATION_ATTEMPTS attempts")
    }

    /** AWT delivers the focus events after the window state changes. Compose must see them before the next input. */
    private suspend fun settle() = delay(300)

    /** Starts the helper app beside the oracle window and waits until it has the focus. */
    suspend fun deactivate(what: String) {
        stopHelper()
        // Beside the oracle window, not over it; the capture reads the oracle window alone anyway.
        val p = window.locationOnScreen
        val screen = java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().maximumWindowBounds
        val x = if (p.x - 60 >= screen.x) p.x - 60 else p.x + window.width + 12
        val java = ProcessHandle.current().info().command().orElse("java")
        val process = withContext(Dispatchers.IO) {
            ProcessBuilder(java, "-cp", System.getProperty("java.class.path"), "ring.FocusHelperKt", "$x", "${p.y}")
                .redirectError(ProcessBuilder.Redirect.INHERIT).start()
        }
        helper = process
        val line = withContext(Dispatchers.IO) { process.inputStream.bufferedReader().readLine() }
        if (line != "focused") fail("$what: the helper app did not take the focus ($line)")
        await(what, "the oracle window kept the focus") { !window.isFocused }
    }

    fun dispose() { stopHelper(); runCatching { Runtime.getRuntime().removeShutdownHook(hook) } }

    private fun stopHelper() {
        helper?.let { h -> runCatching { h.outputStream.close() }; if (!h.waitFor(2, java.util.concurrent.TimeUnit.SECONDS)) h.destroyForcibly() }
        helper = null
    }

    private companion object {
        const val ACTIVATION_ATTEMPTS = 5
        /** The desktop API that activates this app, or null where the platform has none. */
        val foreground: java.awt.Desktop? = java.awt.Desktop.isDesktopSupported().takeIf { it }
            ?.let { java.awt.Desktop.getDesktop() }
            ?.takeIf { it.isSupported(java.awt.Desktop.Action.APP_REQUEST_FOREGROUND) }
    }

    private suspend fun await(what: String, failure: String, done: () -> Boolean) {
        repeat(60) { if (done()) return; delay(50) }
        fail("$what: $failure")
    }
}

internal fun controls(tree: JsonObject, into: MutableMap<String, Control> = mutableMapOf(), popup: Boolean = false, layer: Int = -1): Map<String, Control> {
    tree["key"]?.jsonPrimitive?.contentOrNull?.let { k ->
        val b = tree["bounds"]!!.jsonArray.map { it.jsonPrimitive.float }
        into[k] = Control(b[0], b[1], b[2], b[3], tree["disabled"]?.jsonPrimitive?.boolean == true, popup, layer = layer)
    }
    tree["children"]?.jsonArray?.forEach { controls(it.jsonObject, into, popup, layer) }
    return into
}

/**
 * The popups after one step, from the headless run's `steps_<scenario>.popups.json` (#206): the
 * controls inside the open popups, each popup's box, and the focus the window's content keeps.
 */
internal class OpenPopups(val controls: Map<String, Control>, val boxes: List<Control>, val windowFocus: String?, val keys: List<String> = emptyList()) {
    /** Each open popup's key with its box. */
    val named: List<Pair<String, Control>> get() = keys.zip(boxes)
}

/**
 * The rectangle of the native window that holds the popup [node] of a headless tree: the union of
 * the popup's node and its direct children. The node that Compose's `Popup` marks can be smaller
 * than the content it lays out: Jewel's Got It balloon reports only its text there, while its
 * content, with the balloon's padding and arrow, is the size of the native window (measured on
 * screen, #388). Deeper nodes are left out, as a scrolled list's items can lie outside the popup.
 */
internal fun popupWindowBounds(node: JsonObject): List<Float> {
    fun b(n: JsonObject) = n["bounds"]!!.jsonArray.map { it.jsonPrimitive.float }
    val all = listOf(b(node)) + node["children"]?.jsonArray.orEmpty().map { b(it.jsonObject) }
    val l = all.minOf { it[0] }; val t = all.minOf { it[1] }
    val r = all.maxOf { it[0] + it[2] }; val btm = all.maxOf { it[1] + it[3] }
    return listOf(l, t, r - l, btm - t)
}

internal fun openPopups(step: JsonObject, specs: List<oracle.PopupSpec>): OpenPopups {
    val nodes = step["open"]!!.jsonArray.map { it.jsonObject }
    val into = mutableMapOf<String, Control>()
    // The headless run lists the open popups in the order they opened, so a later one is on top.
    nodes.forEachIndexed { i, n -> controls(n, into, popup = true, layer = i) }
    return OpenPopups(into, nodes.mapIndexed { i, n ->
        val key = n["key"]!!.jsonPrimitive.content
        val spec = specs.firstOrNull { it.key == key } ?: error("popup $key is open, but the fixture does not declare it")
        // A native popup (#388) is a window of its own, which grabs no pointer: the main window's
        // controls take the pointer outside it, also while a focusable popup is open.
        popupWindowBounds(n).let { b ->
            Control(b[0], b[1], b[2], b[3], false, popup = true, takesPointer = spec.focusable && !oracle.nativePopupsOn(), layer = i)
        }
    }, step["window_focused"]?.jsonPrimitive?.contentOrNull, nodes.map { it["key"]!!.jsonPrimitive.content })
}

/**
 * The renderer of a window: Compose's render API, plus Skiko's description of the GPU and backend
 * when the window's Skia layer offers one (`getRenderInfo`, read reflectively: it is not public API).
 */
private fun rendererOf(window: androidx.compose.ui.awt.ComposeWindow): JsonObject {
    fun find(c: Component): String? {
        c.javaClass.methods.firstOrNull { it.name == "getRenderInfo" && it.parameterCount == 0 }
            ?.let { m -> runCatching { m.invoke(c)?.toString() }.getOrNull()?.let { return it } }
        return (c as? java.awt.Container)?.components?.firstNotNullOfOrNull(::find)
    }
    return buildJsonObject {
        put("api", window.renderApi.toString())
        put("info", find(window)?.lines()?.filter { it.isNotBlank() }?.joinToString("; ") { it.trim() })
    }
}

/**
 * Interference mode, for testing that the oracle takes the front back (issue #88). It is off unless
 * the system property `oracle.interfere` is `true` (`./run_parity.sh --interfere`). Then intruder
 * apps (Intruder.kt) come to the front at random times, and right before and after each snap of a
 * scenario with a `window` step, as a person switching apps would. The goldens must not change.
 */
private object Interference {
    private val enabled = System.getProperty("oracle.interfere") == "true"
    private val intruders by lazy { Intruders() }
    @Volatile private var running = false

    /** Top centre of the screen: away from the oracle window, which opens near a corner. */
    private fun spot(): Pair<Int, Int> {
        val screen = java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().maximumWindowBounds
        return screen.centerX.toInt() - 20 to screen.y + 40
    }

    /** Starts intruders every 2 to 6 s, each living 1.5, 3 or 6 s. */
    fun startRandom() {
        if (!enabled) return
        running = true
        println("interference: on")
        kotlin.concurrent.thread(isDaemon = true, name = "interference") {
            while (running) {
                Thread.sleep((2000L..6000L).random())
                if (!running) break
                val (x, y) = spot()
                intruders.start(x, y, listOf(1500L, 3000L, 6000L).random(), waitForFront = false)
            }
        }
    }

    /** Starts an intruder and waits until it has the front. */
    suspend fun intrude(what: String) {
        if (!enabled) return
        val (x, y) = spot()
        val front = withContext(Dispatchers.IO) { intruders.start(x, y, 3000, waitForFront = true) }
        println("interference $what: ${if (front) "an intruder took the front" else "the intruder did not get the front"}")
    }

    fun stop() { if (enabled) { running = false; intruders.dispose() } }
}

/** How many times a snap is captured when the window activation changes during the capture. */
private const val SNAP_ATTEMPTS = 3

/** How the goldens are captured, for the provenance record. */
private const val CAPTURE = "CGWindowListCreateImage of the oracle window only, Metal layer tagged with the screen's colour space, no colour conversion"

/**
 * Tags [window]'s Metal layer with its screen's colour space and has Skia draw a new frame, because
 * the window server applies the colour space only to frames presented after it is set. Returns the
 * colour space's ICC profile.
 */
private suspend fun useScreenColourSpace(window: androidx.compose.ui.awt.ComposeWindow): ByteArray {
    val icc = ScreenCapture.useScreenColourSpace(window.windowHandle)
    fun layers(c: Component): List<org.jetbrains.skiko.SkiaLayer> =
        listOfNotNull(c as? org.jetbrains.skiko.SkiaLayer) + ((c as? java.awt.Container)?.components?.flatMap(::layers) ?: emptyList())
    val found = layers(window)
    check(found.isNotEmpty()) { "the window has no SkiaLayer to redraw" }
    found.forEach { it.needRedraw() }
    delay(300)
    return icc
}

/**
 * Captures [w] x [h] points of [window]'s content. A window that macOS does not composite, for
 * example while the person shows another desktop (Space), captures as transparent: the capture is
 * tried again (see [ScreenCapture.retryTransparent]), then the run exits with [what].
 */
private suspend fun captureOnScreen(window: androidx.compose.ui.awt.ComposeWindow, w: Int, h: Int, what: String): ScreenCapture.Capture =
    ScreenCapture.retryTransparent(
        capture = { val p = window.contentPane.locationOnScreen; ScreenCapture.capture(ScreenCapture.windowNumber(window.windowHandle), p.x, p.y, w, h) },
        giveUp = { e, seconds ->
            System.err.println("$what: the window still captures as transparent after $seconds s (${e.message}); it is not on screen, for example because another desktop is shown")
            kotlin.system.exitProcess(2)
        })

/**
 * Captures [w] x [h] points of [window]'s content, which [useScreenColourSpace][ScreenCapture.useScreenColourSpace]
 * tagged with [icc], and exits with [what] when the capture is in another colour space.
 */
private suspend fun captureExact(window: androidx.compose.ui.awt.ComposeWindow, w: Int, h: Int, icc: ByteArray, what: String) =
    withContext(Dispatchers.IO) {
        val c = captureOnScreen(window, w, h, what)
        if (c.icc == null || !c.icc.contentEquals(icc)) {
            System.err.println("$what: the capture is not in the colour space of the window's screen, so its pixels were converted")
            kotlin.system.exitProcess(2)
        }
        c.image
    }

/** How often, and for how long at most, [captureSettled] captures while it waits for the window to stop changing. */
private const val SETTLE_INTERVAL_MS = 100L
private const val SETTLE_TIMEOUT_MS = 3000L

/**
 * Whether the on-screen oracle plays the scenario [sc]: it has a frame to capture, and it doesn't say `"screen": false`.
 * A scenario says so when where it ends depends on the time of each frame, which only the headless oracle's clock fixes.
 * The comparator then takes its frames from the headless run.
 */
internal fun playsOnScreen(sc: JsonObject): Boolean =
    sc["screen"]?.jsonPrimitive?.boolean != false && sc["steps"]!!.jsonArray.any { it.jsonObject.containsKey("snap") }

/**
 * How long a step of kind [op] waits before its checks and its capture. An overlay scrollbar shows
 * while the content scrolls and stays for 700 ms after, then it fades out. After 500 ms the two
 * equal captures of [captureSettled] came before the fade in one run and after it in another. A wheel
 * step with a [snap] waits less, so both come while the scrollbar still shows, as in the headless
 * run's frame. Without a snap it waits until its scrollbar is gone, so that it is not in the next step's.
 */
internal fun waitAfter(op: String, snap: Boolean): Long = if (op != "wheel") 500 else if (snap) 200 else 1200

/**
 * Captures the window once it has stopped changing: two captures [SETTLE_INTERVAL_MS] apart must
 * match pixel for pixel. Jewel animates some changes after the step's fixed wait, for example the
 * tab strip's scrollbar, which fades out 700 ms after a scroll. A golden taken during such an
 * animation differs from run to run. If the window keeps changing for [SETTLE_TIMEOUT_MS], this
 * returns the last capture, and the golden stability check in capture_goldens.sh reports it.
 *
 * Before each wait, Skia must draw a new frame of the window ([redraw]). A screen capture does not
 * draw one, and some changes wait for the next frame: speed search writes its matches from the
 * window's frame dispatcher, so the highlight of the last typed letter could stay off screen while
 * nothing else in the window changed. Two captures of that stale frame matched, and the golden
 * showed the highlight one letter behind in one run but not in the other.
 */
private suspend fun captureSettled(window: androidx.compose.ui.awt.ComposeWindow, w: Int, h: Int, icc: ByteArray, what: String): java.awt.image.BufferedImage {
    val (img, settled) = settle({ captureExact(window, w, h, icc, what) }, kick = { redraw(window) })
    if (!settled) println("$what: the window was still changing after $SETTLE_TIMEOUT_MS ms")
    return img
}

/**
 * Tags the Metal layer of the native popup [dialog] with its screen's colour space (#388), as
 * [useScreenColourSpace] does for the window, and has Skia draw a new frame. The popup must be on
 * the window's screen: its colour space must be [icc], or its frames would not be comparable.
 */
private suspend fun tagPopup(dialog: java.awt.Window, icc: ByteArray, what: String) {
    val popupIcc = runCatching { ScreenCapture.useScreenColourSpace(nsWindowOf(dialog)) }.getOrElse {
        System.err.println("$what: a native popup's pixels can't be read without colour conversion: ${it.message}")
        kotlin.system.exitProcess(2)
    }
    if (!popupIcc.contentEquals(icc)) {
        System.err.println("$what: a native popup is on another screen than the window, with another colour space")
        kotlin.system.exitProcess(2)
    }
    redraw(dialog)
    delay(300)
}

/**
 * Captures each open native popup of [window] as a frame of its own, `<snap>.popup.<key>.png` in
 * [out], once it has stopped changing (#388). Each popup is named by the headless run's popup that
 * lies at the same place ([expected], [namePopups]); a popup that lies elsewhere, or a popup of the
 * headless run that is not on screen, is a bad golden. Its corners are transparent, so the frame
 * keeps the alpha channel. Returns each popup's key, rectangle and frame file.
 */
private suspend fun capturePopups(window: androidx.compose.ui.awt.ComposeWindow, expected: List<Pair<String, Control>>, icc: ByteArray,
    tagged: MutableSet<java.awt.Window>, out: File, snap: String): List<Triple<String, List<Float>, String?>> {
    val dialogs = popupWindows(window)
    for (d in dialogs.filter { tagged.add(it) }) tagPopup(d, icc, "bad golden $snap")
    val rects = dialogs.map { popupRect(window, it) }
    val names = namePopups(rects, expected).getOrElse {
        System.err.println("bad golden $snap: the native popups are not where the headless run placed them: ${it.message}")
        kotlin.system.exitProcess(2)
    }
    return dialogs.indices.map { k ->
        val (d, r, key) = Triple(dialogs[k], rects[k], names[k])
        val what = "bad golden $snap, popup $key"
        val grab: suspend () -> java.awt.image.BufferedImage = {
            withContext(Dispatchers.IO) {
                val c = ScreenCapture.retryTransparent(
                    capture = { val p = d.popupContent.locationOnScreen; ScreenCapture.capture(ScreenCapture.windowNumber(nsWindowOf(d)), p.x, p.y, r.w, r.h, translucent = true) },
                    giveUp = { e, seconds -> System.err.println("$what: the popup still captures as transparent after $seconds s (${e.message})"); kotlin.system.exitProcess(2) })
                if (c.icc == null || !c.icc.contentEquals(icc)) {
                    System.err.println("$what: the capture is not in the colour space of the window's screen, so its pixels were converted")
                    kotlin.system.exitProcess(2)
                }
                c.image
            }
        }
        // A native popup's window can keep showing an older frame after the step changed what the
        // popup draws, for example the focus after Tab (#703). That frame does not change, so the
        // settle check alone accepts it, and the two golden captures differ. Skia draws the popup
        // again before the capture, and the log says when the frame on screen was an older one.
        val before = grab()
        redraw(d)
        delay(300)
        val (img, settled) = settle(grab)
        if (!samePixels(before, img)) println("snap $snap popup $key: the popup showed an older frame until it was drawn again")
        if (!settled) println("$what: the popup was still changing after $SETTLE_TIMEOUT_MS ms")
        if (img.width != r.w * 2 || img.height != r.h * 2) {
            System.err.println("$what: ${img.width}x${img.height}, want ${r.w * 2}x${r.h * 2}")
            kotlin.system.exitProcess(2)
        }
        val file = "$snap.popup.$key.png"
        ImageIO.write(img, "png", File(out, file))
        println("snap $snap popup $key at ${r.json()} ${img.width}x${img.height}")
        Triple(key, r.bounds, file)
    }
}

/**
 * The wait of [captureSettled], without the screen: calls [capture] every [interval] ms until two
 * captures in a row match, for at most [timeout] ms. Calls [kick] before each wait, so that the
 * next capture shows a newly drawn frame. Returns the last capture and whether it settled.
 */
internal suspend fun settle(
    capture: suspend () -> java.awt.image.BufferedImage,
    kick: suspend () -> Unit = {},
    interval: Long = SETTLE_INTERVAL_MS,
    timeout: Long = SETTLE_TIMEOUT_MS,
    wait: suspend (Long) -> Unit = { delay(it) },
    now: () -> Long = System::currentTimeMillis,
): Pair<java.awt.image.BufferedImage, Boolean> {
    var last = capture()
    val start = now()
    while (now() - start < timeout) {
        kick()
        wait(interval)
        val next = capture()
        if (samePixels(last, next)) return next to true
        last = next
    }
    return last to false
}

internal fun samePixels(a: java.awt.image.BufferedImage, b: java.awt.image.BufferedImage): Boolean =
    a.width == b.width && a.height == b.height &&
        a.getRGB(0, 0, a.width, a.height, null, 0, a.width).contentEquals(b.getRGB(0, 0, b.width, b.height, null, 0, b.width))

/**
 * The capture check: draws [ScreenCapture.CHECK_COLOURS] as 16 pt squares in a window on the real
 * GPU path, captures it as the goldens are captured, and exits with "bad capture" unless every
 * square reads back exactly. Then calls [done].
 */
@Composable
private fun CaptureCheck(mode: FocusMode, guard: NoFocusGuard, done: () -> Unit) {
    val colours = ScreenCapture.CHECK_COLOURS
    val state = rememberWindowState(position = WindowPosition(60.dp, 60.dp), size = DpSize((16 * colours.size).dp, 16.dp))
    Window(onCloseRequest = {}, state = state, undecorated = true, alwaysOnTop = true, resizable = false,
        focusable = mode.focusableWindows, title = "jewel-oracle colour check") {
        if (mode == FocusMode.NONE) remember(window) { guard.watch(window, "the colour check window") }
        Row(Modifier.fillMaxSize()) { for (c in colours) Box(Modifier.size(16.dp).background(Color(0xFF000000 or c.toLong()))) }
        LaunchedEffect(Unit) {
            delay(800)
            val icc = useScreenColourSpace(window)
            val img = captureExact(window, 16 * colours.size, 16, icc, "bad capture")
            val s = img.width / (16 * colours.size)
            val wrong = ScreenCapture.colourMismatches(colours, colours.indices.map { img.getRGB(it * 16 * s + 8 * s, 8 * s) })
            if (wrong.isNotEmpty()) {
                System.err.println("bad capture: the screen capture changes colours: ${wrong.joinToString("; ")}")
                kotlin.system.exitProcess(2)
            }
            println("capture check: ${colours.size} colours read back exactly at ${s}x")
            done()
        }
    }
}

/**
 * The fixtures a run captures: every fixture in the registry, or the ones that [only] names, a
 * comma-separated list (`oracle.only`). An unknown name fails the run before any window opens.
 */
/**
 * Readies [fixture] for a window of its own: each window starts from the fixture's first state, as
 * each headless scenario does (Main.kt's runScenario), so a window doesn't see what the one before
 * it changed, and the observation check compares like with like (#210).
 */
internal fun startRun(fixture: Fixture) = fixture.reset()

/**
 * Logs when each fixture's capture starts and how long it took, with its number of snaps (#690), so
 * out/capture_a.log shows which fixtures are slow. A fixture's runs come one after another.
 */
internal object FixtureClock {
    private var name: String? = null
    private var start = 0L
    private var snaps = 0

    fun start(fixture: String) {
        if (fixture == name) return
        finish()
        name = fixture
        start = System.nanoTime()
        snaps = 0
        println("fixture $fixture: start ${java.time.Instant.now()}")
    }

    fun snap() { snaps++ }

    fun finish() {
        val n = name ?: return
        println("fixture $n: $snaps snaps in ${"%.1f".format(java.util.Locale.ROOT, (System.nanoTime() - start) / 1e9)} s")
        name = null
    }
}

internal fun selectFixtures(only: String?, all: List<Fixture> = FIXTURES): List<Fixture> {
    val names = only.orEmpty().split(',').map { it.trim() }.filter { it.isNotEmpty() }.toSet()
    if (names.isEmpty()) return all
    val unknown = names.filter { n -> all.none { it.name == n } }
    require(unknown.isEmpty()) {
        "oracle.only names unknown fixtures: ${unknown.joinToString(", ")}. The fixtures are: ${all.joinToString(", ") { it.name }}"
    }
    return all.filter { it.name in names }
}

/**
 * One window: a scenario (or a forced-state scene as a one-step scenario) of one fixture. [focus]
 * holds, for each step, whether the expected focus is known and which key it is (null: none).
 */
private class Run(val fixture: Fixture, val controls: Map<String, Control>, val scenario: JsonObject, val focus: List<Pair<Boolean, String?>>,
    val popups: List<OpenPopups> = emptyList(), val observed: List<JsonObject> = emptyList()) {
    /** The controls after step [i] (-1: before the first): those of `normal`, and those of the popups open then. */
    fun controlsAfter(i: Int): Map<String, Control> = controls + (popups.getOrNull(i)?.controls ?: emptyMap())
    fun coversAfter(i: Int): List<Control> = popups.getOrNull(i)?.boxes.orEmpty()
    /** The focus the window's content keeps after step [i] while a popup is open, or null. */
    fun windowFocusAfter(i: Int): String? = popups.getOrNull(i)?.takeIf { it.boxes.isNotEmpty() }?.windowFocus
}

fun main(args: Array<String>) {
    // An unexpected exception, or a window that never finishes, ends the run with "bad golden"
    // instead of leaving the oracle and its window on screen.
    FailFast.install()
    FailFast.watchdog()
    // The oracle's input is synthetic; the real pointer must not reach its windows (RealPointerFilter.kt).
    val realPointer = RealPointerFilter.install()
    // Jewel draws its popups in windows of their own (#388); fail before any window opens if it would not.
    requireNativePopupWindows()
    val mode = FocusMode.fromSystemProperties()
    // An accessory app: launching it and showing its windows does not activate it. This must be set
    // before AWT starts. The Gradle task sets it too.
    if (mode == FocusMode.NONE) System.setProperty("apple.awt.UIElement", "true")
    val guard = NoFocusGuard()
    println("focus mode: ${if (mode == FocusMode.NONE) "none (takes no OS focus)" else "real (changes the OS focus)"}")
    val outRoot = File(args[0])
    val scenarioRoot = File(args[1])
    val jewelOut = File(args[2])
    val fixtures = selectFixtures(System.getProperty("oracle.only"))
    if (fixtures.size < FIXTURES.size) println("partial capture: ${fixtures.size} of ${FIXTURES.size} fixtures: ${fixtures.joinToString(", ") { it.name }}")
    requireCurrentHeadlessRun(jewelOut, scenarioRoot, fixtures.map { it.name })
    // The semantics trees the control positions come from, recorded so the check sees later changes.
    // The headless observations that the state check takes the expected focus from.
    val observations = mutableListOf<File>()
    val scenarios = fixtures.flatMap { fixture ->
        val controls = controls(Json.parseToJsonElement(File(jewelOut, "${fixture.name}/normal.tree.json").readText()).jsonObject)
        File(outRoot, fixture.name).mkdirs()
        scenarioFiles(scenarioRoot, fixture)
            .map { Json.parseToJsonElement(it.readText()).jsonObject }
            .filter(::playsOnScreen)
            .map { sc ->
                // The headless run's focus after each step: both runs are Jewel, so they must agree.
                val f = File(jewelOut, "${fixture.name}/steps_${sc["name"]!!.jsonPrimitive.content}.json").also { observations += it }
                val headless = Json.parseToJsonElement(f.readText()).jsonArray.map { it.jsonObject }
                val focus = headless.map { true to it["focused"]?.jsonPrimitive?.contentOrNull }
                // The popups open after each step, which normal.tree.json does not hold (#206).
                val popups = if (fixture.popups.isEmpty()) emptyList() else
                    File(jewelOut, "${fixture.name}/steps_${sc["name"]!!.jsonPrimitive.content}.popups.json").also { observations += it }
                        .let { p -> Json.parseToJsonElement(p.readText()).jsonArray.map { openPopups(it.jsonObject, fixture.popups) } }
                Run(fixture, controls, sc, focus, popups, headless)
            } +
            // Goldens for the forced-state scenes, each from a fresh window driven the same way.
            // A scene with no key parks the pointer at (2, 2), outside every control. A Jewel press
            // also focuses, so a pressed scene expects its control focused, and any other scene none.
            // A clocked fixture's scene is its first frame (Clock.kt): a clock step of 0 ms.
            fixture.scenes.map { scene ->
                val step = if (fixture.clocked) """"op":"clock","ms":0""" else
                    scene.key?.let { k -> """"op":"${if (scene.press) "down" else "move"}","key":"$k"""" } ?: """"op":"move","at":[2,2]"""
                Run(fixture, controls, Json.parseToJsonElement("""{"steps":[{$step,"snap":"${scene.name}"}]}""").jsonObject,
                    listOf(true to scene.key?.takeIf { scene.press }))
            }
    }
    // The behaviour entries that explain an on-screen difference from the headless run (#210).
    val allowed = loadAllowed(oracle.repoRoot())
    val knownRuneValues = runeValues(allowed)
    // Recorded with the goldens, so their reuse checks that these entries are still the same.
    val entriesByFixture = buildJsonObject { fixtures.forEach { put(it.name, observationEntries(allowed, it.name)) } }
    val consumed = oracle.consumedFiles(outRoot, fixtures.map { File(jewelOut, "${it.name}/normal.tree.json") } + observations)
    // Written when the last window closes, so a capture that fails part way leaves no record.
    File(outRoot, "provenance.json").delete()
    var renderer: JsonObject? = null
    var scale: Double? = null
    var iccSha256: String? = null
    Interference.startRandom()
    application {
      @OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
      androidx.compose.runtime.CompositionLocalProvider(
          androidx.compose.ui.window.LocalWindowExceptionHandlerFactory provides FailFast.windowExceptionHandlerFactory) {
        // -1: the capture check, before the first golden.
        var index by remember { mutableStateOf(-1) }
        if (index < 0) { CaptureCheck(mode, guard) { index = 0 }; return@CompositionLocalProvider }
        if (index >= scenarios.size) {
            if (mode == FocusMode.NONE) {
                val wrong = guard.violations()
                if (wrong.isNotEmpty()) {
                    System.err.println("bad golden: the oracle took the OS focus in a run that must take none: ${wrong.joinToString("; ")}")
                    kotlin.system.exitProcess(2)
                }
                println("no-focus check: the oracle took no OS focus (${guard.checks} checks)")
            }
            FixtureClock.finish()
            println("real pointer events dropped: ${realPointer.dropped}, the oracle's own probes included")
            writeProvenance(outRoot, scenarioRoot, "on_screen", scale, "screen transform of the oracle window",
                fixtures.map { it.name }, renderer ?: buildJsonObject { put("api", "none: no frame was captured") }, consumed,
                iccSha256 = iccSha256, scrollbars = oracle.scrollbarsRecord(), observationEntries = entriesByFixture,
                popups = oracle.popupsRecord(ON_SCREEN_POPUP_RENDERER))
            Interference.stop()
            exitApplication(); return@CompositionLocalProvider
        }
        key(index) {
            // Open away from the real cursor, so real OS mouse events can't mix with synthetic ones.
            // The screen also holds every native popup the run opens (#388), so none moves
            // because of the screen's edge, and each lies where the headless run placed it.
            val pos = remember {
                val cursor = java.awt.MouseInfo.getPointerInfo()?.location ?: java.awt.Point(0, 0)
                val screen = java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().maximumWindowBounds
                val f = scenarios[index].fixture
                val reach = popupReach(scenarios[index].popups.flatMap { it.boxes }, f.width, f.height)
                val x = if (cursor.x < screen.centerX) screen.maxX.toInt() - f.width - 60 - reach.right else screen.x + 60 + reach.left
                val y = if (cursor.y < screen.centerY) screen.maxY.toInt() - f.height - 68 - reach.bottom else screen.y + 60 + reach.top
                WindowPosition(x.dp, y.dp)
            }
            val run = scenarios[index]
            remember { FixtureClock.start(run.fixture.name); startRun(run.fixture) }
            val (w, h) = run.fixture.width to run.fixture.height
            val out = File(outRoot, run.fixture.name)
            val state = rememberWindowState(position = pos, size = DpSize(w.dp, h.dp))
            // FocusMode.NONE: the activation the scenario intends, as Compose sees it.
            var simulatedActive by remember { mutableStateOf(true) }
            // A clocked fixture (#247, ClockedScene.kt), or a timed fixture's scenario (#282): the
            // window draws the paused test's scene, and the test plays each step. A timed fixture's
            // scenes take no clock step, so they show in the window as any other fixture's.
            // [shown] counts the frames the window shows.
            val clocked = remember {
                val timedRun = run.fixture.timed && run.scenario["steps"]!!.jsonArray.any { it.jsonObject["op"]?.jsonPrimitive?.content == "clock" }
                if (run.fixture.clocked || timedRun) ClockedScene(run.fixture) else null
            }
            var shown by remember { mutableStateOf(0) }
            Window(onCloseRequest = ::exitApplication, state = state, undecorated = true, alwaysOnTop = true, resizable = false,
                focusable = mode.focusableWindows, title = "jewel-oracle") {
                if (mode == FocusMode.NONE) remember(window) { guard.watch(window, "the ${run.fixture.name} window") }
                // Popups see the window's own activation, not oracle.WindowFocus (ComposeWindowFocus.kt).
                if (mode == FocusMode.NONE) SideEffect { setComposeWindowFocused(window, simulatedActive) }
                Box(Modifier.fillMaxSize().background(Color.White)) {
                    if (clocked != null) ClockedCanvas(clocked, shown)
                    else NativePopupHost(window, simulatedFocus = mode == FocusMode.NONE) {
                        if (mode == FocusMode.REAL) oracle.NoCaretBlink { run.fixture.Content() }
                        else oracle.WindowFocus(simulatedActive) { oracle.NoCaretBlink { run.fixture.Content() } }
                    }
                }
                LaunchedEffect(Unit) {
                    delay(800)
                    val icc = useScreenColourSpace(window)
                    val input = Synthetic(window.contentPane) {
                        popupWindows(window).map { d -> popupRect(window, d).let { r -> PopupTarget(d.popupContent, r.x, r.y) } }
                    }
                    // The native popups that the guard watches and whose Metal layer has the screen's colour space.
                    val taggedPopups = java.util.Collections.newSetFromMap(java.util.IdentityHashMap<java.awt.Window, Boolean>())
                    val steps = run.scenario["steps"]!!.jsonArray
                    // Every scenario starts from an active window, as a window the user works in
                    // would. Some fixtures draw differently in an inactive window (the title bar
                    // does), so a golden from a window that another app left in the background
                    // would differ between runs (issue #88).
                    // With no OS focus (FocusMode.NONE) there is no driver: the window stays
                    // inactive, and Compose sees the activation the scenario intends.
                    val focusDriver = if (mode == FocusMode.REAL) WindowFocusDriver(window) else null
                    fun requireNoFocus(what: String) {
                        val wrong = guard.violations()
                        if (wrong.isNotEmpty()) {
                            System.err.println("bad golden $what: the oracle took the OS focus in a run that must take none: ${wrong.joinToString("; ")}")
                            kotlin.system.exitProcess(2)
                        }
                    }
                    oracle.checkHeldKeys(steps)
                    oracle.checkHeldButtons(steps)
                    if (clocked != null) {
                        oracle.checkClockSteps(run.fixture.name, run.fixture.clocked, steps, run.fixture.timed)
                        // The test draws at the headless oracle's density; the window must show its
                        // pixels one to one.
                        val windowScale = window.graphicsConfiguration.defaultTransform.scaleX
                        if (windowScale != clocked.density.toDouble()) {
                            System.err.println("bad golden ${run.fixture.name}: the clocked scene draws at density ${clocked.density}, the window's scale is $windowScale")
                            kotlin.system.exitProcess(2)
                        }
                        runClocked(run.fixture.name, "start") { clocked.start() }
                        shown++
                    }
                    val windowScenario = steps.any { it.jsonObject["op"]?.jsonPrimitive?.content == "window" }
                    if (windowScenario) Interference.intrude("${run.fixture.name}: before the scenario")
                    if (focusDriver != null) focusDriver.activate("${run.fixture.name}: before the scenario")
                    else { simulatedActive = true; requireNoFocus("${run.fixture.name}: before the scenario") }
                    // The activation each snap must show, until a window step changes it.
                    var wantActive = true
                    val timing = ClickTiming({ System.nanoTime() / 1_000_000 }, { delay(it) })
                    for ((i, el) in steps.withIndex()) {
                        val step = el.jsonObject
                        val (px, py) = step["key"]?.jsonPrimitive?.content?.let { run.controlsAfter(i - 1).getValue(it).centre }
                            ?: step["at"]?.jsonArray?.let { it[0].jsonPrimitive.int to it[1].jsonPrimitive.int } ?: (input.x to input.y)
                        val scrollsBefore = (run.fixture as? oracle.ScrollProbe)?.scrollPositions().orEmpty()
                        // The paused scene plays every step itself, as the headless run does, with the
                        // window's activation simulated there: the window only draws it, and stays active.
                        if (clocked != null) {
                            runClocked(run.fixture.name, "step ${i + 1}") { clocked.perform(step) }
                            shown++
                        } else when (step["op"]!!.jsonPrimitive.content) {
                            "move" -> input.move(px, py)
                            "wheel" -> input.wheel(px, py, oracle.wheelNotches(step))
                            "down" -> input.buttonDown(px, py, oracle.clickButton(step))
                            "up" -> input.buttonUp(px, py, oracle.clickButton(step))
                            // A click and a key hold the step's modifiers, and let them go also when they fail:
                            // a modifier left down would change every fixture after this one.
                            // A click starts CLICK_GAP_MS after the last one at the earliest, so two click
                            // steps never make a double click (ClickTiming).
                            "click" -> timing.spaced {
                                oracle.stepMods(step).let { mods ->
                                    input.holdMods(mods)
                                    try {
                                        when (oracle.clickButton(step)) {
                                            oracle.ClickButton.Primary -> { input.down(px, py); input.up(px, py) }
                                            oracle.ClickButton.Secondary -> { input.buttonDown(px, py, oracle.ClickButton.Secondary); input.buttonUp(px, py, oracle.ClickButton.Secondary) }
                                            oracle.ClickButton.Middle -> input.middleClick(px, py)
                                        }
                                    } finally { input.releaseMods(mods) }
                                }
                            }
                            "double_click" -> timing.spaced { timing.doubleClick(input, px, py) }
                            "key" -> oracle.stepMods(step).let { mods ->
                                input.holdMods(mods)
                                try { awtKey(step).let { (code, ch) -> input.key(code, ch) } } finally { input.releaseMods(mods) }
                            }
                            "key_down" -> awtKey(step).let { (code, ch) -> input.keyDown(code, ch) }
                            "key_repeat" -> awtKey(step).let { (code, ch) -> repeat(step["count"]!!.jsonPrimitive.int) { input.keyDown(code, ch) } }
                            "key_up" -> awtKey(step).let { (code, ch) -> input.keyUp(code, ch) }
                            "window" -> {
                                val what = step["snap"]?.jsonPrimitive?.content ?: "step ${i + 1}"
                                wantActive = oracle.windowActive(step)
                                when {
                                    focusDriver == null -> simulatedActive = wantActive
                                    wantActive -> focusDriver.activate(what)
                                    else -> focusDriver.deactivate(what)
                                }
                            }
                        }
                        delay(waitAfter(step["op"]!!.jsonPrimitive.content, "snap" in step))
                        // Each new native popup: it must take no OS focus either (FocusMode.NONE), and it
                        // shows its pixels without colour conversion, as the window does.
                        if (clocked == null) for (d in popupWindows(window).filter { taggedPopups.add(it) }) {
                            if (mode == FocusMode.NONE) guard.watch(d, "a popup window of ${run.fixture.name}")
                            tagPopup(d, icc, "bad golden ${run.fixture.name}, step ${i + 1}")
                        }
                        if (step["op"]!!.jsonPrimitive.content == "wheel") {
                            val after = (run.fixture as? oracle.ScrollProbe)?.scrollPositions().orEmpty()
                            oracle.wheelCalibration(scrollsBefore, after, oracle.wheelNotches(step))?.let {
                                System.err.println("bad wheel step ${run.fixture.name}, step ${i + 1}: $it")
                                kotlin.system.exitProcess(2)
                            }
                        }
                        step["snap"]?.jsonPrimitive?.content?.let { snap ->
                            var img: java.awt.image.BufferedImage? = null
                            for (attempt in 1..SNAP_ATTEMPTS) {
                                // The window must still be as active as the scenario start or the
                                // last window step left it. If a person switched to another app
                                // since, the oracle takes the front back. The state check below then
                                // confirms that Compose kept its focus: AWT reports such a switch as
                                // a temporary focus loss.
                                if (focusDriver == null) {
                                    // No OS focus: the oracle must still be inactive and not in
                                    // front, and Compose must see the activation the step intends.
                                    requireNoFocus(snap)
                                    if (simulatedActive != wantActive) {
                                        System.err.println("bad golden $snap: Compose should see the window ${if (wantActive) "" else "not "}active")
                                        kotlin.system.exitProcess(2)
                                    }
                                } else if (wantActive && !window.isFocused) {
                                    println("snap $snap: another app took the front; activating the oracle again")
                                    focusDriver.activate(snap)
                                }
                                if (focusDriver != null && window.isFocused != wantActive) {
                                    System.err.println("bad golden $snap: the oracle window should ${if (wantActive) "" else "not "}be active")
                                    kotlin.system.exitProcess(2)
                                }
                                // A real pointer that leaves the window must change nothing (#619).
                                if (clocked == null) {
                                    val before = realPointer.dropped
                                    if (input.postRealExit(realPointer::probe) && realPointer.dropped == before) {
                                        System.err.println("bad golden $snap: a real pointer event reached the oracle window")
                                        kotlin.system.exitProcess(2)
                                    }
                                }
                                // The golden must show the state the step intends, as Jewel really holds it.
                                // A paused scene gets no window input, so the expected state can't come from it.
                                if (clocked == null) run.fixture.states?.snapshot()?.takeIf { it.isNotEmpty() }?.let { actual ->
                                    val (focusKnown, focus) = run.focus.getOrElse(i) { false to null }
                                    val expected = expectedState(step["op"]!!.jsonPrimitive.content, input.pointer, input.held || input.keyHeld,
                                        run.controlsAfter(i), actual.keys, focusKnown, focus, run.coversAfter(i), run.windowFocusAfter(i),
                                        oracle.clickButton(step), actual.filterValues { it.disabled }.keys)
                                    val wrong = stateMismatches(expected, actual)
                                    if (wrong.isNotEmpty()) {
                                        System.err.println("bad golden $snap: Jewel is not in the state the step intends: ${wrong.joinToString("; ")}")
                                        kotlin.system.exitProcess(2)
                                    }
                                }
                                // The fixture's own observations must be the headless run's after the same step (#210).
                                run.observed.getOrNull(i)?.let { headless ->
                                    val v = checkObservations(run.fixture.name, run.scenario["name"]?.jsonPrimitive?.content ?: "", i + 1,
                                        headless, buildJsonObject { run.fixture.observe(this) }, knownRuneValues)
                                    if (v.wrong.isNotEmpty()) {
                                        System.err.println("bad golden $snap: Jewel's observations differ from the headless run after the same step: ${v.wrong.joinToString("; ")}")
                                        kotlin.system.exitProcess(2)
                                    }
                                    v.explained.forEach { println("snap $snap: differs from the headless run as the entry says: $it") }
                                }
                                val shot = captureSettled(window, w, h, icc, "bad golden $snap")
                                // Another app can take the front while the capture runs. The
                                // capture then may show the other activation, so it is taken again.
                                if (focusDriver == null) { requireNoFocus(snap); img = shot; break }
                                if (window.isFocused == wantActive) { img = shot; break }
                                println("snap $snap: the window activation changed during the capture; capturing again")
                            }
                            if (img == null) {
                                System.err.println("bad golden $snap: the window activation changed during $SNAP_ATTEMPTS captures")
                                kotlin.system.exitProcess(2)
                            }
                            // Goldens must come from the GPU path at 2x; anything else is a bad golden, not a pass.
                            val api = window.renderApi.toString()
                            val expected = System.getProperty("oracle.renderApi", "METAL")
                            if (api != expected || img.width != w * 2 || img.height != h * 2) {
                                System.err.println("bad golden $snap: renderApi=$api (want $expected), ${img.width}x${img.height} (want ${w * 2}x${h * 2})")
                                kotlin.system.exitProcess(2)
                            }
                            if (renderer == null) {
                                renderer = JsonObject(rendererOf(window) + ("capture" to JsonPrimitive(CAPTURE)))
                                scale = window.graphicsConfiguration.defaultTransform.scaleX
                                iccSha256 = oracle.iccSha256(icc)
                            }
                            ImageIO.write(img, "png", File(out, "$snap.png"))
                            // Each native popup is a frame of its own (#388); a clocked scene draws its popups in its frame.
                            if (run.fixture.popups.isNotEmpty()) {
                                val open = run.popups.getOrNull(i)?.named.orEmpty()
                                val frames = if (clocked != null) popupFramesJson("in_frame", open.map { (k, c) -> Triple(k, listOf(c.x, c.y, c.w, c.h), null) })
                                    else popupFramesJson("native", capturePopups(window, open, icc, taggedPopups, out, snap))
                                File(out, "$snap.popups.json").writeText(frames.toString())
                            }
                            File(out, "$snap.json").writeText(
                                (if (clocked != null) "{\"golden\":\"on_screen_scene\"," else "{") + "\"renderApi\":\"$api\",\"width\":${img.width},\"height\":${img.height}," +
                                    "\"os\":\"${System.getProperty("os.name")} ${System.getProperty("os.version")}\"," +
                                    "\"jvm\":\"${System.getProperty("java.version")}\"}")
                            println("snap $snap ${img.width}x${img.height} renderApi=$api")
                            FixtureClock.snap()
                            FailFast.progress()
                            // Interference mode: another app takes the front before the next step.
                            if (windowScenario) Interference.intrude("after snap $snap")
                        }
                    }
                    focusDriver?.dispose()
                    clocked?.close()
                    index++
                }
            }
        }
      }
    }
}

/** The clocked scene's latest frame, one to one on the window's GPU canvas ([shown] redraws it). */
@Composable
private fun ClockedCanvas(clocked: ClockedScene, shown: Int) {
    androidx.compose.foundation.Canvas(Modifier.fillMaxSize()) {
        if (shown == 0) return@Canvas
        drawIntoCanvas { clocked.draw(it) }
    }
}

/** Runs a hand-off with the clocked scene off the window's thread; a failure or timeout is a bad golden. */
private suspend fun runClocked(fixture: String, what: String, block: () -> Unit) {
    try {
        withContext(Dispatchers.IO) { block() }
    } catch (t: Throwable) {
        System.err.println("bad golden $fixture, $what: ${t.message}")
        kotlin.system.exitProcess(2)
    }
}
