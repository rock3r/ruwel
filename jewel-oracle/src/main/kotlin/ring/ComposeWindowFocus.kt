// The window activation that Compose itself sees in a window with no OS focus (FocusMode.NONE).
//
// oracle.WindowFocus overrides LocalWindowInfo for the window's content, but every popup layer
// composes its content again under ProvideCommonCompositionLocals, which provides the owner's own
// WindowInfo (Wrapper.skiko.kt, CompositionLocals.kt). Inside a popup, Compose therefore sees the
// real OS activation: the window that takes no OS focus is inactive there, so a focused text field
// in a popup draws no caret (TextFieldDecoratorModifier.isFocused). Speed search's input is such a
// field, so its frames lost the caret only in the run without OS focus, and the nightly run's
// capture with real focus disagreed with them (UNSTABLE speed_search_lists and speed_search_trees).
//
// This sets the WindowInfo that Compose's window keeps (PlatformWindowContext, which the window
// and its same-canvas popup layers share) to the activation the scenario intends. A window that
// takes no OS focus gets no AWT focus events, so nothing sets it back.
package ring

import java.lang.reflect.Field
import java.lang.reflect.Modifier

private const val WINDOW_CONTEXT = "androidx.compose.ui.platform.PlatformWindowContext"

/** Sets the activation Compose sees in [window], a ComposeWindow, and in its popups to [focused]. */
fun setComposeWindowFocused(window: Any, focused: Boolean) {
    val context = findWindowContext(window)
        ?: error("no $WINDOW_CONTEXT in ${window.javaClass.name}: Compose changed how a window keeps its activation")
    setWindowContextFocused(context, focused)
}

/** Calls PlatformWindowContext.setWindowFocused, which is internal to Compose. */
internal fun setWindowContextFocused(context: Any, focused: Boolean) {
    val set = context.javaClass.getDeclaredMethod("setWindowFocused", Boolean::class.javaPrimitiveType)
    set.isAccessible = true
    set.invoke(context, focused)
}

/**
 * The first object of class [WINDOW_CONTEXT] reachable from [root] through the fields of Compose's
 * own objects (ComposeWindow -> ComposeWindowPanel -> ComposeContainer -> windowContext), breadth
 * first and at most [depth] fields deep, or null.
 */
internal fun findWindowContext(root: Any, depth: Int = 4): Any? {
    var level = listOf(root)
    val seen = java.util.Collections.newSetFromMap(java.util.IdentityHashMap<Any, Boolean>())
    repeat(depth + 1) {
        val next = mutableListOf<Any>()
        for (o in level) {
            if (!seen.add(o)) continue
            if (o.javaClass.name == WINDOW_CONTEXT) return o
            if (!o.javaClass.name.startsWith("androidx.compose.")) continue
            for (f in fieldsOf(o.javaClass)) {
                val v = runCatching { f.isAccessible = true; f.get(o) }.getOrNull() ?: continue
                next += v
            }
        }
        level = next
    }
    return null
}

private fun fieldsOf(c: Class<*>): List<Field> =
    generateSequence(c) { it.superclass }.takeWhile { it.name.startsWith("androidx.compose.") }
        .flatMap { it.declaredFields.asSequence() }
        .filter { !Modifier.isStatic(it.modifiers) && !it.type.isPrimitive }
        .toList()
