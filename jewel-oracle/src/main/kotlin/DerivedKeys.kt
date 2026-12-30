// Derived keys (#170): keys the oracle gives to nodes a fixture cannot tag, such as the link and
// icon actions a Jewel banner builds from its DSL (`action(text, onClick)`, `iconAction(...)`),
// which take no modifier. A fixture declares each one by the tagged node it sits under, its role and
// its accessible name; the oracle finds that node and treats the key as its test tag in the tree
// dump, in the focus it reports, and in the steps and scenes that name it.
@file:OptIn(org.jetbrains.jewel.foundation.InternalJewelApi::class)

package oracle

import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.isFocused
import org.jetbrains.jewel.markdown.rendering.DOWNSCALED_INLINE_CONTENT_TAG
import org.jetbrains.jewel.ui.component.IsHoveredKey

/**
 * The key [key] for the one node under the node tagged [parent] whose role is [role] (lowercase,
 * as [nodeRole] reports it, or "" for a node with no role, such as a tree's row) and whose
 * accessible name (see [accessibleName]) is [name]. A [lazy] key names a row of a lazy list or
 * tree, which exists only while it is composed: it may match no node, but never more than one.
 * [parent] can also be another derived key (#196), such as a tab's close icon under the tab that a
 * derived key names: that key is resolved first, and its node is the parent.
 *
 * A node with no accessible name, such as a link in a text (Compose gives each `LinkAnnotation` a
 * node of its own, with no text), is named by its place instead: with [unnamed], the key names the
 * [unnamed]th (from 0) node under [parent] with role [role] and no name, in tree order, and [name]
 * is empty.
 */
data class DerivedKey(val key: String, val parent: String, val role: String, val name: String, val lazy: Boolean = false,
    val unnamed: Int? = null)

/**
 * A node's accessible name: its text, or its content description when it has no text. Compose for desktop takes the
 * description first, but only the rows of Jewel's trees have both, and there the description is "expanded" or
 * "collapsed" (docs/JEWEL_FINDINGS.md).
 */
internal fun SemanticsNode.accessibleName(): String? =
    config.getOrNull(SemanticsProperties.Text)?.merged() ?: config.getOrNull(SemanticsProperties.ContentDescription)?.merged()

/** The texts or descriptions of a merged node as one, as Compose for desktop gives them to a screen reader (`mergeText` in `ComposeAccessible`, #520). */
internal fun List<CharSequence>.merged(): String = joinToString(", ")

internal fun SemanticsNode.descendants(): Sequence<SemanticsNode> =
    children.asSequence().flatMap { sequenceOf(it) + it.descendants() }

internal fun SemanticsNode.selfAndDescendants(): Sequence<SemanticsNode> = sequenceOf(this) + descendants()

/**
 * The node id each of [keys] names in the merged semantics tree under [root]. Fails when a parent
 * tag is missing or used twice, when a key matches no node (unless it is [DerivedKey.lazy]) or more
 * than one, when a key is declared twice, when a derived key is also a test tag, when a parent is
 * neither a tag, a popup nor a derived key, and when derived keys name each other as parents in a
 * cycle (#196).
 */
fun resolveDerivedKeys(root: SemanticsNode, keys: List<DerivedKey>): Map<Int, String> = resolveDerivedKeys(listOf(root), keys)

/**
 * [resolveDerivedKeys] over several roots: the main root and the boxes of the open popups (#206).
 * [popups] maps each open popup's key to its box, so a derived key can name the popup itself as its
 * parent, as it names a tagged node. [closed] holds the keys of the declared popups that are closed:
 * a lazy key under one of them resolves to nothing, as a lazy row that is not composed does.
 */
