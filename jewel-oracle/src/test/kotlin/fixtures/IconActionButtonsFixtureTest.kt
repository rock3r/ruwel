@file:OptIn(ExperimentalTestApi::class)

package fixtures

import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.*
import kotlin.test.Test
import kotlin.test.assertEquals
import oracle.SCALE
import oracle.WindowFocus
import oracle.runComposeTest

/**
 * The icon action buttons fixture stands for an active window of an app that tracks activation, so
 * Jewel draws its selected icon action button, and its toggleable one that is on, with the
 * selected-and-activated fill (blue 4, #3574F0, in both Int UI themes). If Jewel drew the selected
 * gray instead, the parity run would compare gray with gray and never see the white stroke.
 */
class IconActionButtonsFixtureTest {
    @Test
    fun theSelectedAndTheOnIconActionButtonsAreBlue() {
        val fills = mutableMapOf<String, String>()
        runComposeTest(IconActionButtonsFixture) {
            IconActionButtonsFixture.reset()
            setContent { WindowFocus(true) { IconActionButtonsFixture.Content() } }
            waitForIdle()
            val img = onRoot().captureToImage().toAwtImage()
            for (key in listOf("siab_a", "tiab", "dark_siab_a", "dark_tiab", "siab_b")) {
                val b = onNodeWithTag(key).fetchSemanticsNode().boundsInRoot
                // Two points in from the left edge, half way down: the fill, clear of the border and icon.
                fills[key] = "#%06X".format(img.getRGB((b.left + 2 * SCALE).toInt(), b.center.y.toInt()) and 0xFFFFFF)
            }
        }
        assertEquals(mapOf("siab_a" to "#3574F0", "tiab" to "#3574F0", "dark_siab_a" to "#3574F0", "dark_tiab" to "#3574F0"),
            fills.filterKeys { it != "siab_b" }, "the selected and the on buttons, in both blocks")
        assertEquals("#F7F8FA", fills["siab_b"], "the unselected button has no fill: the light panel shows")
    }
}
