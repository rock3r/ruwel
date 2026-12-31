//! The Profiler page where it is not available, for the reasons in `log_viewer_missing.rs`.
use rune::{App, El, Tx, text};
use crate::ruwel::Theme;

#[derive(Default)]
pub struct ProfilerPage;

impl ProfilerPage {
    pub fn sample(_: bool) -> Self { Self }
    pub fn poll(&mut self, _: f64, _: &mut Tx) -> bool { false }
}

pub fn frames<S>(app: App<S>) -> App<S> { app }

pub fn page<S>(_: &S, t: &Theme, _: &ProfilerPage, _: impl Fn(&mut S) -> &mut ProfilerPage) -> El {
    text("The profiler is only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}
