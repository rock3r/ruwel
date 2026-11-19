package ring

import androidx.compose.ui.platform.WindowInfo
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertSame

/**
 * The on-screen oracle sets the activation that Compose's window keeps, so that popups, which do not
 * see oracle.WindowFocus, draw as in the window the scenario intends (ComposeWindowFocus.kt). These
 * tests fail when Compose renames or moves what that relies on.
 */
class ComposeWindowFocusTest {
    private fun newWindowContext(): Any =
        Class.forName("androidx.compose.ui.platform.PlatformWindowContext").getDeclaredConstructor()
            .apply { isAccessible = true }.newInstance()

    private fun windowInfo(context: Any): WindowInfo =
        context.javaClass.getDeclaredMethod("getWindowInfo").apply { isAccessible = true }.invoke(context) as WindowInfo

    @Test
    fun `the window context takes the activation the scenario intends`() {
        val context = newWindowContext()
        assertEquals(false, windowInfo(context).isWindowFocused)
        setWindowContextFocused(context, true)
        assertEquals(true, windowInfo(context).isWindowFocused)
        setWindowContextFocused(context, false)
        assertEquals(false, windowInfo(context).isWindowFocused)
    }

    @Test
    fun `a window's container holds the window context`() {
        // ComposeWindow -> ComposeWindowPanel -> ComposeContainer -> windowContext. A ComposeWindow
        // needs a display, so this checks the last link, which holds the context itself.
        val container = Class.forName("androidx.compose.ui.scene.ComposeContainer")
        assertNotNull(container.declaredFields.firstOrNull { it.type.name == "androidx.compose.ui.platform.PlatformWindowContext" },
            "ComposeContainer has no PlatformWindowContext field")
    }

    @Test
    fun `the search finds the context through Compose's objects only`() {
        val context = newWindowContext()
        assertSame(context, findWindowContext(context))
        assertNull(findWindowContext(Holder(context)), "a class outside Compose is not searched")
    }

    private class Holder(@Suppress("unused") val context: Any)
}
