// Text areas: Jewel's TextArea (Int UI standalone), a light block and a dark block. Each block has
// three 104 by 64 dp areas: one with two lines of text, an empty one with a placeholder, and one with
// Outline.Error (#444). Below them, a light area of the same size holds eight lines, more than fit, and
// scrolls with macOS's always visible scrollbar, set explicitly so the system's setting can't change
// it (#452). Rune side: rune-intui/parity/src/fixtures/text_areas.rs. Scenarios: scenarios/text_areas/.
package fixtures

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.Outline
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextArea
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

object TextAreasFixture : Fixture, oracle.ScrollProbe {
    override val name = "text_areas"
    override val width = 352
    override val height = 264

    override val scenes = listOf(Scene("normal"))

    // No ControlStates, as in TextFieldsFixture: Jewel's InputField takes its hover from an
    // interaction source of its own.

    /** One area of a block: its key, initial text, placeholder and outline. */
    private class Area(val name: String, val text: String, val placeholder: String, val outline: Outline)

    private val areas = listOf(
        Area("area_text", "First line\nSecond", "", Outline.None),
        Area("area_empty", "", "Notes", Outline.None),
        Area("area_error", "Too short", "", Outline.Error),
    )

    /** The light block's areas, then the dark block's. */
    private var edits = initial()

    private fun initial(): List<TextFieldState> = (0..1).flatMap { areas.map { TextFieldState(it.text) } }

    /** The long area's text, its scroll state, and the density that turns its pixels into points. */
    private const val LONG_TEXT = "Line 1\nLine 2\nLine 3\nLine 4\nLine 5\nLine 6\nLine 7\nLine 8"
    private var long = TextFieldState(LONG_TEXT)
    private var longScroll: ScrollState? = null

    /** A word that is too long for its line (#851). */
    private const val WORD = "Internationalization"
    private var word = TextFieldState(WORD)
    private var density = 1f

    private fun key(dark: Boolean, name: String) = if (dark) "dark_$name" else name

    @Composable
    private fun Block(dark: Boolean) {
        val base = if (dark) areas.size else 0
        Row(
            Modifier.fillMaxWidth().height(88.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.Top,
        ) {
            areas.forEachIndexed { i, a ->
                TextArea(
                    edits[base + i],
                    Modifier.size(104.dp, 64.dp).testTag(key(dark, a.name)),
                    outline = a.outline,
                    placeholder = if (a.placeholder.isEmpty()) null else ({ Text(a.placeholder) }),
                )
            }
        }
    }

    @Composable
    private fun LongRow() {
        val scroll = rememberScrollState()
        longScroll = scroll
        density = LocalDensity.current.density
        Row(
            Modifier.fillMaxWidth().height(88.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.Top,
        ) {
            TextArea(
                long,
                Modifier.size(104.dp, 64.dp).testTag("area_long"),
                scrollState = scroll,
                scrollbarStyle = ScrollbarStyle.macOsLight(
                    trackClickBehavior = TrackClickBehavior.JumpToSpot,
                    scrollbarVisibility = AlwaysVisible.macOs(),
                ),
            )
            TextArea(word, Modifier.size(104.dp, 64.dp).testTag("area_word"))
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block(false) }
            IntUiTheme(isDark = true) { Block(true) }
            IntUiTheme(isDark = false) { LongRow() }
        }
    }

    override fun reset() {
        edits = initial()
        long = TextFieldState(LONG_TEXT)
        word = TextFieldState(WORD)
    }

    override fun scrollPositions() =
        longScroll?.let { mapOf("area_long" to oracle.ScrollAt(it.value / density, it.maxValue / density)) }.orEmpty()

    override fun observe(into: JsonObjectBuilder) {
        for (dark in listOf(false, true)) {
            val base = if (dark) areas.size else 0
            areas.forEachIndexed { i, a -> into.put("${key(dark, a.name)}_text", edits[base + i].text.toString()) }
        }
        into.put("area_long_text", long.text.toString())
        into.put("area_long_offset", (longScroll?.value ?: 0) / density)
    }
}
