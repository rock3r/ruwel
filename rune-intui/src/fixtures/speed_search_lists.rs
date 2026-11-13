//! Speed search lists (#239): Ruwel's `speed_searchable_lazy_column`, the same layout and keys as the
//! Jewel oracle's `SpeedSearchListsFixture.kt`. A list of 40 file names, 240 points tall so 10 rows
//! show, starting 40 points down so the search input fits above it, and an outlined button after it,
//! where Tab goes from the input. Scenarios:
//! `scenarios/speed_search_lists/`.
use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::list_selection::SelectionMode;
use ruwel::selectable_list::{ListAccess, ListItem, SelectableList};
use ruwel::speed_search::{SearchAccess, SpeedSearch, speed_searchable_lazy_column};
use ruwel::{HasIx, Icons, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;

/// The rows' texts, as the oracle's `FILES`.
pub const FILES: [&str; 40] = [
    "AndroidManifest.xml", "build.gradle.kts", "settings.gradle.kts", "gradle.properties", "README.md",
    "LICENSE", "MainActivity.kt", "MainViewModel.kt", "SettingsScreen.kt", "SettingsViewModel.kt",
    "FeedRepository.kt", "FeedDao.kt", "FeedItem.kt", "FeedParser.kt", "HttpClient.kt",
    "ImageLoader.kt", "Logger.kt", "Navigation.kt", "NotificationHelper.kt", "Preferences.kt",
    "ReaderScreen.kt", "ReaderViewModel.kt", "SearchBar.kt", "SearchScreen.kt", "SearchViewModel.kt",
    "SyncWorker.kt", "Theme.kt", "Typography.kt", "UrlUtils.kt", "UserProfile.kt",
    "WidgetProvider.kt", "colors.xml", "strings.xml", "themes.xml", "proguard-rules.pro",
    "detekt.yml", "libs.versions.toml", "gradlew", "gradlew.bat", "local.properties",
];

pub struct State { pub ix: Ix, pub icons: Icons, pub list: SelectableList, pub search: SpeedSearch }
impl Default for State {
    fn default() -> Self {
        let items = FILES.iter().enumerate().map(|(i, f)| ListItem::new(format!("ss_files_r{i}"), *f)).collect();
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), list: SelectableList::new(items, SelectionMode::Single),
            search: SpeedSearch::default() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const LIST: ListAccess<State> = ListAccess { get: |s| &s.list, get_mut: |s| &mut s.list };
const SEARCH: SearchAccess<State> = SearchAccess { get: |s| &s.search, get_mut: |s| &mut s.search };

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let scale = cx.env().scale;
    let area = col().key("ss_files_area").w(220.0).h(240.0)
        .child(speed_searchable_lazy_column(s, cx, t, Some(&s.icons), scale, "ss_files", "ss_files_input", LIST, SEARCH));
    let after = ruwel::button(s, t, "ss_after", "After", ruwel::ButtonKind::Outlined, true, |_| {});
    col().w_full().h_full().fill(t.global_colors.panel_background).pl(16.0).pt(40.0).pr(16.0).pb(16.0).gap(8.0)
        .child(area).child(row().child(after))
}

impl Spec for State {
    const NAME: &'static str = "speed_search_lists";
    const SIZE: (f32, f32) = (260.0, 332.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("ss_files_selected".into(), self.list.selected_keys().into());
        into.insert("ss_files_anchor".into(), self.list.selection.anchor.map_or(-1, |a| a as i64).into());
        into.insert("ss_files_first".into(), self.list.visible.start.into());
        into.insert("ss_search_visible".into(), self.search.visible.into());
        into.insert("ss_search_text".into(), self.search.search_text().into());
        into.insert("ss_search_matches".into(), self.search.has_matches().into());
    }
}
