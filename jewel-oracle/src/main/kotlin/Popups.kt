// In-window popups (#206). Compose draws a Popup inside the window by default, and Jewel's popups
// (PopupContainer, menus, combo box lists) use it. In a Compose test, each open popup is a separate
// semantics root. A fixture declares the popups it opens (Fixture.popups); the oracle then dumps
// every root: the main root as before, with one node per open popup appended to its children. That
// node is synthetic: it carries the popup's key, the popup's box as its bounds (in the window), and
// a `popup` field with the key of the control it is anchored to and the reach of its shadow. The
// popup's own nodes are its children. Ruwel draws a popup in the one window, under an element keyed
// with the popup's key, so both trees have the same shape.
package oracle

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onRoot

/**
 * An in-window popup that a fixture opens. [key] names the popup in both trees, and [anchor] is the
 * key of the control it is anchored to. [shadow] is the shadow's size in dp (Jewel's
 * `PopupContainerMetrics.shadowSize`, 0 for none): the pixel check grows the popup's box by it, as
 * Jewel draws the shadow outside the box. [marker] is the test tag of a node inside the popup, or a
 * derived key whose parent is this popup: the popup holds a node with that key's role and name. A
 * submenu's content takes no modifier, and Compose drops the tags inside the items it merges, so
 * its items' derived keys mark it (#256). The marker tells the popups apart when a fixture declares
 * more than one; with one popup it can be null.
 * [focusable] says whether the popup is focusable, as Jewel's `PopupContainer` is by default
 * (`PopupProperties(focusable = true)`). A focusable popup takes the pointer outside it too, so
 * while it is open no control of the window's content is hovered.
 */
data class PopupSpec(val key: String, val anchor: String, val shadow: Float = 0f, val marker: String? = null, val focusable: Boolean = true)

/** One open popup: its declaration, and the node Compose's `Popup` lays the content out in. */
class OpenPopup(val spec: PopupSpec, val box: SemanticsNode)

/** The test's main root, and the popups that are open in it. */
class Roots(val main: SemanticsNode, val popups: List<OpenPopup>) {
    /** The root of every node: the main root and each popup's box. */
    val all: List<SemanticsNode> get() = listOf(main) + popups.map { it.box }
}

/** Whether this is the node that Compose's `Popup` marks with `popup()`. */
internal fun SemanticsNode.isPopupBox(): Boolean = config.contains(SemanticsProperties.IsPopup)

/** The popup box at or under this root, or null for the main root. */
internal fun SemanticsNode.popupBox(): SemanticsNode? = selfAndDescendants().firstOrNull { it.isPopupBox() }

/** Whether this node is inside a popup: its bounds are in the popup's root, not the window's. */
internal fun SemanticsNode.inPopup(): Boolean = generateSequence(this) { it.parent }.any { it.isPopupBox() }

/**
 * Sorts [roots] into the main root and the open popups that [specs] declare. Fails when there is not
 * exactly one root without a popup, when a popup is open that no declaration matches, or when a
 * declaration matches more than one open popup. A popup with no node in it is left out.
 */
fun classifyRoots(roots: List<SemanticsNode>, specs: List<PopupSpec>, keys: List<DerivedKey> = emptyList()): Roots {
    val (popupRoots, plain) = roots.partition { it.popupBox() != null }
    require(plain.size == 1) { "expected one main semantics root, found ${plain.size}" }
    // A popup with no node in it holds nothing a step or the tree can reach: Jewel's tooltip keeps
    // its popup open, empty, once it has hidden its content (#280). It counts as closed.
    val open = popupRoots.filter { it.popupBox()!!.children.isNotEmpty() }.map { r ->
        val tags = r.selfAndDescendants().mapNotNull { it.config.getOrNull(SemanticsProperties.TestTag) }.toSet()
        val matches = specs.filter { s -> if (s.marker == null) specs.size == 1 else s.marker in tags || r.marks(s, keys) }
        require(matches.size == 1) {
            if (specs.isEmpty()) "an in-window popup is open, but the fixture declares no popups (Fixture.popups)"
            else "an open popup matches ${matches.size} of the declared popups ${specs.map { it.key }}: give each a marker inside it"
        }
        OpenPopup(matches.single(), r.popupBox()!!)
    }
    val twice = open.groupBy { it.spec.key }.filterValues { it.size > 1 }.keys
    require(twice.isEmpty()) { "popup ${twice.joinToString()} is open more than once" }
    return Roots(plain.single(), open)
}

