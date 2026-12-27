// Markdown text: Jewel's Markdown (jewel-markdown-core, with the Int UI standalone styling), a light
// pane and a dark pane side by side. Each has a paragraph that wraps, emphasis and code, links, soft
// and hard line breaks, and a disabled document. Rune side: rune-intui/parity/src/fixtures/markdown_text.rs.
// Scenarios: scenarios/markdown_text/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.markdown.standalone.ProvideMarkdownStyling
import org.jetbrains.jewel.intui.markdown.standalone.dark
import org.jetbrains.jewel.intui.markdown.standalone.light
import org.jetbrains.jewel.intui.markdown.standalone.styling.dark
import org.jetbrains.jewel.intui.markdown.standalone.styling.extensions.frontmatter.dark
import org.jetbrains.jewel.intui.markdown.standalone.styling.extensions.frontmatter.light
import org.jetbrains.jewel.intui.markdown.standalone.styling.extensions.github.alerts.dark
import org.jetbrains.jewel.intui.markdown.standalone.styling.extensions.github.alerts.light
import org.jetbrains.jewel.intui.markdown.standalone.styling.extensions.github.tables.dark
import org.jetbrains.jewel.intui.markdown.standalone.styling.extensions.github.tables.light
import org.jetbrains.jewel.intui.markdown.standalone.styling.light
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.markdown.Markdown
import org.jetbrains.jewel.markdown.extensions.autolink.AutolinkProcessorExtension
import org.jetbrains.jewel.markdown.extensions.frontmatter.FrontMatterProcessorExtension
import org.jetbrains.jewel.markdown.extensions.frontmatter.FrontMatterRendererExtension
import org.jetbrains.jewel.markdown.extensions.frontmatter.FrontMatterStyling
import org.jetbrains.jewel.markdown.extensions.github.alerts.AlertStyling
import org.jetbrains.jewel.markdown.extensions.github.alerts.GitHubAlertProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.alerts.GitHubAlertRendererExtension
import org.jetbrains.jewel.markdown.extensions.github.strikethrough.GitHubStrikethroughProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.strikethrough.GitHubStrikethroughRendererExtension
import org.jetbrains.jewel.markdown.extensions.github.tables.GfmTableStyling
import org.jetbrains.jewel.markdown.extensions.github.tables.GitHubTableProcessorExtension
import org.jetbrains.jewel.markdown.extensions.github.tables.GitHubTableRendererExtension
import org.jetbrains.jewel.markdown.extensions.markdownProcessor
import org.jetbrains.jewel.markdown.processing.MarkdownProcessor
import org.jetbrains.jewel.markdown.rendering.MarkdownBlockRenderer
import org.jetbrains.jewel.markdown.rendering.MarkdownStyling

/**
 * [markdown] as Jewel draws it. The fixture parses it in the composition, where Jewel's own overload
 * for a String parses it on another thread and shows nothing until that ends.
 */
@OptIn(ExperimentalJewelApi::class)
@Composable
internal fun MarkdownDocument(tag: String, markdown: String, enabled: Boolean = true, selectable: Boolean = false, onUrlClick: (String) -> Unit = {}) {
    val processor = JewelTheme.markdownProcessor
    val blocks = remember(processor, markdown) { processor.processMarkdownDocument(markdown) }
    Markdown(blocks, markdown, Modifier.testTag(tag).fillMaxWidth(), enabled = enabled, selectable = selectable, onUrlClick = onUrlClick)
}

/**
 * A light pane and a dark pane side by side, each with [content] in Jewel's Markdown styling, with its
 * strikethrough extension if [strikethrough], its alerts if [alerts], its tables if [tables], front matter if [frontMatter] and
 * its autolink extension if [autolinks], and with the HTML in the text converted if [embeddedHtml]. With [imageKeys], [SizedImages] draws the images.
 */
