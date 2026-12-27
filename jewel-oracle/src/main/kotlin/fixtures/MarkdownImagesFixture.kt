// Images in Markdown paragraphs and headings, of known sizes and with nothing to load: how Jewel's
// paragraph renderer places them in a line and scales the ones wider than their pane. Rune side:
// rune-intui/parity/src/fixtures/markdown_images.rs.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.unit.sp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.markdown.InlineMarkdown
import org.jetbrains.jewel.markdown.extensions.ImageRenderResult
import org.jetbrains.jewel.markdown.extensions.ImageRendererExtension
import org.jetbrains.jewel.markdown.extensions.MarkdownRendererExtension

/**
 * Draws an image whose source is its size in points, such as `64x40`, as a coloured box on the bottom
 * of its line, where Jewel's own image extension puts a loaded image, with the role that extension's `Image`
 * gives it. [keys] has each image's key by title, and one without a key draws nothing. One with another
 * source fails.
 */
@OptIn(ExperimentalJewelApi::class)
internal class SizedImages(private val prefix: String, private val keys: Map<String, String>) : MarkdownRendererExtension {
    private val SIZE = Regex("(\\d+)x(\\d+)")

    override val imageRendererExtension = object : ImageRendererExtension {
        @Composable
        override fun renderImage(image: InlineMarkdown.Image): ImageRenderResult {
            val (width, height) = SIZE.matchEntire(image.source)?.destructured?.toList()?.map { it.toInt() } ?: return ImageRenderResult.Failed
            val title = image.title.orEmpty()
            return ImageRenderResult.Success(
                InlineTextContent(Placeholder(width.sp, height.sp, PlaceholderVerticalAlign.Bottom)) {
                    val key = keys[title] ?: return@InlineTextContent
                    Box(
                        Modifier.testTag(prefix + key).fillMaxSize()
                            .semantics { contentDescription = title; role = Role.Image }.background(Color(0xFF3574F0)),
                    )
                },
            )
        }
    }
}

object MarkdownImagesFixture : Fixture {
    override val name = "markdown_images"
    override val width = 640
    override val height = 560

    override val scenes = listOf(Scene("normal"))

    private val PARAGRAPHS = listOf(
        "Text before ![](64x40 \"Small\") and after.",
        "![](400x60 \"Wide\")",
        "Text, then ![](400x30 \"Trailing\")",
        "![](400x30 \"Leading\") then text.",
        "![](48x24 \"Fits\") ![](592x40 \"Halved\")",
        "An image ![](8x8 \"Tiny\") lower than its line.",
        "One with ![](0x0 \"Nothing\") no width.",
        "![](297x20 \"Barely\")",
        "A link: [![](32x20 \"Linked\")](https://example.com/image).",
        "### Heading ![](24x32 \"Heading\")",
        "A link with [text ![](32x20 \"Inside\") and more](https://example.com/text).",
    )

    private val KEYS = mapOf(
        "Small" to "images_0.image_0", "Wide" to "images_1.image_0", "Trailing" to "images_2.image_0",
        "Leading" to "images_3.image_0", "Fits" to "images_4.image_0", "Halved" to "images_4.image_1",
        "Tiny" to "images_5.image_0", "Barely" to "images_7.image_0",
        "Linked" to "images_8.image_0", "Heading" to "images_9.image_0",
        "Inside" to "images_10.image_0",
    )

    /** The paragraphs' texts, which have the images' sources, by the keys Ruwel gives them. */
    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            "Text before  ![](64x40 \"Small\")  and after.",
            " ![](400x60 \"Wide\") ",
            "Text, then  ![](400x30 \"Trailing\") ",
            " ![](400x30 \"Leading\")  then text.",
            " ![](48x24 \"Fits\")   ![](592x40 \"Halved\") ",
            "An image  ![](8x8 \"Tiny\")  lower than its line.",
            "One with  ![](0x0 \"Nothing\")  no width.",
            " ![](297x20 \"Barely\") ",
            "A link:  ![](32x20 \"Linked\") .",
            "Heading  ![](24x32 \"Heading\") ",
            "A link with text  ![](32x20 \"Inside\")  and more.",
        ).mapIndexed { i, text -> oracle.DerivedKey("${p}images_$i", "${p}images", "", text) } +
            oracle.DerivedKey("${p}images_8.link_0", "${p}images_8", "", "", unnamed = 0) +
            oracle.DerivedKey("${p}images_10.link_0", "${p}images_10", "", "", unnamed = 0)
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes(imageKeys = KEYS) { p ->
        MarkdownDocument("${p}images", PARAGRAPHS.joinToString("\n\n")) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
