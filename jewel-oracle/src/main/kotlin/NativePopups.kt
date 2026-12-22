// Native popups (#388). Ruwel draws every popup, menu and tooltip in a native window of its own
// (epic #8). So the oracle runs Jewel with `JewelFlags.useCustomPopupRenderer` on, and Jewel then
// draws its popups the same way. The build sets the flag once for every oracle JVM, through the
// system property `jewel.customPopupRender` (build.gradle.kts). [requireNativePopups] fails a run
// that starts without it, so no golden comes from in-window popups by mistake.
//
// What the flag changes in Jewel 0.43 (docs/NATIVE_POPUPS.md has the details and the sources):
// - Jewel's `Popup` asks `LocalPopupRenderer` for the popup. In a window, the on-screen oracle
//   provides Jewel's own `JDialogRenderer`: each popup is an undecorated JDialog (a focusable popup)
//   or JWindow (any other popup) that holds a ComposePanel (ring/NativePopupWindows.kt).
// - `Modifier.popupShadowAndBorder` draws nothing: no in-content shadow and no border (JEWEL-1481).
//   macOS draws the window's shadow (the `Window.shadow` client property).
// - The popup is placed on the screen, not in the window: its position provider gets the screen's
//   size, so a popup can reach past the window's edge.
//
// The headless oracle has no window and no screen. [VirtualScreenPopupRenderer] keeps Compose's
// in-window popup, but places it as the native one: on a large virtual screen around the window,
// without clipping it to the window, and with the pointer outside it reaching the window's content.
// The popup's box in the tree is then the native popup's rectangle relative to the main window.
package oracle

import androidx.compose.foundation.shape.CornerSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.unit.dp
import kotlin.math.floor
import kotlinx.coroutines.launch
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.JewelFlags
import org.jetbrains.jewel.ui.component.LocalPopupRenderer
import org.jetbrains.jewel.ui.component.PopupRenderer

/** The system property that sets `JewelFlags.useCustomPopupRenderer` when the JVM starts. */
const val NATIVE_POPUPS_PROPERTY = "jewel.customPopupRender"

/**
 * How far the virtual screen reaches past the window on every side, in dp. No popup of a fixture
 * reaches this far, so no popup flips or moves because of the virtual screen's edge. The on-screen
 * oracle opens its window where the screen leaves room for every popup of the run (OnScreenOracle.kt),
 * so a native popup does not move because of the real screen's edge either.
 */
const val VIRTUAL_SCREEN_MARGIN_DP = 1000

/**
 * How far the headless scene of a fixture with popups reaches past the window's right and bottom
 * edges, in dp (Main.kt, sceneSize). Compose's test input reaches only points in the scene, and a
 * native popup can lie past the window's edge, for example a submenu near the window's end.
 */
const val HEADLESS_POPUP_ROOM_DP = 400

/** Whether Jewel draws its popups in native windows: `JewelFlags.useCustomPopupRenderer`. */
@OptIn(ExperimentalJewelApi::class)
fun nativePopupsOn(): Boolean = JewelFlags.useCustomPopupRenderer

/**
 * Fails unless Jewel draws its popups in native windows. The build sets the flag through
 * [NATIVE_POPUPS_PROPERTY] for every oracle JVM; a run without it would make in-window goldens.
 */
fun requireNativePopups() {
    check(nativePopupsOn()) {
        "JewelFlags.useCustomPopupRenderer is off: the oracle renders popups in native windows (#388). " +
            "Run it through Gradle, which sets -D$NATIVE_POPUPS_PROPERTY=true."
    }
}

/**
 * The `window` of a popup in the tree and in fixture.json: `native` when the popup is a window of
 * its own, `in_window` when Jewel draws it inside the main window.
 */
fun popupWindowKind(): String = if (nativePopupsOn()) "native" else "in_window"

/**
 * The shadow that Jewel draws around the popup inside the frame that holds it, in dp: the tree's
 * `shadow`, which the comparator grows the popup's box by. A native popup has none: Jewel's
 * `popupShadowAndBorder` draws nothing when the flag is on, and macOS draws the window's shadow
 * outside the window, where no frame holds it. [PopupSpec.shadow] keeps Jewel's metric.
 */