fun resolveDerivedKeys(roots: List<SemanticsNode>, keys: List<DerivedKey>, popups: Map<String, SemanticsNode> = emptyMap(),
    closed: Set<String> = emptySet()): Map<Int, String> {
    if (keys.isEmpty()) return emptyMap()
    val all = roots.flatMap { it.selfAndDescendants() }
    val tags = all.mapNotNull { it.config.getOrNull(SemanticsProperties.TestTag) }
    require(keys.map { it.key }.toSet().size == keys.size) { "a derived key is declared twice: ${keys.map { it.key }}" }
    val ids = mutableMapOf<Int, String>()
    val nodes = mutableMapOf<String, SemanticsNode?>()
    for (d in parentsFirst(keys)) {
        require(d.key !in tags) { "derived key ${d.key} is also a test tag" }
        val parent: SemanticsNode = if (nodes.containsKey(d.parent)) {
            // A derived key under another derived key (#196): that key was resolved first.
            require(d.parent !in tags) { "derived key ${d.key}: ${d.parent} is both a test tag and a derived key" }
            nodes[d.parent] ?: run {
                require(d.lazy) { "derived key ${d.key}: its parent, the derived key ${d.parent}, names no node now; declare ${d.key} lazy" }
                nodes[d.key] = null
                continue
            }
        } else {
            val parents = all.filter { it.config.getOrNull(SemanticsProperties.TestTag) == d.parent } + listOfNotNull(popups[d.parent])
            if (parents.isEmpty() && d.lazy && d.parent in closed) { nodes[d.key] = null; continue }
            require(parents.isNotEmpty()) { "derived key ${d.key}: its parent ${d.parent} is no test tag, popup or derived key" }
            require(parents.size == 1) { "derived key ${d.key}: ${parents.size} nodes are tagged ${d.parent}, expected 1" }
            parents.single()
        }
        val matches = if (d.unnamed != null) {
            require(d.name.isEmpty()) { "derived key ${d.key} names an unnamed node by its place, and has the name \"${d.name}\"" }
            val unnamed = parent.descendants().filter { (nodeRole(it.config) ?: "") == d.role && it.accessibleName() == null }.toList()
            listOfNotNull(unnamed.getOrNull(d.unnamed))
        } else {
            parent.descendants().filter { (nodeRole(it.config) ?: "") == d.role && it.accessibleName() == d.name }.toList()
        }
        if (matches.isEmpty() && d.lazy) { nodes[d.key] = null; continue }
        require(matches.size == 1) {
            if (d.unnamed != null) "derived key ${d.key}: under ${d.parent}, no node ${d.unnamed} with role ${d.role} and no name"
            else "derived key ${d.key}: ${matches.size} nodes under ${d.parent} have role ${d.role} and name \"${d.name}\", expected 1"
        }
        require(ids.put(matches.single().id, d.key) == null) { "derived key ${d.key} names a node that another derived key names" }
        nodes[d.key] = matches.single()
    }
    return ids
}

/**
 * [keys] with each key after the derived key it names as its parent, if any (#196), keeping the
 * declared order otherwise. Fails on a cycle of parents.
 */
internal fun parentsFirst(keys: List<DerivedKey>): List<DerivedKey> {
    val byKey = keys.associateBy { it.key }
    val done = mutableSetOf<String>()
    val out = mutableListOf<DerivedKey>()
    fun visit(d: DerivedKey, path: List<String>) {
        if (d.key in done) return
        require(d.key !in path) { "derived keys name each other as parents in a cycle: ${(path.dropWhile { it != d.key } + d.key).joinToString(" -> ")}" }
        byKey[d.parent]?.let { visit(it, path + d.key) }
        done += d.key
        out += d
    }
    keys.forEach { visit(it, emptyList()) }
    return out
}

/**
 * The derived keys of [keys] in the merged tree of this test, resolved now, over every root. A
 * derived key whose parent is a popup ([popups]) that is closed now resolves to nothing, as a lazy
 * row that is not composed does; it must be declared lazy.
 */
fun SemanticsNodeInteractionsProvider.derivedKeyIds(keys: List<DerivedKey>, popups: List<PopupSpec> = emptyList()): Map<Int, String> {
    if (keys.isEmpty()) return emptyMap()
    if (popups.isEmpty()) return resolveDerivedKeys(allRoots(), keys)
    val r = roots(popups, keys)
    val open = r.popups.associate { it.spec.key to it.box }
    return resolveDerivedKeys(r.all, keys, open, popups.map { it.key }.toSet() - open.keys)
}

/**
 * A node's key: the derived key it was given, or its test tag. A derived key wins over a tag Jewel
 * gives to a node of every instance alike, as a split button's chevron is always tagged
 * `Jewel.SplitButton.SecondaryAction` (#114). The tag that Jewel's Markdown gives to the box around every
 * text with images is no key: the box has nothing of its own (#423).
 */
fun SemanticsNode.keyIn(derived: Map<Int, String>): String? =
    derived[id] ?: config.getOrNull(SemanticsProperties.TestTag)?.takeIf { it != DOWNSCALED_INLINE_CONTENT_TAG }

/**
 * The node keyed [key], by test tag or derived key, in any root. The key of an open popup ([popups])
 * names its box.
 */
