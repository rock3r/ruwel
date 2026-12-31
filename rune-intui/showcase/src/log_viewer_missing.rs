//! The Log viewer page where the log viewer can't be: a browser, which has no log files, and hot reload, whose program
//! compiles the library again and so can't use `ruwel-app`, which is built with the other copy.
use rune::{Cx, El, Tx, text};
use crate::ruwel::{Icons, Theme};

#[derive(Default)]
pub struct LogPage;

impl LogPage {
    pub fn set_waker(&mut self, _: rune::Waker) {}
    pub fn poll(&mut self, _: &mut Tx) -> bool { false }
}

pub fn page<S>(_: &S, _: &Cx<S>, t: &Theme, _: &Icons, _: f32, _: impl Fn(&S) -> &LogPage, _: impl Fn(&mut S) -> &mut LogPage) -> El {
    text("The log viewer is only in the desktop showcase. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: impl Fn(&S) -> &LogPage, _: impl Fn(&mut S) -> &mut LogPage) -> Option<El> { None }
