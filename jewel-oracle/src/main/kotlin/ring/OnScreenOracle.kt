// On-screen oracle: for every fixture in fixtures/Registry.kt, plays each shared scenario and each
// forced-state scene in a real Jewel window (Compose's normal GPU path, Metal on macOS) and
// captures every `snap` step from the screen. Input is synthetic AWT events dispatched into the
// window, as Spectre's SyntheticRobotAdapter does, so the user's mouse and keyboard are never
// touched. Element centres come from Jewel's own semantics tree (<jewel out>/<fixture>/normal.tree.json).
// Before each capture it checks that the fixture's tracked controls are hovered, pressed and focused
// as the step intends (StateCheck.kt), and fails with "bad golden" when they are not.
// Captures hold exactly the pixels Skia drew, with no colour conversion (ScreenCapture.kt). A first
// window checks this: it draws known colours and fails with "bad capture" unless it reads them back.
// A `{"op": "window"}` step makes the oracle window inactive (a separate helper app, FocusHelper.kt,
// takes the focus) or active again (WindowFocusDriver). A scenario with such a step first activates
// the oracle window, which brings this process to the front.
// Usage: onScreenOracle <out> <scenarios> <jewel out>. Writes <out>/<fixture>/<snap>.png.
package ring

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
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

private class Synthetic(private val root: java.awt.Container) {
    var x = 0; var y = 0
    /** Where the pointer is after the last pointer event, or null before the first one. */
    var pointer: Pair<Int, Int>? = null; private set
    val held get() = grab != null
    private var grab: Component? = null
    private var pressAt: Pair<Int, Int>? = null
    private fun target(px: Int, py: Int) = SwingUtilities.getDeepestComponentAt(root, px, py) ?: root
    private fun send(c: Component, id: Int, px: Int, py: Int, mods: Int, button: Int, clicks: Int = 0) {
        val p = SwingUtilities.convertPoint(root, px, py, c)
        c.dispatchEvent(MouseEvent(c, id, System.currentTimeMillis(), mods, p.x, p.y, clicks, false, button))
    }
    fun move(px: Int, py: Int) {
        x = px; y = py; pointer = px to py
        val g = grab
        if (g != null) send(g, MouseEvent.MOUSE_DRAGGED, px, py, InputEvent.BUTTON1_DOWN_MASK, MouseEvent.NOBUTTON)
        else send(target(px, py), MouseEvent.MOUSE_MOVED, px, py, 0, MouseEvent.NOBUTTON)
    }
    fun down(px: Int, py: Int) {
        move(px, py)
        val c = target(px, py); grab = c; pressAt = px to py
        send(c, MouseEvent.MOUSE_PRESSED, px, py, InputEvent.BUTTON1_DOWN_MASK, MouseEvent.BUTTON1, 1)
    }
    fun up(px: Int, py: Int) {
        move(px, py)
        val c = grab ?: target(px, py)
        send(c, MouseEvent.MOUSE_RELEASED, px, py, 0, MouseEvent.BUTTON1, 1)
        if (pressAt == (px to py)) send(c, MouseEvent.MOUSE_CLICKED, px, py, 0, MouseEvent.BUTTON1, 1)
        grab = null; pressAt = null
    }
    fun key(code: Int, ch: Char) {
        // As Spectre's SyntheticRobotAdapter: redispatch through the focus manager so a key reaches
        // the component even when AWT has no focus owner (dispatchEvent can redirect or drop it).
        val kfm = java.awt.KeyboardFocusManager.getCurrentKeyboardFocusManager()
        val c = kfm.focusOwner ?: target(x, y)
        val t = System.currentTimeMillis()
        kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_PRESSED, t, 0, code, ch))
        if (ch != KeyEvent.CHAR_UNDEFINED) kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_TYPED, t, 0, KeyEvent.VK_UNDEFINED, ch))
        kfm.redispatchEvent(c, KeyEvent(c, KeyEvent.KEY_RELEASED, t, 0, code, ch))
    }
}