fun PopupSpec.drawnShadow(): Float = if (nativePopupsOn()) 0f else shadow

/**
 * The `popups` of a provenance record: the popup mode the outputs were made in. [renderer] names
 * what drew the popups, which differs between the headless and the on-screen oracle.
 */
fun popupsRecord(renderer: String): JsonObject = buildJsonObject {
    put("mode", if (nativePopupsOn()) "native" else "in_window")
    put("jewel_flag", "JewelFlags.useCustomPopupRenderer")
    put("use_custom_popup_renderer", nativePopupsOn())
    put("renderer", renderer)
    put("interop_blending", System.getProperty("compose.interop.blending"))
}

/** What drew the headless oracle's popups, for [popupsRecord]. */
const val HEADLESS_POPUP_RENDERER =
    "Compose in-window popup, placed as JDialogRenderer places it on a virtual screen ${VIRTUAL_SCREEN_MARGIN_DP} dp past each window edge, not clipped to the window"

/**
 * A position provider that places a popup as on a screen that reaches [margin] px past the window
 * ([window] px) on every side, with the window at ([margin], [margin]) on it. Jewel's native renderer
 * gives its position provider the anchor on the screen and the screen's size (JDialogRenderer's
 * `JPopupMeasurePolicy`); this one does the same, then returns the position relative to the window.
 * Compose's own window size is not used: the headless scene can be larger than the window.
 * [wholePoints] rounds the place down to a whole point.
 */
class OnVirtualScreen(private val inner: PopupPositionProvider, private val margin: Int, private val window: IntSize, private val wholePoints: Boolean = false) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val origin = IntOffset(margin, margin)
        val screen = IntSize(window.width + 2 * margin, window.height + 2 * margin)
        val at = inner.calculatePosition(anchorBounds.translate(origin), screen, layoutDirection, popupContentSize) - origin
        return if (wholePoints) IntOffset(wholePoints(at.x), wholePoints(at.y)) else at
    }

    override fun equals(other: Any?) = other is OnVirtualScreen && other.inner == inner && other.margin == margin && other.window == window && other.wholePoints == wholePoints
    override fun hashCode() = ((31 * inner.hashCode() + margin) * 31 + window.hashCode()) * 31 + wholePoints.hashCode()
}

/** [px] rounded down to a whole point at [SCALE], as JDialogRenderer places and sizes its window. */
private fun wholePoints(px: Int): Int = (floor(px / SCALE) * SCALE).toInt()

/** Draws only what a window of the content's size, rounded down to whole points, shows. */
private fun Modifier.cutToWholePoints(): Modifier = drawWithContent {
    clipRect(right = wholePoints(size.width.toInt()).toFloat(), bottom = wholePoints(size.height.toInt()).toFloat()) { this@drawWithContent.drawContent() }
}

/**
 * The properties of the in-window popup that stands for a native one. A native popup is not clipped
 * to the window ([PopupProperties.clippingEnabled] off). A pointer event outside it reaches the
 * window's content, as the popup window grabs no pointer ([PopupProperties.consumePointerInputOutside]
 * off). A focusable popup that a click outside dismisses is dismissed by [OutsideReleases] after the
 * click, as JDialogRenderer does ([dismissedAfterClick]), so Compose must not dismiss it on the press.
 */
@OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
fun asNative(p: PopupProperties): PopupProperties = PopupProperties(
    focusable = p.focusable,
    dismissOnBackPress = p.dismissOnBackPress,
    dismissOnClickOutside = p.dismissOnClickOutside && !dismissedAfterClick(p),
    clippingEnabled = false,
    usePlatformDefaultWidth = p.usePlatformDefaultWidth,
    usePlatformInsets = p.usePlatformInsets,
    consumePointerInputOutside = false,
)

