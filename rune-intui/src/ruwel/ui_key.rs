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
