// Oracle: renders every fixture in fixtures/Registry.kt with the real Jewel (Int UI standalone),
// on Compose's virtual clock, and dumps a PNG per forced-state scene, a normalized semantics tree
// (normal.tree.json), and per-step observations of every shared scenario, with a PNG and a tree
// (<snap>.png, <snap>.tree.json) for each snap.
// Usage: run <out> <scenarios> [fixture...]. Writes <out>/<fixture>/; reads <scenarios>/<fixture>/*.json.
@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.WindowInfo
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsConfiguration
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.Density
import fixtures.FIXTURES
import fixtures.Fixture
import java.io.File
import kotlinx.serialization.json.*
import javax.imageio.ImageIO

const val SCALE = 2f

/**
 * A node's role, lowercase: its Compose `Role`, or "slider" for a node with a progress range that
 * takes `SetProgress`, which is how Compose exposes a slider to accessibility tools. Jewel's
 * `Slider` sets those and no `Role`.
 */
fun nodeRole(c: SemanticsConfiguration): String? =
    c.getOrNull(SemanticsProperties.Role)?.toString()?.lowercase()
        ?: if (c.contains(SemanticsProperties.ProgressBarRangeInfo) && c.contains(SemanticsActions.SetProgress)) "slider" else null

/**
 * Normalized node: same shape the comparator builds from Rune's accessibility JSON. A node's key is
 * its test tag, or the derived key [derived] gives its id (#170). [popups] are the open popups,
 * written as the last children of this node, the main root (see [OpenPopup.toJson]). Nodes inside a popup
 * ([inWindow]) give their bounds in the window, as their own root is the popup's.
 */
fun SemanticsNode.toJson(sb: StringBuilder, derived: Map<Int, String> = emptyMap(), popups: List<OpenPopup> = emptyList(), inWindow: Boolean = false) {
    val c = config
    val tag = keyIn(derived)
    val text = c.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
    // Compose's accessible name for nodes with no text, such as icons.
    val description = c.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ")
    val role = nodeRole(c)
    val disabled = c.contains(SemanticsProperties.Disabled)
    val b = if (inWindow) boundsInWindow else boundsInRoot
    sb.append("{\"key\":").append(tag?.let { "\"$it\"" } ?: "null")
        .append(",\"role\":").append(role?.let { "\"$it\"" } ?: "null")
        .append(",\"text\":").append(text?.let { JsonPrimitive(it).toString() } ?: "null")
        .append(",\"description\":").append(description?.let { JsonPrimitive(it).toString() } ?: "null")
        .append(",\"disabled\":").append(disabled)
        .append(",\"bounds\":[${b.left / SCALE},${b.top / SCALE},${b.width / SCALE},${b.height / SCALE}]")
        .append(",\"children\":[")
    children.forEachIndexed { i, ch -> if (i > 0) sb.append(','); ch.toJson(sb, derived, inWindow = inWindow) }
    popups.forEach { p -> if (children.isNotEmpty() || p !== popups.first()) sb.append(','); p.toJson(sb, derived) }
    sb.append("]}")
}

/**
 * An open popup in the tree (#206): a synthetic node with the popup's key, no role, and the bounds of
 * the popup in the window. Its `popup` field names the control it is anchored to and the size of its
 * shadow in dp. The nodes of the popup are its children. Compose's popup layout fills the window and
 * places the content in it, so the popup's bounds are those of its content.
 */
fun OpenPopup.toJson(sb: StringBuilder, derived: Map<Int, String>) {
    val b = box.children.map { it.boundsInWindow }.reduceOrNull { u, r -> androidx.compose.ui.geometry.Rect(minOf(u.left, r.left), minOf(u.top, r.top), maxOf(u.right, r.right), maxOf(u.bottom, r.bottom)) } ?: box.boundsInWindow
    sb.append("{\"key\":").append(JsonPrimitive(spec.key))
        .append(",\"role\":null,\"text\":null,\"description\":null,\"disabled\":false")
        .append(",\"bounds\":[${b.left / SCALE},${b.top / SCALE},${b.width / SCALE},${b.height / SCALE}]")
        .append(",\"popup\":{\"anchor\":").append(JsonPrimitive(spec.anchor)).append(",\"shadow\":${spec.shadow}}")
        .append(",\"children\":[")
    box.children.forEachIndexed { i, ch -> if (i > 0) sb.append(','); ch.toJson(sb, derived, inWindow = true) }
    sb.append("]}")
}

