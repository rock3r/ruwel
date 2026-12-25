package markdown

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/** Ruwel's `cargo test` compares how it reads Markdown with the committed blocks, so they must stay equal to what this Jewel version gives. */
class MarkdownSpecDumpTest {
    @Test
    fun committedBlocksEqualAFreshDump() =
        assertEquals(specBlocksText(File("..")), File("..", SPEC_BLOCKS_PATH).readText(), "$SPEC_BLOCKS_PATH differs from a fresh dump. Update it: ./gradlew dumpMarkdownSpec")
}
