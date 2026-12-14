@file:OptIn(ExperimentalTestApi::class)

package fixtures

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.asImage
import coil3.compose.AsyncImagePainter
import coil3.compose.AsyncImage
import coil3.decode.DataSource
import coil3.fetch.Fetcher
import coil3.fetch.ImageFetchResult
import coil3.request.ImageRequest
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * What Coil 3.2.0's `AsyncImage` does when its element's size changes (#647): the sizes it asks its
 * fetcher for, and what it shows meanwhile. Each fetch waits until the test lets it go. Ruwel's
 * `async_image` copies this (rune-intui `async_image_tests.rs`). At a density of 2, 40 dp is 80 px.
 */
class CoilResizeTest {
    private object Data
    private object Other

    private class Rig {
        val log = mutableListOf<String>()
        val pending = mutableListOf<CompletableDeferred<Unit>>()
        val loader = ImageLoader.Builder(PlatformContext.INSTANCE)
            .components {
                add(Fetcher.Factory<Other> { _, options, _ -> Fetcher { log += "fetch other ${options.size}"; null } })
                add(Fetcher.Factory<Data> { _, options, _ ->
                    Fetcher {
                        val gate = CompletableDeferred<Unit>()
                        log += "fetch ${options.size}"
                        pending += gate
                        try {
                            gate.await()
                        } catch (e: kotlinx.coroutines.CancellationException) {
                            log += "cancelled ${options.size}"
                            throw e
                        }
                        val bitmap = org.jetbrains.skia.Bitmap().apply { allocN32Pixels(10, 10) }
                        ImageFetchResult(bitmap.asImage(), isSampled = false, dataSource = DataSource.NETWORK)
                    }
                })
            }
            .coroutineContext(Dispatchers.Unconfined)
            .build()
        val state: (AsyncImagePainter.State) -> Unit = { s ->
            log += "state " + when (s) {
                is AsyncImagePainter.State.Success -> "Success"
                else -> s::class.simpleName
            }
        }
        fun release() { pending.forEach { it.complete(Unit) }; pending.clear() }
        fun take(): List<String> = log.toList().also { log.clear() }
    }

    private fun fetch(px: Int) = "fetch Size(width=Pixels(px=$px), height=Pixels(px=$px))"

    /** The first layout fixes the size: twenty resizes, ten while the load waits and ten after it, fetch nothing. */
    @Test
    fun aLayoutSizeIsKeptThroughTwentyResizes() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var side by mutableStateOf(40)
        setContent {
            AsyncImage(ImageRequest.Builder(PlatformContext.INSTANCE).data(Data).build(), null, rig.loader,
                Modifier.size(side.dp), onState = rig.state)
        }
        waitForIdle()
        assertEquals(listOf("state Loading", fetch(80)), rig.take())
        for (i in 1..20) {
            if (i == 11) {
                rig.release(); waitForIdle()
                assertEquals(listOf("state Success"), rig.take())
            }
            side = 40 + i * 3
            waitForIdle()
            assertEquals(emptyList(), rig.take(), "resize to ${side}dp")
        }
    }

    /** An axis with no bound loads at the source's own size on that axis (part 2b of #647). */
    @Test
    fun anUnboundedAxisIsUndefined() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        setContent {
            Box {
                Row(Modifier.horizontalScroll(rememberScrollState())) {
                    AsyncImage(Data, null, rig.loader, Modifier.height(40.dp), onState = rig.state)
                }
            }
        }
        waitForIdle()
        assertEquals(listOf("state Loading", "fetch Size(width=Undefined, height=Pixels(px=80))"), rig.take())
        rig.release(); waitForIdle()
    }

    /** An element of no size waits, with no fetch, until it has one. */
    @Test
    fun anElementOfNoSizeWaits() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var side by mutableStateOf(0)
        setContent { AsyncImage(Data, null, rig.loader, Modifier.size(side.dp), onState = rig.state) }
        waitForIdle()
        assertEquals(listOf("state Loading"), rig.take())
        side = 30; waitForIdle()
        assertEquals(listOf(fetch(60)), rig.take())
        rig.release(); waitForIdle()
    }

    /** A new density is a new size in pixels, which loads nothing. */
    @Test
    fun aDensityChangeLoadsNothing() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var density by mutableStateOf(2f)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(density)) {
                AsyncImage(Data, null, rig.loader, Modifier.size(40.dp), onState = rig.state)
            }
        }
        waitForIdle()
        rig.release(); waitForIdle()
        assertEquals(listOf("state Loading", fetch(80), "state Success"), rig.take())
        density = 1f; waitForIdle()
        assertEquals(emptyList(), rig.take())
    }

    /** An equal request loads nothing; other data loads at the element's size of now. */
    /** A request of a fixed size between two sized by layout: the second loads at the size of now. */
    @Test
    fun aLayoutSizeAfterAFixedOneIsTheSizeOfNow() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var side by mutableStateOf(10)
        var fixed by mutableStateOf(false)
        setContent {
            val request = androidx.compose.runtime.remember(fixed) {
                val builder = ImageRequest.Builder(PlatformContext.INSTANCE)
                if (fixed) builder.data(Other).size(7) else builder.data(Data)
                builder.build()
            }
            AsyncImage(request, null, rig.loader, Modifier.size(side.dp), onState = rig.state)
        }
        waitForIdle()
        rig.release(); waitForIdle()
        assertEquals(listOf("state Loading", fetch(20), "state Success"), rig.take())
        fixed = true; waitForIdle()
        assertEquals(listOf("state Loading", "fetch other Size(width=Pixels(px=7), height=Pixels(px=7))", "state Error"), rig.take())
        side = 20; waitForIdle()
        fixed = false; waitForIdle()
        assertEquals(listOf("state Loading", fetch(40)), rig.take())
        rig.release(); waitForIdle()
    }

    @Test
    fun anotherRequestLoadsAtTheSizeOfNow() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var side by mutableStateOf(40)
        var data: Any by mutableStateOf(Data)
        var generation by mutableStateOf(0)
        setContent {
            // A new, equal request when generation moves; other data when data does.
            val request = androidx.compose.runtime.remember(data, generation) { ImageRequest.Builder(PlatformContext.INSTANCE).data(data).build() }
            AsyncImage(request, null, rig.loader, Modifier.size(side.dp), onState = rig.state)
        }
        waitForIdle()
        assertEquals(listOf("state Loading", fetch(80)), rig.take())
        side = 60; waitForIdle()
        assertEquals(emptyList(), rig.take(), "a resize while the load waits")
        rig.release(); waitForIdle()
        assertEquals(listOf("state Success"), rig.take())
        side = 80; waitForIdle()
        generation = 1; waitForIdle()
        assertEquals(emptyList(), rig.take(), "an equal request")
        side = 100; waitForIdle()
        data = Other; waitForIdle()
        assertEquals(listOf("state Loading", "fetch other Size(width=Pixels(px=200), height=Pixels(px=200))", "state Error"), rig.take())
        data = Data; waitForIdle()
        assertEquals(listOf("state Loading", fetch(200)), rig.take())
        rig.release(); waitForIdle()
    }

    /** A new request while the element has no size waits for one, and loads at the size it then gets. */
    @Test
    fun aNewRequestWaitsWhileTheElementHasNoSize() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var side by mutableStateOf(10)
        var data: Any by mutableStateOf(Data)
        setContent { AsyncImage(data, null, rig.loader, Modifier.size(side.dp), onState = rig.state) }
        waitForIdle(); rig.release(); waitForIdle()
        assertEquals(listOf("state Loading", fetch(20), "state Success"), rig.take())
        side = 0; waitForIdle()
        assertEquals(emptyList(), rig.take(), "the loaded image stays")
        data = Other; waitForIdle()
        assertEquals(listOf("state Loading"), rig.take(), "no fetch at the old size")
        side = 30; waitForIdle()
        assertEquals(listOf("fetch other Size(width=Pixels(px=60), height=Pixels(px=60))", "state Error"), rig.take())
    }

    /** A new request and a resize in the same update load at the size of before. */
    @Test
    fun aRequestAndAResizeTogetherKeepTheOldSize() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var side by mutableStateOf(10)
        var data: Any by mutableStateOf(Data)
        setContent { AsyncImage(data, null, rig.loader, Modifier.size(side.dp), onState = rig.state) }
        waitForIdle(); rig.release(); waitForIdle()
        assertEquals(listOf("state Loading", fetch(20), "state Success"), rig.take())
        data = Other; side = 20; waitForIdle()
        assertEquals(listOf("state Loading", "fetch other Size(width=Pixels(px=20), height=Pixels(px=20))", "state Error"), rig.take())
    }

    /**
     * A restart reports Loading at once and loads at the size of now. `AsyncImage` has no restart, so
     * this uses its painter with the same size resolver.
     */
    @Test
    fun aRestartLoadsAtTheSizeOfNow() = runSkikoComposeUiTest(density = Density(2f)) {
        val rig = Rig()
        var side by mutableStateOf(10)
        lateinit var painter: AsyncImagePainter
        setContent {
            val resolver = coil3.compose.rememberConstraintsSizeResolver()
            val request = androidx.compose.runtime.remember { ImageRequest.Builder(PlatformContext.INSTANCE).data(Data).size(resolver).build() }
            painter = coil3.compose.rememberAsyncImagePainter(request, rig.loader, onState = rig.state)
            androidx.compose.foundation.Image(painter, null, Modifier.size(side.dp).then(resolver))
        }
        waitForIdle(); rig.release(); waitForIdle()
        assertEquals(listOf("state Loading", fetch(20), "state Success"), rig.take())
        side = 20; waitForIdle()
        assertEquals(emptyList(), rig.take())
        painter.restart(); waitForIdle()
        assertEquals(listOf("state Loading", fetch(40)), rig.take())
        rig.release(); waitForIdle()
    }
}