/** Scenario files of [fixture], in name order. Fails on scenario files no fixture would read. */
fun scenarioFiles(scenarioRoot: File, fixture: Fixture): List<File> {
    for (f in scenarioRoot.listFiles()!!) {
        require(!f.isDirectory || FIXTURES.any { it.name == f.name }) { "scenarios/${f.name}/ has no fixture of that name in fixtures/Registry.kt" }
        require(f.isDirectory || f.extension != "json") { "scenarios/${f.name} must be in a fixture directory: scenarios/<fixture>/${f.name}" }
    }
    return File(scenarioRoot, fixture.name).listFiles { f -> f.extension == "json" }.orEmpty().sortedBy { it.name }
}

/**
 * Writes the merged semantics tree of what [fixture] shows now to [file], keyed as [toJson] keys it.
 * The comparator judges a frame's controls at the bounds in this tree: `normal.tree.json` for the
 * forced-state scenes, and `<snap>.tree.json` for each snap of a scenario, whose rows may have moved.
 */
fun SemanticsNodeInteractionsProvider.writeTree(fixture: Fixture, file: File) {
    file.writeText(treeJson(fixture))
}

/**
 * The tree [writeTree] writes. A fixture that declares popups gets every root: the main root, with
 * a synthetic node for each open popup appended to its children (#206). Any other fixture has one
 * root, and its tree is the same as before #206.
 */
fun SemanticsNodeInteractionsProvider.treeJson(fixture: Fixture): String {
    val sb = StringBuilder()
    if (fixture.popups.isEmpty()) {
        onRoot(useUnmergedTree = false).fetchSemanticsNode().toJson(sb, derivedKeyIds(fixture.derivedKeys))
    } else {
        val r = roots(fixture.popups, fixture.derivedKeys)
        r.main.toJson(sb, derivedKeyIds(fixture.derivedKeys, fixture.popups), r.popups)
    }
    return sb.toString()
}

/**
 * The popups after a step, one JSON object per step: `open` holds the open popups as the synthetic
 * nodes of [treeJson], and `window_focused` the focus that the window's own content keeps
 * ([windowFocusedKey]). The on-screen oracle aims at popup controls and checks their state from
 * these (#206), as the popups are closed in `normal.tree.json`.
 */
fun SemanticsNodeInteractionsProvider.popupsJson(fixture: Fixture): JsonObject {
    val r = roots(fixture.popups, fixture.derivedKeys)
    val derived = derivedKeyIds(fixture.derivedKeys, fixture.popups)
    return buildJsonObject {
        put("open", JsonArray(r.popups.map { p -> Json.parseToJsonElement(StringBuilder().also { p.toJson(it, derived) }.toString()) }))
        put("window_focused", windowFocusedKey(fixture.derivedKeys, fixture::focusFlagOnly, fixture.popups))
    }
}

/**
 * Draws one frame of a clocked fixture's paused clock (Clock.kt): its infinite transitions start on
 * this frame, so their play time is 0 here and moves on with the clock steps.
 */
fun SkikoComposeUiTest.startClock() = mainClock.advanceTimeBy(CLOCK_FRAME_MS, ignoreFrameDuration = true)

fun runComposeTest(fixture: Fixture, block: SkikoComposeUiTest.() -> Unit) =
    runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(fixture.width * SCALE, fixture.height * SCALE), density = Density(SCALE), block = block)

/**
 * The test tag of the focused node or, when it has none, of its nearest tagged ancestor: the
 * control a step leaves focused. Most controls take focus on their tagged node; a segmented
 * control's tag sits on the box around the row that takes focus. Both oracles read focus here.
 */
