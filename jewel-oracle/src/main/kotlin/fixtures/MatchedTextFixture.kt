// Matched text: Jewel's speed search highlight (highlightTextSearch and highlightSpeedSearchMatches,
// search/Highlight.kt) on labels outside a list (#552), in a light block and a dark block: a
// checkbox whose label has one match, and a plain label with two. Each takes a match state of its
// own, as a settings search would give it. Compares Ruwel's `search::matched_text` and
// `Content::matched_text`.
// Rune side: rune-intui/parity/src/fixtures/matched_text.rs. Scenarios: scenarios/matched_text/.
@file:OptIn(ExperimentalJewelApi::class)

package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.search.SpeedSearchMatcher
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.CheckboxRow
import org.jetbrains.jewel.ui.component.NodeSearchMatchState
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.search.highlightSpeedSearchMatches
import org.jetbrains.jewel.ui.component.search.highlightTextSearch
import org.jetbrains.jewel.ui.component.styling.SearchMatchStyle
import org.jetbrains.jewel.ui.theme.searchMatchStyle

object MatchedTextFixture : Fixture {
    override val name = "matched_text"
    override val width = 240
    override val height = 144

    override val scenes = listOf(Scene("normal"))

    private var lineNumbers by mutableStateOf(true)

    /** `text` with the characters in `ranges` (inclusive, as Jewel's matcher gives them) highlighted. */
    @Composable
    private fun Matched(text: String, ranges: List<IntRange>, modifier: Modifier = Modifier) {
        val style = JewelTheme.searchMatchStyle
        val state = remember(style, ranges) {
            object : NodeSearchMatchState {
                override val matchResult: SpeedSearchMatcher.MatchResult = SpeedSearchMatcher.MatchResult.Match(ranges)
                override val style: SearchMatchStyle = style
            }
        }
        var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
        Text(text.highlightTextSearch(state), modifier.highlightSpeedSearchMatches(layout, state), onTextLayout = { layout = it })
    }

    @Composable
    private fun Block(p: String) {
        Column(
            Modifier.fillMaxWidth().height(72.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row {
                CheckboxRow(lineNumbers, { lineNumbers = it }, Modifier.testTag("${p}mt_check")) {
                    Matched("Show line numbers", listOf(5..8))
                }
            }
            Box(Modifier.testTag("${p}mt_label")) { Matched("Editor font size", listOf(0..1, 7..10)) }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { lineNumbers = true }

    override fun observe(into: JsonObjectBuilder) { into.put("line_numbers", lineNumbers) }
}
