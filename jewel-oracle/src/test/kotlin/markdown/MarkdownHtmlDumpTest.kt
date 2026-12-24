package markdown

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/** Ruwel's `cargo test` compares how it reads HTML with the committed blocks, so they must stay equal to what this Jewel version gives. */
class MarkdownHtmlDumpTest {
    @Test
    fun committedBlocksEqualAFreshDump() =
        assertEquals(blocksText(File("..")), File("..", BLOCKS_PATH).readText(), "$BLOCKS_PATH differs from a fresh dump. Update it: ./gradlew dumpMarkdownHtml")
}
