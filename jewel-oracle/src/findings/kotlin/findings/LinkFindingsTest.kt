// Findings about Jewel's links.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Link
import org.jetbrains.jewel.ui.component.styling.LinkColors
import org.jetbrains.jewel.ui.component.styling.LinkStyle
import org.jetbrains.jewel.ui.theme.linkStyle

class LinkFindingsTest {
    @Test
    fun thePressedLinksUnderlineKeepsTheHoveredColour() = evidence("62-link-underline.txt", "The colours in a link that is blue while hovered and red while pressed") {
        fun reds(image: java.awt.image.BufferedImage): Pair<Int, Int> {
            var red = 0
            var blue = 0
            for (y in 0 until image.height) for (x in 0 until image.width) {
                val c = java.awt.Color(image.getRGB(x, y))
                if (c.red > 150 && c.blue < 60 && c.green < 60) red++
                if (c.blue > 150 && c.red < 60 && c.green < 60) blue++
            }
            return red to blue
        }
        val seen = mutableListOf<Pair<Int, Int>>()
        runSkikoComposeUiTest(size = Size(200f, 80f), density = Density(2f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    val s = JewelTheme.linkStyle
                    val colors = LinkColors(Color.Black, Color.Gray, Color.Black, contentPressed = Color.Red, contentHovered = Color.Blue, contentVisited = Color.Black)
                    Box(Modifier.fillMaxSize().background(Color.White).padding(10.dp)) {
                        Link("Seen", {}, style = LinkStyle(colors, s.metrics, s.icons, s.underlineBehavior))
                    }
                }
            }
            val root = onAllNodes(isRoot())[0]
            root.performMouseInput { moveTo(Offset(40f, 35f)) }
            waitForIdle()
            seen += reds(root.captureToImage().toAwtImage())
            root.performMouseInput { press() }
            waitForIdle()
            seen += reds(root.captureToImage().toAwtImage())
        }
        line("hovered: ${seen[0].first} red pixels, ${seen[0].second} blue ones")
        line("pressed: ${seen[1].first} red pixels, ${seen[1].second} blue ones")
        assertEquals(listOf(false, true), listOf(seen[0].first > 0, seen[0].second > 0))
        assertEquals(listOf(true, true), listOf(seen[1].first > 0, seen[1].second > 0))
    }
}
