// Async image: the harness fixture for Coil 3.2.0's AsyncImage (coil-compose), which Ruwel's
// async_image follows (#634). Four images of 48 by 48 dp, each a state of the load: an image
// decoded from bytes, a load that never ends (its placeholder), a load that fails (its error) and
// no data (its fallback). Each painter is a plain colour. The loader runs its work on
// Dispatchers.Unconfined, so the image is there when the test is idle.
// Rune side: rune-intui/parity/src/fixtures/async_image.rs. Scenarios: scenarios/async_image/.
// The image: assets/async_image.png, 96 by 96 px.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.painter.ColorPainter
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.compose.AsyncImage
import coil3.fetch.FetchResult
import coil3.fetch.Fetcher
import coil3.request.Options
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme

object AsyncImageFixture : Fixture {
    override val name = "async_image"
    override val width = 280
    override val height = 88

    override val scenes = listOf(Scene("normal"))

    /** The colours of the placeholder, the error and the fallback. */
    val PLACEHOLDER = Color(0xFFDFE1E5)
    val ERROR = Color(0xFFE55765)
    val FALLBACK = Color(0xFFA8ADBD)

    /** A load that never ends, and one that fails. */
    private object Pending
    private object Broken

    private val bytes: ByteArray by lazy {
        AsyncImageFixture::class.java.getResourceAsStream("/async_image.png")!!.use { it.readBytes() }
    }

    private val loader: ImageLoader by lazy {
        ImageLoader.Builder(PlatformContext.INSTANCE)
            .components {
                add(Fetcher.Factory<Pending> { _, _, _ -> Fetcher { awaitCancellation() } })
                add(Fetcher.Factory<Broken> { _, _, _ -> Fetcher { error("the fixture's failing load") } })
            }
            .coroutineContext(Dispatchers.Unconfined)
            .build()
    }

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                Row(Modifier.offset(20.dp, 20.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    for ((key, model) in listOf("ai_success" to bytes, "ai_loading" to Pending, "ai_error" to Broken, "ai_fallback" to null)) {
                        AsyncImage(model = model, contentDescription = key, imageLoader = loader, modifier = Modifier.size(48.dp).testTag(key),
                            placeholder = ColorPainter(PLACEHOLDER), error = ColorPainter(ERROR), fallback = ColorPainter(FALLBACK))
                    }
                }
            }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}
