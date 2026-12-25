//! Inline banners: Ruwel's inline banners in a light block and a dark block, each with an
//! information banner with a title, two link actions and a close icon action, an error banner with
//! one link action, a success banner without actions, and a narrow one with words that are too long
//! for their lines (#851), the same layout and keys as the Jewel
//! oracle's `InlineBannersFixture.kt`. Scenarios: `scenarios/inline_banners/`.

use super::Spec;
use rune::{Cx, El, col};
use ruwel::icons::AllIconsKeys;
use ruwel::{BannerIcon, BannerKind, BannerLink, HasIx, Icons, Ix, Theme, inline_banner};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State { pub ix: Ix, pub icons: Icons, pub updated: u32, pub later: u32, pub closed: u32, pub details: u32 }
impl Default for State {
    fn default() -> Self {
        State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), updated: 0, later: 0, closed: 0, details: 0 }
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
        BannerLink::new(k("inline_update", "dark_inline_update"), "Update", |s: &mut State| s.updated += 1),
        BannerLink::new(k("inline_later", "dark_inline_later"), "Later", |s: &mut State| s.later += 1),
    ];
    // The close action's label is built at run time, as an app builds it from its data (#523), so
    // the parity run checks its accessible name on the owned path too.
    let close = [BannerIcon::new(k("inline_close", "dark_inline_close"), String::from("Close"), AllIconsKeys::General::Close, |s: &mut State| s.closed += 1)];
    let details = [BannerLink::new(k("inline_details", "dark_inline_details"), "Details", |s: &mut State| s.details += 1)];
    col().w_full().h(340.0).fill(t.global_colors.panel_background).padding(12.0).gap(8.0)
        .child(inline_banner(s, t, &s.icons, scale, BannerKind::Information, Some("Update available"), "Version 2.4 is ready to install.",
            &links, None, &close).w_full().key(k("inline_info", "dark_inline_info")))
        .child(inline_banner(s, t, &s.icons, scale, BannerKind::Error, None, "The connection was refused.", &details, None, &[])
            .w_full().key(k("inline_error", "dark_inline_error")))
        .child(inline_banner(s, t, &s.icons, scale, BannerKind::Success, None, "All tests passed.", &[], None, &[])
            .w_full().key(k("inline_success", "dark_inline_success")))
        .child(inline_banner(s, t, &s.icons, scale, BannerKind::Success, Some("Configurations"), "Internationalization", &[], None, &[])
            .w(120.0).key(k("inline_word", "dark_inline_word")))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

impl Spec for State {
    const NAME: &'static str = "inline_banners";
    const SIZE: (f32, f32) = (440.0, 680.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("updated".into(), self.updated.into());
        into.insert("later".into(), self.later.into());
        into.insert("closed".into(), self.closed.into());
        into.insert("details".into(), self.details.into());
    }
}
