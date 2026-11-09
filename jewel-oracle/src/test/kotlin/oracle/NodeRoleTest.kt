@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.progressSemantics
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Slider

/** The tree's role: a Jewel slider is a slider; a node with no role and no slider semantics has none. */
class NodeRoleTest {
    private fun roleOf(tag: String, content: @androidx.compose.runtime.Composable () -> Unit): String? {
        var role: String? = "unset"
        runSkikoComposeUiTest {
            setContent { IntUiTheme(isDark = false) { content() } }
            waitForIdle()
            role = nodeRole(onNodeWithTag(tag).fetchSemanticsNode().config)
        }
        return role
    }

    @Test
    fun aJewelSliderIsASlider() =
        assertEquals("slider", roleOf("s") { Slider(0.5f, {}, Modifier.width(200.dp).testTag("s")) })

    @Test
    fun aProgressRangeWithoutSetProgressIsNoSlider() =
        assertEquals(null, roleOf("p") { Box(Modifier.size(10.dp).progressSemantics(0.5f).testTag("p")) })

    @Test
    fun aPlainNodeHasNoRole() = assertEquals(null, roleOf("b") { Box(Modifier.size(10.dp).testTag("b")) })
}