/**
 * Makes the oracle window inactive and active again, for `{"op": "window"}` steps, as a person
 * switching to another app and back does. A separate helper app (FocusHelper.kt) takes the focus,
 * then the oracle brings itself to the front again. AWT reports both to the oracle window's content
 * as temporary focus changes, so Compose keeps its focus owner. A window of this process could not
 * do it: AWT reports a focus move between windows of one app as permanent, and Compose then clears
 * its focus. Each change waits until AWT reports it, and exits with "bad golden" when it does not
 * happen.
 */
private class WindowFocusDriver(private val window: java.awt.Window) {
    private var helper: Process? = null
    private val hook = Thread { helper?.destroyForcibly() }.also { Runtime.getRuntime().addShutdownHook(it) }

    /**
     * Brings the oracle app to the front, before a scenario that deactivates it and for a step that
     * activates it again. No component asks for the focus: AWT gives it to the window's last focus
     * owner, as when a person switches to the app. (`window.requestFocus()` would move the AWT focus
     * from Compose's canvas to the frame, a permanent loss that clears Compose's focus.)
     */
    suspend fun activate(what: String) {
        // The helper app quits first: macOS does not let a background app take the front from the
        // active app, but gives the front back to the app that was active before the helper.
        stopHelper()
        window.toFront()
        await(what, "the oracle window did not become active") { window.isFocused }
        // AWT delivers the focus events after the window state changes; let Compose see them
        // before the next input.
        delay(300)
    }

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
        if (line != "focused") {
            System.err.println("bad golden $what: the helper app did not take the focus ($line)")
            kotlin.system.exitProcess(2)
        }
        await(what, "the oracle window kept the focus") { !window.isFocused }
    }

    fun dispose() { stopHelper(); runCatching { Runtime.getRuntime().removeShutdownHook(hook) } }

    private fun stopHelper() {
        helper?.let { h -> runCatching { h.outputStream.close() }; if (!h.waitFor(2, java.util.concurrent.TimeUnit.SECONDS)) h.destroyForcibly() }
        helper = null
    }

    private suspend fun await(what: String, failure: String, done: () -> Boolean) {
        repeat(60) { if (done()) return; delay(50) }
        System.err.println("bad golden $what: $failure")
        kotlin.system.exitProcess(2)
    }
}

