//! Banner "More": Ruwel's banners with more than three link actions (#486), which show the first two
//! and a "More" dropdown link whose menu holds the rest, the same layout and keys as the Jewel
//! oracle's `BannerMoreFixture.kt`. A light block and a dark block, each with a default information
//! banner with four link actions and an inline warning banner with five.
//! Scenarios: `scenarios/banner_more/`.
use super::Spec;
use rune::{Cx, El, col};
use ruwel::banner::{BannerMore, more_entries};
use ruwel::menu::{Dismiss, MenuProps, MenuState, popup_menu};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::popup::{closed, opened};
use ruwel::{BannerKind, BannerLink, HasIx, Icons, Ix, Theme, default_banner, inline_banner, track_window_activation};
use serde_json::{Map, Value};
use std::rc::Rc;
use std::sync::Arc;

/// The banners, light then dark: the information banner, then the warning one.
const BANNERS: usize = 4;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Whether each banner's More menu is open.
    pub open: [bool; BANNERS],
    pub menus: [MenuState; BANNERS],
    /// The link actions run, in order, by key.
    pub clicked: Vec<&'static str>,
}
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: [false; BANNERS], menus: Default::default(), clicked: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One banner: its key, its More link's key, its menu's key, and its link actions by key and text.
/// The dark block's first hidden items have other texts than the light block's, as in the oracle,
/// which tells the menus apart by them.
struct Banner { key: &'static str, more: &'static str, menu: &'static str, links: &'static [(&'static str, &'static str)] }
const ALL: [Banner; BANNERS] = [
    Banner { key: "bm_banner_info", more: "bm_info_more", menu: "bm_info_more_menu",
             links: &[("bm_info_resume", "Resume"), ("bm_info_settings", "Settings"), ("bm_info_logs", "Logs"), ("bm_info_help", "Help")] },
    Banner { key: "bm_inline_warning", more: "bm_warning_more", menu: "bm_warning_more_menu",
             links: &[("bm_warning_update", "Update"), ("bm_warning_skip", "Skip"), ("bm_warning_later", "Later"), ("bm_warning_notes", "Notes"), ("bm_warning_ignore", "Ignore")] },
    Banner { key: "dark_bm_banner_info", more: "dark_bm_info_more", menu: "dark_bm_info_more_menu",
             links: &[("dark_bm_info_resume", "Resume"), ("dark_bm_info_settings", "Settings"), ("dark_bm_info_logs", "Errors"), ("dark_bm_info_help", "Help")] },
    Banner { key: "dark_bm_inline_warning", more: "dark_bm_warning_more", menu: "dark_bm_warning_more_menu",
             links: &[("dark_bm_warning_update", "Update"), ("dark_bm_warning_skip", "Skip"), ("dark_bm_warning_later", "Remind"),
                      ("dark_bm_warning_notes", "Notes"), ("dark_bm_warning_ignore", "Ignore")] },
];

/// Banner `i`'s link actions, each recording its key when it runs.
fn links(i: usize) -> Vec<BannerLink<State>> {
    ALL[i].links.iter().map(|&(k, text)| BannerLink::new(k, text, move |s: &mut State| s.clicked.push(k))).collect()
}

/// Banner `i`'s More menu's props, anchored to its More link.
fn props(i: usize) -> MenuProps<State> {
    const STATE: [fn(&State) -> &MenuState; BANNERS] = [|s| &s.menus[0], |s| &s.menus[1], |s| &s.menus[2], |s| &s.menus[3]];
    const STATE_MUT: [fn(&mut State) -> &mut MenuState; BANNERS] = [|s| &mut s.menus[0], |s| &mut s.menus[1], |s| &mut s.menus[2], |s| &mut s.menus[3]];
    let on_dismiss: Dismiss<State> = Rc::new(move |s: &mut State, _mode, tx| { s.open[i] = false; closed(s, tx) });
    MenuProps { key: ALL[i].menu.into(), anchor: ALL[i].more.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
                state: STATE[i], state_mut: STATE_MUT[i], on_dismiss }
}

