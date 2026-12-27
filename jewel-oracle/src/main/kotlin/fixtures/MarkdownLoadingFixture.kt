// Images that load in a Markdown document (#644), through Jewel's Coil3ImageRendererExtension: each
// button shows a document whose images load, fail, change or move. A source is
// `fixture://<colour>/<width>x<height>/<ms>`: an image of that colour with a dark quarter, which its load gives after that
// time. One that starts with `fixture://bad` fails. The loads and Jewel's debounce wait on the test's
// clock, so the fixture is timed (#282). It starts without images: on screen, nothing holds that clock.
// Rune side: rune-intui/parity/src/fixtures/markdown_loading.rs. Scenarios: scenarios/markdown_loading/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import coil3.Image
import coil3.PlatformContext
import coil3.Uri
import coil3.asImage
import coil3.compose.LocalPlatformContext
import coil3.decode.DataSource
import coil3.fetch.Fetcher
import coil3.fetch.ImageFetchResult
import kotlin.coroutines.ContinuationInterceptor
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.IRect
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.markdown.standalone.ProvideMarkdownStyling
import org.jetbrains.jewel.intui.markdown.standalone.dark
import org.jetbrains.jewel.intui.markdown.standalone.light
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.markdown.InlineMarkdown
import org.jetbrains.jewel.markdown.extensions.ImageRenderResult
import org.jetbrains.jewel.markdown.extensions.ImageRendererExtension
import org.jetbrains.jewel.markdown.extensions.MarkdownRendererExtension
import org.jetbrains.jewel.markdown.extensions.images.Coil3ImageRendererExtension
import org.jetbrains.jewel.markdown.processing.MarkdownProcessor
import org.jetbrains.jewel.markdown.rendering.MarkdownBlockRenderer
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text

@OptIn(ExperimentalJewelApi::class)
object MarkdownLoadingFixture : Fixture {
    override val name = "markdown_loading"
    override val width = 520
    override val height = 200

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    /** An image of a document: its title, its source, and the size that the text gives it. */
    private class Shot(val title: String, val url: String, val size: Pair<Int, Int>? = null)

    private val BLUE = Shot("Blue", "fixture://3574F0/64x40/64")
    private val BROKEN = Shot("Broken", "fixture://bad/64")
    private val RED = Shot("Red", "fixture://E55765/40x30/64")
    private val NEW = Shot("New", "fixture://59A869/48x24/320")

    /** The buttons' names and the documents they show. */
    private val DOCUMENTS = listOf(
        "Slow" to listOf(Shot("Slow", "fixture://3574F0/64x40/480"), Shot("Reserved", "fixture://E55765/80x40/480", 80 to 40)),
        "First" to listOf(Shot("Edited", "fixture://59A869/48x24/64")),
        "Typed" to listOf(Shot("Edited", "fixture://E55765/80x30/64")),
        "Last" to listOf(Shot("Edited", "fixture://F2B044/96x48/320")),
        "Broken" to listOf(Shot("Edited", "fixture://bad/64")),
        "List" to listOf(BLUE, BROKEN, RED),
        "Insert" to listOf(NEW, BLUE, BROKEN, RED),
        "Sort" to listOf(RED, BROKEN, NEW, BLUE),
        "Same" to listOf(
            Shot("One", "fixture://3574F0/20x20/same/64"), Shot("Two", "fixture://3574F0/20x20/same/64", 40 to 60),
            Shot("Three", "fixture://bad/same/64"), Shot("Four", "fixture://bad/same/64"),
        ),
        "Wide" to listOf(Shot("Wide", "fixture://3574F0/1200x60/64"), BROKEN),
    )

    private var shots by mutableStateOf(emptyList<Shot>())
    /** Whether the extension says that the images load, with nothing to show for it. */
    private var dropped by mutableStateOf(false)
    private var dark by mutableStateOf(false)
    /** Jewel loads the images again when this changes, and only then. */
    private var context by mutableStateOf(PlatformContext.INSTANCE)
    /** What each image shows, by title: its size in pixels, or a word. */
    private val shown = mutableMapOf<String, String>()
    /** The sources that loads started for. */
    private val loads = mutableListOf<String>()

    private fun source(shots: List<Shot>) = if (shots.isEmpty()) "No images." else "Images: " + shots.joinToString(" ") {
        "![](${it.url} \"${it.title}\")" + it.size?.let { (w, h) -> "{width=$w height=$h}" }.orEmpty()
    }

