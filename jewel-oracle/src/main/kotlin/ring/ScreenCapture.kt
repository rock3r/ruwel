// Captures an on-screen oracle window with no colour conversion, so a golden holds exactly the
// pixels that Skia drew (issue #64, docs/ON_SCREEN_CAPTURE.md).
//
// Skiko's Metal layer has no colour space. The window server then treats its pixels as sRGB and
// converts them to the display's colour space when it composites the screen, and java.awt.Robot
// converts the capture back to sRGB. On the 2x Mac (M1 Max, built-in XDR display) the first
// conversion is not repeatable: the same window, captured in two runs, differs by 1 level in whole
// colour areas, and Robot's conversion back turns that into up to 2 levels.
//
// So the oracle tags the layer with the colour space of its screen. The window server then copies
// the pixels without conversion, and [capture] reads the window's bytes as they are
// (CGWindowListCreateImage, read through the Java FFM API). Both steps call macOS directly.
// [capture] takes only the oracle's own window, so another window that opens on top of it (a
// notification, another app's floating window) cannot end up in a golden.
package ring

import java.awt.image.BufferedImage
import java.lang.foreign.*
import java.lang.foreign.ValueLayout.*
import java.lang.invoke.MethodHandle

object ScreenCapture {
    private val linker = Linker.nativeLinker()
    private fun lib(path: String) = SymbolLookup.libraryLookup(path, Arena.global())
    private val cg by lazy { lib("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics") }
    private val cf by lazy { lib("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation") }
    private val objc by lazy { lib("/usr/lib/libobjc.A.dylib") }
    private fun fn(l: SymbolLookup, name: String, d: FunctionDescriptor): MethodHandle = linker.downcallHandle(l.find(name).orElseThrow(), d)
    private val RECT = MemoryLayout.structLayout(JAVA_DOUBLE, JAVA_DOUBLE, JAVA_DOUBLE, JAVA_DOUBLE)