/** Every semantics root of the test, merged. */
fun SemanticsNodeInteractionsProvider.allRoots(): List<SemanticsNode> =
    onAllNodes(isRoot()).fetchSemanticsNodes(atLeastOneRootRequired = true)

/** The main root and the open popups of this test, as [classifyRoots] sorts them. */
fun SemanticsNodeInteractionsProvider.roots(specs: List<PopupSpec>, keys: List<DerivedKey> = emptyList()): Roots =
    classifyRoots(allRoots(), specs, keys)

/**
 * Whether this popup root holds the node that [spec]'s marker names as a derived key of [keys]
 * whose parent is [spec]'s popup: a node with that key's role and name.
 */
private fun SemanticsNode.marks(spec: PopupSpec, keys: List<DerivedKey>): Boolean {
    val d = keys.firstOrNull { it.key == spec.marker && it.parent == spec.key } ?: return false
    return selfAndDescendants().any { (nodeRole(it.config) ?: "") == d.role && it.accessibleName() == d.name }
}

/**
 * The main root, which steps send their input through and frames are captured from. A fixture
 * without popups has one root, so this is `onRoot()`, which fails if a popup opens anyway. With
 * popups, it is the one root that holds no popup: Compose routes input sent through it to the whole
 * scene, popups included, and its capture is the whole window.
 */
fun SemanticsNodeInteractionsProvider.mainRoot(specs: List<PopupSpec>): SemanticsNodeInteraction =
    if (specs.isEmpty()) onRoot() else onNode(SemanticsMatcher("is the main root") { it.isRoot && it.popupBox() == null })

/**
 * Where a step aims at this node, in the window: the centre of its bounds. A node inside a popup
 * has its bounds in the popup's root, so it uses its bounds in the window, which can lie past the
 * window's edge for a native popup. Other nodes keep their
 * bounds in the root, as before #206: the main root fills the window.
 */
fun SemanticsNode.pointerCentre(): Offset = if (inPopup()) unclippedBoundsInWindow().center else boundsInRoot.center

/**
 * This node's bounds in the window, not clipped to the window. A native popup can reach past the
 * window's edge (#388), and Compose's `boundsInWindow` would cut its nodes off there.
 */
fun SemanticsNode.unclippedBoundsInWindow(): androidx.compose.ui.geometry.Rect =
    androidx.compose.ui.geometry.Rect(positionInWindow, androidx.compose.ui.geometry.Size(size.width.toFloat(), size.height.toFloat()))

/**
 * Fails unless the main root fills the window of [width] × [height] dp, for a fixture with [specs]
 * (#206). Steps send their input through the main root, and Compose refuses a press outside its
 * bounds, so a popup that reaches past the content would be out of reach.
 */
fun SemanticsNodeInteractionsProvider.requireContentFillsWindow(fixture: String, width: Int, height: Int, specs: List<PopupSpec>,
    keys: List<DerivedKey> = emptyList()) {
    if (specs.isEmpty()) return
    val b = roots(specs, keys).main.boundsInRoot
    val (w, h) = b.width / SCALE to b.height / SCALE
    require(b.left == 0f && b.top == 0f && w == width.toFloat() && h == height.toFloat()) {
        "$fixture declares popups, so its content must fill the window (${width}×${height} dp), but it covers ${w}×${h} dp at (${b.left / SCALE}, ${b.top / SCALE}): " +
            "steps send their input through the main root, and Compose refuses a press outside it. Give the content Modifier.fillMaxSize()."
    }
}
