// Derived keys (#170): keys the oracle gives to nodes a fixture cannot tag, such as the link and
// icon actions a Jewel banner builds from its DSL (`action(text, onClick)`, `iconAction(...)`),
// which take no modifier. A fixture declares each one by the tagged node it sits under, its role and
// its accessible name; the oracle finds that node and treats the key as its test tag in the tree
// dump, in the focus it reports, and in the steps and scenes that name it.
package oracle

import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.onRoot

/**
 * The key [key] for the one node under the node tagged [parent] whose role is [role] (lowercase,
 * as [nodeRole] reports it, or "" for a node with no role, such as a tree's row) and whose text, or
 * content description when it has no text, is [name]. A [lazy] key names a row of a lazy list or
 * tree, which exists only while it is composed: it may match no node, but never more than one.
 */
data class DerivedKey(val key: String, val parent: String, val role: String, val name: String, val lazy: Boolean = false)

/** A node's accessible name: its text, or its content description when it has no text. */
private fun SemanticsNode.accessibleName(): String? =
    config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
        ?: config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ")

private fun SemanticsNode.descendants(): Sequence<SemanticsNode> =
    children.asSequence().flatMap { sequenceOf(it) + it.descendants() }

private fun SemanticsNode.selfAndDescendants(): Sequence<SemanticsNode> = sequenceOf(this) + descendants()

/**
 * The node id each of [keys] names in the merged semantics tree under [root]. Fails when a parent
 * tag is missing or used twice, when a key matches no node (unless it is [DerivedKey.lazy]) or more
 * than one, when a key is declared twice, or when a derived key is also a test tag.
 */
fun resolveDerivedKeys(root: SemanticsNode, keys: List<DerivedKey>): Map<Int, String> {
    if (keys.isEmpty()) return emptyMap()
    val all = root.selfAndDescendants().toList()
    val tags = all.mapNotNull { it.config.getOrNull(SemanticsProperties.TestTag) }
    require(keys.map { it.key }.toSet().size == keys.size) { "a derived key is declared twice: ${keys.map { it.key }}" }
    val ids = mutableMapOf<Int, String>()
    for (d in keys) {
        require(d.key !in tags) { "derived key ${d.key} is also a test tag" }
        val parents = all.filter { it.config.getOrNull(SemanticsProperties.TestTag) == d.parent }
        require(parents.size == 1) { "derived key ${d.key}: ${parents.size} nodes are tagged ${d.parent}, expected 1" }
        val matches = parents.single().descendants().filter { (nodeRole(it.config) ?: "") == d.role && it.accessibleName() == d.name }.toList()
        if (matches.isEmpty() && d.lazy) continue
        require(matches.size == 1) {
            "derived key ${d.key}: ${matches.size} nodes under ${d.parent} have role ${d.role} and name \"${d.name}\", expected 1"
        }
        require(ids.put(matches.single().id, d.key) == null) { "derived key ${d.key} names a node that another derived key names" }
    }
    return ids
}

/** The derived keys of [keys] in the merged tree of this test, resolved now. */
fun SemanticsNodeInteractionsProvider.derivedKeyIds(keys: List<DerivedKey>): Map<Int, String> =
    if (keys.isEmpty()) emptyMap() else resolveDerivedKeys(onRoot().fetchSemanticsNode(), keys)

/** A node's key: its test tag, or the derived key it was given. */
fun SemanticsNode.keyIn(derived: Map<Int, String>): String? = config.getOrNull(SemanticsProperties.TestTag) ?: derived[id]

/** The node keyed [key] in the merged tree, by test tag or derived key. */
fun SemanticsNodeInteractionsProvider.nodeWithKey(key: String, keys: List<DerivedKey>): SemanticsNode {
    val root = onRoot().fetchSemanticsNode()
    val derived = resolveDerivedKeys(root, keys)
    return root.selfAndDescendants().firstOrNull { it.keyIn(derived) == key } ?: error("no node keyed $key")
}

/**
 * The key of the focused node or, when it has none, of its nearest keyed ancestor, where a key is
 * a test tag or one of the fixture's derived keys. The merged tree, so a focused link reports the
 * node its text merged into, which is the node a derived key names. Nodes for which [flagOnly] is
 * true only carry the flag (`Fixture.focusFlagOnly`) and are skipped.
 */
fun SemanticsNodeInteractionsProvider.focusedKey(keys: List<DerivedKey>, flagOnly: (SemanticsNode) -> Boolean = { false }): String? {
    if (keys.isEmpty()) return focusedTag(flagOnly)
    val derived = derivedKeyIds(keys)
    return onAllNodes(hasInputFocus()).fetchSemanticsNodes().filterNot(flagOnly).firstNotNullOfOrNull { node ->
        generateSequence(node) { it.parent }.firstNotNullOfOrNull { it.keyIn(derived) }
    }
}

/**
 * The node that has input focus: the semantics flag `focused` on a node that can take focus
 * (`RequestFocus`, which `Modifier.focusable` adds). A node can set the flag without focus: Jewel's
 * SelectableLazyColumn sets it on each list's anchor row (#207).
 */
fun hasInputFocus(): androidx.compose.ui.test.SemanticsMatcher =
    isFocused() and androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(androidx.compose.ui.semantics.SemanticsActions.RequestFocus)
