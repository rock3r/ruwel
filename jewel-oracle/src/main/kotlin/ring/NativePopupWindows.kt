// The on-screen oracle's native popups (#388). Jewel draws each popup in a window of its own when
// JewelFlags.useCustomPopupRenderer is on (oracle/NativePopups.kt). In a standalone app, Jewel's own
// `Window` provides the renderer that does it, JDialogRenderer, and the window's component. The
// oracle opens a plain Compose window, so [NativePopupHost] provides both, as Jewel's `Window` does
// (int-ui-standalone's window/Window.kt, ProvideComponent).
//
// Each open popup is then an undecorated window (a JDialog, or a JWindow for a popup that takes no
// focus) owned by the oracle window or by another popup. The oracle sends
// pointer events to it (Synthetic), captures it as a frame of its own, and checks that it lies where
// the headless run placed it (OnScreenOracle.kt).
package ring

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.awt.ComposeWindow
import javax.swing.JComponent
import javax.swing.RootPaneContainer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.add
import org.jetbrains.jewel.foundation.LocalComponent
import org.jetbrains.jewel.ui.component.LocalPopupRenderer
import org.jetbrains.jewel.ui.component.PopupRenderer

/** Jewel's renderer for popups in windows of their own. It is internal to Jewel, so it is read by name. */
private const val JDIALOG_RENDERER = "org.jetbrains.jewel.intui.standalone.popup.JDialogRenderer"

/** What drew the on-screen oracle's popups, for the provenance record. */
const val ON_SCREEN_POPUP_RENDERER = "JDialogRenderer: an undecorated JDialog per focusable popup and a JWindow per other popup, with Compose interop blending"

/** Jewel's JDialogRenderer, the object Jewel's standalone `Window` provides as [LocalPopupRenderer]. */
fun jDialogRenderer(): PopupRenderer =
    Class.forName(JDIALOG_RENDERER).getField("INSTANCE").get(null) as? PopupRenderer
        ?: error("$JDIALOG_RENDERER is not a PopupRenderer: Jewel changed how it renders native popups")

/**
 * Fails unless JDialogRenderer will open a window for each popup. It falls back to the in-window
 * popup, with only a log warning, unless the JVM is the JetBrains Runtime or Compose's interop
 * blending is on. The oracle always runs with blending, on any JDK (build.gradle.kts).
 */
fun requireNativePopupWindows() {
    oracle.requireNativePopups()
    check(System.getProperty("compose.interop.blending") == "true") {
        "compose.interop.blending is not true: Jewel's JDialogRenderer would draw the popups in the window. " +
            "Run the on-screen oracle through Gradle (onScreenOracle), which sets it."
    }
    jDialogRenderer()
}

/**
 * [content] with Jewel's native popups in [window]: [LocalComponent] is the window's Compose
 * component, and [LocalPopupRenderer] is JDialogRenderer, as Jewel's standalone `Window` provides
 * them. With [simulatedFocus] (the capture without OS focus), JDialogRenderer goes inside
 * [oracle.SimulatedAppSwitchRenderer], which closes the popups on the simulated app switch as
 * JDialogRenderer closes them on a real one (#623).
 */
@Composable
fun NativePopupHost(window: ComposeWindow, simulatedFocus: Boolean = false, content: @Composable () -> Unit) {
    val component = androidx.compose.runtime.remember(window) { window.contentPane.components.filterIsInstance<JComponent>().first() }
    val renderer = androidx.compose.runtime.remember(simulatedFocus) {
        jDialogRenderer().let { if (simulatedFocus) oracle.SimulatedAppSwitchRenderer(it) else it }
    }
    CompositionLocalProvider(LocalComponent provides component, LocalPopupRenderer provides renderer, content = content)
}

/**
 * The open native popups of [owner], topmost last: the windows it owns, and the windows they own in
 * turn, that show and have a size. Jewel 0.43's JDialogRenderer opens a `JDialog` for a focusable
 * popup and a `JWindow` for one that is not focusable, such as a tooltip. A popup opened from
 * inside another popup, such as a submenu, is owned by that popup's window. Jewel keeps a tooltip's
 * popup open, empty, once it has hidden its content (#280); its window then has no size.
 */
fun popupWindows(owner: java.awt.Window): List<java.awt.Window> =
    owner.ownedWindows.filter { it is RootPaneContainer && it.isShowing && it.width > 0 && it.height > 0 }
        .flatMap { listOf(it) + popupWindows(it) }

/** The content of the popup window [popup], which holds its ComposePanel. */
val java.awt.Window.popupContent: java.awt.Container get() = (this as RootPaneContainer).contentPane

/** A popup window's rectangle in pt, relative to the main window's content. */
data class PopupRect(val x: Int, val y: Int, val w: Int, val h: Int) {
    fun json(): kotlinx.serialization.json.JsonArray = kotlinx.serialization.json.buildJsonArray { add(x); add(y); add(w); add(h) }
    val bounds: List<Float> get() = listOf(x.toFloat(), y.toFloat(), w.toFloat(), h.toFloat())
}

