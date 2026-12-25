// Finding: an always visible scrollIndicator on a lazy list lays the list out again on every frame, on macOS.
// The test counts how often the content is measured until the page is idle, and gives up at 500 times.
@file:OptIn(ExperimentalTestApi::class, ExperimentalJewelApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.scrollIndicator
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

private const val LIMIT = 500

class ScrollIndicatorFindingsTest {
    private fun Modifier.counted(onMeasure: () -> Unit) = layout { measurable, constraints ->
        onMeasure()
        val placeable = measurable.measure(constraints)
        layout(placeable.width, placeable.height) { placeable.place(0, 0) }
    }

    /** How often [content] is measured until the page is idle, or [LIMIT] when it isn't by then: the content goes away. */
    private fun measures(content: @Composable (onMeasure: () -> Unit) -> Unit): Int {
        var count = 0
        var shows by mutableStateOf(true)
        runSkikoComposeUiTest {
            setContent { IntUiTheme(isDark = false) { if (shows) content { if (++count >= LIMIT) shows = false } } }
            waitForIdle()
        }
        return count.coerceAtMost(LIMIT)
    }

    @Composable
    private fun style(visibility: ScrollbarVisibility) =
        ScrollbarStyle.macOsLight(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = visibility)

    @Composable
    private fun LazyRows(visibility: ScrollbarVisibility, onMeasure: () -> Unit) {
        val state = rememberLazyListState()
        LazyColumn(Modifier.size(120.dp, 96.dp).scrollIndicator(state, style = style(visibility)).counted(onMeasure), state) {
            items(10) { Box(Modifier.fillMaxWidth().height(24.dp)) }
        }
    }

    @Composable
    private fun Rows(visibility: ScrollbarVisibility, onMeasure: () -> Unit) {
        val state = rememberScrollState()
        Column(Modifier.size(120.dp, 96.dp).scrollIndicator(state, style = style(visibility)).counted(onMeasure).verticalScroll(state)) {
            repeat(10) { Box(Modifier.fillMaxWidth().height(24.dp)) }
        }
    }

    @Test
    fun anAlwaysVisibleIndicatorKeepsALazyListLayingOut() = evidence(
        "55-scroll-indicator-lazy-list.txt", "Finding: an always visible scrollIndicator keeps a lazy list laying out",
    ) {
        line("Ten rows of 24 dp in a list of 96 dp at density 1, on ${System.getProperty("os.name")}: how often the list is measured until the page")
        line("is idle, with nothing changing. $LIMIT means it was still not idle by then, and the test took the list away.")
        val lazyAlways = measures { LazyRows(AlwaysVisible.macOs(), it) }
        val lazyWhen = measures { LazyRows(WhenScrolling.macOs(), it) }
        val always = measures { Rows(AlwaysVisible.macOs(), it) }
        line("LazyColumn, always visible: $lazyAlways")
        line("LazyColumn, when scrolling: $lazyWhen")
        line("Column with verticalScroll, always visible: $always")
        assertEquals(LIMIT, lazyAlways, "never idle")
        assertTrue(lazyWhen < 10 && always < 10, "the other two are idle at once")
    }
}
