// Dialogs: the dialog shell (#492). Jewel has no dialog component, so this fixture builds one by
// hand, as a Jewel app would today: a PopupContainer that is focusable and that a click outside does
// not close, centred in the window by a position provider of its own, over a layer that takes every
// pointer event so the content behind is inert. The content behind also leaves the semantics tree, as
// behind any modal dialog: a screen reader must not reach what the pointer and the keys can't (#668).
// The dialog focuses its Save button when it opens.
// Inside the container: a title in the h4 text style, a body text and a row of three buttons at the
// end, with the metrics of Ruwel's shell (ruwel::dialog). Behind it: an Open button and an Other
// button. An Options button opens a second dialog, built the same way, with a ListComboBox and a
// button that opens a PopupMenu: Compose opens their popups over the dialog's, and they take the
// pointer and the keys (#662). Rune side: rune-intui/parity/src/fixtures/dialogs.rs. Scenarios: scenarios/dialogs/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import kotlinx.serialization.json.add
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.ListComboBox
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupContainer
import org.jetbrains.jewel.ui.component.PopupMenu
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics
import org.jetbrains.jewel.ui.typography

/**
 * Puts the popup in the middle of its anchor, as Compose's `Popup(alignment = Alignment.Center)`
 * does. The popup's anchor is the box that fills the window, so the dialog is centred in the window.
 */
private object CentredInAnchor : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset =
        IntOffset(
            anchorBounds.left + maxOf(0, (anchorBounds.width - popupContentSize.width) / 2),
            anchorBounds.top + maxOf(0, (anchorBounds.height - popupContentSize.height) / 2),
        )
}

object DialogsFixture : Fixture {
    override val name = "dialogs"
    override val width = 400
    override val height = 260

    override val scenes = listOf(Scene("normal"), Scene("open_hovered", "dlg_open"))

    override val states = ControlStates()

    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    private val colours = listOf("Red", "Green", "Blue")

    override val popups = listOf(
        oracle.PopupSpec("dlg", anchor = "dlg_open", shadow = shadow, marker = "dlg_title"),
        oracle.PopupSpec("opt", anchor = "opt_open", shadow = shadow, marker = "opt_title"),
        oracle.PopupSpec("opt_list_popup", anchor = "opt_list", shadow = shadow, marker = "opt_list_popup_0", focusable = false),
        oracle.PopupSpec("opt_menu", anchor = "opt_more", shadow = shadow, marker = "opt_menu_box"),
    )

    /**
     * The list's items and the menu's items, which Jewel's ListComboBox and the MenuScope DSL don't
     * let the fixture tag: each is the node under its popup with that text, keyed as Ruwel keys it.
     * They exist only while their popup is open.
     */
    override val derivedKeys = colours.mapIndexed { i, c -> oracle.DerivedKey("opt_list_popup_$i", "opt_list_popup", "", c, lazy = true) } +
        listOf(oracle.DerivedKey("opt_first", "opt_menu", "", "First", lazy = true), oracle.DerivedKey("opt_second", "opt_menu", "", "Second", lazy = true))

    var open by mutableStateOf(false)
    var result = ""
    var otherClicks = 0
    var options by mutableStateOf(false)
    var listSelected by mutableIntStateOf(0)
    var listOpen by mutableStateOf(false)
    var menuShown by mutableStateOf(false)
    val clicked = mutableListOf<String>()

