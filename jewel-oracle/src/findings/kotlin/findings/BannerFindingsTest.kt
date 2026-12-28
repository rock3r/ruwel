// Finding: a screen reader gets nothing of a banner's kind, which only its icon and its colours show.
@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.layout.Column
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultErrorBanner
import org.jetbrains.jewel.ui.component.DefaultInformationBanner
import org.jetbrains.jewel.ui.component.DefaultSuccessBanner
import org.jetbrains.jewel.ui.component.DefaultWarningBanner
import org.jetbrains.jewel.ui.component.InlineErrorBanner
import org.jetbrains.jewel.ui.component.InlineInformationBanner
import org.jetbrains.jewel.ui.component.InlineSuccessBanner
import org.jetbrains.jewel.ui.component.InlineWarningBanner

class BannerFindingsTest {
    @Test
    fun aBannerDoesNotSayItsKind() = evidence("59-banner-kind.txt",
        "Finding: a banner does not tell a screen reader which kind of message it is") {
        val read = mutableListOf<String>()
        fun collect(node: SemanticsNode) {
            read += node.config.getOrNull(SemanticsProperties.Text).orEmpty().map { "text \"${it.text}\"" }
            read += node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty().map { "description \"$it\"" }
            node.children.forEach(::collect)
        }
        runSkikoComposeUiTest(size = Size(800f, 1200f), density = Density(2f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    Column {
                        DefaultInformationBanner(text = "one")
                        DefaultSuccessBanner(text = "two")
                        DefaultWarningBanner(text = "three")
                        DefaultErrorBanner(text = "four")
                        InlineInformationBanner(text = "five")
                        InlineSuccessBanner(text = "six")
                        InlineWarningBanner(text = "seven")
                        InlineErrorBanner(text = "eight")
                    }
                }
            }
            waitForIdle()
            collect(onNode(isRoot(), useUnmergedTree = true).fetchSemanticsNode())
        }
        line("An information, a success, a warning and an error banner, first as default banners and then as")
        line("inline ones. All that their semantics nodes say:")
        read.forEach { line("  $it") }
        assertEquals(listOf("one", "two", "three", "four", "five", "six", "seven", "eight").map { "text \"$it\"" }, read)
        line()
        line("Result: only the messages. Nothing says information, success, warning or error. Reproduced.")
    }
}
