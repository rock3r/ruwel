// The dump of HTML in Markdown (#810): what Jewel's MarkdownProcessor makes of pieces of Markdown with
// `parseEmbeddedHtml`, for Ruwel's reader in rune-intui/src/ruwel/markdown/embedded.rs. It writes
// parity/jewel_markdown_html/blocks.json, which is committed and compared with a fresh dump by
// MarkdownHtmlDumpTest. The pieces are the ones in parity/jewel_markdown_html/samples.txt, between lines of
// `=====`, and tags and texts put together at random, always the same ones.
//
// Usage: ./gradlew dumpMarkdownHtml   (writes the file into the repository)
package markdown

import java.io.File
import kotlin.random.Random
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.markdown.InlineMarkdown
import org.jetbrains.jewel.markdown.MarkdownBlock
import org.jetbrains.jewel.markdown.MarkdownMode
import org.jetbrains.jewel.markdown.processing.MarkdownParserFactory
import org.jetbrains.jewel.markdown.processing.MarkdownProcessor

const val SAMPLES_PATH = "parity/jewel_markdown_html/samples.txt"
const val BLOCKS_PATH = "parity/jewel_markdown_html/blocks.json"

/** How many random pieces the dump has. */
private const val PIECES = 1500

private val PARTS = listOf(
    "<p>", "</p>", "<b>", "</b>", "<i>", "</i>", "<a href=\"u\">", "</a>", "<ul>", "</ul>", "<ol>", "</ol>", "<li>", "</li>", "<h2>",
    "</h2>", "<pre>", "</pre>", "<code>", "</code>", "<br>", "<img src=\"s\" alt=\"t\">", "<div>", "</div>", "<span>", "</span>",
    "<p align=\"center\">", "text", "*em*", "**", "one two", " ", " ", "\n", "\n", "\n\n", "&amp;", "&lt;b&gt;", "<!-- c -->", "`c`",
    "- ", "<em>", "</em>",
)

/** A text in one style: `b` for strong, `c` for code, `e` for emphasis, `h` for a tag, a link's destination, and `i` for an image. */
private data class Piece(val flags: Set<Char>, val link: String?, val text: String) {
    val isImage get() = 'i' in flags
    val style get() = "bceh".filter { it in flags } + (link?.let { "<$it>" } ?: "") + if (isImage) "i" else ""
}

@OptIn(ExperimentalJewelApi::class)
private fun pieces(inlines: List<InlineMarkdown>, flags: Set<Char> = emptySet(), link: String? = null): List<Piece> = inlines.flatMap { inline ->
    when (inline) {
        is InlineMarkdown.Text -> listOf(Piece(flags, link, inline.content))
        is InlineMarkdown.Code -> listOf(Piece(flags + 'c', link, inline.content))
        is InlineMarkdown.HtmlInline -> listOf(Piece(flags + 'h', link, inline.content))
        is InlineMarkdown.Emphasis -> pieces(inline.inlineContent, flags + 'e', link)
        is InlineMarkdown.StrongEmphasis -> pieces(inline.inlineContent, flags + 'b', link)
        is InlineMarkdown.Link -> pieces(inline.inlineContent, flags, inline.destination)
        is InlineMarkdown.HardLineBreak -> listOf(Piece(flags, link, "\n"))
        is InlineMarkdown.SoftLineBreak -> listOf(Piece(flags, link, " "))
        is InlineMarkdown.Image -> {
            val size = { size: Any? -> size?.toString()?.filter(Char::isDigit) ?: "-" }
            listOf(Piece(flags + 'i', link, listOf(inline.source, inline.alt, inline.title ?: "-", size(inline.width), size(inline.height)).joinToString("|")))
        }
        else -> error("an inline the dump doesn't know: $inline")
    }
}

/** The text with each style's part in braces, as `{b:strong}`. Neighbours of one style are one part. */
private fun outline(inlines: List<InlineMarkdown>): String {
    val parts = mutableListOf<Pair<String, String>>()
    for (piece in pieces(inlines).filter { it.text.isNotEmpty() }) {
        val last = parts.lastOrNull()
        if (last != null && !piece.isImage && last.first == piece.style) parts[parts.lastIndex] = last.first to last.second + piece.text
        else parts += piece.style to piece.text
    }
    return parts.joinToString("") { (style, text) -> if (style.isEmpty()) text else "{$style:$text}" }
}

internal fun outlines(blocks: List<MarkdownBlock>): String = blocks.joinToString(" ") { outline(it) }

private fun items(list: MarkdownBlock.ListBlock): String =
    list.children.joinToString("", (if (list.isTight) "" else "~") + "[", "]") { "${it.level}(${outlines(it.children)})" }

@OptIn(ExperimentalJewelApi::class)
private fun outline(block: MarkdownBlock): String = when (block) {
    is MarkdownBlock.Paragraph -> "p'${outline(block.inlineContent)}'"
    is MarkdownBlock.Heading -> "h${block.level}'${outline(block.inlineContent)}'"
    is MarkdownBlock.BlockQuote -> ">(${outlines(block.children)})"
    is MarkdownBlock.ListItem -> "item(${outlines(block.children)})"
    is MarkdownBlock.ListBlock.OrderedList -> "${block.startFrom}${block.delimiter}${items(block)}"
    is MarkdownBlock.ListBlock.UnorderedList -> "-${items(block)}"
    is MarkdownBlock.CodeBlock -> {
        val language = (block as? MarkdownBlock.CodeBlock.FencedCodeBlock)?.language.orEmpty()
        "c${if (language.isEmpty()) "" else "<$language>"}'${block.content}'"
    }
    is MarkdownBlock.ThematicBreak -> "---"
    is MarkdownBlock.HtmlBlockWithAttributes ->
        "@${block.attributes["align"]?.takeIf { it in listOf("left", "center", "right") } ?: ""}(${outline(block.mdBlock)})"
    else -> error("a block the dump doesn't know: $block")
}

/** One case per line: the Markdown and the outline of its blocks. */
@OptIn(ExperimentalJewelApi::class)
fun blocksText(root: File): String {
    val processor = MarkdownProcessor(emptyList(), MarkdownMode.Standalone, MarkdownParserFactory.create(false, emptyList()), parseEmbeddedHtml = true)
    val random = Random(810)
    val samples = root.resolve(SAMPLES_PATH).readText().split("\n=====\n")
    val sources = samples + List(PIECES) { List(random.nextInt(3, 15)) { PARTS.random(random) }.joinToString("") }
    return sources.joinToString(",\n", "[\n", "\n]\n") { source ->
        buildJsonArray { add(source); add(outlines(processor.processMarkdownDocument(source))) }.toString()
    }
}

fun main(args: Array<String>) {
    val root = File(args.getOrElse(0) { ".." })
    root.resolve(BLOCKS_PATH).writeText(blocksText(root))
}