@OptIn(ExperimentalJewelApi::class)
@Composable
internal fun MarkdownPanes(strikethrough: Boolean = false, alerts: Boolean = false, tables: Boolean = false, frontMatter: Boolean = false, autolinks: Boolean = false, embeddedHtml: Boolean = false, imageKeys: Map<String, String> = emptyMap(), content: @Composable (prefix: String) -> Unit) {
    Row(Modifier.fillMaxSize()) {
        for (dark in listOf(false, true)) {
            IntUiTheme(isDark = dark) {
                val extensions = remember {
                    listOfNotNull(
                        GitHubStrikethroughRendererExtension.takeIf { strikethrough },
                        (if (dark) GitHubAlertRendererExtension(AlertStyling.dark(), MarkdownStyling.dark()) else GitHubAlertRendererExtension(AlertStyling.light(), MarkdownStyling.light())).takeIf { alerts },
                        (if (dark) GitHubTableRendererExtension(GfmTableStyling.dark(), MarkdownStyling.dark()) else GitHubTableRendererExtension(GfmTableStyling.light(), MarkdownStyling.light())).takeIf { tables },
                        FrontMatterRendererExtension(if (dark) FrontMatterStyling.dark() else FrontMatterStyling.light()).takeIf { frontMatter },
                        SizedImages(if (dark) "dark_" else "", imageKeys).takeIf { imageKeys.isNotEmpty() },
                    )
                }
                val renderer = remember(extensions) { if (dark) MarkdownBlockRenderer.dark(rendererExtensions = extensions) else MarkdownBlockRenderer.light(rendererExtensions = extensions) }
                val processor = remember { MarkdownProcessor(listOfNotNull(GitHubStrikethroughProcessorExtension().takeIf { strikethrough }, GitHubAlertProcessorExtension.takeIf { alerts }, GitHubTableProcessorExtension.takeIf { tables }, FrontMatterProcessorExtension.takeIf { frontMatter }, AutolinkProcessorExtension.takeIf { autolinks }), parseEmbeddedHtml = embeddedHtml) }
                ProvideMarkdownStyling(markdownProcessor = processor, markdownBlockRenderer = renderer) {
                    Column(
                        Modifier.width(320.dp).fillMaxHeight().background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) { content(if (dark) "dark_" else "") }
                }
            }
        }
    }
}

object MarkdownTextFixture : Fixture {
    override val name = "markdown_text"
    override val width = 640
    override val height = 332

    override val scenes = listOf(Scene("normal"))

    private const val DOCUMENT = "A paragraph wraps onto a second line when its pane is too narrow for all of its words.\n\n" +
        "Some *emphasis*, **strong text**, ***both*** and `inline code`.\n\n" +
        "Read [the guide](https://example.com/guide) or [the **full** list](https://example.com/list).\n\n" +
        "A soft\nbreak is a space, and a hard  \nbreak starts a new line.\n\n" +
        "Two spaces end a line  \nand then **strong text**\nends one too, as `code`\ndoes."
    private const val DISABLED = "Disabled, with `code` and [a link](https://example.com/off)."

    /** Each block's text under its document, with the keys Ruwel gives them, and the third's links, which have no name. */
    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            oracle.DerivedKey("${p}document_0", "${p}document", "", "A paragraph wraps onto a second line when its pane is too narrow for all of its words."),
            oracle.DerivedKey("${p}document_1", "${p}document", "", "Some emphasis, strong text, both and inline code."),
            oracle.DerivedKey("${p}document_2", "${p}document", "", "Read the guide or the full list."),
            oracle.DerivedKey("${p}document_3", "${p}document", "", "A soft break is a space, and a hard\nbreak starts a new line."),
            oracle.DerivedKey("${p}document_4", "${p}document", "", "Two spaces end a line\nand then strong text\nends one too, as code\ndoes."),
            oracle.DerivedKey("${p}md_disabled_0", "${p}md_disabled", "", "Disabled, with code and a link."),
            oracle.DerivedKey("${p}document_2.link_0", "${p}document_2", "", "", unnamed = 0),
            oracle.DerivedKey("${p}document_2.link_1", "${p}document_2", "", "", unnamed = 1),
        )
    }

    /** The URLs of the clicked links, in order. */
    private val opened = mutableListOf<String>()

    @Composable
    override fun Content() = MarkdownPanes { p ->
        MarkdownDocument("${p}document", DOCUMENT) { opened += it }
        MarkdownDocument("${p}md_disabled", DISABLED, enabled = false) { opened += it }
    }

    override fun reset() = opened.clear()

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonArray("opened") { opened.forEach { add(it) } }
    }
}
