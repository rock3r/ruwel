//! The Memory and CPU page in hot reload, for the reason in `actions_missing.rs`.
use rune::{Cx, El, Tx, text};
use crate::ruwel::Theme;

#[derive(Default)]
pub struct UsagePage;

impl UsagePage {
    pub fn sample() -> Self { Self }
    pub fn poll(&mut self, _: &Theme, _: u32, _: &mut Tx) -> bool { false }
}

pub fn page<S>(_: &S, t: &Theme, _: impl Fn(&S) -> &UsagePage, _: impl Fn(&mut S) -> &mut UsagePage) -> El {
    text("The Memory and CPU page isn't in hot reload. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: impl Fn(&S) -> &UsagePage) -> Option<El> { None }
