// The real interaction state of a fixture's controls, as Jewel sees it. A fixture passes
// `states.source(key)` as the interactionSource of each control the harness checks. The on-screen
// oracle (ring/OnScreenOracle.kt) reads these states before every capture and refuses a golden
// whose controls are not in the state the scenario step intends (ring/StateCheck.kt).
package fixtures

import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.Interaction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import kotlinx.coroutines.flow.Flow

/** Hovered, pressed and focused, reduced from the interactions as Jewel's ButtonState reduces them. */
class ControlState {
    @Volatile var hovered = false; private set
    @Volatile var pressed = false; private set
    @Volatile var focused = false; private set
    /** Whether the control is disabled now. Jewel ends the hover and press of a disabled control. */
    @Volatile var disabled = false; internal set

    fun record(interaction: Interaction) {
        when (interaction) {
            is HoverInteraction.Enter -> hovered = true
            is HoverInteraction.Exit -> hovered = false
            is PressInteraction.Press -> pressed = true
            is PressInteraction.Release, is PressInteraction.Cancel -> pressed = false
            is FocusInteraction.Focus -> focused = true
            is FocusInteraction.Unfocus -> focused = false
        }
    }

    override fun toString() = "hovered=$hovered pressed=$pressed focused=$focused" + if (disabled) " disabled" else ""
}

/** The tracked controls of one fixture, by key. */
class ControlStates {
    private val states = java.util.concurrent.ConcurrentHashMap<String, ControlState>()

    /** The latest state of every tracked control. */
    fun snapshot(): Map<String, ControlState> = states.toMap()

    /**
     * An interaction source for the control with [key] that also records its state. Each new
     * composition (each oracle window) gets a fresh source, which replaces the record of the last one.
     */
    @Composable
    fun source(key: String, enabled: Boolean = true): MutableInteractionSource {
        val source = remember { track(key) }
        // A control a step disables loses its hover, so the state check must know it (#443).
        SideEffect { source.state.disabled = !enabled }
        // A control can leave the window while the window stays, such as an item of a popup that
        // closed (#206): its last state no longer counts.
        DisposableEffect(source) { onDispose { states.remove(key, source.state) } }
        return source
    }

    fun track(key: String): Tracked {
        val state = ControlState()
        states[key] = state
        return Tracked(MutableInteractionSource(), state)
    }
}

class Tracked internal constructor(private val inner: MutableInteractionSource, internal val state: ControlState) : MutableInteractionSource {
    override val interactions: Flow<Interaction> get() = inner.interactions

    override suspend fun emit(interaction: Interaction) {
        state.record(interaction)
        inner.emit(interaction)
    }

    override fun tryEmit(interaction: Interaction): Boolean {
        state.record(interaction)
        return inner.tryEmit(interaction)
    }
}
