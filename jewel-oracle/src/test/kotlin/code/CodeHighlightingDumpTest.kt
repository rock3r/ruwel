package code

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Ruwel highlights with the committed grammars, and its `cargo test` compares its tokens with the
 * committed ones, so both must stay equal to what this Jewel version gives.
 */
class CodeHighlightingDumpTest {
    private val root = File("..")

    @Test
    fun committedGrammarsEqualAFreshDump() =
        assertEquals(grammarsRust(), root.resolve(GRAMMARS_PATH).readText(), "$GRAMMARS_PATH differs from a fresh dump. Update it: ./gradlew dumpCodeHighlighting")

    @Test
    fun committedTokensEqualAFreshDump() =
        assertEquals(tokensText(root), root.resolve(TOKENS_PATH).readText(), "$TOKENS_PATH differs from a fresh dump. Update it: ./gradlew dumpCodeHighlighting")
}
