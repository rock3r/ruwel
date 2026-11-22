//! SearchTextField (Jewel's `SearchTextField.kt`, styled by `theme.search_text_field` over
//! `theme.text_field`): a text field for a search, with the search icon before the text and a clear
//! button after it while it holds text (#537).
//!
//! As in Jewel 0.43:
//! - The field is undecorated by default: no background, border or focus outline, and the text and
//!   the icons sit at its edges. [`SearchTextField::decorated`] draws the text field's box, padded
//!   with the search style's content padding.
//! - The search icon, padded by the search style's content padding, comes `space_between_icons`
//!   before the text. With a search history it is the history icon instead, a button that asks the
//!   app to show the history ([`SearchTextField::on_show_history`]), as Alt+Down does.
//! - The clear button, `space_between_icons` after the text, shows while the field holds text and
//!   empties it. It stays enabled in a disabled field, as Jewel's does.
//! - Escape doesn't clear the field: in Jewel it only closes the history popup.
//! - The error style draws the text and the caret in the search style's error colour.
//!
//! The history popup needs native popups (#389), so Ruwel has only its hook: the app keeps the
//! history and decides what showing it means.
use super::content::Label;
use super::icon_button::IconButton;
use super::icons::{IconHints, Icons};
use super::text_field::TextField;
use super::{HasIx, Theme};
use rune::{El, Key, KeyEvent, TextEdit, Tx, row};
use std::rc::Rc;

/// A search field's keys: the field's, its clear button's and its history button's. Ruwel's own
/// keys must be unique in a frame, so derive the buttons' keys from the field's, as
/// `ruwel::derived_keys` names them: `"<field>.clear"` and `"<field>.search_history"` (#494).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchKeys {
    pub field: &'static str,
    pub clear: &'static str,
    pub history: &'static str,
}

/// A theme's icon key as the icon button takes it.
fn icon_key(k: &super::theme::IconKey) -> super::icons::IconKey { super::icons::IconKey::intellij(k.path, k.new_ui_path) }

/// `withSearchInputStyle`'s text and caret colour: the error colour, or the search style's
/// foreground, which Int UI leaves unspecified, so the text field's own colours stay.
pub(crate) fn foreground(t: &Theme, error: bool) -> Option<rune::Color> {
    let c = &t.search_text_field.colors;
    if error { Some(c.error) } else { c.foreground }
}

/// The search field's leading slot around `icon`, the search icon or the history button: the
/// search style's content padding, and its space between the icon and the text.
pub(crate) fn leading(t: &Theme, icon: El) -> El {
    let m = &t.search_text_field.metrics;
    let p = &m.content_padding;
    row().pl(p.start).pr(p.end).pt(p.top).pb(p.bottom).child(row().pr(m.space_between_icons).child(icon))
}

type ShowHistory<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut TextEdit>;

/// Jewel's `SearchTextField`, built step by step: its keys, the text it edits ([`Self::on_edit`]),
/// and its options. Draw it with [`Self::view`].
pub struct SearchTextField<S> {
    keys: SearchKeys,
    placeholder: Label,
    enabled: bool,
    error: bool,
    decorated: bool,
    allow_clear: bool,
    has_history: bool,
    access: Option<Access<S>>,
    show_history: Option<ShowHistory<S>>,
}