    private val listCreateImage by lazy { fn(cg, "CGWindowListCreateImage", FunctionDescriptor.of(ADDRESS, RECT, JAVA_INT, JAVA_INT, JAVA_INT)) }
    private val imageProvider by lazy { fn(cg, "CGImageGetDataProvider", FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val providerCopyData by lazy { fn(cg, "CGDataProviderCopyData", FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val imageLong = mutableMapOf<String, MethodHandle>()
    private fun imageInfo(name: String, image: MemorySegment): Long =
        imageLong.getOrPut(name) { fn(cg, name, FunctionDescriptor.of(JAVA_LONG, ADDRESS)) }.invokeExact(image) as Long
    private val imageBitmapInfo by lazy { fn(cg, "CGImageGetBitmapInfo", FunctionDescriptor.of(JAVA_INT, ADDRESS)) }
    private val imageColorSpace by lazy { fn(cg, "CGImageGetColorSpace", FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val colorSpaceIcc by lazy { fn(cg, "CGColorSpaceCopyICCData", FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val dataBytes by lazy { fn(cf, "CFDataGetBytePtr", FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val dataLength by lazy { fn(cf, "CFDataGetLength", FunctionDescriptor.of(JAVA_LONG, ADDRESS)) }
    private val release by lazy { fn(cf, "CFRelease", FunctionDescriptor.ofVoid(ADDRESS)) }

    private val selector by lazy { fn(objc, "sel_registerName", FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val className by lazy { fn(objc, "object_getClassName", FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val msgSend by lazy { objc.find("objc_msgSend").orElseThrow() }
    private val send by lazy { linker.downcallHandle(msgSend, FunctionDescriptor.of(ADDRESS, ADDRESS, ADDRESS)) }
    private val sendIndex by lazy { linker.downcallHandle(msgSend, FunctionDescriptor.of(ADDRESS, ADDRESS, ADDRESS, JAVA_LONG)) }
    private val sendLong by lazy { linker.downcallHandle(msgSend, FunctionDescriptor.of(JAVA_LONG, ADDRESS, ADDRESS)) }
    private val sendOnMain by lazy { linker.downcallHandle(msgSend, FunctionDescriptor.ofVoid(ADDRESS, ADDRESS, ADDRESS, ADDRESS, JAVA_BYTE)) }

    private fun sel(name: String): MemorySegment = Arena.ofConfined().use { selector.invokeExact(it.allocateFrom(name)) as MemorySegment }
    private fun call(o: MemorySegment, name: String): MemorySegment = send.invokeExact(o, sel(name)) as MemorySegment
    private fun classOf(o: MemorySegment) = (className.invokeExact(o) as MemorySegment).reinterpret(256).getString(0)

    private fun cfData(d: MemorySegment): ByteArray {
        val n = dataLength.invokeExact(d) as Long
        return (dataBytes.invokeExact(d) as MemorySegment).reinterpret(n).toArray(JAVA_BYTE)
    }

    private fun iccOf(colorSpace: MemorySegment): ByteArray? {
        if (colorSpace == MemorySegment.NULL) return null
        val d = colorSpaceIcc.invokeExact(colorSpace) as MemorySegment
        if (d == MemorySegment.NULL) return null
        return cfData(d).also { release.invokeExact(d) }
    }

    private fun metalLayer(layer: MemorySegment): MemorySegment? {
        if (layer == MemorySegment.NULL) return null
        if (classOf(layer) == "AWTMetalLayer") return layer
        val subs = call(layer, "sublayers")
        if (subs == MemorySegment.NULL) return null
        val n = sendLong.invokeExact(subs, sel("count")) as Long
        for (i in 0 until n) metalLayer(sendIndex.invokeExact(subs, sel("objectAtIndex:"), i) as MemorySegment)?.let { return it }
        return null
    }

    /**
     * Tags Skiko's Metal layer in the NSWindow [nsWindow] with the colour space of the window's
     * screen, so the window server shows the layer's pixels without converting them. Returns that
     * colour space's ICC profile, which every [capture] must then carry.
     */
    fun useScreenColourSpace(nsWindow: Long): ByteArray {
        val window = MemorySegment.ofAddress(nsWindow)
        val layer = metalLayer(call(call(window, "contentView"), "layer"))
            ?: error("the window has no Skiko Metal layer (AWTMetalLayer)")
        val screen = call(window, "screen")
        check(screen != MemorySegment.NULL) { "the window is on no screen" }
        val space = call(call(screen, "colorSpace"), "CGColorSpace")
        val icc = iccOf(space) ?: error("the screen's colour space has no ICC profile")
        // Layer properties belong to the main thread; wait until the layer has the colour space.
        sendOnMain.invokeExact(layer, sel("performSelectorOnMainThread:withObject:waitUntilDone:"), sel("setColorspace:"), space, 1.toByte())
        return icc
    }

    private val getClass by lazy { fn(objc, "objc_getClass", FunctionDescriptor.of(ADDRESS, ADDRESS)) }

    /**
     * The ICC profile of the primary screen's colour space, without a window: the screen that AWT's
     * default device is and that the oracle windows open on. MachineProbe.kt reads it for the
     * golden cache key; [useScreenColourSpace] reads the same profile from a window's screen.
     */
    fun primaryScreenIcc(): ByteArray {
        val cls = Arena.ofConfined().use { getClass.invokeExact(it.allocateFrom("NSScreen")) as MemorySegment }
        check(cls != MemorySegment.NULL) { "AppKit is not loaded: start AWT before reading the screen" }
        val screens = call(cls, "screens")
        check(screens != MemorySegment.NULL && (sendLong.invokeExact(screens, sel("count")) as Long) > 0) { "no screen" }
        val screen = sendIndex.invokeExact(screens, sel("objectAtIndex:"), 0L) as MemorySegment
        return iccOf(call(call(screen, "colorSpace"), "CGColorSpace")) ?: error("the screen's colour space has no ICC profile")
    }

    /** The window server's number for the NSWindow [nsWindow], which [capture] takes. */
    fun windowNumber(nsWindow: Long): Long = sendLong.invokeExact(MemorySegment.ofAddress(nsWindow), sel("windowNumber")) as Long

    /** A screen capture: the pixels as 0xAARRGGBB, and the ICC profile of the colour space they are in. */
    class Capture(val image: BufferedImage, val icc: ByteArray?)

    /**
     * A captured pixel that is not opaque. A window that macOS is not compositing, for example
     * because the person switched to another desktop (Space), captures as transparent.
     */
    class NotOpaque(val x: Int, val y: Int, val alpha: Int) : IllegalArgumentException("pixel ($x, $y) is not opaque (alpha $alpha)")

    /**
     * Runs [capture] until it returns an opaque image: a [NotOpaque] capture is tried again up to
     * [attempts] times, [waitMs] apart, then [giveUp] gets the last error and the seconds waited.
     * Any other exception is not caught.
     */
    suspend fun <T> retryTransparent(attempts: Int = 20, waitMs: Long = 500, capture: () -> T, giveUp: (NotOpaque, Long) -> Nothing): T {
        for (attempt in 1..attempts) {
            try { return capture() } catch (e: NotOpaque) {
                if (attempt == attempts) giveUp(e, attempts * waitMs / 1000)
                kotlinx.coroutines.delay(waitMs)
            }
        }
        error("attempts must be at least 1")
    }

    /**
     * Captures the screen rectangle (in points) of the window [window] (a [windowNumber]) at the
     * display's full resolution, as the bytes are. Other windows are left out, even when on top.
     */
    fun capture(window: Long, x: Int, y: Int, width: Int, height: Int, translucent: Boolean = false): Capture = Arena.ofConfined().use { arena ->
        val rect = arena.allocate(RECT)
        rect.set(JAVA_DOUBLE, 0, x.toDouble()); rect.set(JAVA_DOUBLE, 8, y.toDouble())
        rect.set(JAVA_DOUBLE, 16, width.toDouble()); rect.set(JAVA_DOUBLE, 24, height.toDouble())
        // kCGWindowListOptionIncludingWindow: this window alone; kCGWindowImageBoundsIgnoreFraming | BestResolution.
        val image = listCreateImage.invokeExact(rect, 8, window.toInt(), 1 or 8) as MemorySegment
        check(image != MemorySegment.NULL) { "CGWindowListCreateImage returned no image (is Screen Recording allowed?)" }
        try {
            val data = providerCopyData.invokeExact(imageProvider.invokeExact(image) as MemorySegment) as MemorySegment
            val bytes = try { cfData(data) } finally { release.invokeExact(data) }
            val w = imageInfo("CGImageGetWidth", image).toInt(); val h = imageInfo("CGImageGetHeight", image).toInt()
            val argb = decode(bytes, w, h, imageInfo("CGImageGetBytesPerRow", image).toInt(), imageInfo("CGImageGetBitsPerPixel", image).toInt(),
                imageInfo("CGImageGetBitsPerComponent", image).toInt(), imageBitmapInfo.invokeExact(image) as Int, translucent)
            val out = BufferedImage(w, h, if (translucent) BufferedImage.TYPE_INT_ARGB else BufferedImage.TYPE_INT_RGB).apply { setRGB(0, 0, w, h, argb, 0, w) }
            Capture(out, iccOf(imageColorSpace.invokeExact(image) as MemorySegment))
        } finally {
            release.invokeExact(image)
        }
    }

    /**
     * Turns the bytes of a CGImage into 0xAARRGGBB pixels, without changing any value. Accepts only
     * 8-bit RGB with alpha or a padding byte first, in either byte order. Every pixel must be opaque:
     * an opaque pixel is the same premultiplied or not, so no division can round a value.
     *
     * A [translucent] window, a native popup (#388), has pixels that are not opaque at its rounded
     * corners. Then a pixel may have any alpha, and the result keeps it. A premultiplied pixel that is
     * not opaque is divided by its alpha, so its colour can be off by a rounding step; an opaque pixel
     * keeps its exact value. Only a capture whose every pixel is fully transparent is refused, as a
     * window that macOS does not composite.
     */
    fun decode(bytes: ByteArray, width: Int, height: Int, bytesPerRow: Int, bitsPerPixel: Int, bitsPerComponent: Int, bitmapInfo: Int,
               translucent: Boolean = false): IntArray {
        require(bitsPerPixel == 32 && bitsPerComponent == 8) { "unsupported pixel format: $bitsPerPixel bits per pixel, $bitsPerComponent per component" }
        val alpha = bitmapInfo and 0x1F // kCGBitmapAlphaInfoMask
        val order = bitmapInfo and 0x7000 // kCGBitmapByteOrderMask
        require(bitmapInfo and 0x100 == 0) { "unsupported pixel format: floating-point components" }
        // kCGImageAlphaPremultipliedFirst, kCGImageAlphaFirst, kCGImageAlphaNoneSkipFirst.
        require(alpha == 2 || alpha == 4 || alpha == 6) { "unsupported alpha layout $alpha (bitmap info 0x${bitmapInfo.toString(16)})" }
        // kCGBitmapByteOrder32Little stores B, G, R, A; the default and 32Big store A, R, G, B.
        val little = when (order) { 0x2000 -> true; 0, 0x4000 -> false
            else -> throw IllegalArgumentException("unsupported byte order 0x${order.toString(16)}") }
        require(bytesPerRow >= width * 4 && bytes.size >= (height - 1) * bytesPerRow + width * 4) { "too few bytes for a ${width}x$height image" }
        val out = IntArray(width * height)
        var anyVisible = false
        for (y in 0 until height) for (x in 0 until width) {
            val o = y * bytesPerRow + x * 4
            val b0 = bytes[o].toInt() and 255; val b1 = bytes[o + 1].toInt() and 255
            val b2 = bytes[o + 2].toInt() and 255; val b3 = bytes[o + 3].toInt() and 255
            val (a, r, g, b) = if (little) listOf(b3, b2, b1, b0) else listOf(b0, b1, b2, b3)
            val opaque = if (alpha == 6) 255 else a
            if (opaque == 255) { out[y * width + x] = (255 shl 24) or (r shl 16) or (g shl 8) or b; anyVisible = true; continue }
            if (!translucent) throw NotOpaque(x, y, a)
            if (opaque > 0) anyVisible = true
            // kCGImageAlphaPremultipliedFirst: the colour was multiplied by the alpha.
            fun straight(c: Int) = if (alpha != 2 || opaque == 0) c else minOf(255, (c * 255 + opaque / 2) / opaque)
            out[y * width + x] = (opaque shl 24) or (straight(r) shl 16) or (straight(g) shl 8) or straight(b)
        }
        if (translucent && !anyVisible) throw NotOpaque(0, 0, 0)
        return out
    }

    /**
     * The colours that the capture check draws, one square each: Int UI colours that the runs in
     * issue #64 changed, and a grey ramp.
     */
    val CHECK_COLOURS = listOf(0x3574F0, 0x3369D6, 0xDFE1E5, 0x868A91, 0x6F737A, 0xC9CCD6, 0x2B2D30, 0x000000, 0x404040, 0x808080, 0xC0C0C0, 0xFFFFFF)

    /** The squares whose captured centre pixel (0xRRGGBB, [actual]) is not the colour drawn there ([expected]). */
    fun colourMismatches(expected: List<Int>, actual: List<Int>): List<String> =
        expected.indices.filter { i -> (actual.getOrNull(i) ?: -1) and 0xFFFFFF != expected[i] }.map { i ->
            "drew #%06X, captured %s".format(expected[i], actual.getOrNull(i)?.let { "#%06X".format(it and 0xFFFFFF) } ?: "nothing")
        }
}
