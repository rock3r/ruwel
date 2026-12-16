@file:OptIn(ExperimentalTestApi::class)

package fixtures

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.painter.ColorPainter
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import coil3.fetch.Fetcher
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.NullRequestDataException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * What Coil 3.2.0 does with a request with no data while every fetcher thread is busy: it fails at
 * once, before any fetch ends (#770). Ruwel's image loader copies this (rune-intui
 * `async_image_tests.rs` and `dispatch_tests.rs`).
 */
class CoilNullDataTest {
    private data class Busy(val n: Int)

    /** A loader with eight fetcher threads, whose fetches wait for [gate]. */
    private class Rig : AutoCloseable {
        val threads = 8
        val started = CountDownLatch(threads)
        val fetches = AtomicInteger()
        private val pool = Executors.newFixedThreadPool(threads)
        private val gate = CountDownLatch(1)
        val loader = ImageLoader.Builder(PlatformContext.INSTANCE)
            .components {
                add(Fetcher.Factory<Busy> { _, _, _ -> Fetcher { fetches.incrementAndGet(); started.countDown(); gate.await(); null } })
            }
            .fetcherCoroutineContext(pool.asCoroutineDispatcher())
            .build()

        fun waitUntilBusy() = assertTrue(started.await(10, TimeUnit.SECONDS), "every fetcher thread is busy")

        override fun close() {
            gate.countDown()
            pool.shutdown()
        }
    }

    private fun request(data: Any?) = ImageRequest.Builder(PlatformContext.INSTANCE).data(data).build()

    /** `AsyncImage` shows its fallback. */
    @Test
    fun asyncImageShowsItsFallback() = runSkikoComposeUiTest(density = Density(2f)) {
        Rig().use { rig ->
            val states = mutableMapOf<String, MutableList<AsyncImagePainter.State>>()
            fun log(name: String): (AsyncImagePainter.State) -> Unit = { states.getOrPut(name) { mutableListOf() } += it }
            var late by mutableStateOf(false)
            val fallback = ColorPainter(Color.Red)
            setContent {
                Row {
                    repeat(rig.threads) { AsyncImage(Busy(it), null, rig.loader, Modifier.size(10.dp)) }
                    if (late) {
                        AsyncImage(Busy(rig.threads), null, rig.loader, Modifier.size(10.dp), onState = log("queued"))
                        AsyncImage(null, null, rig.loader, Modifier.size(10.dp), fallback = fallback,
                            onLoading = log("no data"), onSuccess = log("no data"), onError = log("no data"))
                    }
                }
            }
            waitForIdle()
            rig.waitUntilBusy()
            late = true
            waitForIdle()
            assertEquals(listOf("Loading"), states["queued"]?.map { it::class.simpleName })
            assertEquals(listOf("Error"), states["no data"]?.map { it::class.simpleName })
            assertEquals<Any?>(fallback, states["no data"]?.single()?.painter)
            assertEquals(rig.threads, rig.fetches.get(), "no fetch ended and none more started")
        }
    }

    /** `execute` returns the error. A request with data waits for a thread. */
    @Test
    fun executeReturnsTheError() = runBlocking {
        Rig().use { rig ->
            repeat(rig.threads) { launch(Dispatchers.Default) { rig.loader.execute(request(Busy(it))) } }
            rig.waitUntilBusy()
            // The timeouts cover the waits only: cancelling a queued `execute` itself waits for a thread.
            val queued = async(Dispatchers.Default) { rig.loader.execute(request(Busy(rig.threads))) }
            assertNull(withTimeoutOrNull(500) { queued.await() }, "a request with data waits")
            val noData = async(Dispatchers.Default) { rig.loader.execute(request(null)) }
            val result = withTimeoutOrNull(5_000) { noData.await() }
            assertIs<NullRequestDataException>(assertIs<ErrorResult>(result).throwable)
            assertEquals(rig.threads, rig.fetches.get(), "no fetch ended and none more started")
        }
    }
}
