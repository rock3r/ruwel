// Scrolled popups: the harness fixture for popups anchored inside a scrolled container (#306). Two
// vertically scrolling columns side by side, 160 by 160: the first holds, 100 pt down its content,
// an Edit button that opens a PopupMenu; the second holds, 168 pt down, a ContextMenuArea. Each
// starts scrolled to its end, 68 and 168 pt: its ScrollState starts past the end, and Compose
// clamps it there as it measures. No input scrolls them, so the headless and the on-screen runner,
// and Rune's scene captures, start from the same offsets (the on-screen wheel moved them
// differently, #316). The columns have no scrollbar: the popups are what the fixture measures. Jewel's popups show where they go for an anchor that the
// scroll has moved: the menu 2 pt below the button as drawn, and the context menu at the press
// point. The items are built by the MenuScope DSL, which takes no modifier, so they have derived
// keys under their popup.
// Rune side: rune-intui/parity/src/fixtures/scrolled_popups.rs. Scenarios: scenarios/scrolled_popups/.
@file:OptIn(ExperimentalFoundationApi::class)

package fixtures

import androidx.compose.foundation.ContextMenuArea
import androidx.compose.foundation.ContextMenuItem
import androidx.compose.foundation.ContextMenuState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupMenu
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object ScrolledPopupsFixture : Fixture {
    override val name = "scrolled_popups"
    override val width = 368
    override val height = 240

    override val scenes = listOf(Scene("normal"))

    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /** The Edit button's menu and the area's context menu, each anchored to what opens it and marked by its first item. */
    override val popups = listOf(
        oracle.PopupSpec("sp_menu", anchor = "sp_open", shadow = shadow, marker = "sp_menu_box"),
        oracle.PopupSpec("sp_ctx_menu", anchor = "sp_area", shadow = shadow, marker = "sp_ctx_rename"),
    )

    /** Every item, by its text, under its popup; they exist only while their popup is open. */
    override val derivedKeys = listOf(
        Triple("sp_cut", "sp_menu", "Cut"), Triple("sp_copy", "sp_menu", "Copy"),
        Triple("sp_ctx_rename", "sp_ctx_menu", "Rename"), Triple("sp_ctx_delete", "sp_ctx_menu", "Delete"),
    ).map { (key, popup, text) -> oracle.DerivedKey(key, popup, "", text, lazy = true) }

    private val menuShown = mutableStateOf(false)
    private var ctx = ContextMenuState()
    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()

    private fun ctxItems(): List<ContextMenuItem> = listOf(
        ContextMenuItem("Rename") { clicked += "sp_ctx_rename" },
        ContextMenuItem("Delete") { clicked += "sp_ctx_delete" },
    )

    /** A box keyed [key], 160 by 160, around a column that scrolls to its end, around [content]. */
    @Composable
    private fun List(key: String, content: @Composable ColumnScope.() -> Unit) {
        val state = rememberScrollState(1_000_000)
        Box(Modifier.testTag(key).size(160.dp, 160.dp)) {
            Column(Modifier.fillMaxSize().verticalScroll(state)) {
                Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp), content = content)
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Row(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                List("sp_list") {
                    Spacer(Modifier.height(100.dp))
                    // The menu's anchor is the box around the button: the button's bounds.
                    Box {
                        OutlinedButton({ menuShown.value = !menuShown.value }, Modifier.testTag("sp_open")) { Text("Edit") }
                        if (menuShown.value) {
                            PopupMenu(
                                onDismissRequest = { menuShown.value = false; true },
                                horizontalAlignment = Alignment.Start,
                                modifier = Modifier.testTag("sp_menu_box"),
                            ) {
                                selectableItem(selected = false, onClick = { clicked += "sp_cut" }) { Text("Cut") }
                                selectableItem(selected = false, onClick = { clicked += "sp_copy" }) { Text("Copy") }
                            }
                        }
                    }
                    Spacer(Modifier.height(100.dp))
                }
                List("sp_list2") {
                    Spacer(Modifier.height(168.dp))
                    ContextMenuArea(items = ::ctxItems, state = ctx) {
                        Box(Modifier.fillMaxWidth().height(60.dp).testTag("sp_area")) {
                            Text("Right-click here", Modifier.padding(8.dp))
                        }
                    }
                    Spacer(Modifier.height(100.dp))
                }
            }
        }
    }

    override fun reset() {
        menuShown.value = false
        ctx = ContextMenuState()
        clicked.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("menu_shown", menuShown.value)
        into.put("ctx_menu_shown", ctx.status is ContextMenuState.Status.Open)
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
