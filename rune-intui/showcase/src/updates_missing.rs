//! The Updates page where the update checker can't be, for the reasons in `log_viewer_missing.rs`.
use rune::{Cx, El, Tx, Waker, text};
use crate::ruwel::{Icons, Theme, theme::AppTexts};

#[derive(Default)]
pub struct UpdatesPage;

impl UpdatesPage {
    pub fn set_waker(&mut self, _: Waker) {}
    pub fn poll(&mut self, _: &mut Tx, _: &AppTexts) -> bool { false }
}

pub fn open<S>(_: &mut S, _: impl Fn(&mut S) -> &mut UpdatesPage) {}

pub fn page<S>(_: &S, t: &Theme, _: Option<&Icons>, _: f32, _: impl Fn(&S) -> &UpdatesPage, _: impl Fn(&mut S) -> &mut UpdatesPage) -> El {
    text("The update checker is only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: impl Fn(&S) -> &UpdatesPage, _: impl Fn(&mut S) -> &mut UpdatesPage) -> Option<El> { None }
