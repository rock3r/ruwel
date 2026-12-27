// Speed search lists (#239): Jewel's SpeedSearchArea around a SpeedSearchableLazyColumn of file
// names, each row a SimpleListItem with its matches highlighted, as Jewel's own sample does. The list
// is 240 dp tall, so 10 of its 40 rows show and a match can lie off screen. Typing shows the search
// input, a popup that isn't focusable, above the area: the area starts 40 dp down so it fits. An
// outlined button after the area is where Tab goes from the input.
// Rune side: rune-intui/parity/src/fixtures/speed_search_lists.rs. Scenarios: scenarios/speed_search_lists/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import kotlin.coroutines.ContinuationInterceptor
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.lazy.SelectableLazyListState
import org.jetbrains.jewel.foundation.lazy.SelectionMode
import org.jetbrains.jewel.foundation.lazy.rememberSelectableLazyListState
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.SimpleListItem
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.SpeedSearchArea
import org.jetbrains.jewel.ui.component.SpeedSearchState
import org.jetbrains.jewel.ui.component.rememberSpeedSearchState
import org.jetbrains.jewel.ui.component.search.SpeedSearchableLazyColumn
import org.jetbrains.jewel.ui.component.search.highlightSpeedSearchMatches
import org.jetbrains.jewel.ui.component.search.highlightTextSearch

object SpeedSearchListsFixture : Fixture {
    override val name = "speed_search_lists"
    override val width = 260
    override val height = 332

    override val scenes = listOf(Scene("normal"))

    /** The search input, Jewel's `SpeedSearchArea.Input` in a popup at the top of the area. */
    override val popups = listOf(oracle.PopupSpec("ss_files_input", anchor = "ss_files", focusable = false))

    /** The rows' texts: names a speed search finds by camel humps, prefixes and substrings. */
    val FILES = listOf(
        "AndroidManifest.xml", "build.gradle.kts", "settings.gradle.kts", "gradle.properties", "README.md",
        "LICENSE", "MainActivity.kt", "MainViewModel.kt", "SettingsScreen.kt", "SettingsViewModel.kt",
        "FeedRepository.kt", "FeedDao.kt", "FeedItem.kt", "FeedParser.kt", "HttpClient.kt",
        "ImageLoader.kt", "Logger.kt", "Navigation.kt", "NotificationHelper.kt", "Preferences.kt",
        "ReaderScreen.kt", "ReaderViewModel.kt", "SearchBar.kt", "SearchScreen.kt", "SearchViewModel.kt",
        "SyncWorker.kt", "Theme.kt", "Typography.kt", "UrlUtils.kt", "UserProfile.kt",
        "WidgetProvider.kt", "colors.xml", "strings.xml", "themes.xml", "proguard-rules.pro",
        "detekt.yml", "libs.versions.toml", "gradlew", "gradlew.bat", "local.properties",
    )

    private var list: SelectableLazyListState? = null
    private var search: SpeedSearchState? = null

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(start = 16.dp, top = 40.dp, end = 16.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val state = rememberSelectableLazyListState(selectionMode = SelectionMode.Single)
                val speedSearch = rememberSpeedSearchState()
                // Jewel matches on Dispatchers.Default by default, and its effect then calls
                // scrollToItem from that thread, which the headless test stops ("multithreaded
                // access to SnapshotStateObserver") when a match lies off screen. The composition's
                // own dispatcher runs the matching on the test clock, so every step's observation
                // sees its result. See docs/JEWEL_FINDINGS.md.
                val dispatcher = rememberCoroutineScope().coroutineContext[ContinuationInterceptor] as CoroutineDispatcher
                list = state
                search = speedSearch
                SpeedSearchArea(speedSearch, Modifier.testTag("ss_files_area").width(220.dp).height(240.dp)) {
                    SpeedSearchableLazyColumn(Modifier.testTag("ss_files").fillMaxSize(), selectionMode = SelectionMode.Single, state = state,
                        dispatcher = dispatcher) {
                        items(FILES, textContent = { it }, key = { "ss_files_r${FILES.indexOf(it)}" }) { file ->
                            var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
                            SimpleListItem(
                                text = file.highlightTextSearch(),
                                selected = isSelected,
                                active = isActive,
                                onTextLayout = { layout = it },
                                textModifier = Modifier.highlightSpeedSearchMatches(layout),
                                modifier = Modifier.testTag("ss_files_r${FILES.indexOf(file)}"),
                            )
                        }
                    }
                }
                OutlinedButton({}, Modifier.testTag("ss_after")) { Text("After") }
            }
        }
    }

    override fun reset() {
        list = null
        search = null
    }

    /** The selected row, the anchor, the first visible row, and the search: shown, its text, whether it matches. */
    override fun observe(into: JsonObjectBuilder) {
        val l = list ?: return
        into.putJsonArray("ss_files_selected") { for (i in FILES.indices) if ("ss_files_r$i" in l.selectedKeys) add("ss_files_r$i") }
        into.put("ss_files_anchor", l.lastActiveItemIndex ?: -1)
        into.put("ss_files_first", l.firstVisibleItemIndex)
        val s = search ?: return
        into.put("ss_search_visible", s.isVisible)
        into.put("ss_search_text", s.searchText)
        into.put("ss_search_matches", s.hasMatches)
    }
}
