// A component fixture for the oracles. Main.kt (renders, trees, scenario observations) and the
// on-screen oracle (ring/OnScreenOracle.kt) read every fixture from Registry.kt. The Rune side
// declares the same fixture in rune-intui/parity/src/fixtures/. See docs/ADDING_A_COMPONENT.md.
package fixtures

import androidx.compose.runtime.Composable
import kotlinx.serialization.json.JsonObjectBuilder

interface Fixture {
    /** Directory name in scenarios/ and out/; the Rune fixture has the same name. */
    val name: String

    /** Window size in dp. */
    val width: Int get() = 240
    val height: Int get() = 112

    /** Forced-state scenes. One must be named "normal": the semantics tree is dumped from it. */
    val scenes: List<Scene>

    /** The controls, in the Int UI theme. Every control the harness checks has a testTag key. */
    @Composable fun Content()

    /** Clears the fixture's counters before a scenario. */
    fun reset()

    /** Fixture-specific fields of a scenario observation (the runner adds "focused"). */
    fun observe(into: JsonObjectBuilder)

    /**
     * The controls whose hover, press and focus the on-screen oracle checks before each capture.
     * A fixture with interactive controls passes `states.source(key)` as their interactionSource.
     */
    val states: ControlStates? get() = null

    /**
     * Keys for controls the fixture cannot tag, such as a banner's link actions (#170): each names
     * the one node under a tagged node with a role and an accessible name. Both oracles treat them
     * as test tags. A key that matches no node, or more than one, fails the run.
     */
    val derivedKeys: List<oracle.DerivedKey> get() = emptyList()

    /**
     * The in-window popups the fixture opens (#206). In a Compose test each open popup is a
     * semantics root of its own. The oracles dump, aim at and observe the nodes of the popups
     * declared here; a popup that opens without a declaration fails the run.
     */
    val popups: List<oracle.PopupSpec> get() = emptyList()

    /**
     * An animated fixture that the runners draw at fixed times (#168, Clock.kt): its runs keep the
     * animation clock paused, its scenarios move it with clock steps only, and its scenes show the
     * animation's first frame. The on-screen oracle draws it from a paused test (ring/ClockedScene.kt).
     */
    val clocked: Boolean get() = false

    /**
     * A fixture whose behaviour waits on the clock, as a tooltip's show delay does (#282, Clock.kt):
     * its runs keep the clock paused, as a clocked fixture's do, and its scenarios mix clock steps
     * with pointer and window steps, each of which moves the clock two 16 ms frames. The on-screen
     * oracle draws it from a paused test too.
     */
    val timed: Boolean get() = false

    /** Whether the runners keep this fixture's clock paused: a clocked or a timed fixture. */
    val pausedClock: Boolean get() = clocked || timed

    /**
     * Whether [node] has the semantics flag `focused` and `RequestFocus` without having the input
     * focus, so the focus the oracle reports skips it. Only a fixture whose controls set the flag
     * themselves overrides this; see TreesFixture.
     */
    fun focusFlagOnly(node: androidx.compose.ui.semantics.SemanticsNode): Boolean = false
}

/**
 * A forced-state scene: the pointer rests on the centre of [key] (hovered), and is pressed there
 * when [press] is true. With no [key], the pointer stays outside the fixture.
 */
class Scene(val name: String, val key: String? = null, val press: Boolean = false)
