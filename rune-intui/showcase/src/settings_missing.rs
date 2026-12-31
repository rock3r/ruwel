//! The Settings page where the settings can't be, for the reasons in `log_viewer_missing.rs`.
use rune::{Cx, El, text};
use crate::ruwel::{Icons, Theme};

pub struct SettingsPage<S>(std::marker::PhantomData<S>);

impl<S> Default for SettingsPage<S> {
    fn default() -> Self { Self(std::marker::PhantomData) }
}

pub trait HasSettingsPage: Sized {
    fn settings_page(&self) -> &SettingsPage<Self>;
    fn settings_page_mut(&mut self) -> &mut SettingsPage<Self>;
}

pub fn sample<S: HasSettingsPage>(_: &mut S) {}

pub fn page<S: HasSettingsPage>(_: &S, t: &Theme) -> El {
    text("The settings dialog is only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S: HasSettingsPage>(_: &S, _: &Cx<S>, _: &Theme, _: &Icons) -> Vec<El> { Vec::new() }
