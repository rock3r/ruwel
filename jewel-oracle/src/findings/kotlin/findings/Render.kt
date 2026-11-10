// Rendering helpers for the reproductions: a Jewel composition drawn headless with Skia, and an SVG
// drawn as the IDE's Swing side draws it, through the IntelliJ Platform's SVG loader and the new
// icon API's Swing frontend.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import com.intellij.platform.icons.impl.patchers.DefaultSvgPatcher
import com.intellij.ui.svg.loadSvg
import com.intellij.util.SVGLoader
import java.awt.image.BufferedImage

/** [content] drawn headless at [density] in a [width] x [height] dp root, as an ARGB image. */
fun renderCompose(width: Int, height: Int, density: Float = 1f, content: @Composable () -> Unit): BufferedImage {
    var image: BufferedImage? = null
    runSkikoComposeUiTest(
        size = androidx.compose.ui.geometry.Size(width * density, height * density),
        density = Density(density),
    ) {
        setContent(content)
        waitForIdle()
        image = onRoot().captureToImage().toAwtImage()
    }
    return image!!
}

/** A resource under src/findings/resources/findings/. */
fun resource(name: String): ByteArray =
    Evidence::class.java.classLoader.getResourceAsStream("findings/$name")?.readAllBytes() ?: error("findings/$name is missing")

/**
 * The platform's Swing frontend for the new icon API (`ProxySvgPatcher` in
 * `com.intellij.platform.icons.impl.intellij.rendering`, icons-impl-intellij 263.7307.200), with
 * [patcher] and no stroke or root patcher. It is internal to the platform, so it is built by
 * reflection.
 */
fun swingPatcherProvider(patcher: DefaultSvgPatcher): SVGLoader.SvgElementColorPatcherProvider {
    val cls = Class.forName("com.intellij.platform.icons.impl.intellij.rendering.ProxySvgPatcher")
    val ctor = cls.declaredConstructors.single { it.parameterCount == 3 }
    ctor.isAccessible = true
    return ctor.newInstance(null, patcher, null) as SVGLoader.SvgElementColorPatcherProvider
}

/** [svg] drawn as the IDE's Swing side draws a new-API icon with [provider], at [scale]. */
fun renderSwing(name: String, svg: ByteArray, scale: Float, provider: SVGLoader.SvgElementColorPatcherProvider?): BufferedImage =
    loadSvg(name, svg.inputStream(), scale, null, provider)

/** The colour at ([x], [y]) as #AARRGGBB. */
fun BufferedImage.at(x: Int, y: Int) = hex(getRGB(x, y))

/** The pixel bounds (x0, y0, x1, y1, end exclusive) where [match] holds, or null when nowhere. */
fun BufferedImage.bounds(match: (Int) -> Boolean): IntArray? {
    var x0 = Int.MAX_VALUE; var y0 = Int.MAX_VALUE; var x1 = -1; var y1 = -1
    for (y in 0 until height) for (x in 0 until width) if (match(getRGB(x, y))) {
        x0 = minOf(x0, x); y0 = minOf(y0, y); x1 = maxOf(x1, x + 1); y1 = maxOf(y1, y + 1)
    }
    return if (x1 < 0) null else intArrayOf(x0, y0, x1, y1)
}

/** Pixels whose dominant channel is red, green or blue (alpha above half), as Jewel draws the solid test SVGs. */
fun isRed(argb: Int) = (argb ushr 24) > 127 && (argb shr 16 and 255) > 127 && (argb shr 8 and 255) < 64 && (argb and 255) < 64
fun isGreen(argb: Int) = (argb ushr 24) > 127 && (argb shr 8 and 255) > 127 && (argb shr 16 and 255) < 64 && (argb and 255) < 64
fun isBlue(argb: Int) = (argb ushr 24) > 127 && (argb and 255) > 127 && (argb shr 16 and 255) < 64 && (argb shr 8 and 255) < 64

fun IntArray?.show() = if (this == null) "none" else "x ${this[0]}..${this[2]}, y ${this[1]}..${this[3]} (${this[2] - this[0]} x ${this[3] - this[1]} px)"

/** A new-API icon designed by [design], drawn by Jewel's `Icon` in a [box] x [box] dp box, in the light theme. */
fun jewelIcon(box: Int, density: Float = 1f, scale: com.intellij.platform.icons.scale.IconScale? = null,
              design: com.intellij.platform.icons.design.IconDesigner.() -> Unit): BufferedImage =
    renderCompose(box, box, density) {
        org.jetbrains.jewel.intui.standalone.theme.IntUiTheme(isDark = false) {
            androidx.compose.foundation.layout.Box(Modifier.size(box.dp)) {
                org.jetbrains.jewel.ui.component.Icon(contentDescription = null, scale = scale) { design() }
            }
        }
    }

val loader: ClassLoader = Evidence::class.java.classLoader
