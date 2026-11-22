package ring

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The parts of the on-screen oracle's native popups (#388) that run without a display. */
class NativePopupWindowsTest {
    private fun box(x: Float, y: Float, w: Float, h: Float) = Control(x, y, w, h, false, popup = true)

    /** JDialogRenderer rounds a popup down to whole points; the headless box can lie on a half point. */
    @Test
    fun aNativePopupIsNamedByTheHeadlessPopupAtItsPlace() {
        val expected = listOf("menu" to box(16f, 46.5f, 88f, 44f), "sub" to box(104f, 54f, 60f, 30.5f))
        val names = namePopups(listOf(PopupRect(104, 54, 60, 30), PopupRect(16, 46, 88, 44)), expected)
        assertEquals(listOf("sub", "menu"), names.getOrThrow())
    }

    @Test
    fun aPopupElsewhereOrMissingIsReported() {
        val expected = listOf("menu" to box(16f, 46f, 88f, 44f))
        // Flipped above its anchor: on screen it would be where the headless run did not put it.
        val moved = namePopups(listOf(PopupRect(16, -40, 88, 44)), expected).exceptionOrNull()!!.message!!
        assertTrue("matches no popup of the headless run" in moved, moved)
        assertTrue("not on screen: menu" in moved, moved)
        val missing = namePopups(emptyList(), expected).exceptionOrNull()!!.message!!
        assertTrue("not on screen: menu" in missing, missing)
        val extra = namePopups(listOf(PopupRect(16, 46, 88, 44)), emptyList()).exceptionOrNull()!!.message!!
        assertTrue("matches no popup" in extra, extra)
    }

    @Test
    fun theReachIsHowFarPopupsGoPastTheWindow() {
        assertEquals(Reach(0, 0, 0, 0), popupReach(emptyList(), 200, 100))
        assertEquals(Reach(0, 0, 0, 0), popupReach(listOf(box(10f, 10f, 50f, 50f)), 200, 100))
        assertEquals(Reach(3, 8, 31, 1), popupReach(listOf(box(-2.5f, 60f, 50f, 40.5f), box(180f, -8f, 50.5f, 20f)), 200, 100))
    }

    @Test
    fun theFramesFileListsEachPopupWithItsPlaceAndFrame() {
        val j = Json.parseToJsonElement(popupFramesJson("native", listOf(Triple("menu", PopupRect(16, 46, 88, 44).bounds, "s.popup.menu.png"))).toString()).jsonObject
        assertEquals("native", j["window"]!!.jsonPrimitive.content)
        val p = j["popups"]!!.jsonArray.single().jsonObject
        assertEquals("menu", p["key"]!!.jsonPrimitive.content)
        assertEquals(listOf(16f, 46f, 88f, 44f), p["bounds"]!!.jsonArray.map { it.jsonPrimitive.content.toFloat() })
        assertEquals("s.popup.menu.png", p["frame"]!!.jsonPrimitive.content)
    }

    /** The on-screen oracle needs Jewel's renderer for popups in windows of their own; Jewel keeps it internal. */
    @Test
    fun aGotItBalloonsWindowIsItsContentNotItsMarkedNode() {
        // Measured on screen (#388): Compose's popup node holds only the balloon's text, while the
        // native window is the size of the balloon's content box, its direct child.
        val node = Json.parseToJsonElement("""{"key":"gi_above","bounds":[68,264.5,133,15.5],"children":[
            {"key":"gi_above_box","bounds":[52,252.5,165,47.5],"children":[{"bounds":[68,264.5,133,15.5],"children":[]}]}]}""").jsonObject
        assertEquals(listOf(52f, 252.5f, 165f, 47.5f), popupWindowBounds(node))
    }

    @Test
    fun jewelsNativeRendererIsFound() {
        assertEquals("JDialogRenderer", jDialogRenderer().javaClass.simpleName)
    }

    /**
     * A native popup is a window of its own, which grabs no pointer: while a focusable one is open,
     * the window's controls outside it still take the pointer (the headless run places it the same
     * way, oracle.asNative). Over the popup, only the popup's controls are under the pointer.
     */
    @Test
    fun aNativePopupTakesNoPointerOutsideIt() {
        val step = Json.parseToJsonElement("""{"open":[{"key":"popup","bounds":[16,46,88,44],"children":[]}],"window_focused":null}""").jsonObject
        val open = openPopups(step, fixtures.PopupsFixture.popups)
        assertEquals(listOf("popup"), open.keys)
        assertTrue(!open.boxes.single().takesPointer)
        val controls = mapOf("popup_open" to Control(16f, 16f, 60f, 28f, false))
        val e = expectedState("move", 30 to 20, false, controls, setOf("popup_open"), false, null, open.boxes)
        assertEquals(setOf("popup_open"), e.hovered)
    }
}
