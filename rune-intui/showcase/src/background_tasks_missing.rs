//! The Background tasks page where the tasks can't be, for the reasons in `log_viewer_missing.rs`.
use rune::{App, Cx, El, Tx, text};
use crate::ruwel::{Icons, Theme};
use std::marker::PhantomData;

pub struct TasksPage<S>(PhantomData<S>, ());
impl<S> Default for TasksPage<S> { fn default() -> Self { Self(PhantomData, ()) } }
impl<S> TasksPage<S> {
    pub fn tasks(&mut self) -> &mut () { &mut self.1 }
}

pub fn connect<S>(_: &App<S>, _: fn(&mut S) -> &mut ()) {}
pub fn poll<S>(_: &mut S, _: &mut Tx, _: impl Fn(&mut S) -> &mut TasksPage<S>) -> bool { false }

pub fn page<S>(_: &S, _: &Cx<S>, t: &Theme, _: &Icons, _: impl Fn(&S) -> &TasksPage<S>, _: impl Fn(&mut S) -> &mut TasksPage<S>) -> El {
    text("The background tasks are only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: &Icons, _: impl Fn(&S) -> &TasksPage<S>, _: impl Fn(&mut S) -> &mut TasksPage<S>) -> Option<El> { None }