/// Banner `i`'s More link.
fn more(i: usize) -> BannerMore<State> {
    BannerMore::new(ALL[i].more, move |s: &State| s.open[i], move |s: &mut State| { s.open[i] = true; opened(s, ALL[i].menu) }, props(i))
}

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let (info, warning) = if dark { (2, 3) } else { (0, 1) };
    col().w_full().h(260.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(default_banner(s, t, &s.icons, scale, BannerKind::Information, "Indexing is paused.", &links(info), Some(&more(info)), &[])
            .w_full().key(ALL[info].key))
        .child(inline_banner(s, t, &s.icons, scale, BannerKind::Warning, None, "The SDK is out of date.", &links(warning), Some(&more(warning)), &[])
            .w_full().key(ALL[warning].key))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps the focus, as in Compose.
    let root = col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale));
    let mut root = track_window_activation::<State>(root);
    for i in 0..BANNERS {
        if s.open[i] {
            let t = if i >= 2 { Theme::dark() } else { Theme::light() };
            root = root.child(popup_menu(cx, s, &t, &s.icons, props(i), more_entries(&links(i))));
        }
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "banner_more";
    const SIZE: (f32, f32) = (480.0, 520.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicked".into(), self.clicked.clone().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{runtime, settle};
    use rune::{Key, KeyEvent, Mods};

    fn press(rt: &mut rune::Runtime<State>, k: Key) {
        rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() });
        settle(rt);
    }
    fn click(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(rt);
    }

    /// Four link actions show two and More, whose menu holds the other two; five show two and a
    /// menu of three. A click on a menu item runs its action and closes the menu.
    #[test]
    fn more_holds_the_links_after_the_second_and_runs_them() {
        let mut rt = runtime::<State>();
        for hidden in ["bm_info_logs", "bm_info_help", "bm_warning_later", "bm_warning_notes", "bm_warning_ignore"] {
            assert!(rt.find(hidden).is_none(), "{hidden} is in a menu, not in the banner");
        }
        for shown in ["bm_info_resume", "bm_info_settings", "bm_info_more", "bm_warning_update", "bm_warning_skip", "bm_warning_more"] {
            assert!(rt.find(shown).is_some(), "{shown} shows");
        }
        click(&mut rt, "bm_info_more");
        assert!(rt.state.open[0]);
        assert!(rt.find("bm_info_logs").is_some() && rt.find("bm_info_help").is_some());
        click(&mut rt, "bm_info_help");
        assert_eq!((rt.state.clicked.as_slice(), rt.state.open[0]), (&["bm_info_help"][..], false));
        click(&mut rt, "bm_warning_more");
        for k in ["bm_warning_later", "bm_warning_notes", "bm_warning_ignore"] { assert!(rt.find(k).is_some(), "{k} is in the menu") }
        click(&mut rt, "bm_warning_ignore");
        assert_eq!(rt.state.clicked, ["bm_info_help", "bm_warning_ignore"]);
    }

    /// From the keyboard: Tab reaches More after the two links, Enter opens its menu, Down focuses
    /// its first item, and Enter runs it and gives the focus back to More.
    #[test]
    fn the_keyboard_reaches_more_and_its_items() {
        let mut rt = runtime::<State>();
        for _ in 0..3 { press(&mut rt, Key::Tab) }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("bm_info_more"));
        press(&mut rt, Key::Enter);
        assert!(rt.state.open[0]);
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.ix.focused.as_deref(), Some("bm_info_logs"));
        press(&mut rt, Key::Enter);
        assert_eq!((rt.state.clicked.as_slice(), rt.state.open[0], rt.state.ix.focused.as_deref()), (&["bm_info_logs"][..], false, Some("bm_info_more")));
    }
}