/**
 * Whether JDialogRenderer dismisses this popup after a click outside it, not on the press: it
 * dismisses a focusable popup when a button comes up in its owner window outside it, after the
 * window has handled the click (`shouldDeferDismissOnMouseReleased`, then `invokeLater`). So a click
 * on the button that opened a menu reaches the button first, then closes the menu. It dismisses a
 * popup that is not focusable when a button goes down outside it, before the window handles the press.
 */
fun dismissedAfterClick(p: PopupProperties): Boolean = p.focusable && p.dismissOnClickOutside

/**
 * The button presses and releases of one window's content, passed to the popups that a click
 * outside dismisses ([dismissedAfterClick]) and that this window owns, directly or through other
 * popups. The main window has one; each popup has one for its own content ([child]). A window's
 * content gets a pointer event only outside every popup above it, since a popup's layer takes the
 * events over it.
 *
 * As Jewel 0.43's `PopupOutsidePressTracker`, a popup is dismissed by a release only when it saw the
 * press of the same button outside it while it was open. So the release of the right button that
 * opened a context menu does not close it. JDialogRenderer dismisses a popup for a click in any
 * window of its owner chain: a click in the main window reaches every popup, and a click in a menu
 * reaches its submenus (`isInWindowOwnerChainOf`).
 */
class OutsideReleases {
    class Listener internal constructor(internal val dismiss: () -> Unit) { internal val pending = mutableSetOf<Int>() }
    private val listeners = mutableListOf<Listener>()
    private val children = mutableListOf<OutsideReleases>()
    fun add(dismiss: () -> Unit): Listener = Listener(dismiss).also { listeners += it }
    fun remove(l: Listener) { listeners -= l }
    /** The scope of a popup that this window owns, for the popup's own content. */
    fun child(): OutsideReleases = OutsideReleases().also { children += it }
    fun removeChild(c: OutsideReleases) { children -= c }
    private fun all(): List<Listener> = listeners + children.flatMap { it.all() }
    fun pressed(button: Int) = all().forEach { it.pending += button }
    fun released(button: Int) = all().filter { it.pending.remove(button) }.forEach { it.dismiss() }
}

private val LocalOutsideReleases = staticCompositionLocalOf<OutsideReleases?> { null }

/** [content], with its button presses and releases passed to [releases] (Final pass, after the content). */
@Composable
@OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
private fun ReportingClicks(releases: OutsideReleases, modifier: Modifier, content: @Composable () -> Unit) {
    Box(
        modifier.pointerInput(releases) {
            awaitPointerEventScope {
                while (true) {
                    val e = awaitPointerEvent(PointerEventPass.Final)
                    val button = e.button?.index ?: 0
                    if (e.type == PointerEventType.Press) releases.pressed(button)
                    if (e.type == PointerEventType.Release) releases.released(button)
                }
            }
        },
        propagateMinConstraints = true,
    ) {
        CompositionLocalProvider(LocalOutsideReleases provides releases, content = content)
    }
}

/**
 * The input mode of one native popup. JDialogRenderer gives each popup a ComposePanel, a Compose
 * scene of its own with its own `InputModeManager`, which starts in [InputMode.Keyboard] and turns
 * to [InputMode.Touch] when a button goes down in the popup ([pressSetsTouch]). A pointer that only
 * moves over the popup leaves it as it is. Measured on screen (#388, `popup_submenus/dismissal`): an
 * item activated with Enter after the pointer only moved onto it closes the menu in the Keyboard
 * mode, and a clicked item in the Touch mode. Jewel's own requests (arrow keys) set it too.
 */
class PopupInputMode : InputModeManager {
    private var mode by mutableStateOf(InputMode.Keyboard)
    override val inputMode: InputMode get() = mode
    override fun requestInputMode(inputMode: InputMode): Boolean { mode = inputMode; return true }
}

/** A button going down in this node sets [mode] to [InputMode.Touch], before the content sees it. */
private fun Modifier.pressSetsTouch(mode: PopupInputMode): Modifier = pointerInput(mode) {
    awaitPointerEventScope {
        while (true) {
            val e = awaitPointerEvent(PointerEventPass.Initial)
            if (e.type == PointerEventType.Press) mode.requestInputMode(InputMode.Touch)
        }
    }
}

