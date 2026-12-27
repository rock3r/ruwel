// Async image scale: the harness fixture for the content scales and alignments of Coil 3.2.0's
// AsyncImage (coil-compose), which Ruwel's async_image follows (#647). The image is
// assets/async_image_scale.png, 160 by 96 px: four coloured quarters, a white circle in the top
// left one and a dark square in the bottom right one, so a stretch, a crop or a shift shows. It
// loads at its original size, so only the content scale decides how it is drawn.
// Three rows show each of Compose's seven content scales, centred, in a box wider than the image's
// shape (72 by 40 dp), one taller (40 by 72 dp) and one larger than the image (96 by 64 dp). A
// fourth row shows Crop and None with the alignments at the corners, and None centred in a box of
// 40.5 dp, which the image overflows by an odd number of pixels (79 by 15 at 2x).
// Rune side: rune-intui/parity/src/fixtures/async_image_scale.rs. Scenarios: scenarios/async_image_scale/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.size.Size
import kotlinx.coroutines.Dispatchers
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme

object AsyncImageScaleFixture : Fixture {
    override val name = "async_image_scale"
    override val width = 760
    override val height = 328

    override val scenes = listOf(Scene("normal"))

    /** The colour of each box, behind the image. */
    val BOX = Color(0xFFC9CCD6)

    /** The content scales, by the name that the keys use. */
    val SCALES = listOf(
        "fit" to ContentScale.Fit, "crop" to ContentScale.Crop, "fill_bounds" to ContentScale.FillBounds,
        "fill_width" to ContentScale.FillWidth, "fill_height" to ContentScale.FillHeight,
        "inside" to ContentScale.Inside, "none" to ContentScale.None,
    )

    /** The boxes of the first three rows: a name, a width and a height in dp. */
    val SHAPES = listOf(Triple("wide", 72, 40), Triple("tall", 40, 72), Triple("large", 96, 64))

    /** The fourth row: a key, a content scale, an alignment and a box. */
    val ALIGNED = listOf(
        Triple("crop_start", ContentScale.Crop, Alignment.TopStart) to SHAPES[0],
        Triple("crop_end", ContentScale.Crop, Alignment.BottomEnd) to SHAPES[0],
        Triple("none_start", ContentScale.None, Alignment.TopStart) to SHAPES[1],
        Triple("none_end", ContentScale.None, Alignment.BottomEnd) to SHAPES[1],
    )

    private val bytes: ByteArray by lazy {
        AsyncImageScaleFixture::class.java.getResourceAsStream("/async_image_scale.png")!!.use { it.readBytes() }
    }

    private val loader: ImageLoader by lazy {
        ImageLoader.Builder(PlatformContext.INSTANCE).coroutineContext(Dispatchers.Unconfined).build()
    }

    private val request: ImageRequest by lazy {
        ImageRequest.Builder(PlatformContext.INSTANCE).data(bytes).size(Size.ORIGINAL).build()
    }

    @Composable
    private fun Cell(key: String, scale: ContentScale, alignment: Alignment, w: Float, h: Float) {
        AsyncImage(model = request, contentDescription = key, imageLoader = loader,
            modifier = Modifier.size(w.dp, h.dp).background(BOX).testTag(key), contentScale = scale, alignment = alignment)
    }

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                Column(Modifier.offset(20.dp, 20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    for ((shape, w, h) in SHAPES) {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            for ((name, scale) in SCALES) {
                                Box(Modifier.width(96.dp)) { Cell("as_${shape}_$name", scale, Alignment.Center, w.toFloat(), h.toFloat()) }
                            }
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        for ((cell, shape) in ALIGNED) {
                            Box(Modifier.width(96.dp)) { Cell("as_${cell.first}", cell.second, cell.third, shape.second.toFloat(), shape.third.toFloat()) }
                        }
                        Box(Modifier.width(96.dp)) { Cell("as_none_odd", ContentScale.None, Alignment.Center, 40.5f, 40.5f) }
                    }
                }
            }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}