fun SemanticsNodeInteractionsProvider.nodeWithKey(key: String, keys: List<DerivedKey>, popups: List<PopupSpec> = emptyList()): SemanticsNode {
    val r = if (popups.isEmpty()) null else roots(popups, keys)
    r?.popups?.firstOrNull { it.spec.key == key }?.let { return it.box }
    val all = r?.all ?: allRoots()
    val derived = derivedKeyIds(keys, popups)
    return all.flatMap { it.selfAndDescendants() }.firstOrNull { it.keyIn(derived) == key } ?: error("no node keyed $key")
}

/**
 * The key of the focused node or, when it has none, of its nearest keyed ancestor, where a key is
 * a test tag or one of the fixture's derived keys. The merged tree, so a focused link reports the
 * node its text merged into, which is the node a derived key names. Nodes for which [flagOnly] is
 * true only carry the flag (`Fixture.focusFlagOnly`) and are skipped.
 *
 * Every root counts (#206). A focusable popup takes the keys while it is open, but the control that
 * opened it keeps its focus flag, so a focused node inside a popup comes first. Inside a popup, a
 * node with no keyed ancestor reports the popup's key ([popups]).
 */
fun SemanticsNodeInteractionsProvider.focusedKey(keys: List<DerivedKey>, flagOnly: (SemanticsNode) -> Boolean = { false }, popups: List<PopupSpec> = emptyList()): String? {
    if (keys.isEmpty() && popups.isEmpty()) return focusedTag(flagOnly)
    return topmostKeyOf(hasInputFocus(), keys, popups) { !flagOnly(it) }
}

/**
 * The key of the hovered menu item, named as [focusedKey] names the focused node. Jewel's menus build
 * their items and take no interaction source for them, so `ControlStates` can't see them. Each item
 * says in the semantics whether it is hovered (`IsHoveredKey`, #744). An item that opens a submenu
 * does not, so null also means that the pointer may be on one.
 */
fun SemanticsNodeInteractionsProvider.hoveredMenuItem(keys: List<DerivedKey>, popups: List<PopupSpec>): String? =
    if (popups.isEmpty()) null else topmostKeyOf(SemanticsMatcher.expectValue(IsHoveredKey, true), keys, popups) { true }

/**
 * The focus that the window's own content keeps while a popup is open (#206): the key of the
 * focused node outside every popup, as [focusedKey] reports it. Compose's popup layer takes the keys
 * but leaves the window's focus in place, so the control that opened a popup still shows its focus.
 */
fun SemanticsNodeInteractionsProvider.windowFocusedKey(keys: List<DerivedKey>, flagOnly: (SemanticsNode) -> Boolean = { false }, popups: List<PopupSpec> = emptyList()): String? =
    topmostKeyOf(hasInputFocus(), keys, popups) { !flagOnly(it) && !it.inPopup() }

/** The key of the node that [matcher] and [where] accept, or of its nearest keyed ancestor; in the topmost popup, if there are several. */
private fun SemanticsNodeInteractionsProvider.topmostKeyOf(matcher: SemanticsMatcher, keys: List<DerivedKey>, popups: List<PopupSpec>, where: (SemanticsNode) -> Boolean): String? {
    val derived = derivedKeyIds(keys, popups)
    val boxes = if (popups.isEmpty()) emptyMap() else roots(popups, keys).popups.associate { it.box.id to it.spec.key }
    // Each open popup is a layer with a focus of its own, and the topmost takes the keys: a submenu's
    // over its menu's. So the focus in the last popup opened comes first, then the earlier ones', then
    // the window's own.
    val layer = allRoots().mapIndexed { i, r -> r.id to i }.toMap()
    fun rootOf(n: SemanticsNode) = generateSequence(n) { it.parent }.last()
    return onAllNodes(matcher).fetchSemanticsNodes().filter(where)
        .sortedBy { if (it.inPopup()) -(layer[rootOf(it).id] ?: 0) else Int.MAX_VALUE }
        .firstNotNullOfOrNull { node -> generateSequence(node) { it.parent }.firstNotNullOfOrNull { it.keyIn(derived) ?: boxes[it.id] } }
}

/**
 * The node that has input focus: the semantics flag `focused` on a node that can take focus
 * (`RequestFocus`, which `Modifier.focusable` adds). A node can set the flag without focus: Jewel's
 * SelectableLazyColumn sets it on each list's anchor row (#207).
 */
fun hasInputFocus(): SemanticsMatcher =
    isFocused() and SemanticsMatcher.keyIsDefined(androidx.compose.ui.semantics.SemanticsActions.RequestFocus)
