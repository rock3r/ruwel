use rune::El;
use ruwel::{HasIx, Ix, Theme};

pub struct PrefsState {
    pub ix: Ix,
    pub auto_connect: bool,
}

impl HasIx for PrefsState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// Implement `toggle_switch` matching light & dark themes and Ruwel interaction rules.
pub fn toggle_switch<S: HasIx>(
    _s: &S,
    _t: &Theme,
    _key: &'static str,
    _checked: bool,
    _enabled: bool,
    _on_toggle: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static,
) -> El {
    todo!()
}
