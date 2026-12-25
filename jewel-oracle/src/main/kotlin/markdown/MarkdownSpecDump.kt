// The dump of plain Markdown (#422): what Jewel's MarkdownProcessor makes of the sources in its own parser tests, for
// Ruwel's parser in rune-intui/src/ruwel/markdown/parse.rs. It writes parity/jewel_markdown_spec/blocks.json, which is
// committed and compared with a fresh dump by MarkdownSpecDumpTest. The sources are in
// parity/jewel_markdown_spec/sources.json. They are the examples of the CommonMark specification and a few more, from
// Jewel's MarkdownProcessorDocumentParsingTest and MarkdownProcessorDocumentParsingExtraTest at 0.45.0.
//
// Usage: ./gradlew dumpMarkdownSpec   (writes the file into the repository)
package markdown

import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.markdown.processing.MarkdownProcessor

const val SPEC_SOURCES_PATH = "parity/jewel_markdown_spec/sources.json"
const val SPEC_BLOCKS_PATH = "parity/jewel_markdown_spec/blocks.json"

/** One case per line: the Markdown and the outline of its blocks. */
@OptIn(ExperimentalJewelApi::class)
fun specBlocksText(root: File): String {
    val sources = Json.decodeFromString<List<String>>(root.resolve(SPEC_SOURCES_PATH).readText())
    val processor = MarkdownProcessor()
    return sources.joinToString(",\n", "[\n", "\n]\n") { source ->
        buildJsonArray { add(source); add(outlines(processor.processMarkdownDocument(source))) }.toString()
    }
}

fun main(args: Array<String>) {
    val root = File(args.getOrElse(0) { ".." })
    root.resolve(SPEC_BLOCKS_PATH).writeText(specBlocksText(root))
}