/** [popup]'s rectangle relative to [window]'s content, in pt. */
fun popupRect(window: ComposeWindow, popup: java.awt.Window): PopupRect {
    val o = window.contentPane.locationOnScreen
    val c = popup.popupContent
    val p = c.locationOnScreen
    return PopupRect(p.x - o.x, p.y - o.y, c.width, c.height)
}

/**
 * Names the native popups [rects] by the headless run's open popups [expected] (key and box in pt,
 * relative to the window): each native popup is the expected one whose box it matches, within
 * [tolerance] pt on each edge. JDialogRenderer rounds the popup's position and size down to whole
 * points, and the headless box can lie on a half point at 2x, hence the tolerance of one point.
 * Returns the key of each rect, in order, or the problems.
 */
fun namePopups(rects: List<PopupRect>, expected: List<Pair<String, Control>>, tolerance: Float = 1f): Result<List<String>> {
    val problems = mutableListOf<String>()
    fun near(r: PopupRect, c: Control) = kotlin.math.abs(r.x - c.x) <= tolerance && kotlin.math.abs(r.y - c.y) <= tolerance &&
        kotlin.math.abs(r.x + r.w - (c.x + c.w)) <= tolerance && kotlin.math.abs(r.y + r.h - (c.y + c.h)) <= tolerance
    val names = rects.map { r ->
        val m = expected.filter { (_, c) -> near(r, c) }
        when (m.size) {
            1 -> m.single().first
            0 -> { problems += "a native popup at ${r.json()} matches no popup of the headless run (${expected.joinToString { (k, c) -> "$k at [${c.x}, ${c.y}, ${c.w}, ${c.h}]" }})"; "" }
            else -> { problems += "a native popup at ${r.json()} matches ${m.size} popups of the headless run: ${m.joinToString { it.first }}"; "" }
        }
    }
    val missing = expected.map { it.first }.filter { it !in names }
    if (missing.isNotEmpty()) problems += "the headless run has popups open that are not on screen: ${missing.joinToString()}"
    val twice = names.filter { it.isNotEmpty() }.groupBy { it }.filterValues { it.size > 1 }.keys
    if (twice.isNotEmpty()) problems += "more than one native popup matches ${twice.joinToString()}"
    return if (problems.isEmpty()) Result.success(names) else Result.failure(IllegalStateException(problems.joinToString("; ")))
}

/**
 * How far a run's popups reach past its window, in pt, on each side: the boxes of every popup the
 * headless run opened, against a window of [width] × [height] pt. The oracle opens the window where
 * the screen holds these too, so that no native popup moves because of the screen's edge.
 */
data class Reach(val left: Int, val top: Int, val right: Int, val bottom: Int)

fun popupReach(boxes: List<Control>, width: Int, height: Int): Reach = Reach(
    left = boxes.maxOfOrNull { -it.x }?.let { kotlin.math.ceil(it).toInt() }?.coerceAtLeast(0) ?: 0,
    top = boxes.maxOfOrNull { -it.y }?.let { kotlin.math.ceil(it).toInt() }?.coerceAtLeast(0) ?: 0,
    right = boxes.maxOfOrNull { it.x + it.w - width }?.let { kotlin.math.ceil(it).toInt() }?.coerceAtLeast(0) ?: 0,
    bottom = boxes.maxOfOrNull { it.y + it.h - height }?.let { kotlin.math.ceil(it).toInt() }?.coerceAtLeast(0) ?: 0,
)

/**
 * The `<snap>.popups.json` of a snap of a fixture with popups: [window] says where the popups are
 * drawn (`native`: each in a frame of its own; `in_frame`: inside the snap's own frame, for a clocked
 * scene), and [popups] holds one entry per open popup: its key, its rectangle in pt relative to the
 * main window's content, and the file of its frame (null when it is in the snap's frame).
 */
fun popupFramesJson(window: String, popups: List<Triple<String, List<Float>, String?>>): JsonObject = buildJsonObject {
    put("window", window)
    putJsonArray("popups") {
        popups.forEach { (key, b, frame) ->
            add(buildJsonObject {
                put("key", key)
                putJsonArray("bounds") { b.forEach { add(it) } }
                put("frame", frame)
            })
        }
    }
}

/** The NSWindow of the popup window [dialog], from the Skiko layer of its ComposePanel, for [ScreenCapture]. */
fun nsWindowOf(dialog: java.awt.Window): Long {
    fun layers(c: java.awt.Component): List<org.jetbrains.skiko.SkiaLayer> =
        listOfNotNull(c as? org.jetbrains.skiko.SkiaLayer) + ((c as? java.awt.Container)?.components?.flatMap(::layers) ?: emptyList())
    val layer = layers(dialog).firstOrNull() ?: error("the popup window has no SkiaLayer")
    return layer.windowHandle.also { check(it != 0L) { "the popup window has no native window yet" } }
}

/** Has Skia draw a new frame in every Skiko layer of [c]. */
fun redraw(c: java.awt.Component) {
    (c as? org.jetbrains.skiko.SkiaLayer)?.needRedraw()
    (c as? java.awt.Container)?.components?.forEach(::redraw)
}
