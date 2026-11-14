package ring

import fixtures.FIXTURES
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** Issue #190: `run_parity.sh --only` captures only the fixtures it names (`oracle.only`). */
class SelectFixturesTest {
    @Test
    fun withoutASelectionEveryFixtureIsCaptured() {
        assertEquals(FIXTURES, selectFixtures(null))
        assertEquals(FIXTURES, selectFixtures(""))
    }

    @Test
    fun aSelectionKeepsTheRegistryOrder() {
        val picked = selectFixtures(" links,buttons ,links")
        assertEquals(FIXTURES.map { it.name }.filter { it == "buttons" || it == "links" }, picked.map { it.name })
    }

    @Test
    fun anUnknownFixtureFailsTheRun() {
        val e = assertFailsWith<IllegalArgumentException> { selectFixtures("buttons,tabs") }
        assertTrue("unknown fixtures: tabs" in e.message!!, e.message)
    }
}
