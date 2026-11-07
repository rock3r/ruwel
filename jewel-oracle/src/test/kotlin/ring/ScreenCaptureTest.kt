package ring

import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** The parts of the exact screen capture (issue #64) that run without a display. */
class ScreenCaptureTest {
    // kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little: what CGWindowListCreateImage returns on the 2x Mac.
    private val bgra = 0x2002

    private fun bytes(vararg v: Int) = ByteArray(v.size) { v[it].toByte() }

    @Test
    fun capturedBytesKeepEveryValue() {
        // Two pixels per row and two padding bytes per row: #3574F0 and #DFE1E5, then #3369D6 and #868A91.
        val raw = bytes(
            0xF0, 0x74, 0x35, 0xFF, 0xE5, 0xE1, 0xDF, 0xFF, 0, 0,
            0xD6, 0x69, 0x33, 0xFF, 0x91, 0x8A, 0x86, 0xFF, 0, 0)
        val px = ScreenCapture.decode(raw, 2, 2, 10, 32, 8, bgra)
        assertContentEquals(intArrayOf(0xFF3574F0.toInt(), 0xFFDFE1E5.toInt(), 0xFF3369D6.toInt(), 0xFF868A91.toInt()), px)
    }

    @Test
    fun bigEndianBytesAreReadAsArgb() {
        assertContentEquals(intArrayOf(0xFF3574F0.toInt()), ScreenCapture.decode(bytes(0xFF, 0x35, 0x74, 0xF0), 1, 1, 4, 32, 8, 0x4002))
        // kCGImageAlphaNoneSkipFirst: the first byte is padding, so its value does not matter.
        assertContentEquals(intArrayOf(0xFF3574F0.toInt()), ScreenCapture.decode(bytes(0x00, 0x35, 0x74, 0xF0), 1, 1, 4, 32, 8, 0x0006))
    }

    @Test
    fun formatsThatWouldNeedAConversionAreRefused() {
        val one = bytes(0xF0, 0x74, 0x35, 0xFF)
        // Alpha last, 16-bit components, floating-point components, and a translucent pixel.
        assertFailsWith<IllegalArgumentException> { ScreenCapture.decode(one, 1, 1, 4, 32, 8, 0x2001) }
        assertFailsWith<IllegalArgumentException> { ScreenCapture.decode(ByteArray(8), 1, 1, 8, 64, 16, 0x1002) }
        assertFailsWith<IllegalArgumentException> { ScreenCapture.decode(one, 1, 1, 4, 32, 8, bgra or 0x100) }
        assertFailsWith<IllegalArgumentException> { ScreenCapture.decode(bytes(0xF0, 0x74, 0x35, 0x80), 1, 1, 4, 32, 8, bgra) }
        assertFailsWith<IllegalArgumentException> { ScreenCapture.decode(one, 2, 1, 8, 32, 8, bgra) }
    }

    @Test
    fun theColourCheckFailsOnTheJitterSeenInIssue64() {
        val drawn = ScreenCapture.CHECK_COLOURS
        assertEquals(emptyList(), ScreenCapture.colourMismatches(drawn, drawn.map { it or (0xFF shl 24) }))
        // The accent blue came back as (52,116,240) in one run and (53,115,240) in the other.
        val captured = drawn.map { if (it == 0x3574F0) 0x3573F0 else it }
        assertEquals(listOf("drew #3574F0, captured #3573F0"), ScreenCapture.colourMismatches(drawn, captured))
        assertEquals(listOf("drew #3574F0, captured nothing"), ScreenCapture.colourMismatches(listOf(0x3574F0), emptyList()))
        for (c in listOf(0x3574F0, 0x3369D6, 0xDFE1E5, 0x868A91, 0x6F737A)) assertTrue(c in drawn, "#%06X".format(c))
    }
}
