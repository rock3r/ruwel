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
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.unit.toSize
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
fun SemanticsNode.toJson(sb: StringBuilder, derived: Map<Int, String> = emptyMap(), popups: List<OpenPopup> = emptyList(), inWindow: Boolean = false,
    window: androidx.compose.ui.geometry.Size? = null) {
    val c = config
    val tag = keyIn(derived)
    // Two parts of the node's accessible name: see accessibleName.
    val text = c.getOrNull(SemanticsProperties.Text)?.merged()
    val description = c.getOrNull(SemanticsProperties.ContentDescription)?.merged()
    val role = nodeRole(c)
    val disabled = c.contains(SemanticsProperties.Disabled)
    // The root's bounds are the window's: a fixture with popups has a larger scene (sceneSize).
    val b = when {
        inWindow -> unclippedBoundsInWindow()
        window != null -> androidx.compose.ui.geometry.Rect(Offset.Zero, window)
        else -> boundsInRoot
    }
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
 * places the content in it, so the popup's bounds are those of its content: the layouts just under
 * the popup's, which hold its nodes. A node can sit inside padding that has no node of its own, as
 * the text in Jewel's tooltip does (#280), so the bounds are the content's, not its nodes'.
 */
fun OpenPopup.toJson(sb: StringBuilder, derived: Map<Int, String>) {
    val b = box.children.map { contentRoot(it).let { c -> androidx.compose.ui.geometry.Rect(c.positionInWindow(), c.size.toSize()) } }
        .reduceOrNull { u, r -> androidx.compose.ui.geometry.Rect(minOf(u.left, r.left), minOf(u.top, r.top), maxOf(u.right, r.right), maxOf(u.bottom, r.bottom)) } ?: box.unclippedBoundsInWindow()
    sb.append("{\"key\":").append(JsonPrimitive(spec.key))
        .append(",\"role\":null,\"text\":null,\"description\":null,\"disabled\":false")
        .append(",\"bounds\":[${b.left / SCALE},${b.top / SCALE},${b.width / SCALE},${b.height / SCALE}]")
        .append(",\"popup\":{\"anchor\":").append(JsonPrimitive(spec.anchor)).append(",\"shadow\":${spec.drawnShadow()}")
        .append(",\"window\":\"${popupWindowKind()}\"}")
        .append(",\"children\":[")
    box.children.forEachIndexed { i, ch -> if (i > 0) sb.append(','); ch.toJson(sb, derived, inWindow = true) }
    sb.append("]}")
}

/** The coordinates of the layout under [OpenPopup.box]'s that holds [node]: the popup's content. */
private fun OpenPopup.contentRoot(node: SemanticsNode): androidx.compose.ui.layout.LayoutCoordinates {
    val popup = box.layoutInfo
    var info: androidx.compose.ui.layout.LayoutInfo = node.layoutInfo
    while (true) {
        val parent = info.parentInfo ?: return node.layoutInfo.coordinates
        if (parent == popup) return info.coordinates
        info = parent
    }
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
    val window = androidx.compose.ui.geometry.Size(fixture.width * SCALE, fixture.height * SCALE)
    if (fixture.popups.isEmpty()) {
        onRoot(useUnmergedTree = false).fetchSemanticsNode().toJson(sb, derivedKeyIds(fixture.derivedKeys), window = window)
    } else {
        val r = roots(fixture.popups, fixture.derivedKeys)
        r.main.toJson(sb, derivedKeyIds(fixture.derivedKeys, fixture.popups), r.popups, window = window)
    }
    return sb.toString()
}

/**
 * The popups after a step, one JSON object per step: `open` holds the open popups as the synthetic
 * nodes of [treeJson], and `window_focused` the focus that the window's own content keeps
 * ([windowFocusedKey]). The on-screen oracle aims at popup controls and checks their state from
 * these (#206), as the popups are closed in `normal.tree.json`.
 *
 * Content that leaves the semantics tree behind a modal popup, as the dialogs fixture's does
 * (#668), keeps its focus: then the focus comes from the fixture's tracked controls, the one that
 * is focused outside the open popups.
 */
fun SemanticsNodeInteractionsProvider.popupsJson(fixture: Fixture): JsonObject {
    val r = roots(fixture.popups, fixture.derivedKeys)
    val derived = derivedKeyIds(fixture.derivedKeys, fixture.popups)
    val open = r.popups.map { p -> Json.parseToJsonElement(StringBuilder().also { p.toJson(it, derived) }.toString()) }
    val inPopups = open.flatMap { keysIn(it) }.toSet()
    val tracked = if (open.isEmpty()) null else fixture.states?.snapshot()?.filter { (key, s) -> s.focused && key !in inPopups }?.keys?.singleOrNull()
    return buildJsonObject {
        put("open", JsonArray(open))
        put("window_focused", windowFocusedKey(fixture.derivedKeys, fixture::focusFlagOnly, fixture.popups) ?: tracked)
    }
}

/** Every `key` in a tree's JSON. */
private fun keysIn(node: JsonElement): List<String> = (node as? JsonObject)?.let { o ->
    listOfNotNull(o["key"]?.jsonPrimitive?.contentOrNull) + o["children"]?.jsonArray.orEmpty().flatMap(::keysIn)
}.orEmpty()

/**
 * Draws one frame of a clocked fixture's paused clock (Clock.kt): its infinite transitions start on
 * this frame, so their play time is 0 here and moves on with the clock steps.
 */
fun SkikoComposeUiTest.startClock() = mainClock.advanceTimeBy(CLOCK_FRAME_MS, ignoreFrameDuration = true)

/**
 * The size of [fixture]'s headless scene, in dp: its window, and for a fixture with popups also
 * [HEADLESS_POPUP_ROOM_DP] past the window's right and bottom edges (#388). A native popup can reach
 * past the window's edge, and Compose's test input reaches only what lies in the scene. The fixture's
 * content keeps the window's size, at the scene's top left ([HeadlessPopups]), and its frames are the
 * window's part of the scene ([windowFrame]).
 */
fun sceneSize(fixture: Fixture): Pair<Int, Int> =
    if (fixture.popups.isEmpty()) fixture.width to fixture.height
    else fixture.width + HEADLESS_POPUP_ROOM_DP to fixture.height + HEADLESS_POPUP_ROOM_DP

fun runComposeTest(fixture: Fixture, block: SkikoComposeUiTest.() -> Unit) = sceneSize(fixture).let { (w, h) ->
    runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(w * SCALE, h * SCALE), density = Density(SCALE), block = block)
}