/**
 * The headless oracle's popup renderer: Compose's in-window popup, placed and given the pointer as
 * Jewel's native popup ([OnVirtualScreen], [asNative], [OutsideReleases]). Like Jewel's in-window
 * path, a dismissal reports [InputMode.Touch]; a key that dismisses goes through the popup's own key
 * handling.
 *
 * It overrides the overload without an input mode. Jewel calls the overload with one, whose default
 * parameter the Compose compiler of this build lowers differently from Jewel's (an override of it is
 * never called). That overload's own body passes the call on to this one, reporting the pointer mode.
 */
/**
 * What Jewel's JDialogRenderer does when another application takes the focus (#623): every open popup
 * that a press outside would close gets `onDismissRequest(InputMode.Keyboard)`
 * (`shouldDismissOnApplicationSwitch`: `WINDOW_LOST_FOCUS` with no opposite window, for the popup's
 * window or a window that owns it). A real app switch sends that AWT event. The headless oracle and
 * the on-screen capture without OS focus only simulate the switch: they make [LocalWindowInfo]
 * report the window unfocused ([WindowFocus]). So a popup that sees the window lose its focus that
 * way dismisses itself here, as JDialogRenderer would. A popup that opens while the window is
 * unfocused stays, as JDialogRenderer's listener sees no focus loss for it.
 */
@Composable
fun DismissOnSimulatedAppSwitch(properties: PopupProperties, onDismissRequest: ((InputMode) -> Unit)?) {
    val focused = LocalWindowInfo.current.isWindowFocused
    val dismiss by rememberUpdatedState(onDismissRequest)
    val was = remember { booleanArrayOf(focused) }
    LaunchedEffect(focused) {
        if (was[0] && !focused && properties.dismissOnClickOutside) dismiss?.invoke(InputMode.Keyboard)
        was[0] = focused
    }
}

/**
 * Jewel's JDialogRenderer, for the on-screen capture without OS focus: the window's focus is
 * simulated there, so [DismissOnSimulatedAppSwitch] stands in for the app switch that
 * JDialogRenderer would see (#623). With real focus changes, JDialogRenderer sees the real switch
 * and this wrapper is not used.
 */
class SimulatedAppSwitchRenderer(private val inner: PopupRenderer) : PopupRenderer {
    @Composable
    override fun Popup(
        popupPositionProvider: PopupPositionProvider,
        properties: PopupProperties,
        onDismissRequest: ((inputMode: InputMode) -> Unit)?,
        onPreviewKeyEvent: ((KeyEvent) -> Boolean)?,
        onKeyEvent: ((KeyEvent) -> Boolean)?,
        cornerSize: CornerSize,
        windowShape: ((IntSize) -> java.awt.Shape)?,
        content: @Composable () -> Unit,
    ) {
        DismissOnSimulatedAppSwitch(properties, onDismissRequest)
        inner.Popup(popupPositionProvider, properties, onDismissRequest, onPreviewKeyEvent, onKeyEvent, cornerSize, windowShape, content)
    }
}

/**
 * [wholePoints]: as JDialogRenderer's window, whose place and size are rounded down to whole points
 * and which cuts its content (#550). The popup keeps the size of its content; only what is drawn is cut.
 */
class VirtualScreenPopupRenderer(private val margin: Int, private val window: IntSize, private val wholePoints: Boolean = false) : PopupRenderer {
    /**
     * The overload that Jewel calls, with the dismissal's input mode: the window's simulated loss of
     * focus dismisses the popup in Keyboard ([DismissOnSimulatedAppSwitch], #623). Every other
     * dismissal goes through the overload below, in Touch.
     */
    @Composable
    override fun Popup(
        popupPositionProvider: PopupPositionProvider,
        properties: PopupProperties,
        onDismissRequest: ((inputMode: InputMode) -> Unit)?,
        onPreviewKeyEvent: ((KeyEvent) -> Boolean)?,
        onKeyEvent: ((KeyEvent) -> Boolean)?,
        cornerSize: CornerSize,
        windowShape: ((IntSize) -> java.awt.Shape)?,
        content: @Composable () -> Unit,
    ) {
        DismissOnSimulatedAppSwitch(properties, onDismissRequest)
        val touch: (() -> Unit)? = onDismissRequest?.let { d -> { d(InputMode.Touch) } }
        @Suppress("DEPRECATION")
        Popup(popupPositionProvider, properties, touch, onPreviewKeyEvent, onKeyEvent, cornerSize, windowShape, content)
    }