fun SemanticsNodeInteractionsProvider.focusedTag(flagOnly: (androidx.compose.ui.semantics.SemanticsNode) -> Boolean = { false }): String? =
    onAllNodes(oracle.hasInputFocus()).fetchSemanticsNodes().filterNot(flagOnly).sortedBy { if (it.inPopup()) 0 else 1 }.firstNotNullOfOrNull { node ->
        generateSequence(node) { it.parent }.firstNotNullOfOrNull { it.config.getOrNull(SemanticsProperties.TestTag) }
    }

fun main(args: Array<String>) {
    val outRoot = File(args.getOrElse(0) { "out/jewel" })
    val scenarioRoot = File(args.getOrElse(1) { "../scenarios" })
    val only = args.drop(2)
    require(only.all { n -> FIXTURES.any { it.name == n } }) { "unknown fixture in $only" }
    require(FIXTURES.map { it.name }.toSet().size == FIXTURES.size) { "a fixture name is registered twice" }
    // Written last, so a run that fails part way leaves no record and --skip-jewel refuses to reuse it.
    File(outRoot, "provenance.json").delete()
    val fixtures = FIXTURES.filter { only.isEmpty() || it.name in only }
    for (fixture in fixtures) {
        val out = File(outRoot, fixture.name).apply { mkdirs() }
        require(fixture.scenes.any { it.name == "normal" }) { "fixture ${fixture.name} needs a \"normal\" scene: the tree is dumped from it" }
        // What the comparator compares for this fixture: its window size and its forced-state scenes.
        File(out, "fixture.json").writeText(buildJsonObject {
            put("name", fixture.name); put("width", fixture.width); put("height", fixture.height)
            putJsonArray("scenes") { fixture.scenes.forEach { add(it.name) } }
            // The popups the fixture opens (#206), for the comparator. Only fixtures with popups
            // write the field, so the others keep their fixture.json.
            if (fixture.popups.isNotEmpty()) putJsonArray("popups") {
                fixture.popups.forEach { p -> addJsonObject { put("key", p.key); put("anchor", p.anchor); put("shadow", p.shadow) } }
            }
            // A clocked fixture's goldens come from this run (#168, Clock.kt). Only clocked
            // fixtures write the field, so the others keep their fixture.json.
            if (fixture.clocked) put("clocked", true)
        }.toString())
        for (scene in fixture.scenes) {
            runComposeTest(fixture) {
                // A clocked fixture's scene shows its animations' first frame.
                if (fixture.clocked) require(scene.key == null) { "${fixture.name}, scene ${scene.name}: a clocked fixture's scene can't hover or press, its clock stays paused" }
                if (fixture.clocked) mainClock.autoAdvance = false
                setContent { NoCaretBlink { fixture.Content() } }
                waitForIdle()
                requireContentFillsWindow(fixture.name, fixture.width, fixture.height, fixture.popups, fixture.derivedKeys)
                scene.key?.let { k ->
                    val c = nodeWithKey(k, fixture.derivedKeys, fixture.popups).pointerCentre()
                    mainRoot(fixture.popups).performMouseInput { moveTo(c); if (scene.press) press() }
                }
                if (fixture.clocked) startClock() else mainClock.advanceTimeBy(1000)
                waitForIdle()
                val img = mainRoot(fixture.popups).captureToImage().toAwtImage()
                ImageIO.write(img, "png", File(out, "${scene.name}.png"))
                // A forced-state scene is judged at normal.tree.json, which holds no popup, so its
                // popups would not be checked (#206). A popup is opened by a scenario step instead.
                if (fixture.popups.isNotEmpty()) check(roots(fixture.popups, fixture.derivedKeys).popups.isEmpty()) {
                    "${fixture.name}, scene ${scene.name}: a popup is open in a forced-state scene; open it in a scenario step with a snap"
                }
                if (scene.name == "normal") writeTree(fixture, File(out, "normal.tree.json"))
            }
        }
        // Behaviour oracle: interpret every shared scenario (pointer at coordinates through Compose's
        // test input, keys sent to the scene as a window sends them), observe after every step, and
        // capture `snap` steps.
        for (file in scenarioFiles(scenarioRoot, fixture)) {
            val sc = Json.parseToJsonElement(file.readText()).jsonObject
            val name = sc["name"]!!.jsonPrimitive.content
            val popups = mutableListOf<JsonElement>()
            val observations = JsonArray(runScenario(fixture, sc["steps"]!!.jsonArray, out, popups))
            File(out, "steps_$name.json").writeText(Json { prettyPrint = true }.encodeToString(JsonElement.serializer(), observations))
            // The open popups after each step, for the on-screen oracle (#206). Its name starts
            // with steps_, so the golden cache key and the on-screen provenance include it.
            if (fixture.popups.isNotEmpty()) File(out, "steps_$name.popups.json").writeText(JsonArray(popups).toString())
        }
    }
    writeProvenance(outRoot, scenarioRoot, "headless", SCALE.toDouble(), "Compose test density", fixtures.map { it.name },
        buildJsonObject { put("api", "SOFTWARE"); put("info", "Skia CPU raster in runSkikoComposeUiTest, no GPU") })
    println("wrote ${outRoot.absolutePath}")
}