/** The window's part of a frame of [fixture]'s scene ([sceneSize]). */
fun windowFrame(fixture: Fixture, img: java.awt.image.BufferedImage): java.awt.image.BufferedImage {
    val (w, h) = (fixture.width * SCALE).toInt() to (fixture.height * SCALE).toInt()
    return if (img.width == w && img.height == h) img else img.getSubimage(0, 0, w, h)
}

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
    requireNativePopups()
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
                fixture.popups.forEach { p -> addJsonObject { put("key", p.key); put("anchor", p.anchor); put("shadow", p.drawnShadow()); put("window", popupWindowKind()) } }
            }
            // A clocked fixture's goldens come from this run (#168, Clock.kt). Only clocked
            // fixtures write the field, so the others keep their fixture.json.
            if (fixture.clocked) put("clocked", true)
            // The derived keys that name a node by its place (`DerivedKey.unnamed`), such as a link in
            // a text: the judge leaves them to the tree, as their glyphs are their parent's text.
            val treeOnly = fixture.derivedKeys.filter { it.unnamed != null }.map { it.key }
            if (treeOnly.isNotEmpty()) putJsonArray("tree_only") { treeOnly.forEach { add(it) } }
        }.toString())
        for (scene in fixture.scenes) {
            runComposeTest(fixture) {
                // A clocked fixture's scene shows its animations' first frame.
                if (fixture.clocked) require(scene.key == null) { "${fixture.name}, scene ${scene.name}: a clocked fixture's scene can't hover or press, its clock stays paused" }
                if (fixture.clocked) mainClock.autoAdvance = false
                setContent { HeadlessPopups(fixture.width, fixture.height) { NoCaretBlink { fixture.Content() } } }
                waitForIdle()
                requireContentFillsWindow(fixture.name, sceneSize(fixture).first, sceneSize(fixture).second, fixture.popups, fixture.derivedKeys)
                scene.key?.let { k ->
                    val c = nodeWithKey(k, fixture.derivedKeys, fixture.popups).pointerCentre()
                    mainRoot(fixture.popups).performMouseInput { moveTo(c); if (scene.press) press() }
                }
                if (fixture.clocked) startClock() else mainClock.advanceTimeBy(1000)
                waitForIdle()
                val img = windowFrame(fixture, mainRoot(fixture.popups).captureToImage().toAwtImage())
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
            val observations = JsonArray(runScenario(fixture, sc["steps"]!!.jsonArray, out, popups, name))
            File(out, "steps_$name.json").writeText(Json { prettyPrint = true }.encodeToString(JsonElement.serializer(), observations))
            // The open popups after each step, for the on-screen oracle (#206). Its name starts
            // with steps_, so the golden cache key and the on-screen provenance include it.
            if (fixture.popups.isNotEmpty()) File(out, "steps_$name.popups.json").writeText(JsonArray(popups).toString())
        }
    }
    writeProvenance(outRoot, scenarioRoot, "headless", SCALE.toDouble(), "Compose test density", fixtures.map { it.name },
        buildJsonObject { put("api", "SOFTWARE"); put("info", "Skia CPU raster in runSkikoComposeUiTest, no GPU") },
        popups = popupsRecord(HEADLESS_POPUP_RENDERER))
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
/**
 * The default for [SCENARIO_TIMEOUT_S]. On the test Mac, in the owner's desktop session, the
 * `held_keys` scenario of `split_buttons` takes longer than 300 s, the old default, and finishes
 * within 900 s.
 */
