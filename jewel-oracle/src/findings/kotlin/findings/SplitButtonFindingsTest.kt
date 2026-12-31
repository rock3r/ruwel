// Findings about Jewel's split buttons.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultSplitButton
import org.jetbrains.jewel.ui.component.Text

class SplitButtonFindingsTest {
    @Test
    fun theArrowIsNamedAfterItsShape() = evidence("63-split-button-arrow.txt", "What a split button named Run tells a screen reader") {
        val read = mutableListOf<String>()
        fun collect(node: SemanticsNode) {
            read += node.config.getOrNull(SemanticsProperties.Text).orEmpty().map { "text \"${it.text}\"" }
            read += node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty().map { "description \"$it\"" }
            node.children.forEach(::collect)
        }
        runSkikoComposeUiTest(size = Size(200f, 100f), density = Density(2f)) {
            setContent { IntUiTheme(isDark = false) { DefaultSplitButton(onClick = {}, secondaryOnClick = {}, content = { Text("Run") }, menuContent = {}) } }
            waitForIdle()
            collect(onNode(isRoot(), useUnmergedTree = true).fetchSemanticsNode())
        }
        read.forEach { line(it) }
        assertEquals(listOf("text \"Run\"", "description \"Chevron\""), read)
    }
}
