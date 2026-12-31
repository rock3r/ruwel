//! The Notifications page in hot reload, for the reason in `actions_missing.rs`.
use rune::{Cx, El, Tx, text};
use crate::ruwel::{Icons, Theme, theme::AppTexts};

pub struct NotificationsPage<S>(std::marker::PhantomData<S>);

impl<S> Default for NotificationsPage<S> {
    fn default() -> Self { Self(std::marker::PhantomData) }
}

impl<S> NotificationsPage<S> {
    pub fn sample(_: bool, _: impl Fn(&mut S) -> &mut Self) -> Self { Self::default() }
}

pub fn poll<S>(_: &mut S, _: &mut Tx, _: &AppTexts, _: impl Fn(&mut S) -> &mut NotificationsPage<S>) -> bool { false }

pub fn page<S>(_: &S, _: &Cx<S>, t: &Theme, _: &Icons, _: impl Fn(&S) -> &NotificationsPage<S>, _: impl Fn(&mut S) -> &mut NotificationsPage<S>) -> El {
    text("The Notifications page isn't in hot reload. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: &Icons, _: impl Fn(&S) -> &NotificationsPage<S>, _: impl Fn(&mut S) -> &mut NotificationsPage<S>) -> Vec<El> { Vec::new() }
