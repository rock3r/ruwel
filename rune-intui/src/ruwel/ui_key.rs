//! A control's key as Ruwel tracks it (#524): a string literal, or a key built at run time, such as
//! one row's key in a list built from app data. `Ix` holds the keys of the hovered, pressed and
//! focused controls as `UiKey`s, so a control keyed at run time takes hover, press and focus as a
//! control keyed with a literal does.
use std::borrow::{Borrow, Cow};
use std::fmt;
use std::ops::Deref;

/// A control's key: a `&'static str`, a `String`, or a key and an index, such as a row's
/// (`("row", 3)` is `"row_3"`). It reads as a `str`, and compares with one.
///
/// Ruwel builds keys two ways: the `i`th of a series takes `_i` after the series' key, as a combo
/// box's items are `<popup_key>_<i>`, and a fixed part of a component takes `.<part>` after the
/// component's key, as its clear button is `<field>.clear` (`ruwel::derived_keys`, #494).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct UiKey(Cow<'static, str>);

impl UiKey {
    /// A literal key, in a `const` too, where `From` can't run: a component's props built in a
    /// `const` take their keys this way (#584).
    pub const fn lit(key: &'static str) -> UiKey { UiKey(Cow::Borrowed(key)) }
    /// The key as a `str`.
    pub fn as_str(&self) -> &str { &self.0 }
}

impl Deref for UiKey {
    type Target = str;
    fn deref(&self) -> &str { &self.0 }
}
impl AsRef<str> for UiKey {
    fn as_ref(&self) -> &str { &self.0 }
}
impl Borrow<str> for UiKey {
    fn borrow(&self) -> &str { &self.0 }
}
impl fmt::Debug for UiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&*self.0, f) }
}
impl fmt::Display for UiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
}

impl From<&'static str> for UiKey {
    fn from(key: &'static str) -> Self { UiKey(Cow::Borrowed(key)) }
}
impl From<String> for UiKey {
    fn from(key: String) -> Self { UiKey(Cow::Owned(key)) }
}
impl From<Cow<'static, str>> for UiKey {
    fn from(key: Cow<'static, str>) -> Self { UiKey(key) }
}
/// A key and an index, such as one row's: `("row", 3)` is `"row_3"`.
impl From<(&'static str, usize)> for UiKey {
    fn from((key, index): (&'static str, usize)) -> Self { UiKey(Cow::Owned(format!("{key}_{index}"))) }
}
impl From<&UiKey> for UiKey {
    fn from(key: &UiKey) -> Self { key.clone() }
}
impl From<UiKey> for String {
    fn from(key: UiKey) -> Self { key.0.into_owned() }
}

impl rune::IntoMemoKey for UiKey {
    fn memo_key_str(&self) -> &str { &self.0 }
    fn into_rc_str(self) -> std::rc::Rc<str> { std::rc::Rc::from(&*self.0) }
}
impl rune::IntoMemoKey for &UiKey {
    fn memo_key_str(&self) -> &str { &self.0 }
    fn into_rc_str(self) -> std::rc::Rc<str> { std::rc::Rc::from(&*self.0) }
}

impl PartialEq<str> for UiKey {
    fn eq(&self, other: &str) -> bool { *self.0 == *other }
}
impl PartialEq<&str> for UiKey {
    fn eq(&self, other: &&str) -> bool { *self.0 == **other }
}
impl PartialEq<UiKey> for &str {
    fn eq(&self, other: &UiKey) -> bool { **self == *other.0 }
}
impl PartialEq<UiKey> for str {
    fn eq(&self, other: &UiKey) -> bool { *self == *other.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A literal, a `String` and a key with an index are keys, and each compares with a `str`.
    #[test]
    fn keys_come_from_literals_strings_and_indexes() {
        let row = 3;
        assert_eq!(UiKey::from("ok"), "ok");
        assert_eq!(UiKey::from(format!("row_{row}")), "row_3");
        assert_eq!(UiKey::from(("row", row)), UiKey::from("row_3"));
        assert_eq!(&*UiKey::from(("row", row)), "row_3");
        assert_ne!(UiKey::from(("row", 1)), UiKey::from(("row", 2)));
    }
}

/// The simple controls with keys built at run time (#525).
#[cfg(test)]
mod control_tests {
    use crate::ruwel::icons::AllIconsKeys;
    use crate::ruwel::*;
    use rune::{Cx, El, Env, col};
    use std::sync::Arc;

    struct St { ix: Ix, icons: Icons, clicks: Vec<u32>, value: f32 }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    /// The controls' kinds, in the order of their clicks; each control's key is `<kind>_<row>`.
    const KINDS: [&str; 8] = ["button", "icon", "link", "badge", "chip", "check", "radio", "switch"];
    const ROW: usize = 7;

    fn view(s: &St, cx: &mut Cx<St>) -> El {
        let t = Theme::light();
        let (i, k) = (&s.icons, |n: usize| UiKey::from((KINDS[n], ROW)));
        let hit = |n: usize| move |s: &mut St| s.clicks[n] += 1;
        col().padding(8.0).gap(6.0).items_start()
            .child(button(s, &t, k(0), "Button", ButtonKind::Default, true, hit(0)))
            .child(icon_button(s, &t, i, 2.0, k(1), "Add", AllIconsKeys::General::Add, true, hit(1)))
            .child(link::link(s, &t, 2.0, k(2), "Link", true, hit(2)))
            .child(clickable_badge(s, cx, &t, k(3), "Badge", &t.badge.blue_secondary, true, hit(3)))
            .child(chip(s, cx, &t, k(4), "Chip", false, true, hit(4)))
            .child(checkbox::checkbox(s, &t, i, 2.0, k(5), "Check", false, true, hit(5)))
            .child(checkbox::radio(s, &t, i, 2.0, k(6), "Radio", false, true, hit(6)))
            .child(on_off_button(s, &t, i, 2.0, k(7), false, true, |s: &mut St, _| s.clicks[7] += 1))
            .child(slider::slider(s, &t, format!("slider_{ROW}"), "Value", s.value, (0.0, 1.0), 0, true, |s: &mut St, v| s.value = v, |_: &mut St| {}).w(160.0))
    }

    /// Each control keyed at run time is keyed so in the tree, takes its click, and `Ix` tracks
    /// its focus by that key.
    #[test]
    fn simple_controls_take_keys_built_at_run_time() {
        let st = St { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), clicks: vec![0; KINDS.len()], value: 0.0 };
        let mut rt = fonts::runtime(st, view, (240.0, 420.0), Env::new(false, 2.0));
        for _ in 0..5 { rt.frame(1.0 / 60.0); }
        let mut t = 0.1;
        let keys: Vec<String> = KINDS.iter().map(|k| format!("{k}_{ROW}")).chain([format!("slider_{ROW}")]).collect();
        for key in &keys {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is keyed in the tree"));
            rt.pointer_move(x, y);
            rt.frame(t);
            if !key.starts_with("slider") { assert_eq!(rt.state.ix.hovered.as_deref(), Some(key.as_str()), "{key} is hovered") }
            rt.pointer_down(x, y);
            rt.frame(t + 0.05);
            rt.pointer_up(x, y);
            for i in 0..3 { rt.frame(t + 0.1 + f64::from(i) / 60.0); }
            t += 0.5;
        }
        assert_eq!(rt.state.clicks, vec![1; KINDS.len()], "each control takes its click");
        assert_eq!(rt.state.ix.focused.as_deref(), Some(format!("slider_{ROW}").as_str()), "the slider takes the focus by its key");
        assert!(rt.state.ix.state(&format!("slider_{ROW}"), true).focused);
    }
}
