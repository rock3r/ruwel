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
//! - Escape doesn't clear the field. The field takes it only while the history popup is open, to
//!   close it ([`SearchTextField::history_open`], [`SearchTextField::on_hide_history`]), as Jewel's
//!   does (`SearchTextField.kt:255`). Otherwise it goes on: inside a Ruwel popup, such as a palette,
//!   to the popup, which closes. Outside a popup the field keeps it, with its text and its focus, as
//!   Compose's text field does, where Rune's input would give up the focus (#559).
//! - [`SearchTextField::on_fallback_key`] sees each key after the field's own search keys and before
//!   the editor, as Jewel's `fallbackKeyEventHandler` (`:136`), so an app can steer a list of results
//!   with Up, Down and Enter.
//! - The error style draws the text and the caret in the search style's error colour.
//!
//! The history popup needs native popups (#389), so Ruwel has only its hook: the app keeps the
//! history and decides what showing it means.
use super::content::Label;
use super::icon_button::IconButton;
use super::icons::{IconHints, Icons};
use super::text_field::{Change, TextField};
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

type Hook<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
type KeyHook<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;
type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut TextEdit>;

/// Jewel's `SearchTextField`, built step by step: its keys, the text it edits ([`Self::on_edit`]),
/// and its options. Draw it with [`Self::view`].
pub struct SearchTextField<S> {
    keys: SearchKeys,
    placeholder: Option<Label>,
    label: Option<String>,
    active_descendant: Option<String>,
    enabled: bool,
    error: bool,
    decorated: bool,
    allow_clear: bool,
    has_history: bool,
    history_open: bool,
    access: Option<Access<S>>,
    change: Option<Change<S>>,
    show_history: Option<Hook<S>>,
    hide_history: Option<Hook<S>>,
    fallback_key: Option<KeyHook<S>>,
    clear: Option<Hook<S>>,
}