impl<S: HasIx + 'static> SearchTextField<S> {
    /// An enabled, undecorated search field keyed `keys`, with Jewel's "Search" placeholder, a
    /// clear button and no history.
    pub fn new(keys: SearchKeys) -> Self {
        SearchTextField { keys, placeholder: "Search".into(), enabled: true, error: false, decorated: false, allow_clear: true,
                          has_history: false, access: None, show_history: None }
    }
    /// The text shown while the field is empty, "Search" by default.
    pub fn placeholder(mut self, placeholder: impl Into<Label>) -> Self { self.placeholder = placeholder.into(); self }
    /// Jewel's `enabled`.
    pub fn enabled(mut self, enabled: bool) -> Self { self.enabled = enabled; self }
    /// Jewel's `error`: the text and the caret in the search style's error colour, as when nothing
    /// matches.
    pub fn error(mut self, error: bool) -> Self { self.error = error; self }
    /// Jewel's `undecorated = false`: the text field's box, border and focus outline, padded with
    /// the search style's content padding.
    pub fn decorated(mut self, decorated: bool) -> Self { self.decorated = decorated; self }
    /// Jewel's `allowClear`: whether the clear button shows while the field holds text.
    pub fn allow_clear(mut self, allow: bool) -> Self { self.allow_clear = allow; self }
    /// Whether the app has a search history to show: the search icon becomes the history button,
    /// as Jewel's does with a non-empty `history`.
    pub fn history(mut self, has_history: bool) -> Self { self.has_history = has_history; self }
    /// Binds the field to its `TextEdit` in the state, as [`TextField::on_edit`] does.
    pub fn on_edit(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self { self.access = Some(Rc::new(f)); self }
    /// The hook for the history popup, which Ruwel doesn't draw yet (#389): called when the history
    /// button is clicked, and on Alt+Down in a field with a history, as Jewel opens its popup.
    pub fn on_show_history(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.show_history = Some(Rc::new(f)); self }

    /// The field, drawn from `edit`, the `TextEdit` that [`Self::on_edit`] returns.
    #[track_caller]
    pub fn view(self, s: &S, t: &Theme, icons: &Icons, scale: f32, edit: &TextEdit) -> El {
        let SearchTextField { keys, placeholder, enabled, error, decorated, allow_clear, has_history, access, show_history } = self;
        let (st, tf) = (&t.search_text_field, &t.text_field);
        let (sm, gap) = (&st.metrics, st.metrics.space_between_icons);
        let foreground = foreground(t, error);
        // The search icon, or the history button, padded by the content padding, then the gap.
        let p = &sm.content_padding;
        let icon = if has_history {
            let show = show_history.clone();
            IconButton::new(keys.history, "Search History").icon(icon_key(&st.icons.search_history_icon)).style(&tf.icon_button_style)
                .on_click_tx(move |s: &mut S, tx| if let Some(f) = &show { f(s, tx) }).view(s, t, icons, scale)
        } else {
            icons.icon_themed(st.icons.search_icon.new_ui_path, &IconHints::int_ui(t.is_dark), 16.0, scale).a11y_hidden()
        };
        let leading = leading(t, icon).center_y();
        let mut f = TextField::new(keys.field).placeholder(placeholder.into_owned()).enabled(enabled)
            .undecorated(!decorated).foreground(foreground).content_padding(sm.content_padding.clone()).leading(leading);
        if allow_clear && !edit.text.is_empty() {
            let clear = access.clone();
            let button = IconButton::new(keys.clear, "Clear").icon(icon_key(&st.icons.clear_icon)).style(&tf.icon_button_style)
                .on_click(move |s: &mut S| if let Some(a) = &clear { let e = a(s); e.replace_text(""); e.set_caret(0) }).view(s, t, icons, scale);
            f = f.trailing(row().pl(gap).center_y().child(button));
        }
        if let Some(a) = access { f = f.on_edit(move |s: &mut S| a(s)) }
        // The history button takes the focus after the text, as in Jewel: the leading slot is its
        // padding, the button and the gap.
        if has_history {
            let im = &tf.icon_button_style.metrics;
            let button = (16.0 + im.padding.start + im.padding.end).max(im.min_size.width);
            f = f.leading_focus_after_text(p.start + button + gap + p.end);
        }
        let show = show_history.filter(|_| has_history);
        f = f.on_key_preview(move |s: &mut S, k: &KeyEvent, tx| {
            let plain = !(k.mods.alt || k.mods.cmd || k.mods.ctrl || k.mods.shift);
            match &k.key {
                // Escape keeps the text and the focus: Jewel's field leaves it to the history popup,
                // and Compose's text field doesn't give up the focus on it, where Rune's input would.
                Key::Escape if plain => true,
                // Alt+Down asks for the history, as it opens Jewel's popup.
                Key::Down if k.mods.alt && !(k.mods.cmd || k.mods.ctrl || k.mods.shift) => match &show {
                    Some(show) => { show(s, tx); true }
                    None => false,
                },
                _ => false,
            }
        });
        // Jewel's search field is at least the text field's minimum height, decorated or not.
        f.view(t, edit).min_h(tf.metrics.min_size.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, Mods, Runtime, col};
    use std::sync::Arc;

    struct St { ix: Ix, icons: Icons, edit: TextEdit, history_asks: u32 }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const KEYS: SearchKeys = SearchKeys { field: "q", clear: "q.clear", history: "q.search_history" };

    fn view(s: &St, _: &mut Cx<St>) -> El {
        let t = Theme::light();
        col().padding(8.0).child(SearchTextField::new(KEYS).history(true).on_edit(|s: &mut St| &mut s.edit)
            .on_show_history(|s: &mut St, _| s.history_asks += 1).view(s, &t, &s.icons, 2.0, &s.edit).w(200.0))
    }
    fn runtime(text: &str) -> Runtime<St> {
        let st = St { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edit: TextEdit::new(text), history_asks: 0 };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 60.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn settle(rt: &mut Runtime<St>) { for _ in 0..5 { rt.frame(1.0 / 60.0); } }
    fn click(rt: &mut Runtime<St>, k: &str) {
        let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no {k}"));
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        settle(rt);
    }
    fn press(rt: &mut Runtime<St>, key: Key, mods: Mods) {
        rt.key(KeyEvent { key: key.clone(), mods }); rt.key_up(KeyEvent { key, mods });
        settle(rt);
    }
    fn focused(rt: &Runtime<St>) -> Option<String> {
        let els = rt.elements();
        let f = els.iter().find(|e| e.focused)?;
        els.iter().filter(|e| e.key.is_some() && (e.path == f.path || f.path.starts_with(&format!("{}/", e.path))))
            .max_by_key(|e| e.path.len()).and_then(|e| e.key.clone())
    }
    fn has(rt: &Runtime<St>, k: &str) -> bool { rt.elements().iter().any(|e| e.key.as_deref() == Some(k)) }

    /// The clear button shows while the field holds text and empties it, and Escape keeps the text
    /// and the focus, as in Jewel (#537).
    #[test]
    fn the_clear_button_empties_the_field_and_escape_keeps_it() {
        let mut rt = runtime("Query");
        click(&mut rt, "q");
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!((rt.state.edit.text.as_str(), focused(&rt).as_deref()), ("Query", Some("q")), "Escape keeps the text and the focus");
        assert!(has(&rt, "q.clear"));
        click(&mut rt, "q.clear");
        assert_eq!(rt.state.edit.text, "");
        assert!(!has(&rt, "q.clear"), "the clear button hides with the text");
    }

    /// The history button and Alt+Down ask the app to show the history; Ruwel draws no popup yet.
    #[test]
    fn the_history_button_and_alt_down_ask_for_the_history() {
        let mut rt = runtime("");
        click(&mut rt, "q.search_history");
        click(&mut rt, "q");
        press(&mut rt, Key::Down, Mods { alt: true, ..Mods::default() });
        press(&mut rt, Key::Down, Mods::default());
        assert_eq!(rt.state.history_asks, 2, "the click and Alt+Down, not a plain Down");
    }

    /// Tab reaches the field's text before its history button and then its clear button, as Compose
    /// focuses a text field before the content of its decoration box.
    #[test]
    fn tab_reaches_the_text_before_the_buttons() {
        let mut rt = runtime("Query");
        click(&mut rt, "q");
        let mut seen = vec![focused(&rt)];
        for _ in 0..2 { press(&mut rt, Key::Tab, Mods::default()); seen.push(focused(&rt)); }
        assert_eq!(seen, [Some("q".into()), Some("q.search_history".into()), Some("q.clear".into())]);
    }
}
