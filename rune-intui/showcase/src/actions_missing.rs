//! The Actions page in hot reload, whose program compiles the library again and so can't use `ruwel-app`, which is
//! built with the other copy.
use rune::{Cx, El, Tx, text};
use crate::ruwel::{Icons, Theme};

pub struct ActionsPage<S>(std::marker::PhantomData<S>);

impl<S> Default for ActionsPage<S> {
    fn default() -> Self { Self(std::marker::PhantomData) }
}

impl<S> ActionsPage<S> {
    pub fn poll(&mut self, _: &Theme, _: f64, _: u32, _: &mut Tx) -> bool { false }
}

/// The showcase implements it for the real page too.
#[allow(dead_code)]
pub trait HasActionsPage: Sized {
    fn actions_page(&self) -> &ActionsPage<Self>;
    fn actions_page_mut(&mut self) -> &mut ActionsPage<Self>;
}

pub fn page<S>(_: &S, _: &Cx<S>, t: &Theme, _: &Icons) -> El {
    text("The Actions page isn't in hot reload. Run it with cargo run --bin showcase.").font(t.body()).rounded_lines().trim_lines().wrap().color(t.global_colors.text.info)
}

pub fn popup<S>(_: &S, _: &Cx<S>, _: &Theme, _: &Icons) -> Option<El> { None }
