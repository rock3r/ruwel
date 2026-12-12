import coil3.ImageLoader
import coil3.PlatformContext
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.transformations
import coil3.size.Size
import coil3.toBitmap
import coil3.transform.Transformation
import java.io.File
import kotlinx.coroutines.runBlocking
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorSpace
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import org.jetbrains.skia.ImageInfo

/**
 * Writes what Coil 3.2.0 gives for each source image in a folder, after a grayscale and after a
 * blur: `coil-<source>-<transformation>.png` for `source-<source>`. The sources are opaque. The test
 * `rune-intui/src/ruwel/image/transform_tests.rs` has the same two transformations, and compares
 * its pixels with these.
 */
fun main(args: Array<String>) = runBlocking {
    val dir = File(args[0])
    val loader = ImageLoader(PlatformContext.INSTANCE)
    for (source in dir.listFiles()!!.filter { it.name.startsWith("source-") }.sorted()) {
        for (transformation in listOf(Pixels("grayscale") { _, _, v -> grayscale(v) }, Pixels("blur", ::blur))) {
            val request = ImageRequest.Builder(PlatformContext.INSTANCE)
                .data(source.readBytes())
                .size(Size.ORIGINAL)
                .transformations(transformation)
                .build()
            val result = loader.execute(request) as SuccessResult
            val png = Image.makeFromBitmap(result.image.toBitmap()).encodeToData(EncodedImageFormat.PNG)!!
            File(dir, "${source.nameWithoutExtension.replace("source-", "coil-")}-${transformation.cacheKey}.png").writeBytes(png.bytes)
        }
    }
}

private fun info(width: Int, height: Int) = ImageInfo(width, height, ColorType.RGBA_8888, ColorAlphaType.UNPREMUL, ColorSpace.sRGB)

class Pixels(override val cacheKey: String, private val change: (Int, Int, ByteArray) -> Unit) : Transformation() {
    override suspend fun transform(input: Bitmap, size: Size): Bitmap {
        val info = info(input.width, input.height)
        val rgba = input.readPixels(info, input.width * 4)!!
        change(input.width, input.height, rgba)
        return Bitmap().apply { installPixels(info, rgba, input.width * 4) }
    }
}

private fun ByteArray.at(i: Int) = this[i].toInt() and 255

fun grayscale(rgba: ByteArray) {
    for (i in rgba.indices step 4) {
        val y = (rgba.at(i) * 54 + rgba.at(i + 1) * 183 + rgba.at(i + 2) * 19) shr 8
        for (c in 0..2) rgba[i + c] = y.toByte()
    }
}

/** A box blur of radius 3, across and then down. Pixels past an edge count as the edge's. */
fun blur(width: Int, height: Int, rgba: ByteArray) {
    for ((dx, dy) in listOf(1 to 0, 0 to 1)) {
        val from = rgba.copyOf()
        for (y in 0 until height) for (x in 0 until width) for (c in 0..3) {
            var sum = 0
            for (k in -3..3) {
                sum += from.at(((y + k * dy).coerceIn(0, height - 1) * width + (x + k * dx).coerceIn(0, width - 1)) * 4 + c)
            }
            rgba[(y * width + x) * 4 + c] = ((sum + 3) / 7).toByte()
        }
    }
}