    @Suppress("OVERRIDE_DEPRECATION")
    @Composable
    override fun Popup(
        popupPositionProvider: PopupPositionProvider,
        properties: PopupProperties,
        onDismissRequest: (() -> Unit)?,
        onPreviewKeyEvent: ((KeyEvent) -> Boolean)?,
        onKeyEvent: ((KeyEvent) -> Boolean)?,
        cornerSize: CornerSize,
        windowShape: ((IntSize) -> java.awt.Shape)?,
        content: @Composable () -> Unit,
    ) {
        val provider = remember(popupPositionProvider, margin, window, wholePoints) { OnVirtualScreen(popupPositionProvider, margin, window, wholePoints) }
        val dismiss by rememberUpdatedState(onDismissRequest)
        val releases = LocalOutsideReleases.current
        if (releases != null && dismissedAfterClick(properties)) {
            val scope = rememberCoroutineScope()
            DisposableEffect(releases) {
                // As JDialogRenderer's invokeLater: after the window has handled the click.
                val l = releases.add { scope.launch { dismiss?.invoke() } }
                onDispose { releases.remove(l) }
            }
        }
        // The popup's own content: the popups it owns, such as a submenu, see its clicks.
        val own = if (releases != null) remember(releases) { releases.child() } else null
        if (releases != null && own != null) DisposableEffect(releases, own) { onDispose { releases.removeChild(own) } }
        androidx.compose.ui.window.Popup(
            popupPositionProvider = provider,
            onDismissRequest = onDismissRequest,
            properties = asNative(properties),
            onPreviewKeyEvent = onPreviewKeyEvent,
            onKeyEvent = onKeyEvent,
        ) {
            // As in a native popup, whose ComposePanel is a scene of its own: its own input mode.
            val mode = remember { PopupInputMode() }
            CompositionLocalProvider(LocalInputModeManager provides mode) {
                Box(Modifier.pressSetsTouch(mode).then(if (wholePoints) Modifier.cutToWholePoints() else Modifier), propagateMinConstraints = true) {
                    if (own != null) ReportingClicks(own, Modifier, content) else content()
                }
            }
        }
    }
}

/**
 * [content] in a window of [width] × [height] dp, with the headless oracle's popups:
 * [VirtualScreenPopupRenderer] at [SCALE] px per dp, with the button releases of the window's content
 * passed to the popups ([OutsideReleases]). The content keeps the window's size at the scene's top
 * left when the scene is larger (Main.kt, sceneSize). Both headless entry points (Main.kt and
 * ScenarioPlayer) compose fixtures inside it. [wholePoints] is for a scene that is captured on
 * screen, whose popups stand for windows (ring/ClockedScene.kt).
 */
@Composable
fun HeadlessPopups(width: Int, height: Int, wholePoints: Boolean = false, content: @Composable () -> Unit) {
    val renderer = remember(width, height, wholePoints) {
        VirtualScreenPopupRenderer((VIRTUAL_SCREEN_MARGIN_DP * SCALE).toInt(), IntSize((width * SCALE).toInt(), (height * SCALE).toInt()), wholePoints)
    }
    val releases = remember { OutsideReleases() }
    // The scene's top left; the content gets the window's size, as a fixed constraint.
    Box(Modifier.fillMaxSize()) {
        ReportingClicks(releases, Modifier.size(width.dp, height.dp)) {
            CompositionLocalProvider(LocalPopupRenderer provides renderer, content = content)
        }
    }
}
