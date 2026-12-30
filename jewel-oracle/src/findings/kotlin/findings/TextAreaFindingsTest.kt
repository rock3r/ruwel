// Findings about Jewel's text area: a press on its scrollbar is also a press on its text.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.MouseInjectionScope
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.TextArea

class TextAreaFindingsTest {
    /** The caret's line and the scroll offset after each of [steps], each with frames of its own, in an area with 30 lines whose caret starts on line 1. */
    private fun after(vararg steps: MouseInjectionScope.() -> Unit): List<Pair<Int, Int>> {
        val text = TextFieldState((1..30).joinToString("\n") { "line $it" }, TextRange(3))
        val scroll = ScrollState(0)
        val seen = mutableListOf<Pair<Int, Int>>()
        runSkikoComposeUiTest(size = Size(300f, 200f), density = Density(1f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    Box(Modifier.fillMaxSize().padding(20.dp)) { TextArea(text, Modifier.size(200.dp, 100.dp), scrollState = scroll) }
                }
            }
            for (step in steps) {
                waitForIdle()
                onAllNodes(isRoot())[0].performMouseInput(step)
                waitForIdle()
                seen += text.text.take(text.selection.end).count { it == '\n' } + 1 to scroll.value
            }
        }
        return seen
    }

    @Test
    fun aPressOnTheScrollbarMovesTheCaret() = evidence("61-text-area-scrollbar.txt", "The caret's line and the scroll offset after a press on a text area's scrollbar") {
        val line1 = Offset(35f, 34f)
        val track = Offset(214f, 90f)
        val thumb = Offset(214f, 30f)
        val click = arrayOf<MouseInjectionScope.() -> Unit>({ press() }, { release() })
        val unfocused = after({ moveTo(track) }, *click)
        val focused = after({ moveTo(line1) }, *click, { moveTo(track) }, *click)
        val onThumb = after({ moveTo(Offset(150f, 60f)) }, { scroll(1f) }, { moveTo(thumb) }, *click)
        line("a click on the track, not focused:           line ${unfocused.last().first}, offset ${unfocused.last().second}")
        line("a click on line 1, then one on the track:    line ${focused.last().first}, offset ${focused.last().second}")
        line("a wheel notch, then a click on the thumb:    line ${onThumb.last().first}, offset ${onThumb[1].second} and then ${onThumb.last().second}")
        assertEquals(7 to 50, unfocused.last())
        assertEquals(7 to 50, focused.last())
        assertEquals(listOf(1 to 10, 1 to 0), listOf(onThumb[1], onThumb.last()))
    }
}
