use rune::{Cx, El, Env, TextEdit, col};
use ruwel::{HasIx, Ix, Theme};

pub struct NewWindowState {
    pub ix: Ix,
    pub name: TextEdit,
    pub dark: bool,
}

impl HasIx for NewWindowState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn root_view(_s: &NewWindowState, _cx: &mut Cx<NewWindowState>) -> El {
    col()
}