/**
 * [content] with [LocalWindowInfo] reporting [focused]: the headless form of another window taking
 * focus. The test host's own window info always reports a focused window. Compose reads
 * `isWindowFocused` only for text fields (the caret and the text toolbar), so focus and hover are
 * not touched, as on screen, where Compose treats the loss as temporary.
 */
@Composable
fun WindowFocus(focused: Boolean, content: @Composable () -> Unit) {
    val outer = LocalWindowInfo.current
    val info = remember(outer, focused) { object : WindowInfo by outer { override val isWindowFocused = focused } }
    CompositionLocalProvider(LocalWindowInfo provides info, content = content)
}

/** The window activation that a `{"op": "window", "state": ...}` step asks for. */
fun windowActive(step: JsonObject): Boolean = when (val s = step["state"]?.jsonPrimitive?.content) {
    "active" -> true
    "inactive" -> false
    else -> error("a window step needs \"state\": \"active\" or \"inactive\", not $s")
}

/**
 * Plays [steps] on [fixture] and returns one observation per step. For a fixture with popups, it
 * also adds the open popups after each step to [popups] ([popupsJson]).
 */
fun runScenario(fixture: Fixture, steps: JsonArray, out: File, popups: MutableList<JsonElement> = mutableListOf()): List<JsonElement> {
    val obs = mutableListOf<JsonElement>()
    runComposeTest(fixture) {
        fixture.reset()
        checkClockSteps(fixture.name, fixture.clocked, steps)
        if (fixture.clocked) mainClock.autoAdvance = false
        var windowFocused by mutableStateOf(true)
        // Keys go to the scene as a desktop window sends them, so Escape closes a popup (#233).
        val keys = SceneKeys(this)
        setContent { keys.Window { WindowFocus(windowFocused) { NoCaretBlink { fixture.Content() } } } }
        waitForIdle()
        requireContentFillsWindow(fixture.name, fixture.width, fixture.height, fixture.popups, fixture.derivedKeys)
        if (fixture.clocked) startClock()
        // Pointer steps send their input through the main root, which enters the scene's input
        // handler as scene.sendPointerEvent does: the popup layers get it too (SceneKeys.kt).
        fun root() = mainRoot(fixture.popups)
        fun point(step: JsonObject): Offset {
            step["key"]?.jsonPrimitive?.content?.let { k ->
                return nodeWithKey(k, fixture.derivedKeys, fixture.popups).pointerCentre()
            }
            val a = step["at"]!!.jsonArray
            return Offset(a[0].jsonPrimitive.float * SCALE, a[1].jsonPrimitive.float * SCALE)
        }
        checkHeldKeys(steps)
        val held = HeldKeys()
        val spacing = ClickSpacing()
        fun scenarioKey(step: JsonObject) = composeKey(step["name"]!!.jsonPrimitive.content)
        for (el in steps) {
            val step = el.jsonObject
            val op = step["op"]!!.jsonPrimitive.content
            val scrollsBefore = (fixture as? ScrollProbe)?.scrollPositions().orEmpty()
            // A click waits until CLICK_GAP_MS after the last one, so two click steps never make a
            // double click. Moving the clock on would repeat a held key, so a held key refuses it.
            if (clicks(op)) spacing.wait(mainClock.currentTime).takeIf { it > 0 }?.let { w ->
                require(held.pause(w) == w) { "${fixture.name}, step ${obs.size + 1}: a click within ${CLICK_GAP_MS} ms of the last one while a key is held would read as a double click; use a double_click step" }
                mainClock.advanceTimeBy(w)
            }
            when (op) {
                "move" -> { val p = point(step); root().performMouseInput { moveTo(p) } }
                "down" -> { val p = point(step); root().performMouseInput { moveTo(p); press() } }
                "up" -> { val p = point(step); root().performMouseInput { moveTo(p); release() } }
                "click" -> {
                    val p = point(step)
                    val button = when (oracle.clickButton(step)) {
                        oracle.ClickButton.Primary -> androidx.compose.ui.test.MouseButton.Primary
                        oracle.ClickButton.Middle -> androidx.compose.ui.test.MouseButton.Tertiary
                    }
                    // The step's modifier keys go down before the click and up after it, also when it fails.
                    val held = modifierKeys(oracle.stepMods(step))
                    if (held.isNotEmpty()) keys.send { held.forEach { keyDown(it) } }
                    try {
                        root().performMouseInput { moveTo(p); press(button); release(button) }
                    } finally {
                        if (held.isNotEmpty()) keys.send { held.reversed().forEach { keyUp(it) } }
                    }
                }
                // Two primary clicks DOUBLE_CLICK_GAP_MS apart, at one point.
                "double_click" -> {
                    val p = point(step)
                    root().performMouseInput { moveTo(p); click(p); advanceEventTime(DOUBLE_CLICK_GAP_MS); click(p) }
                }
                "key" -> {
                    val key = scenarioKey(step)
                    val held = modifierKeys(oracle.stepMods(step))
                    keys.send {
                        held.forEach { keyDown(it) }
                        try { tap(key) } finally { held.reversed().forEach { keyUp(it) } }
                    }
                }
                "key_down" -> {
                    val key = scenarioKey(step)
                    keys.send { keyDown(key) }
                    held.down(step["name"]!!.jsonPrimitive.content, mainClock.currentTime)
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
                "clock" -> mainClock.advanceTimeBy(clockMs(step), ignoreFrameDuration = true)
                else -> error("unknown op $op")
            }
            if (clicks(op)) spacing.clicked(mainClock.currentTime)
            // A clock step moves the clock only by its own ms.
            if (op != "clock") mainClock.advanceTimeBy(held.pause(500))
            waitForIdle()
            if (op == "wheel") {
                wheelCalibration(scrollsBefore, (fixture as? ScrollProbe)?.scrollPositions().orEmpty(), wheelNotches(step))
                    ?.let { error("${fixture.name}, step ${obs.size + 1}: $it") }
            }
            val focused = focusedKey(fixture.derivedKeys, fixture::focusFlagOnly, fixture.popups)
            if (fixture.popups.isNotEmpty()) popups.add(popupsJson(fixture))
            obs += buildJsonObject {
                fixture.observe(this); put("focused", focused)
                put("window_active", windowFocused)
                // The tracked control that Jewel shows hovered, for fixtures that track their controls.
                fixture.states?.snapshot()?.takeIf { it.isNotEmpty() }?.let { states ->
                    put("hovered", states.toSortedMap().entries.firstOrNull { it.value.hovered }?.key)
                }
            }
            step["snap"]?.jsonPrimitive?.content?.let { snap ->
                ImageIO.write(root().captureToImage().toAwtImage(), "png", File(out, "$snap.png"))
                // The geometry of this frame: a step can move rows (a scroll, an expanded node).
                writeTree(fixture, File(out, "$snap.tree.json"))
            }
        }
    }
    return obs
}

/** The keys that hold [m] down in Compose's test input: the left Shift, Control, Meta (⌘) and Alt. */
private fun modifierKeys(m: oracle.StepMods): List<androidx.compose.ui.input.key.Key> = buildList {
    if (m.shift) add(androidx.compose.ui.input.key.Key.ShiftLeft)
    if (m.ctrl) add(androidx.compose.ui.input.key.Key.CtrlLeft)
    if (m.meta) add(androidx.compose.ui.input.key.Key.MetaLeft)
    if (m.alt) add(androidx.compose.ui.input.key.Key.AltLeft)
}
