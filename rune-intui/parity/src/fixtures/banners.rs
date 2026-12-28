//! Banners: Ruwel's default banners in a light block and a dark block, each with an information
//! banner with two link actions and a close icon action, a success and a warning banner without
//! actions, and an error banner with one link action and a message that is too long for it (#965), the same layout and keys as the Jewel oracle's
//! `BannersFixture.kt`. Scenarios: `scenarios/banners/`.

use super::Spec;
use rune::{Cx, El, col};
use ruwel::icons::AllIconsKeys;
use ruwel::{BannerIcon, BannerKind, BannerLink, HasIx, Icons, Ix, Theme, default_banner};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub resumed: u32, pub settings: u32, pub closed: u32, pub retried: u32 }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), resumed: 0, settings: 0, closed: 0, retried: 0 }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    let links = [
        BannerLink::new(k("info_resume", "dark_info_resume"), "Resume", |s: &mut State| s.resumed += 1),
        BannerLink::new(k("info_settings", "dark_info_settings"), "Settings", |s: &mut State| s.settings += 1),
    ];
    let close = [BannerIcon::new(k("info_close", "dark_info_close"), String::from("Close"), AllIconsKeys::General::Close, |s: &mut State| s.closed += 1)];
    // The messages, the Retry label and the close action's label above are built at run time, as an
    // app builds them from its data (#523), so the parity run covers owned labels as well as literals.
    let retry = [BannerLink::new(k("error_retry", "dark_error_retry"), String::from("Retry"), |s: &mut State| s.retried += 1)];
    let banner = |kind, message: String, links: &[BannerLink<State>], icons: &[BannerIcon<State>], key| {
        default_banner(s, t, &s.icons, scale, kind, message, links, None, icons).w_full().key(key)
    };
    col().w_full().h(224.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(banner(BannerKind::Information, format!("Indexing is {}.", "paused"), &links, &close, k("banner_info", "dark_banner_info")))
        .child(banner(BannerKind::Success, "The project was built.".to_string(), &[], &[], k("banner_success", "dark_banner_success")))
        .child(banner(BannerKind::Warning, "The SDK is out of date.".to_string(), &[], &[], k("banner_warning", "dark_banner_warning")))
        .child(banner(BannerKind::Error, "The build failed, because three modules of the project do not compile with this version of the SDK.".to_string(), &retry, &[], k("banner_error", "dark_banner_error")))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "banners";
    const SIZE: (f32, f32) = (440.0, 448.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("resumed".into(), self.resumed.into());
        into.insert("settings".into(), self.settings.into());
        into.insert("closed".into(), self.closed.into());
        into.insert("retried".into(), self.retried.into());
    }
}