private fun controls(tree: JsonObject, into: MutableMap<String, Control> = mutableMapOf()): Map<String, Control> {
    tree["key"]?.jsonPrimitive?.contentOrNull?.let { k ->
        val b = tree["bounds"]!!.jsonArray.map { it.jsonPrimitive.float }
        into[k] = Control(b[0], b[1], b[2], b[3], tree["disabled"]?.jsonPrimitive?.boolean == true)
    }
    tree["children"]?.jsonArray?.forEach { controls(it.jsonObject, into) }
    return into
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
 * Captures [w] x [h] points of [window]'s content, which [useScreenColourSpace][ScreenCapture.useScreenColourSpace]
 * tagged with [icc], and exits with [what] when the capture is in another colour space.
 */
private suspend fun captureExact(window: androidx.compose.ui.awt.ComposeWindow, w: Int, h: Int, icc: ByteArray, what: String) =
    withContext(Dispatchers.IO) {
        val p = window.contentPane.locationOnScreen
        val c = ScreenCapture.capture(ScreenCapture.windowNumber(window.windowHandle), p.x, p.y, w, h)
        if (c.icc == null || !c.icc.contentEquals(icc)) {
            System.err.println("$what: the capture is not in the colour space of the window's screen, so its pixels were converted")
            kotlin.system.exitProcess(2)
        }
        c.image
    }

/**
 * The capture check: draws [ScreenCapture.CHECK_COLOURS] as 16 pt squares in a window on the real
 * GPU path, captures it as the goldens are captured, and exits with "bad capture" unless every
 * square reads back exactly. Then calls [done].
 */
@Composable
private fun CaptureCheck(done: () -> Unit) {
    val colours = ScreenCapture.CHECK_COLOURS
    val state = rememberWindowState(position = WindowPosition(60.dp, 60.dp), size = DpSize((16 * colours.size).dp, 16.dp))
    Window(onCloseRequest = {}, state = state, undecorated = true, alwaysOnTop = true, resizable = false, title = "jewel-oracle colour check") {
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
 * One window: a scenario (or a forced-state scene as a one-step scenario) of one fixture. [focus]
 * holds, for each step, whether the expected focus is known and which key it is (null: none).
 */
private class Run(val fixture: Fixture, val controls: Map<String, Control>, val scenario: JsonObject, val focus: List<Pair<Boolean, String?>>)

fun main(args: Array<String>) {
    val outRoot = File(args[0])
    val scenarioRoot = File(args[1])
    val jewelOut = File(args[2])
    requireCurrentHeadlessRun(jewelOut, scenarioRoot)
    // The semantics trees the control positions come from, recorded so the check sees later changes.
    // The headless observations that the state check takes the expected focus from.
    val observations = mutableListOf<File>()
    val scenarios = FIXTURES.flatMap { fixture ->
        val controls = controls(Json.parseToJsonElement(File(jewelOut, "${fixture.name}/normal.tree.json").readText()).jsonObject)
        File(outRoot, fixture.name).mkdirs()
        scenarioFiles(scenarioRoot, fixture)
            .map { Json.parseToJsonElement(it.readText()).jsonObject }
            .filter { sc -> sc["steps"]!!.jsonArray.any { it.jsonObject.containsKey("snap") } }
            .map { sc ->
                // The headless run's focus after each step: both runs are Jewel, so they must agree.
                val f = File(jewelOut, "${fixture.name}/steps_${sc["name"]!!.jsonPrimitive.content}.json").also { observations += it }
                val focus = Json.parseToJsonElement(f.readText()).jsonArray.map { true to it.jsonObject["focused"]?.jsonPrimitive?.contentOrNull }
                Run(fixture, controls, sc, focus)
            } +
            // Goldens for the forced-state scenes, each from a fresh window driven the same way.
            // A scene with no key parks the pointer at (2, 2), outside every control. A Jewel press
            // also focuses, so a pressed scene expects its control focused, and any other scene none.
            fixture.scenes.map { scene ->
                val step = scene.key?.let { k -> """"op":"${if (scene.press) "down" else "move"}","key":"$k"""" } ?: """"op":"move","at":[2,2]"""
                Run(fixture, controls, Json.parseToJsonElement("""{"steps":[{$step,"snap":"${scene.name}"}]}""").jsonObject,
                    listOf(true to scene.key?.takeIf { scene.press }))
            }
    }
    val consumed = oracle.consumedFiles(outRoot, FIXTURES.map { File(jewelOut, "${it.name}/normal.tree.json") } + observations)
    // Written when the last window closes, so a capture that fails part way leaves no record.
    File(outRoot, "provenance.json").delete()
    var renderer: JsonObject? = null
    var scale: Double? = null
    application {
        // -1: the capture check, before the first golden.
        var index by remember { mutableStateOf(-1) }
        if (index < 0) { CaptureCheck { index = 0 }; return@application }
        if (index >= scenarios.size) {
            writeProvenance(outRoot, scenarioRoot, "on_screen", scale, "screen transform of the oracle window",
                FIXTURES.map { it.name }, renderer ?: buildJsonObject { put("api", "none: no frame was captured") }, consumed)
            exitApplication(); return@application
        }
        key(index) {
            // Open away from the real cursor, so real OS mouse events can't mix with synthetic ones.
            val pos = remember {
                val cursor = java.awt.MouseInfo.getPointerInfo()?.location ?: java.awt.Point(0, 0)
                val screen = java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().maximumWindowBounds
                val x = if (cursor.x < screen.centerX) screen.maxX.toInt() - scenarios[index].fixture.width - 60 else screen.x + 60
                val y = if (cursor.y < screen.centerY) screen.maxY.toInt() - scenarios[index].fixture.height - 68 else screen.y + 60
                WindowPosition(x.dp, y.dp)
            }
            val run = scenarios[index]
            val (w, h) = run.fixture.width to run.fixture.height
            val out = File(outRoot, run.fixture.name)
            val state = rememberWindowState(position = pos, size = DpSize(w.dp, h.dp))
            Window(onCloseRequest = ::exitApplication, state = state, undecorated = true, alwaysOnTop = true, resizable = false, title = "jewel-oracle") {
                Box(Modifier.fillMaxSize().background(Color.White)) { run.fixture.Content() }
                LaunchedEffect(Unit) {
                    delay(800)
                    val icc = useScreenColourSpace(window)
                    val input = Synthetic(window.contentPane)
                    val steps = run.scenario["steps"]!!.jsonArray
                    // A scenario that deactivates the window starts from an active window, as a
                    // window the user works in would. Other scenarios leave activation alone.
                    val focusDriver = WindowFocusDriver(window)
                    // The activation each snap must show: null until a window step sets it.
                    var wantActive: Boolean? = null
                    if (steps.any { it.jsonObject["op"]?.jsonPrimitive?.content == "window" }) {
                        focusDriver.activate("${run.fixture.name}: before the scenario")
                        wantActive = true
                    }
                    for ((i, el) in steps.withIndex()) {
                        val step = el.jsonObject
                        val (px, py) = step["key"]?.jsonPrimitive?.content?.let { run.controls.getValue(it).centre }
                            ?: step["at"]?.jsonArray?.let { it[0].jsonPrimitive.int to it[1].jsonPrimitive.int } ?: (input.x to input.y)
                        when (step["op"]!!.jsonPrimitive.content) {
                            "move" -> input.move(px, py)
                            "down" -> input.down(px, py)
                            "up" -> input.up(px, py)
                            "click" -> { input.down(px, py); input.up(px, py) }
                            "key" -> when (step["name"]!!.jsonPrimitive.content) {
                                "Tab" -> input.key(KeyEvent.VK_TAB, '\t')
                                "Space" -> input.key(KeyEvent.VK_SPACE, ' ')
                                "Enter" -> input.key(KeyEvent.VK_ENTER, '\n')
                            }
                            "window" -> {
                                val what = step["snap"]?.jsonPrimitive?.content ?: "step ${i + 1}"
                                wantActive = oracle.windowActive(step)
                                if (wantActive == true) focusDriver.activate(what) else focusDriver.deactivate(what)
                            }
                        }
                        delay(500)
                        step["snap"]?.jsonPrimitive?.content?.let { snap ->
                            // The window must still be as active as the last window step left it.
                            wantActive?.let { want ->
                                if (window.isFocused != want) {
                                    System.err.println("bad golden $snap: the oracle window should ${if (want) "" else "not "}be active")
                                    kotlin.system.exitProcess(2)
                                }
                            }
                            // The golden must show the state the step intends, as Jewel really holds it.
                            run.fixture.states?.snapshot()?.takeIf { it.isNotEmpty() }?.let { actual ->
                                val (focusKnown, focus) = run.focus.getOrElse(i) { false to null }
                                val expected = expectedState(step["op"]!!.jsonPrimitive.content, input.pointer, input.held,
                                    run.controls, actual.keys, focusKnown, focus)
                                val wrong = stateMismatches(expected, actual)
                                if (wrong.isNotEmpty()) {
                                    System.err.println("bad golden $snap: Jewel is not in the state the step intends: ${wrong.joinToString("; ")}")
                                    kotlin.system.exitProcess(2)
                                }
                            }
                            val img = captureExact(window, w, h, icc, "bad golden $snap")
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
                            }
                            ImageIO.write(img, "png", File(out, "$snap.png"))
                            File(out, "$snap.json").writeText(
                                "{\"renderApi\":\"$api\",\"width\":${img.width},\"height\":${img.height}," +
                                    "\"os\":\"${System.getProperty("os.name")} ${System.getProperty("os.version")}\"," +
                                    "\"jvm\":\"${System.getProperty("java.version")}\"}")
                            println("snap $snap ${img.width}x${img.height} renderApi=$api")
                        }
                    }
                    focusDriver.dispose()
                    index++
                }
            }
        }
    }
}
