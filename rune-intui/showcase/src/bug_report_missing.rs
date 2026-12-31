//! The Bug report page where the dialog can't be, for the reasons in `log_viewer_missing.rs`.
use rune::{Cx, El, Tx, text};
use crate::{notifications::NotificationsPage, ruwel::{Icons, Theme, theme::AppTexts}};

#[derive(Default)]
pub struct BugReportPage;

impl BugReportPage {
    pub fn set_waker(&mut self, _: rune::Waker) {}
    pub fn poll(&mut self, _: &mut Tx, _: &AppTexts) -> bool { false }
}

pub fn keep_crashes() {}

pub fn watch<S>(app: rune::App<S>) -> rune::App<S> { app }

/// Hot reload catches panics itself, and a browser can't go on after one.
pub fn recover<S>(app: rune::App<S>, _: impl Fn(&S) -> &BugReportPage, _: impl Fn(&mut S) -> &mut BugReportPage, _: impl Fn(&S, &Cx<S>, &dyn Fn(&Theme) -> El) -> El,
                     _: impl Fn(&mut S) -> &mut NotificationsPage<S>,
                     _: impl Fn(&S) -> std::borrow::Cow<'static, AppTexts>) -> rune::App<S> { app }

pub fn banners<S>(_: &S, _: &Theme, _: &Icons, _: f32, _: impl Fn(&S) -> &BugReportPage, _: impl Fn(&mut S) -> &mut BugReportPage) -> Vec<El> { vec![] }

pub fn open<S>(_: &mut S, _: impl Fn(&mut S) -> &mut BugReportPage) {}

pub fn page<S>(_: &S, t: &Theme, _: impl Fn(&S) -> &BugReportPage, _: impl Fn(&mut S) -> &mut BugReportPage) -> El {
    text("The bug report dialog is only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: &Icons, _: impl Fn(&S) -> &BugReportPage, _: impl Fn(&mut S) -> &mut BugReportPage) -> Option<El> { None }
