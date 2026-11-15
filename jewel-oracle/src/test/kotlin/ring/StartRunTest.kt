package ring

import androidx.compose.runtime.Composable
import fixtures.Fixture
import fixtures.Scene
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put

/** A fixture whose counter a window's scenario changes. */
private object CountingFixture : Fixture {
    override val name = "counting"
    override val scenes = listOf(Scene("normal"))
    var clicks = 0
    @Composable override fun Content() {}
    override fun reset() { clicks = 0 }
    override fun observe(into: JsonObjectBuilder) { into.put("clicks", clicks) }
}

/** #210: each on-screen window starts from the fixture's first state, as each headless scenario does. */
class StartRunTest {
    @Test
    fun aWindowDoesNotSeeWhatTheOneBeforeItChanged() {
        CountingFixture.clicks = 3 // the scenario of the window before
        startRun(CountingFixture)
        assertEquals(0, CountingFixture.clicks)
    }
}
