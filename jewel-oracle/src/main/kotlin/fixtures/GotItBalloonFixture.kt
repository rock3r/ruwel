// Got It balloon: the harness fixture for the balloon of Jewel's GotItTooltip (GotItTooltip.kt and
// GotItTooltipBalloonInternals.kt, jewel-ui 0.42): its outline with the arrow, its shadow and border,
// and where it goes for each GotItBalloonPosition. Five outlined buttons each open a tooltip of plain
// text with no buttons: below, above, at the start and at the end of its button, and one below a
// button near the window's right edge, which Compose's clipPosition keeps inside the window. The
// tooltip isn't focusable and a press outside doesn't close it, so a click on its button opens it
// and the scenario's snap shows it.
// Rune side: rune-intui/parity/src/fixtures/got_it_balloon.rs. Scenarios: scenarios/got_it_balloon/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItBalloonPosition
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip

object GotItBalloonFixture : Fixture {
    override val name = "got_it_balloon"
    override val width = 520
    override val height = 360

    override val scenes = listOf(Scene("normal"))

    /** Each opener: its name, where its button sits, the balloon's side, and the point of the button it points at. */
    private class Opener(val name: String, val x: Int, val y: Int, val position: GotItBalloonPosition, val anchor: Alignment)

    private val OPENERS = listOf(
        Opener("below", 40, 24, GotItBalloonPosition.BELOW, Alignment.BottomCenter),
        Opener("above", 40, 300, GotItBalloonPosition.ABOVE, Alignment.TopCenter),
        Opener("start", 360, 150, GotItBalloonPosition.START, Alignment.CenterStart),
        Opener("end", 40, 150, GotItBalloonPosition.END, Alignment.CenterEnd),
        Opener("edge", 430, 24, GotItBalloonPosition.BELOW, Alignment.BottomCenter),
    )

    /** Each balloon, anchored to its button, with its 1 dp shadow, marked by the content box inside it. It takes no focus. */
    override val popups = OPENERS.map {
        oracle.PopupSpec("gi_${it.name}", anchor = "gi_${it.name}_open", shadow = 1f, marker = "gi_${it.name}_box", focusable = false)
    }

    private val shown = OPENERS.associate { it.name to mutableStateOf(false) }
    /** How many times each tooltip asked to be dismissed. */
    private val dismissed = OPENERS.associate { it.name to 0 }.toMutableMap()

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                for (o in OPENERS) {
                    val visible = shown.getValue(o.name)
                    Box(Modifier.offset(o.x.dp, o.y.dp)) {
                        GotItTooltip(
                            text = "Press Tab to move on",
                            visible = visible.value,
                            onDismiss = { dismissed[o.name] = dismissed.getValue(o.name) + 1; visible.value = false },
                            modifier = Modifier.testTag("gi_${o.name}_box"),
                            buttons = GotItButtons.None,
                            gotItBalloonPosition = o.position,
                            anchor = o.anchor,
                        ) {
                            OutlinedButton({ visible.value = !visible.value }, Modifier.testTag("gi_${o.name}_open")) { Text(o.name.replaceFirstChar { it.uppercase() }) }
                        }
                    }
                }
            }
        }
    }

    override fun reset() {
        shown.values.forEach { it.value = false }
        OPENERS.forEach { dismissed[it.name] = 0 }
    }

    override fun observe(into: JsonObjectBuilder) {
        for (o in OPENERS) {
            into.put("gi_${o.name}_shown", shown.getValue(o.name).value)
            into.put("gi_${o.name}_dismissals", dismissed.getValue(o.name))
        }
    }
}
