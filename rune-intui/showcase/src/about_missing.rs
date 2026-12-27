//! The About page where the About dialog can't be, for the reasons in `log_viewer_missing.rs`.
use rune::{Cx, El, text};
use crate::ruwel::{Icons, Theme};

#[derive(Default)]
pub struct AboutPage;

pub fn watch_gpu<S>(app: rune::App<S>) -> rune::App<S> { app }

pub fn open<S>(_: &mut S, _: impl Fn(&mut S) -> &mut AboutPage) {}

pub fn page<S>(_: &S, t: &Theme, _: impl Fn(&mut S) -> &mut AboutPage) -> El {
    text("The About dialog is only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().trim_lines().wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: &Icons, _: impl Fn(&S) -> &AboutPage, _: impl Fn(&mut S) -> &mut AboutPage) -> Option<El> { None }
