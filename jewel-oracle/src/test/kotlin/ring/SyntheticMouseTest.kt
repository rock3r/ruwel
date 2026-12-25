package ring

import java.awt.event.InputEvent
import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import javax.swing.JPanel
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/** The AWT events the on-screen oracle's synthetic mouse sends, as a real mouse sends them. */
class SyntheticMouseTest {
    private fun events(block: suspend Synthetic.() -> Unit): List<String> {
        val panel = JPanel().apply { setSize(100, 100) }
        val seen = mutableListOf<String>()
        val listener = object : MouseAdapter() {
            override fun mouseMoved(e: MouseEvent) { seen += "moved ${e.x},${e.y}" }
            override fun mouseDragged(e: MouseEvent) { seen += "dragged ${e.x},${e.y}" }
            override fun mousePressed(e: MouseEvent) { seen += "pressed" }
            override fun mouseReleased(e: MouseEvent) { seen += "released" }
            override fun mouseClicked(e: MouseEvent) { seen += "clicked" }
        }
        panel.addMouseListener(listener); panel.addMouseMotionListener(listener)
        runBlocking { Synthetic(panel).block() }
        return seen
    }

    /**
     * A click where the pointer rests sends no drag. Compose would pass a drag that does not move on
     * as an event of type Unknown, which reaches the control under the pointer as a press once a
     * popup that the press closed is gone, so the release would click it (#233).
     */
    @Test
    fun aClickInPlaceSendsNoDrag() {
        assertEquals(listOf("moved 10,10", "pressed", "released", "clicked"), events { down(10, 10); up(10, 10) })
    }

    @Test
    fun aPressThatMovesDrags() {
        assertEquals(listOf("moved 10,10", "pressed", "dragged 20,10", "released"), events { down(10, 10); up(20, 10) })
    }

    /**
     * A wheel while a button is held says that it is, as AWT's does on macOS. Compose reads the
     * buttons from each event, so without it the wheel would end the drag.
     */
    @Test
    fun aWheelDuringADragKeepsTheButtonDown() {
        val panel = JPanel().apply { setSize(100, 100) }
        val seen = mutableListOf<Int>()
        panel.addMouseWheelListener { seen += it.modifiersEx }
        runBlocking {
            Synthetic(panel).run {
                val down = oracle.WheelNotches(dx = 0, dy = 1)
                wheel(10, 10, down)
                for (button in listOf(oracle.ClickButton.Primary, oracle.ClickButton.Secondary)) {
                    buttonDown(10, 10, button)
                    wheel(20, 10, down)
                    wheel(20, 10, oracle.WheelNotches(dx = 1, dy = 0))
                    buttonUp(20, 10, button)
                }
                wheel(20, 10, down)
            }
        }
        val (primary, secondary, shift) = Triple(InputEvent.BUTTON1_DOWN_MASK, InputEvent.BUTTON3_DOWN_MASK, InputEvent.SHIFT_DOWN_MASK)
        assertEquals(listOf(0, primary, primary or shift, secondary, secondary or shift, 0), seen)
    }

    /**
     * A native popup (#388) is a window of its own: a pointer event over it goes to the popup's
     * content, at the point relative to the popup, and one beside it to the main window's content.
     */
    @Test
    fun aPointOverANativePopupGoesToThePopup() {
        val main = JPanel().apply { setSize(100, 100) }
        val popup = JPanel().apply { setSize(40, 30) }
        val seen = mutableListOf<String>()
        fun listen(panel: JPanel, name: String) = panel.addMouseListener(object : MouseAdapter() {
            override fun mousePressed(e: MouseEvent) { seen += "$name pressed ${e.x},${e.y}" }
            override fun mouseReleased(e: MouseEvent) { seen += "$name released ${e.x},${e.y}" }
        })
        listen(main, "main"); listen(popup, "popup")
        runBlocking {
            val input = Synthetic(main) { listOf(PopupTarget(popup, 50, 60)) }
            input.down(55, 70); input.up(55, 70)
            input.down(10, 10); input.up(10, 10)
            // Past the main window's edge, over the popup only.
            input.down(85, 85); input.up(85, 85)
        }
        assertEquals(listOf("popup pressed 5,10", "popup released 5,10", "main pressed 10,10", "main released 10,10",
            "popup pressed 35,25", "popup released 35,25"), seen)
    }

    /**
     * When the pointer moves from the main window into a native popup, the main window gets
     * MOUSE_EXITED and the popup MOUSE_ENTERED, as AWT sends them for a real pointer, so the control
     * under the pointer in the main window loses its hover. A popup that has closed gets no exit.
     */
    @Test
    fun movingIntoAPopupLeavesTheMainWindow() {
        val main = JPanel().apply { setSize(100, 100) }
        val popup = JPanel().apply { setSize(40, 30) }
        val seen = mutableListOf<String>()
        fun listen(panel: JPanel, name: String) = panel.addMouseListener(object : MouseAdapter() {
            override fun mouseEntered(e: MouseEvent) { seen += "$name entered" }
            override fun mouseExited(e: MouseEvent) { seen += "$name exited" }
        })
        listen(main, "main"); listen(popup, "popup")
        var open = true
        runBlocking {
            val input = Synthetic(main) { if (open) listOf(PopupTarget(popup, 50, 60)) else emptyList() }
            input.move(10, 10)
            input.move(55, 70)
            input.move(20, 20)
            input.move(55, 70)
            open = false
            input.move(56, 70)
        }
        assertEquals(listOf("main exited", "popup entered", "popup exited", "main entered", "main exited", "popup entered",
            "main entered"), seen)
    }
}
