// Got It content: the harness fixture for the content of Jewel's GotItTooltip (GotItTooltip.kt,
// GotItTooltipContent and ButtonsContent, jewel-ui 0.42): the body, a bold header with a step number,
// the primary button and the secondary action, the link, and the width rules (280 dp, which grows to
// 328 dp for a body of five lines or more, and a set maximum width). Six buttons each open a tooltip
// below them. A click on a tooltip's button or secondary action runs its action and dismisses it.
// The tooltip's controls are built by Jewel, so they have derived keys under their popup.
// Rune side: rune-intui/parity/src/fixtures/got_it_content.rs. Scenarios: scenarios/got_it_content/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItButton
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItIconOrStep
import org.jetbrains.jewel.ui.component.gotit.GotItLink
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip

object GotItContentFixture : Fixture {
    override val name = "got_it_content"
    override val width = 760
    override val height = 620

    override val scenes = listOf(Scene("normal"))

    /** A tooltip: its name, where its button sits, and what it holds. */
    private class Tip(
        val name: String, val x: Int, val y: Int, val body: String, val header: String? = null, val step: Int? = null,
        val secondary: Boolean = false, val link: Boolean = false, val maxWidth: Dp? = null,
    )

    private val TIPS = listOf(
        Tip("plain", 20, 20, "Press Tab to move to the next field."),
        Tip("header", 400, 20, "Press Tab to move to the next field.", header = "Keyboard navigation", step = 1),
        Tip("secondary", 20, 220, "Press Tab to move to the next field.", secondary = true),
        Tip("link", 400, 220, "Press Tab to move to the next field.", link = true),
        Tip("long", 20, 400,
            "Press Tab to move to the next field, and Shift+Tab to go back. Fields that are disabled are skipped, " +
            "and a field with an error keeps the focus until the error is fixed or the change is undone. " +
            "Press Escape to leave the form."),
        Tip("narrow", 400, 400, "Press Tab to move to the next field, and Shift+Tab to go back.", maxWidth = 200.dp),
    )

    /** Each tooltip, anchored to its button, with its 1 dp shadow, marked by the test tag on its balloon. */
    override val popups = TIPS.map {
        oracle.PopupSpec("gic_${it.name}", anchor = "gic_${it.name}_open", shadow = 1f, marker = "gic_${it.name}_box", focusable = false)
    }

    /** The tooltips' texts and controls, by their text, under their popup; they exist only while it is open. */
    override val derivedKeys = TIPS.flatMap { t ->
        buildList {
            add(Triple("gic_${t.name}_body", t.body, ""))
            add(Triple("gic_${t.name}_primary", "Got It", "button"))
            if (t.header != null) add(Triple("gic_${t.name}_header", t.header, ""))
            if (t.step != null) add(Triple("gic_${t.name}_step", t.step.toString().padStart(2, '0'), ""))
            if (t.secondary) add(Triple("gic_${t.name}_secondary", "Skip", "button"))
            if (t.link) add(Triple("gic_${t.name}_link", "Learn more", "button"))
        }.map { (key, text, role) -> oracle.DerivedKey(key, "gic_${t.name}", role, text, lazy = true) }
    }

    private val shown = TIPS.associate { it.name to mutableStateOf(false) }
    /** What was run, in order: each action by key, and each dismissal as `<name>_dismissed`. */
    private val log = mutableListOf<String>()

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                for (t in TIPS) {
                    val visible = shown.getValue(t.name)
                    Box(Modifier.offset(t.x.dp, t.y.dp)) {
                        GotItTooltip(
                            text = t.body,
                            visible = visible.value,
                            onDismiss = { log += "${t.name}_dismissed"; visible.value = false },
                            modifier = Modifier.testTag("gic_${t.name}_box"),
                            header = t.header,
                            iconOrStep = t.step?.let { GotItIconOrStep.Step(it) },
                            buttons = GotItButtons(
                                GotItButton("Got It") { log += "gic_${t.name}_primary" },
                                if (t.secondary) GotItButton("Skip") { log += "gic_${t.name}_secondary" } else null,
                            ),
                            link = if (t.link) GotItLink.Regular("Learn more") { log += "gic_${t.name}_link" } else null,
                            maxWidth = t.maxWidth,
                        ) {
                            OutlinedButton({ visible.value = !visible.value }, Modifier.testTag("gic_${t.name}_open")) {
                                Text(t.name.replaceFirstChar { it.uppercase() })
                            }
                        }
                    }
                }
            }
        }
    }

    override fun reset() {
        shown.values.forEach { it.value = false }
        log.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        for (t in TIPS) into.put("gic_${t.name}_shown", shown.getValue(t.name).value)
        into.putJsonArray("log") { log.forEach { add(it) } }
    }
}
