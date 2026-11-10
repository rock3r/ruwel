// On-screen evidence for two "not a Jewel bug" entries in docs/JEWEL_FINDINGS.md: the focus ring
// corners (software vs Metal) and the radio glyph asymmetry. Radios are drawn three ways: Jewel's
// Icon, Compose resources' decodeToSvgPainter (what Jewel calls) and Compose UI's loadSvgPainter. Opens one undecorated, non-focusable
// window that never takes focus, draws plain Compose or Jewel content at fixed device-pixel origins,
// and captures only that window's content (java.awt.Robot, full Retina resolution).
//
// Usage: ./gradlew rasterEvidence -Pout=<dir> -Pmode=ring|radio [-PrenderApi=SOFTWARE|METAL]
// Writes <out>/<mode>_<api>.png and <out>/<mode>_<api>.txt (render API, scale, glyph origins).
package ring

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.loadSvgPainter
import org.jetbrains.compose.resources.decodeToSvgPainter
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.WindowPosition
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import java.awt.Rectangle
import java.awt.Robot
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlinx.coroutines.delay
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.icon.PathIconKey

private const val ASSET_DIR = "com/intellij/ide/ui/laf/icons/intellij/"
private val ASSETS = listOf("radioFocused.svg", "radioSelectedFocused.svg")
private val OFFSETS_DP = listOf(0f, 0.25f, 0.5f) // 0, 0.5 and 1 device px at 2x

/** One glyph: which asset, which renderer, and its top-left in dp inside the window. */
private data class Cell(val asset: String, val renderer: String, val offset: Float, val x: Float, val y: Float)

private fun cells(): List<Cell> {
    val out = mutableListOf<Cell>()
    var row = 0
    for (asset in ASSETS) for (renderer in listOf("jewel", "resources", "plain")) {
        OFFSETS_DP.forEachIndexed { col, off -> out += Cell(asset, renderer, off, 16f + col * 40f + off, 16f + row * 40f + off) }
        row++
    }
    return out
}

fun main(args: Array<String>) {
    val out = File(args[0]).apply { mkdirs() }
    val mode = args.getOrElse(1) { "ring" }
    val cells = cells()
    val size = if (mode == "ring") DpSize(120.dp, 76.dp) else DpSize(152.dp, 264.dp)
    application {
        val state = rememberWindowState(position = WindowPosition(300.dp, 300.dp), size = size)
        Window(onCloseRequest = ::exitApplication, state = state, undecorated = true, alwaysOnTop = true,
            resizable = false, focusable = false, title = "raster-evidence") {
            IntUiTheme(isDark = false) {
                Box(Modifier.fillMaxSize().background(Color.White)) {
                    if (mode == "ring") PlainRing() else Radios(cells)
                }
            }
            LaunchedEffect(Unit) {
                delay(1500)
                val api = window.renderApi.toString().lowercase()
                val p = window.contentPane.locationOnScreen
                val bounds = Rectangle(p.x, p.y, window.contentPane.width, window.contentPane.height)
                val shot = Robot().createMultiResolutionScreenCapture(bounds)
                val img = shot.resolutionVariants.maxByOrNull { it.getWidth(null) } as BufferedImage
                val scale = img.width.toDouble() / bounds.width
                ImageIO.write(img, "png", File(out, "${mode}_$api.png"))
                File(out, "${mode}_$api.txt").writeText(buildString {
                    appendLine("renderApi=$api scale=$scale size=${img.width}x${img.height} windowFocused=${window.isFocused}")
                    if (mode == "radio") for (c in cells)
                        appendLine("${c.asset} ${c.renderer} offset_dp=${c.offset} origin_px=${c.x * scale},${c.y * scale} size_px=${24 * scale}")
                })
                println(File(out, "${mode}_$api.txt").readText())
                exitApplication()
            }
        }
    }
}

/** The ring geometry tools/ring_ideal.py scores: a 2 dp stroke centred on the 4 dp rounded rect
 * (16, 16)-(88, 44) dp grown by 1.5 dp. Plain Compose, no Jewel code and no button. */
@androidx.compose.runtime.Composable
private fun PlainRing() {
    Canvas(Modifier.fillMaxSize()) {
        val g = 1.5.dp.toPx()
        val l = 16.dp.toPx() - g; val t = 16.dp.toPx() - g
        val r = 88.dp.toPx() + g; val b = 44.dp.toPx() + g
        drawRoundRect(Color(0xFF3574F0), Offset(l, t), Size(r - l, b - t),
            CornerRadius(4.dp.toPx() + g), style = Stroke(2.dp.toPx()))
    }
}

@androidx.compose.runtime.Composable
private fun Radios(cells: List<Cell>) {
    val density = LocalDensity.current
    for (c in cells) {
        val m = Modifier.absoluteOffset(c.x.dp, c.y.dp).size(24.dp)
        if (c.renderer == "jewel") {
            Icon(PathIconKey(ASSET_DIR + c.asset, Cell::class.java), null, m)
        } else if (c.renderer == "resources") {
            // The loader Jewel's ResourcePainterProvider calls, without Jewel.
            val bytes = Cell::class.java.classLoader.getResourceAsStream(ASSET_DIR + c.asset)!!.readAllBytes()
            Image(bytes.decodeToSvgPainter(density), null, m)
        } else {
            val painter = Cell::class.java.classLoader.getResourceAsStream(ASSET_DIR + c.asset)!!
                .use { loadSvgPainter(it, density) }
            Image(painter, null, m)
        }
    }
}
