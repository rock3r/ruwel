// The caret of a focused text field, held still in both oracles (#239). Compose blinks it every
// 500 ms from the last edit (CursorAnimationState.kt:55-91, foundation 1.12.1), so whether a frame
// shows it would depend on the test clock's phase, and the pixel check would compare a moment of the
// blink. With LocalCursorBlinkEnabled false the caret shows whenever the field has the focus, and
// Rune's runners turn Ruwel's blink off the same way (ruwel::caret::set_blink). Apps keep blinking:
// only the oracles' root sets this.
package oracle

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalCursorBlinkEnabled

/** [content] with the caret of every text field in it held visible, not blinking. */
@Composable
fun NoCaretBlink(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalCursorBlinkEnabled provides false, content = content)
}