    private fun close(how: String) { result = how; open = false }

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(Color.White)) {
                val behind = if (open || options) Modifier.clearAndSetSemantics {} else Modifier
                Column(behind.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row {
                        OutlinedButton({ open = true }, Modifier.testTag("dlg_open"), interactionSource = states.source("dlg_open")) { Text("Open") }
                        Spacer(Modifier.width(100.dp))
                        OutlinedButton({ otherClicks++ }, Modifier.testTag("dlg_other"), interactionSource = states.source("dlg_other")) { Text("Other") }
                    }
                    OutlinedButton({ options = true }, Modifier.testTag("opt_open"), interactionSource = states.source("opt_open")) { Text("Options") }
                }
                if (open) {
                    // The inert layer: it takes every pointer event over the window's content, so nothing
                    // behind the dialog is hovered or pressed.
                    Box(Modifier.fillMaxSize().pointerInput(Unit) {
                        awaitPointerEventScope { while (true) awaitPointerEvent().changes.forEach { it.consume() } }
                    })
                    PopupContainer(
                        onDismissRequest = { close("escape") },
                        horizontalAlignment = Alignment.Start,
                        popupProperties = PopupProperties(focusable = true, dismissOnClickOutside = false),
                        popupPositionProvider = CentredInAnchor,
                    ) {
                        val save = remember { FocusRequester() }
                        Column(Modifier.width(300.dp).padding(16.dp)) {
                            Text("Save changes?", Modifier.testTag("dlg_title"), style = JewelTheme.typography.h4TextStyle)
                            Spacer(Modifier.height(12.dp))
                            Text("Your changes will be lost if you close the file without saving.", Modifier.testTag("dlg_body"))
                            Spacer(Modifier.height(16.dp))
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
                                OutlinedButton({ close("discard") }, Modifier.testTag("dlg_discard"), interactionSource = states.source("dlg_discard")) { Text("Don't Save") }
                                OutlinedButton({ close("cancel") }, Modifier.testTag("dlg_cancel"), interactionSource = states.source("dlg_cancel")) { Text("Cancel") }
                                DefaultButton({ close("save") }, Modifier.testTag("dlg_save").focusRequester(save), interactionSource = states.source("dlg_save")) { Text("Save") }
                            }
                        }
                        LaunchedEffect(Unit) { save.requestFocus() }
                    }
                }
                if (options) OptionsDialog()
            }
        }
    }

    /** The Options dialog: a list combo box and a button that opens a menu, and a Close button. */
    @Composable
    private fun OptionsDialog() {
        Box(Modifier.fillMaxSize().pointerInput(Unit) {
            awaitPointerEventScope { while (true) awaitPointerEvent().changes.forEach { it.consume() } }
        })
        PopupContainer(
            onDismissRequest = { options = false },
            horizontalAlignment = Alignment.Start,
            popupProperties = PopupProperties(focusable = true, dismissOnClickOutside = false),
            popupPositionProvider = CentredInAnchor,
        ) {
            val close = remember { FocusRequester() }
            Column(Modifier.width(260.dp).padding(16.dp)) {
                Text("Options", Modifier.testTag("opt_title"), style = JewelTheme.typography.h4TextStyle)
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    ListComboBox(colours, listSelected, { listSelected = it }, Modifier.testTag("opt_list").width(120.dp),
                        onPopupVisibleChange = { listOpen = it })
                    // The menu's anchor is the box around the button: the button's bounds.
                    Box {
                        // No tracked interaction source: while an item of its menu has the focus,
                        // Compose keeps this button's focus in the dialog's popup, a focus the
                        // on-screen state check does not expect in a popup under the focused one.
                        // The scenario never leaves the pointer on the button, and `focused` comes
                        // from the semantics tree, so nothing is lost.
                        OutlinedButton({ menuShown = !menuShown }, Modifier.testTag("opt_more")) { Text("More") }
                        if (menuShown) {
                            PopupMenu(
                                onDismissRequest = { menuShown = false; true },
                                horizontalAlignment = Alignment.Start,
                                modifier = Modifier.testTag("opt_menu_box"),
                            ) {
                                selectableItem(selected = false, onClick = { clicked += "opt_first" }) { Text("First") }
                                selectableItem(selected = false, onClick = { clicked += "opt_second" }) { Text("Second") }
                            }
                        }
                    }
                }
                Spacer(Modifier.height(16.dp))
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    DefaultButton({ options = false }, Modifier.testTag("opt_close").focusRequester(close), interactionSource = states.source("opt_close")) { Text("Close") }
                }
            }
            LaunchedEffect(Unit) { close.requestFocus() }
        }
    }

    override fun reset() {
        open = false; result = ""; otherClicks = 0
        options = false; listSelected = 0; listOpen = false; menuShown = false; clicked.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("dialog_shown", open)
        into.put("result", result)
        into.put("other_clicks", otherClicks)
        into.put("options_shown", options)
        into.put("list_selected", listSelected)
        into.put("list_open", listOpen)
        into.put("menu_shown", menuShown)
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
