// Finding "Icon animation: a fading frame loses its slot, and its nested layers lose the fade".
@file:OptIn(InternalJewelApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.unit.dp
import com.intellij.platform.icons.design.IconAlign
import com.intellij.platform.icons.design.IconDesigner
import com.intellij.platform.icons.iconDescriptor
import com.intellij.platform.icons.impl.rendering.DefaultImageModifiers
import com.intellij.platform.icons.impl.rendering.resolve
import com.intellij.platform.icons.modifiers.IconModifier
import com.intellij.platform.icons.modifiers.align
import com.intellij.platform.icons.rendering.IconRenderer
import com.intellij.platform.icons.rendering.IconRendererManager
import com.intellij.platform.icons.rendering.createRenderer
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.InternalJewelApi
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.icon.ComposeLayerPaintingContext

/**
 * The animated layer renderer reads the wall clock, so a capture cannot pick the moment of a fade.
 * These icons are drawn exactly as Jewel's `Icon` draws them (`IconRenderNode.draw` in
 * RendererBasedIconPainter.kt: the renderer, a [ComposeLayerPaintingContext] and a save layer the
 * size of the node), except that right before each draw the animated layer renderer's private frame
 * state is set to "frame [frame] started [elapsed] ms ago". Every frame here is
 * `frame(fadeIn = 0, stay = HOUR, fadeOut = FADE)`, so the platform makes two frame renderers: the
 * plain frame (index 0) and its fade-out (index 1), whose alpha is (cos(pi * elapsed / FADE) + 1) / 2.
 */
class Finding23FadeTest {
    private val hour = 3_600_000L
    private val fade = 1_000_000L

    private fun findAnimated(root: Any): Any {
        val seen = java.util.IdentityHashMap<Any, Unit>()
        fun walk(o: Any?, depth: Int): Any? {
            if (o == null || depth > 8 || seen.put(o, Unit) != null) return null
            if (o.javaClass.name == "com.intellij.platform.icons.impl.rendering.layers.AnimatedIconLayerRenderer") return o
            if (o is Iterable<*>) return o.firstNotNullOfOrNull { walk(it, depth + 1) }
            if (!o.javaClass.name.startsWith("com.intellij.platform.icons")) return null
            var c: Class<*>? = o.javaClass
            while (c != null && c.name.startsWith("com.intellij.platform.icons")) {
                for (f in c.declaredFields) {
                    if (java.lang.reflect.Modifier.isStatic(f.modifiers) || f.type.isPrimitive) continue
                    f.isAccessible = true
                    walk(f.get(o), depth + 1)?.let { return it }
                }
                c = c.superclass
            }
            return null
        }
        return walk(root, 0) ?: error("no AnimatedIconLayerRenderer in $root")
    }

    private fun setFrame(renderer: IconRenderer, frame: Int, elapsed: Long) {
        val animated = findAnimated(renderer)
        val dataClass = Class.forName("com.intellij.platform.icons.impl.rendering.layers.AnimatedIconLayerRenderer\$FrameData")
        val ctor = dataClass.declaredConstructors.single { it.parameterCount == 4 }.apply { isAccessible = true }
        val data = ctor.newInstance(System.currentTimeMillis() - elapsed, frame, Long.MAX_VALUE, 0L)
        animated.javaClass.getDeclaredField("lastFrame").apply { isAccessible = true }.set(animated, data)
    }

    /** An animation whose one frame is [content], drawn at [frame] and [elapsed] in a [box] dp box at density 1. */
    private fun draw(box: Int, frame: Int, elapsed: Long, content: IconDesigner.() -> Unit): BufferedImage = renderCompose(box, box) {
        IntUiTheme(isDark = false) {
            val scope = rememberCoroutineScope()
            val updateFlow = remember(scope) { IconRendererManager.createUpdateFlow(scope) }
            val context = remember(updateFlow) {
                IconRendererManager.createRenderingContext(updateFlow = updateFlow, defaultImageModifiers = DefaultImageModifiers(isDark = false))
            }
            val renderer = remember(context) {
                iconDescriptor { animation { frame(0L, hour, fade) { content() } } }.createRenderer(context)
            }
            Box(Modifier.size(box.dp).drawBehind {
                setFrame(renderer, frame, elapsed)
                val resolved = renderer.resolve(density, null)
                val painting = ComposeLayerPaintingContext(this, scaling = resolved.context)
                drawIntoCanvas { canvas -> canvas.saveLayer(Rect(Offset.Zero, size), Paint()); renderer.render(painting); canvas.restore() }
            })
        }
    }

    private fun alpha(argb: Int) = argb ushr 24

    @Test
    fun aFadingFrameLosesItsSlotAndItsNestedLayersLoseTheFade() =
        evidence("23-fade.txt", "Finding: icon animation, a fading frame loses its slot, and its nested layers lose the fade") {
            line("Every icon: animation { frame(fadeIn = 0, stay = 1 h, fadeOut = 1 000 000 ms) { ... } }, at density 1.")
            line("Frame index 0 is the plain frame; index 1 is its fade-out.")
            line()
            line("1. Slot. The frame holds a solid blue 16 x 16 dp image and a red 8 x 8 dp image aligned BottomRight.")
            line("   The frame's slot is 16 x 16 px, so BottomRight puts the red square at x 8..16, y 8..16.")
            val slotted: IconDesigner.() -> Unit = {
                image("findings/blue16.svg", loader)
                image("findings/red8.svg", loader, IconModifier.align(IconAlign.BottomRight))
            }
            val plain = draw(16, 0, 0, slotted)
            val fadeStart = draw(16, 1, 0, slotted)
            line("   plain frame:              red ${plain.bounds(::isRed).show()}")
            line("   fade-out at 0 ms (alpha 1): red ${fadeStart.bounds(::isRed).show()}")
            line()
            line("2. Alpha. At 500 000 ms the fade-out's alpha is (cos(pi / 2) + 1) / 2 = 0.5, so a faded opaque pixel has alpha 128.")
            val direct = draw(16, 1, fade / 2) { image("findings/red16.svg", loader) }
            val nested = draw(16, 1, fade / 2) { box { image("findings/red16.svg", loader) } }
            val directPlain = draw(16, 0, 0) { image("findings/red16.svg", loader) }
            line("   plain frame, red image:                   pixel (8, 8) = ${directPlain.at(8, 8)}")
            line("   fade-out at 0.5, red image in the frame:  pixel (8, 8) = ${direct.at(8, 8)}")
            line("   fade-out at 0.5, the same image in a box: pixel (8, 8) = ${nested.at(8, 8)}")
            line()
            line("3. Group opacity. The frame holds a red 16 x 16 dp image and a blue 8 x 8 dp image over its top left corner")
            line("   (no alignment: in the fading frame every layer lands at the top left anyway, as part 1 shows), at fade 0.5.")
            line("   Fading each draw gives the overlap alpha 1 - 0.5 * 0.5 = 0.75 (191.25 of 255) and a red and blue mix; fading the frame")
            line("   as one group would keep it at 0.5 (128) and blue only.")
            val overlap = draw(16, 1, fade / 2) {
                image("findings/red16.svg", loader)
                image("findings/blue8.svg", loader)
            }
            line("   inside the overlap (2, 2) = ${overlap.at(2, 2)}, outside it (12, 12) = ${overlap.at(12, 12)}")
            line()
            assertContentEquals(intArrayOf(8, 8, 16, 16), plain.bounds(::isRed), "the plain frame aligns in its slot")
            assertContentEquals(intArrayOf(0, 0, 8, 8), fadeStart.bounds(::isRed), "the fading frame has no slot to align in")
            assertTrue(alpha(direct.getRGB(8, 8)) in 126..130, "a direct layer takes the fade")
            assertEquals(255, alpha(nested.getRGB(8, 8)), "a nested layer drops the fade")
            assertTrue(alpha(overlap.getRGB(2, 2)) in 189..194, "Jewel fades each draw, not the group")
            assertTrue(alpha(overlap.getRGB(12, 12)) in 126..130)
            line("Result: the fading frame draws its content with no slot, so BottomRight lands at the top left (0, 0) instead")
            line("of (8, 8). A layer drawn directly in the frame takes the fade (alpha 128), but the same layer inside a box is")
            line("opaque (alpha 255): the nested context takes alpha 1 instead of the parent's. Reproduced. The direct case")
            line("also shows that Jewel fades each draw separately (overlap alpha about 0.75, measured ${alpha(overlap.getRGB(2, 2))} of 255), not the frame as a group, so")
            line("multiplying the inherited alpha into nested layers would still not fade a frame as one image.")
        }
}