impl<S: HasIx + 'static> SearchTextField<S> {
    /// An enabled, undecorated search field keyed `keys`, with Jewel's "Search" placeholder, a
    /// clear button and no history.
    pub fn new(keys: SearchKeys) -> Self {
        SearchTextField { keys, placeholder: None, label: None, active_descendant: None, enabled: true, error: false, decorated: false, allow_clear: true,
                          has_history: false, history_open: false, access: None, change: None, show_history: None, hide_history: None,
                          fallback_key: None, clear: None }
    }
    /// The text shown while the field is empty, [`Texts::search_placeholder`](super::theme::Texts::search_placeholder) by default.
    pub fn placeholder(mut self, placeholder: impl Into<Label>) -> Self { self.placeholder = Some(placeholder.into()); self }
    /// As [`TextField::label`].
    pub fn label(mut self, label: impl Into<String>) -> Self { self.label = Some(label.into()); self }
    /// As [`TextField::active_descendant`].
    pub fn active_descendant(mut self, key: impl Into<String>) -> Self { self.active_descendant = Some(key.into()); self }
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
    /// Whether the app's history popup is open, Jewel's `isSearchHistoryVisible`. While it is, the
    /// field takes Escape and calls [`Self::on_hide_history`], and Alt+Down doesn't ask for the
    /// history again. Without it, Escape goes on (see the module's documentation).
    pub fn history_open(mut self, open: bool) -> Self { self.history_open = open; self }
    /// Called on Escape while the history popup is open ([`Self::history_open`]), as Escape closes
    /// Jewel's popup.
    pub fn on_hide_history(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.hide_history = Some(Rc::new(f)); self }
    /// Jewel's `fallbackKeyEventHandler`: sees each key the field's own search keys (Alt+Down, and
    /// Escape while the history is open) leave, before the field's editor does; returns true to
    /// take the key. Use it to steer a list of results with Up, Down and Enter while the field keeps
    /// the focus, or to close a palette on Escape.
    pub fn on_fallback_key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self {
        self.fallback_key = Some(Rc::new(f));
        self
    }
    /// Called after each edit that changes the text, as [`TextField::on_change`], and also when the
    /// clear button empties the field, before [`Self::on_clear`].
    pub fn on_change(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self { self.change = Some(Rc::new(f)); self }
    /// Called after the clear button empties the field, for example to show every result again.
    /// Jewel has no such parameter: a Compose app observes the field's state instead.
    pub fn on_clear(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.clear = Some(Rc::new(f)); self }

    /// The field, drawn from `edit`, the `TextEdit` that [`Self::on_edit`] returns.
    #[track_caller]
    pub fn view(self, s: &S, t: &Theme, icons: &Icons, scale: f32, edit: &TextEdit) -> El {
        let SearchTextField { keys, placeholder, label, active_descendant, enabled, error, decorated, allow_clear, has_history, history_open, access, change, show_history,
                              hide_history, fallback_key, clear } = self;
        let (st, tf) = (&t.search_text_field, &t.text_field);
        let (sm, gap) = (&st.metrics, st.metrics.space_between_icons);
        let foreground = foreground(t, error);
        // The search icon, or the history button, padded by the content padding, then the gap.
        let p = &sm.content_padding;
        let icon = if has_history {
            let show = show_history.clone();
            IconButton::new(keys.history, t.texts.search_history.clone()).icon(icon_key(&st.icons.search_history_icon)).style(&tf.icon_button_style)
                .on_click_tx(move |s: &mut S, tx| if let Some(f) = &show { f(s, tx) }).view(s, t, icons, scale)
        } else {
            icons.icon_themed(st.icons.search_icon.new_ui_path, &IconHints::int_ui(t.is_dark), 16.0, scale).a11y_hidden()
        };
        let leading = leading(t, icon).center_y();
        let mut f = TextField::new(keys.field).placeholder(placeholder.unwrap_or_else(|| t.texts.search_placeholder.clone()).into_owned()).enabled(enabled)
            .undecorated(!decorated).foreground(foreground).content_padding(sm.content_padding.clone()).leading(leading);
        if let Some(label) = label { f = f.label(label) }
        if let Some(key) = active_descendant { f = f.active_descendant(key) }
        if allow_clear && !edit.text.is_empty() {
            let (edit_access, on_change, on_clear) = (access.clone(), change.clone(), clear);
            let button = IconButton::new(keys.clear, t.texts.search_clear.clone()).icon(icon_key(&st.icons.clear_icon)).style(&tf.icon_button_style)
                .on_click_tx(move |s: &mut S, tx| {
                    if let Some(a) = &edit_access {
                        let e = a(s);
                        e.replace_text("");
                        e.set_caret(0);
                        if let Some(f) = &on_change { f(s, "", tx) }
                    }
                    if let Some(f) = &on_clear { f(s, tx) }
                }).view(s, t, icons, scale);
            f = f.trailing(row().pl(gap).center_y().child(button));
        }
        if let Some(a) = access { f = f.on_edit(move |s: &mut S| a(s)) }
        if let Some(c) = change { f = f.on_change(move |s: &mut S, text, tx| c(s, text, tx)) }
        // The history button takes the focus after the text, as in Jewel: the leading slot is its
        // padding, the button and the gap.
        if has_history {
            let im = &tf.icon_button_style.metrics;
            let button = (16.0 + im.padding.start + im.padding.end).max(im.min_size.width);
            f = f.leading_focus_after_text(p.start + button + gap + p.end);
        }
        let show = show_history.filter(|_| has_history);
        // Inside a Ruwel popup, an Escape the field leaves goes on to the popup, as an Escape that
        // Compose's text field leaves reaches the popup's back handler.
        let in_popup = super::interaction::current_popup_scope().is_some();
        f = f.on_key_preview(move |s: &mut S, k: &KeyEvent, tx| {
            // Jewel's `processKeyEventInternal` first, then its `fallbackKeyEventHandler`.
            match &k.key {
                // Alt+Down asks for the history while it is hidden, as it opens Jewel's popup.
                Key::Down if !history_open && k.mods.alt && !(k.mods.cmd || k.mods.ctrl || k.mods.shift) => {
                    if let Some(show) = &show { show(s, tx); return true }
                }
                // Escape closes the history popup (`SearchTextField.kt:255`).
                Key::Escape if history_open => {
                    if let Some(hide) = &hide_history { hide(s, tx) }
                    return true;
                }
                _ => {}
            }
            if fallback_key.as_ref().is_some_and(|f| f(s, k, tx)) { return true }
            // Outside a popup, nothing in Ruwel takes the Escape after the field, and Rune's input
            // would give up the focus on it, which Compose's text field doesn't: keep it.
            k.key == Key::Escape && !in_popup && !(k.mods.alt || k.mods.cmd || k.mods.ctrl || k.mods.shift)
        });
        // Jewel's search field is at least the text field's minimum height, decorated or not.
        f.view(s, t, edit).min_h(tf.metrics.min_size.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, Mods, Runtime, col};
    use std::sync::Arc;

    #[derive(Default)]
    struct Log { hides: u32, clears: u32, changes: Vec<String>, fallback: Vec<String>, popup_open: bool, dismissed: u32 }
    struct St { ix: Ix, icons: Icons, edit: TextEdit, history_asks: u32, history_open: bool, in_popup: bool, log: Log }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const KEYS: SearchKeys = SearchKeys { field: "q", clear: "q.clear", history: "q.search_history" };

    /// The field, with a history, its hooks logging what they see. The fallback handler takes the
    /// plain Up, Down and Enter, as an app that steers a list of results does.
    fn field(s: &St) -> El {
        let t = Theme::light();
        SearchTextField::new(KEYS).history(true).history_open(s.history_open).on_edit(|s: &mut St| &mut s.edit)
            .on_show_history(|s: &mut St, _| { s.history_asks += 1; s.history_open = true })
            .on_hide_history(|s: &mut St, _| { s.log.hides += 1; s.history_open = false })
            .on_clear(|s: &mut St, _| s.log.clears += 1)
            .on_change(|s: &mut St, text, _| s.log.changes.push(text.into()))
            .on_fallback_key(|s: &mut St, k, _| {
                s.log.fallback.push(format!("{:?}", k.key));
                k.mods == Mods::default() && matches!(k.key, Key::Up | Key::Down | Key::Enter)
            })
            .view(s, &t, &s.icons, 2.0, &s.edit).w(200.0)
    }
    /// The field alone, or inside an open focusable popup that closes on a dismissal.
    fn view(s: &St, cx: &mut Cx<St>) -> El {
        use crate::ruwel::in_window_popup::in_window_popup_layer;
        use crate::ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, closed};
        if !s.in_popup { return col().padding(8.0).child(field(s)) }
        let root = col().w_full().h_full().child(rune::el().key("anchor").size(10.0, 10.0));
        if !s.log.popup_open { return root }
        let handlers = PopupHandlers::dismiss(|s: &mut St, tx| { s.log.popup_open = false; s.log.dismissed += 1; closed(s, tx) });
        root.child(in_window_popup_layer(cx, "palette", PopupProperties::FOCUSABLE, handlers,
            PopupPlacement::Anchored { anchor: "anchor".into(), side: rune::Side::Bottom, align: rune::Align::Start, gap: 0.0 },
            || col().padding(8.0).child(field(s))))
    }
    fn runtime(text: &str) -> Runtime<St> { runtime_in(text, false) }
    fn runtime_in(text: &str, in_popup: bool) -> Runtime<St> {
        let mut st = St { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edit: TextEdit::new(text), history_asks: 0,
                          history_open: false, in_popup, log: Log::default() };
        if in_popup { st.log.popup_open = true; crate::ruwel::in_window_popup::opened(&mut st, "palette") }
        let mut rt = crate::ruwel::fonts::runtime(st, view, (240.0, 120.0), Env::new(false, 2.0));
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

    /// The clear button calls `on_clear` after it empties the field (#559).
    #[test]
    fn the_clear_button_calls_on_clear() {
        let mut rt = runtime("Query");
        click(&mut rt, "q.clear");
        assert_eq!((rt.state.edit.text.as_str(), rt.state.log.clears), ("", 1));
    }

    /// `on_change` sees the user's edits and the clear button (#444).
    #[test]
    fn on_change_sees_edits_and_the_clear_button() {
        let mut rt = runtime("Query");
        click(&mut rt, "q");
        press(&mut rt, Key::End, Mods::default());
        press(&mut rt, Key::Backspace, Mods::default());
        click(&mut rt, "q.clear");
        assert_eq!(rt.state.log.changes, ["Quer", ""]);
    }

    /// Without `on_edit` the clear button empties nothing, so `on_change` hears nothing (#444).
    #[test]
    fn on_change_stays_quiet_when_the_field_cannot_be_edited() {
        fn fixed(s: &St, _: &mut Cx<St>) -> El {
            let t = Theme::light();
            col().padding(8.0).child(SearchTextField::new(KEYS).on_change(|s: &mut St, text, _| s.log.changes.push(text.into()))
                .view(s, &t, &s.icons, 2.0, &s.edit).w(200.0))
        }
        let st = St { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edit: TextEdit::new("Query"), history_asks: 0,
                      history_open: false, in_popup: false, log: Log::default() };
        let mut rt = crate::ruwel::fonts::runtime(st, fixed, (240.0, 120.0), Env::new(false, 2.0));
        settle(&mut rt);
        click(&mut rt, "q.clear");
        assert_eq!((rt.state.edit.text.as_str(), rt.state.log.changes.len()), ("Query", 0));
    }

    /// While the history popup is open, Escape is the field's: it calls `on_hide_history` and keeps
    /// the text and the focus, as Jewel's `SearchTextField.kt:255`. Alt+Down doesn't ask for the
    /// history again while it is open (#559).
    #[test]
    fn escape_hides_an_open_history() {
        let mut rt = runtime("Query");
        click(&mut rt, "q");
        press(&mut rt, Key::Down, Mods { alt: true, ..Mods::default() });
        assert!(rt.state.history_open);
        press(&mut rt, Key::Down, Mods { alt: true, ..Mods::default() });
        assert_eq!(rt.state.history_asks, 1, "Alt+Down doesn't ask again while the history is open");
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!((rt.state.log.hides, rt.state.history_open), (1, false));
        assert_eq!((rt.state.edit.text.as_str(), focused(&rt).as_deref()), ("Query", Some("q")));
        assert!(!rt.state.log.fallback.contains(&"Escape".to_string()), "the open history's Escape doesn't reach the fallback handler");
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!(rt.state.log.hides, 1, "with the history hidden, Escape doesn't hide it again");
    }

    /// Inside a popup, such as a palette, an Escape the field leaves goes on to the popup, which
    /// closes, as in Jewel, where the field takes Escape only while its history shows (#559).
    #[test]
    fn escape_in_a_popup_reaches_the_popup() {
        let mut rt = runtime_in("Query", true);
        click(&mut rt, "q");
        assert_eq!(focused(&rt).as_deref(), Some("q"));
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!((rt.state.log.popup_open, rt.state.log.dismissed), (false, 1), "the popup closes on Escape");
        assert_eq!(rt.state.log.fallback, ["Escape"], "the fallback handler sees the Escape first");
        assert_eq!(rt.state.edit.text, "Query");
    }

    /// With the history open in a popup, Escape hides the history and the popup stays (#559).
    #[test]
    fn escape_in_a_popup_hides_the_history_first() {
        let mut rt = runtime_in("Query", true);
        click(&mut rt, "q");
        press(&mut rt, Key::Down, Mods { alt: true, ..Mods::default() });
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!((rt.state.log.hides, rt.state.log.popup_open), (1, true));
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!((rt.state.log.hides, rt.state.log.popup_open), (1, false));
    }

    /// The fallback handler sees the keys the field's search keys leave before the field's editor
    /// does, as Jewel's `fallbackKeyEventHandler`: Up, Down and Enter that it takes don't move the
    /// caret, and keys it leaves still edit the field (#559).
    #[test]
    fn the_fallback_handler_sees_keys_before_the_editor() {
        let mut rt = runtime("Query");
        click(&mut rt, "q");
        press(&mut rt, Key::End, Mods::default());
        press(&mut rt, Key::Up, Mods::default());
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!(rt.state.edit.focus, 5, "the fallback handler took Up, which would move the caret to the start");
        press(&mut rt, Key::Backspace, Mods::default());
        press(&mut rt, Key::Down, Mods { alt: true, ..Mods::default() });
        assert_eq!(rt.state.edit.text, "Quer", "a key the fallback handler leaves still edits the field");
        assert_eq!(rt.state.log.fallback, ["End", "Up", "Enter", "Backspace"], "Alt+Down is the field's own key and goes no further");
        assert_eq!(rt.state.history_asks, 1);
    }

    /// `SearchTextField` and `SearchKeys` come from the crate root, as `TextField` does (#559).
    #[test]
    fn the_search_field_is_at_the_crate_root() {
        let keys: crate::SearchKeys = KEYS;
        let _: crate::SearchTextField<St> = crate::SearchTextField::new(keys);
    }

    /// The history button and Alt+Down ask the app to show the history; Ruwel draws no popup yet.
    #[test]
    fn the_history_button_and_alt_down_ask_for_the_history() {
        let mut rt = runtime("");
        click(&mut rt, "q.search_history");
        // The app's history closes again before the next ask.
        rt.update(|s, _| s.history_open = false);
        settle(&mut rt);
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

    /// A disabled field takes no focus, but its clear button does, as in Jewel (the oracle's
    /// `search_text_fields` fixture, scenario `focus`): Tab skips the text and reaches the button.
    #[test]
    fn a_disabled_fields_clear_button_takes_the_focus() {
        fn disabled(s: &St, _: &mut Cx<St>) -> El {
            let t = Theme::light();
            col().padding(8.0).child(SearchTextField::new(KEYS).enabled(false).on_edit(|s: &mut St| &mut s.edit)
                .view(s, &t, &s.icons, 2.0, &s.edit).w(200.0))
        }
        let st = St { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edit: TextEdit::new("Query"), history_asks: 0,
                      history_open: false, in_popup: false, log: Log::default() };
        let mut rt = crate::ruwel::fonts::runtime(st, disabled, (240.0, 120.0), Env::new(false, 2.0));
        settle(&mut rt);
        press(&mut rt, Key::Tab, Mods::default());
        assert_eq!(focused(&rt).as_deref(), Some("q.clear"));
    }

    /// The buttons in the field have their own names, and the name of the text has none of them.
    #[test]
    fn the_name_of_the_text_leaves_the_buttons_out() {
        fn with_buttons(s: &St, _: &mut Cx<St>) -> El {
            let t = Theme::light();
            col().padding(8.0).child(SearchTextField::new(KEYS).placeholder("Find a file").history(true).on_edit(|s: &mut St| &mut s.edit)
                .on_show_history(|s: &mut St, _| s.history_asks += 1).view(s, &t, &s.icons, 2.0, &s.edit).w(200.0))
        }
        fn names(node: &serde_json::Value, found: &mut Vec<(String, String)>) {
            let says = |k: &str| node[k].as_str().unwrap_or_default().to_owned();
            if !says("name").is_empty() { found.push((says("role"), says("name"))) }
            node["children"].as_array().into_iter().flatten().for_each(|c| names(c, found));
        }
        let st = St { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edit: TextEdit::new("Query"), history_asks: 0,
                      history_open: false, in_popup: false, log: Log::default() };
        let mut rt = crate::ruwel::fonts::runtime(st, with_buttons, (240.0, 120.0), Env::new(false, 2.0));
        settle(&mut rt);
        let mut found = Vec::new();
        names(&rt.accessibility_value(), &mut found);
        assert_eq!(found.iter().filter(|(role, _)| role == "text-input").map(|(_, name)| name.as_str()).collect::<Vec<_>>(), ["Find a file"], "{found:?}");
        assert_eq!(found.iter().filter(|(role, _)| role == "button").count(), 2, "{found:?}");
    }

    /// A disabled field's clear button reads as enabled in the accessibility tree and takes the
    /// accessibility press, as in Jewel, where only the field's own semantics are disabled (the
    /// `search_text_fields` fixture's `search_disabled` scene, #669).
    #[test]
    fn a_disabled_fields_clear_button_is_enabled_in_the_accessibility_tree() {
        fn disabled(s: &St, _: &mut Cx<St>) -> El {
            let t = Theme::light();
            col().padding(8.0).child(SearchTextField::new(KEYS).enabled(false).on_edit(|s: &mut St| &mut s.edit)
                .on_clear(|s: &mut St, _| s.log.clears += 1).view(s, &t, &s.icons, 2.0, &s.edit).w(200.0))
        }
        fn states(node: &serde_json::Value, key: &str) -> Option<Vec<String>> {
            if node["key"] == key {
                return Some(node["states"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect());
            }
            node["children"].as_array().into_iter().flatten().find_map(|c| states(c, key))
        }
        let st = St { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), edit: TextEdit::new("Query"), history_asks: 0,
                      history_open: false, in_popup: false, log: Log::default() };
        let mut rt = crate::ruwel::fonts::runtime(st, disabled, (240.0, 120.0), Env::new(false, 2.0));
        settle(&mut rt);
        let tree = rt.accessibility_value();
        let field = states(&tree, "q").expect("the field is in the tree");
        assert!(field.iter().any(|s| s == "disabled"), "the field reads as disabled: {field:?}");
        let clear = states(&tree, "q.clear").expect("the clear button is in the tree");
        assert!(!clear.iter().any(|s| s == "disabled"), "the clear button reads as enabled: {clear:?}");
        // Assistive technology's press reaches the button and empties the field.
        assert!(rt.accessibility_action("q.clear", rune::rune_a11y::Action::Click, None), "the clear button takes the accessibility press");
        settle(&mut rt);
        assert_eq!((rt.state.edit.text.as_str(), rt.state.log.clears), ("", 1));
    }
}