    /** Jewel's extension, with a key on each image and a record of what it shows. */
    private class Recorded(private val jewel: Coil3ImageRendererExtension) : MarkdownRendererExtension {
        override val imageRendererExtension = object : ImageRendererExtension {
            @Composable
            override fun renderImage(image: InlineMarkdown.Image): ImageRenderResult {
                val title = image.title.orEmpty()
                val result = if (dropped) ImageRenderResult.Loading(null) else jewel.imageRendererExtension.renderImage(image)
                shown[title] = when (result) {
                    is ImageRenderResult.Loading -> if (result.content == null) "none" else "loading"
                    is ImageRenderResult.Success -> with(androidx.compose.ui.platform.LocalDensity.current) {
                        val room = result.content.placeholder
                        "${room.width.toPx().roundToInt()}x${room.height.toPx().roundToInt()}"
                    }
                    ImageRenderResult.Failed -> "failed"
                }
                fun keyed(content: InlineTextContent) = InlineTextContent(content.placeholder) {
                    val key = "ml_doc_0.image_${shots.indexOfFirst { it.title == title }}"
                    Box(Modifier.testTag(key).semantics(mergeDescendants = true) {}.fillMaxSize()) { content.children(it) }
                }
                return when (result) {
                    is ImageRenderResult.Loading -> ImageRenderResult.Loading(result.content?.let(::keyed))
                    is ImageRenderResult.Success -> ImageRenderResult.Success(keyed(result.content))
                    ImageRenderResult.Failed -> result
                }
            }
        }
    }

    private val fetchers = Fetcher.Factory<Uri> { uri, _, _ ->
        Fetcher {
            val url = uri.toString()
            loads += url
            val parts = url.split('/')
            delay(parts.last().toLong())
            check(parts[2] != "bad") { "the fixture's failing load" }
            val (w, h) = parts[3].split('x').map { it.toInt() }
            ImageFetchResult(picture((0xFF000000 or parts[2].toLong(16)).toInt(), w, h), isSampled = false, dataSource = DataSource.NETWORK)
        }
    }

    /** An image of one [colour] with a dark top left quarter, so that one that is stretched or cut shows. */
    private fun picture(colour: Int, w: Int, h: Int): Image = Bitmap().apply {
        allocN32Pixels(w, h)
        erase(colour)
        erase(0xFF27282E.toInt(), IRect.makeWH(w / 2, h / 2))
        setImmutable()
    }.asImage()

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = dark) {
            // Where the composition's effects run, so the loads wait on the test's clock too.
            val dispatcher = rememberCoroutineScope().coroutineContext[ContinuationInterceptor]!!
            val images = remember {
                val jewel = Coil3ImageRendererExtension.withDefaultLoader(PlatformContext.INSTANCE) {
                    components { add(fetchers) }
                    coroutineContext(dispatcher)
                }
                listOf(Recorded(jewel))
            }
            val renderer = remember(dark) { if (dark) MarkdownBlockRenderer.dark(rendererExtensions = images) else MarkdownBlockRenderer.light(rendererExtensions = images) }
            // The Typed button's document shows for 96 ms, and the Last one's takes its place.
            LaunchedEffect(shots) {
                if (shots !== DOCUMENTS[2].second) return@LaunchedEffect
                delay(96)
                shots = DOCUMENTS[3].second
            }
            val processor = remember { MarkdownProcessor() }
            ProvideMarkdownStyling(markdownProcessor = processor, markdownBlockRenderer = renderer) {
                Column(
                    Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    val buttons = DOCUMENTS.map { (name, shots) -> name to { this@MarkdownLoadingFixture.shots = shots } } +
                        listOf("Retry" to { context = otherContext() }, "Drop" to { dropped = true }, "Dark" to { dark = true })
                    for (line in buttons.chunked(6)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            for ((name, press) in line) OutlinedButton(press, Modifier.testTag("ml_${name.lowercase()}")) { Text(name) }
                        }
                    }
                    CompositionLocalProvider(LocalPlatformContext provides context) { MarkdownDocument("ml_doc", source(shots)) }
                }
            }
        }
    }

    /** Coil has one context on the desktop, whose class has no public constructor. */
    private fun otherContext(): PlatformContext =
        PlatformContext.INSTANCE.javaClass.getDeclaredConstructor().apply { isAccessible = true }.newInstance()

    /** The paragraph by its text, which has the source of the images drawn in it. A failed image changes it, so it is lazy. */
    override val derivedKeys get() = listOf(oracle.DerivedKey("ml_doc_0", "ml_doc", "",
        if (shots.isEmpty()) "No images." else "Images: " + shots.joinToString("") {
            // Jewel drops the space after an image with a size (`parseImageWithAttributes`).
            if (shown[it.title] == "failed") "\uD83D\uDDBC\u00A0${it.url} " else " ![](${it.url} \"${it.title}\") " + if (it.size == null) " " else ""
        }.dropLast(if (shots.last().size == null) 1 else 0), lazy = true))

    override fun reset() {
        shots = emptyList()
        dropped = false
        dark = false
        context = PlatformContext.INSTANCE
        shown.clear()
        loads.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.putJsonObject("images") { for (shot in shots) put(shot.title, shown[shot.title]) }
        // Jewel loads equal sources once for each image, and Ruwel once for all of them.
        into.putJsonArray("loads") { loads.filter { "/same/" !in it }.sorted().forEach { add(it) } }
    }
}
