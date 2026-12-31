//! The Registry page where the registry can't be, for the reasons in `log_viewer_missing.rs`.
use rune::{Cx, El, Tx, text};
use crate::ruwel::{Icons, Theme, theme::AppTexts};

#[derive(Default)]
pub struct RegistryPage;

impl RegistryPage {
    pub fn sample() -> Self { Self }
    pub fn safe_sample() -> Self { Self }
    pub fn shown(&self) {}
    pub fn poll(&mut self, _: &mut Tx, _: &AppTexts) -> bool { false }
}

pub fn read_flags() {}
pub fn ended() {}

pub fn banner<S>(_: &S, _: &Theme, _: &Icons, _: f32, _: impl Fn(&S) -> &RegistryPage, _: impl Fn(&mut S) -> &mut RegistryPage) -> Option<El> { None }

pub fn inspector_window() -> crate::ruwel::inspector::InspectorWindow { crate::ruwel::inspector::InspectorWindow::default() }

pub fn page<S>(_: &S, _: &Cx<S>, t: &Theme, _: &Icons, _: impl Fn(&S) -> &RegistryPage, _: impl Fn(&mut S) -> &mut RegistryPage) -> El {
    text("The registry is only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: impl Fn(&S) -> &RegistryPage, _: impl Fn(&mut S) -> &mut RegistryPage) -> Option<El> { None }