const val DEFAULT_SCENARIO_TIMEOUT_S: Long = 900

/**
 * How long one scenario may run, in seconds: `oracle.scenarioTimeout` (default
 * [DEFAULT_SCENARIO_TIMEOUT_S]). A scenario that Compose never lets get idle would otherwise block
 * the run for hours (#472).
 */
val SCENARIO_TIMEOUT_S: Long = System.getProperty("oracle.scenarioTimeout")?.toLongOrNull() ?: DEFAULT_SCENARIO_TIMEOUT_S

/**
 * Runs [block] and stops the process with exit code 3 when it takes longer than [seconds], naming
 * [what] and the step that [step] reports. A hung Compose test cannot be interrupted, so the
 * watchdog halts the JVM; the run then writes no provenance record, and nothing reuses its outputs.
 */
fun <T> withScenarioTimeout(what: String, seconds: Long = SCENARIO_TIMEOUT_S, step: () -> String,
                            onTimeout: (String) -> Unit = { System.err.println(it); System.err.flush(); Runtime.getRuntime().halt(3) },
                            block: () -> T): T {
    val done = java.util.concurrent.CountDownLatch(1)
    val watchdog = Thread({
        if (!done.await(seconds, java.util.concurrent.TimeUnit.SECONDS)) {
            onTimeout("ERROR: $what did not finish in $seconds s; it was at ${step()}. " +
                "Compose never got idle there. Set -Doracle.scenarioTimeout=<seconds> to wait longer.")
        }
    }, "scenario-watchdog").apply { isDaemon = true; start() }
    try {
        return block()
    } finally {
        done.countDown()
        watchdog.join()
    }
}

fun runScenario(fixture: Fixture, steps: JsonArray, out: File, popups: MutableList<JsonElement> = mutableListOf(),
                name: String = "scenario"): List<JsonElement> {
    val obs = mutableListOf<JsonElement>()
    var at = "the start"
    withScenarioTimeout("${fixture.name}, scenario $name", step = { at }) {
    runComposeTest(fixture) {
        fixture.reset()
        val player = ScenarioPlayer(this, fixture)
        player.check(steps)
        player.setContent()
        requireContentFillsWindow(fixture.name, sceneSize(fixture).first, sceneSize(fixture).second, fixture.popups, fixture.derivedKeys)
        player.startClock()
        fun root() = mainRoot(fixture.popups)
        for ((i, el) in steps.withIndex()) {
            val step = el.jsonObject
            at = "step ${i + 1} (${step["op"]?.jsonPrimitive?.content})"
            player.perform(step)
            val focused = focusedKey(fixture.derivedKeys, fixture::focusFlagOnly, fixture.popups)
            if (fixture.popups.isNotEmpty()) popups.add(popupsJson(fixture))
            obs += buildJsonObject {
                fixture.observe(this); put("focused", focused)
                put("window_active", player.windowFocused)
                // The menu item that Jewel shows hovered or, for fixtures that track their controls, the
                // tracked control.
                val item = hoveredMenuItem(fixture.derivedKeys, fixture.popups)
                if (item != null) put("hovered", item)
                else fixture.states?.snapshot()?.takeIf { it.isNotEmpty() }?.let { states ->
                    put("hovered", states.toSortedMap().entries.firstOrNull { it.value.hovered }?.key)
                }
            }
            step["snap"]?.jsonPrimitive?.content?.let { snap ->
                ImageIO.write(windowFrame(fixture, root().captureToImage().toAwtImage()), "png", File(out, "$snap.png"))
                // The geometry of this frame: a step can move rows (a scroll, an expanded node).
                writeTree(fixture, File(out, "$snap.tree.json"))
            }
        }
    }
    }
    return obs
}
