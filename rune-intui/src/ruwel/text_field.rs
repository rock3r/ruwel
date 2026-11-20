//! TextField (Jewel's `TextField.kt`, styled by `theme.text_field`): a bordered field with a focus
//! outline over the focused border, or a validation [`Outline`] in place of both.
//!
//! [`TextField`] is the builder with every option: an owned key and placeholder, a closure for the
//! edit binding, read-only, and Jewel's validation outlines. [`text_field`] and
//! [`text_field_with_menu`] are the older forms, kept as thin wrappers.
use std::rc::Rc;

use super::text_context_menu::{HasTextMenu, TextMenuKeys, text_menu_area};
use super::{ComponentState, HasIx, Theme};
use rune::{Color, Cx, El, KeyEvent, TextEdit, Tx, el, row, text, text_input};

/// Jewel's `Outline`: the validation outline of a field. `Error` takes the place of the field's
/// border and focus outline, in red; `Warning` does the same in yellow. Both are brighter while the
/// field has the focus (`OutlineColors.focusedError` and `focusedWarning`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Outline {
    #[default]
    None,
    Warning,
    Error,
}

impl Outline {
    /// Jewel's `Outline.of`: `Error` when `error`, else `Warning` when `warning`, else `None`.
    pub fn of(warning: bool, error: bool) -> Outline {
        if error { Outline::Error } else if warning { Outline::Warning } else { Outline::None }
    }
}

/// The edit binding of a field: the state's `TextEdit` for the field. It may capture, for example a
/// row index.
type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut TextEdit>;
/// A submit hook: Return in the field.
type Submit<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
/// A key preview hook: sees each key of the focused field before the editor, and takes it by
/// returning true.
type KeyPreview<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;

/// A text field with Jewel's options. Build it, then draw it with [`TextField::view`]:
///
/// ```ignore
/// TextField::new(format!("name_{row}"))
///     .placeholder("Name")
///     .outline(if invalid { Outline::Error } else { Outline::None })
///     .on_edit(move |s: &mut App| &mut s.rows[row].name)
///     .view(t, &s.rows[row].name)
/// ```
///
/// A field without [`TextField::on_edit`] shows its text but nobody can change it, as with
/// [`TextField::read_only`].
pub struct TextField<S> {
    key: String,
    placeholder: String,
    enabled: bool,
    read_only: bool,
    outline: Outline,
    access: Option<Access<S>>,
    submit: Option<Submit<S>>,
    key_preview: Option<KeyPreview<S>>,
}

impl<S: HasIx + 'static> TextField<S> {
    /// A field with the key `key`, enabled, editable once it has [`TextField::on_edit`], with no
    /// placeholder and no outline.
    pub fn new(key: impl Into<String>) -> Self {
        TextField { key: key.into(), placeholder: String::new(), enabled: true, read_only: false, outline: Outline::None, access: None, submit: None, key_preview: None }
    }
    /// The text shown, in Jewel's placeholder colour, while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self { self.placeholder = placeholder.into(); self }
    /// Jewel's `enabled`: a disabled field takes no focus and no input, in the disabled colours.
    pub fn enabled(mut self, enabled: bool) -> Self { self.enabled = enabled; self }
    /// Jewel's `readOnly`: the field takes the focus and its text can be selected and copied, but
    /// not changed. It keeps the normal colours and shows no caret.
    pub fn read_only(mut self, read_only: bool) -> Self { self.read_only = read_only; self }
    /// Jewel's `outline`: a validation outline in place of the border and the focus outline.
    pub fn outline(mut self, outline: Outline) -> Self { self.outline = outline; self }
    /// Binds the field to its `TextEdit` in the state. `f` may capture, as Rune's `on_edit` does.
    pub fn on_edit(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.access = Some(Rc::new(f));
        self
    }
    /// Jewel's `onKeyboardAction`: called when Return is pressed in the focused field. Without it,
    /// Return presses the window's default button, as Rune's fields do.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.submit = Some(Rc::new(f)); self }
    /// Sees each key of the focused field before the field's editor, the window's `on_key` and a
    /// modal dialog's keys do; returns true to take the key. Use it for keys a form needs inside a
    /// dialog, for example Escape to clear the field or Down to move to a list of suggestions.
    pub fn on_key_preview(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self {
        self.key_preview = Some(Rc::new(f));
        self
    }
    /// The field, drawn from `edit`, the same `TextEdit` that [`TextField::on_edit`] returns.
    #[track_caller]
    pub fn view(self, t: &Theme, edit: &TextEdit) -> El { field(t, self, edit, None) }
}

#[track_caller]
pub fn text_field<S: HasIx>(t: &Theme, key: &'static str, edit: &TextEdit, placeholder: &'static str,
                              enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> El {
    field(t, legacy(key, placeholder, enabled, access), edit, None)
}

/// [`text_field`] with Jewel's text context menu (`ruwel::text_context_menu`): a right press opens
/// it, and Rune's own field menu stays shut. The app attaches `text_context_menu` at the window
/// root.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn text_field_with_menu<S: HasTextMenu>(cx: &Cx<S>, s: &S, t: &Theme, keys: TextMenuKeys, edit: &TextEdit, placeholder: &'static str,
                                             enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> El {
    // While the field's own menu is open, the menu has the focus (hover and the arrows focus its
    // items), but the field keeps its selection for Cut and Copy, as Compose's does.
    let field_key = keys.field;
    let menu_open: KeepSelection<S> = Rc::new(move |s: &S| s.text_menu().open.as_ref().is_some_and(|o| o.keys.field == field_key));
    text_menu_area(cx, s, field(t, legacy(keys.field, placeholder, enabled, access), edit, Some(menu_open)), keys, enabled, access)
}

fn legacy<S: HasIx>(key: &'static str, placeholder: &'static str, enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> TextField<S> {
    TextField { key: key.to_owned(), placeholder: placeholder.to_owned(), enabled, read_only: false, outline: Outline::None,
                access: Some(Rc::new(access)), submit: None, key_preview: None }
}

/// Whether a field that lost the focus keeps its selection: true while its own menu has the focus.
type KeepSelection<S> = Rc<dyn Fn(&S) -> bool>;

/// The field. `menu` is set for a field with Jewel's text menu, which takes the secondary press:
/// it says whether that menu is open.
#[track_caller]
fn field<S: HasIx>(t: &Theme, f: TextField<S>, edit: &TextEdit, menu: Option<KeepSelection<S>>) -> El {
    let own_menu = menu.is_some();
    let caller = std::panic::Location::caller();
    let TextField { key, placeholder, enabled, read_only, outline, access, submit, key_preview } = f;
    // A field with no binding can't change its text: it is read-only.
    let read_only = read_only || access.is_none();
    let focused = edit.focused && enabled;
    let (c, m) = (&t.text_field.colors, &t.text_field.metrics);
    // Rune's text input reports focus but not hover or press, so those stay false. Window
    // activation does not change any text field colour in Jewel (every `active` value is the
    // normal one), so it is not read here. Jewel's field state has no read-only flag: a read-only
    // field keeps the normal colours.
    let st = ComponentState { enabled, focused, ..ComponentState::default() };
    let (border, content) = (c.border_for(st), c.content_for(st));
    // Compose shows no cursor in a read-only field.
    let caret = if read_only { Color::TRANSPARENT } else { c.caret_for(st) };
    // Jewel's disabled background is unspecified, and `InputField` draws no background then: the
    // panel shows through a disabled field (#444, checked on screen by the text_fields fixture).
    let bg = c.background_for(st);
    if !key.starts_with("__insp_") {
        let placeholder = placeholder.clone();
        super::inspector::record_component(&key, "TextField", caller, Some(st), || {
            let sel = edit.range();
            vec![
                ("text_len", format!("{} chars", edit.text.chars().count())),
                ("selection", format!("{}..{}", sel.0, sel.1)),
                ("placeholder", format!("{placeholder:?}")),
                ("read_only", read_only.to_string()),
                ("outline", format!("{outline:?}")),
            ]
        });
    }
    let placeholder_name = placeholder.clone();
    // Jewel's decoration box draws the placeholder as a Text of its own, over the empty field. Ruwel
    // does the same, rather than with Rune's input placeholder, so the placeholder is laid-out text
    // in Ruwel's tree too (the parity comparator judges it as text, not as the field's chrome).
    let shown_placeholder = (edit.text.is_empty() && edit.preedit().is_none() && !placeholder.is_empty()).then_some(placeholder);
    let mut input = text_input(edit, t.body()).rounded_lines().trim_lines().single_line()
        .color(content).caret(caret, t.extras.text_selection_background)
        .disabled(!enabled).w_full()
        // The field's press, down and up, goes to its drag too (`input_press_drags`, from
        // rune-ruwel-input.patch), which notes it as a control's press is (`note_press`): a press
        // in the field hides a tooltip around it (#285).
        .on_drag(|s: &mut S, d, _| super::interaction::note_press(s, d.phase)).input_press_drags()
        // An empty field focuses when the press comes up inside it, as Jewel's does: Compose's
        // mouse selection has no text to start on, so only its tap focuses the field. A field with
        // text focuses on the press, as Rune's does (#292).
        .input_focus_empty_on_release()
        // Compose's text field draws its selection without the focus too, as after a right press
        // on a field that doesn't take the focus (`ruwel::text_context_menu`).
        .input_selection_unfocused();
    // Rune's `disabled` is an accessibility state only: a disabled input with a binding still takes
    // the focus and the keys. So a disabled field has no binding at all, which keeps the focus and
    // every key away, as in Jewel.
    let access = if enabled { access } else { None };
    // Compose collapses a field's selection to its end when the field loses the focus, read-only
    // or not (`collapseSelectionToMax` in its `TextFieldDecoratorModifier`). A window that goes
    // inactive keeps it.
    if let Some(access) = access.clone() {
        input = input.on_focus_change(move |s: &mut S, focused, _| {
            if focused || menu.as_ref().is_some_and(|open| open(s)) { return }
            collapse_to_end(access(s))
        });
    }
    match (read_only, access) {
        (false, Some(access)) => input = input.on_edit(move |s: &mut S| access(s)),
        // Rune's read-only input (`El::input_read_only`, rune-read-only-input.patch, #448) keeps
        // its binding, so the field takes the focus and its caret and selection move, while no
        // key, paste, cut, undo or input method changes its text.
        (true, Some(access)) => input = input.on_edit(move |s: &mut S| access(s)).input_read_only(true),
        // With no binding at all, Rune shows the text and reports the field read-only itself.
        (_, None) => {}
    }
    // A disabled field takes no keys, so its hooks stay off.
    if enabled {
        if let Some(f) = submit { input = input.on_submit(move |s: &mut S, tx| f(s, tx)); }
        if let Some(f) = key_preview { input = input.on_input_key(move |s: &mut S, k, tx| f(s, k, tx)); }
    }
    // A field with Jewel's menu takes the secondary press itself, so Rune's field menu, which
    // focuses the field and moves its caret, stays shut; the menu area opens Jewel's as the press
    // goes down.
    let input = if own_menu { input.on_secondary_press(|_: &mut S, _, _| {}) } else { input };
    // The placeholder is pinned over the input's own box, so its line sits where the input's does.
    let input = match shown_placeholder {
        Some(p) => el().w_full().child(input)
            .child(text(p).font(t.body()).rounded_lines().trim_lines().color(c.placeholder)
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().a11y_hidden()),
        None => input,
    };
    let p = &m.content_padding;
    // The key is on the field's box, as a test tag on Jewel's TextField marks the whole field: the
    // focus of the input inside is reported under it.
    // Jewel's field node is named by its placeholder while it is empty (the placeholder's text joins
    // the field's semantics), and is disabled with the field.
    let empty_name = edit.text.is_empty() && !placeholder_name.is_empty();
    let mut f = row().key(key).disabled(!enabled);
    if empty_name { f = f.label(placeholder_name) }
    let mut f = f.min_w(m.min_size.width).min_h(m.min_size.height).pl(p.start).pr(p.end).pt(p.top).pb(p.bottom)
        .radius(m.corner_size).center_y()
        .child(input);
    if let Some(bg) = bg { f = f.fill(bg) }
    let w = t.global_metrics.outline_width;
    let o = &t.global_colors.outlines;
    // Jewel's `InputField` draws the border and the focus outline only with no validation outline;
    // a validation outline takes their place. Each outline is centred on the field's edge.
    f = match outline {
        Outline::None => {
            f = f.border(m.border_width, border);
            if focused { f.outline(w, -w / 2.0, o.focused) } else { f }
        }
        Outline::Error => f.outline(w, -w / 2.0, if focused { o.focused_error } else { o.error }),
        Outline::Warning => f.outline(w, -w / 2.0, if focused { o.focused_warning } else { o.warning }),
    };
    f
}

/// Collapses the selection to its end, as Compose's `collapseSelectionToMax`.
fn collapse_to_end(edit: &mut TextEdit) {
    let end = edit.anchor.max(edit.focus);
    edit.anchor = end;
    edit.focus = end;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, Key, KeyEvent, Mods, col};

    #[derive(Default)]
    struct S { ix: Ix, edit: TextEdit }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        col().padding(8.0).child(text_field(&Theme::light(), "tf", &s.edit, "Name", true, |s: &mut S| &mut s.edit).w(160.0))
    }

    #[derive(Default)]
    struct Rows { ix: Ix, rows: Vec<TextEdit> }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    /// Two fields from runtime data: owned keys, and a binding that captures the row index. The
    /// second is read-only.
    fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
        let t = Theme::light();
        let mut c = col().padding(8.0).gap(8.0);
        for (i, edit) in s.rows.iter().enumerate() {
            let f = TextField::new(format!("row_{i}")).read_only(i == 1).on_edit(move |s: &mut Rows| &mut s.rows[i]);
            c = c.child(f.view(&t, edit).w(160.0));
        }
        c
    }
    fn rows_runtime() -> rune::Runtime<Rows> {
        let s = Rows { rows: vec![TextEdit::new("one"), TextEdit::new("two")], ..Rows::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, rows_view, (200.0, 100.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn a_captured_binding_edits_its_own_row() {
        let mut rt = rows_runtime();
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.paste("!");
        rt.frame(2.0 / 60.0);
        assert_eq!(rt.state.rows[0].text, "one!");
        assert_eq!(rt.state.rows[1].text, "two");
    }

    #[test]
    fn a_read_only_field_takes_the_focus_but_not_text() {
        let mut rt = rows_runtime();
        for _ in 0..2 { rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() }); rt.frame(1.0 / 60.0); }
        let els = rt.elements();
        let f = els.iter().find(|e| e.focused).expect("a focused element");
        assert!(f.path.contains("row_1"), "Tab reaches the read-only field: {}", f.path);
        rt.paste("!");
        rt.frame(3.0 / 60.0);
        rt.key(KeyEvent { key: Key::Backspace, mods: Mods::default() });
        rt.frame(4.0 / 60.0);
        rt.key(KeyEvent { key: Key::Text("x".into()), mods: Mods::default() });
        rt.frame(5.0 / 60.0);
        assert_eq!(rt.state.rows[1].text, "two");
        rt.key(KeyEvent { key: Key::Left, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(6.0 / 60.0);
        assert_eq!(rt.state.rows[1].range(), (2, 3), "the selection still moves");
        let tree = rt.accessibility_json().to_string();
        assert!(tree.contains("read-only") || tree.contains("read_only") || tree.contains("readOnly"), "{tree}");
    }

    #[derive(Default)]
    struct Empty { ix: Ix, edit: TextEdit }
    impl HasIx for Empty {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn empty_view(s: &Empty, _: &mut Cx<Empty>) -> El {
        let f = TextField::new("name").placeholder("Your name").on_edit(|s: &mut Empty| &mut s.edit);
        col().padding(8.0).child(f.view(&Theme::light(), &s.edit).w(160.0))
    }
    fn empty_runtime() -> rune::Runtime<Empty> {
        let mut rt = crate::ruwel::fonts::runtime(Empty::default(), empty_view, (200.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt
    }
    /// The laid-out texts that show the placeholder.
    fn placeholder_texts(rt: &rune::Runtime<Empty>) -> Vec<rune::ElementInfo> {
        rt.elements().into_iter().filter(|e| e.text.as_deref() == Some("Your name")).collect()
    }

    /// The placeholder is laid-out text of its own, as Jewel's decoration box draws it, but a press on
    /// it reaches the input: the field focuses when the press comes up, and the caret goes in.
    #[test]
    fn a_press_on_the_placeholder_reaches_the_field() {
        let mut rt = empty_runtime();
        let shown = placeholder_texts(&rt);
        assert_eq!(shown.len(), 1, "the placeholder is one laid-out text");
        assert!(shown[0].inert, "the placeholder takes no hits");
        let [x, y, w, h] = shown[0].rect;
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        rt.pointer_move(cx, cy);
        rt.pointer_down(cx, cy);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(cx, cy);
        rt.frame(2.0 / 60.0);
        assert!(rt.state.edit.focused, "the press focused the field");
        rt.paste("A");
        rt.frame(3.0 / 60.0);
        assert_eq!(rt.state.edit.text, "A");
    }

    /// The placeholder goes in the frame that the first character arrives in, and comes back in the
    /// frame the field is empty again.
    #[test]
    fn the_placeholder_goes_with_the_first_character() {
        let mut rt = empty_runtime();
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert_eq!(placeholder_texts(&rt).len(), 1);
        rt.paste("A");
        rt.frame(2.0 / 60.0);
        assert!(placeholder_texts(&rt).is_empty(), "the placeholder still shows over the text");
        rt.key(KeyEvent { key: Key::Backspace, mods: Mods::default() });
        rt.frame(3.0 / 60.0);
        assert_eq!(placeholder_texts(&rt).len(), 1);
    }

    /// In the accessibility tree the placeholder is only the field's name, as in Jewel: no text node
    /// of its own.
    #[test]
    fn the_placeholder_is_the_fields_name_and_no_node_of_its_own() {
        let rt = empty_runtime();
        fn named(node: &serde_json::Value, out: &mut Vec<String>) {
            let says = |k: &str| node.get(k).and_then(|v| v.as_str()) == Some("Your name");
            if says("name") || says("value") || says("label") {
                out.push(node.get("role").and_then(|v| v.as_str()).unwrap_or("").to_owned());
            }
            for c in node.get("children").and_then(|v| v.as_array()).into_iter().flatten() { named(c, out); }
        }
        let mut roles = Vec::new();
        named(&rt.accessibility_json(), &mut roles);
        assert_eq!(roles, ["group"], "only the field's node is named by the placeholder");
    }

    /// A field that loses the focus collapses its selection to the end, as Compose's does, so it
    /// draws no selection while another field has the focus.
    #[test]
    fn a_field_that_loses_the_focus_collapses_its_selection() {
        let mut rt = rows_runtime();
        for _ in 0..2 { rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() }); rt.frame(1.0 / 60.0); }
        rt.key(KeyEvent { key: Key::Home, mods: Mods::default() });
        rt.frame(2.0 / 60.0);
        rt.key(KeyEvent { key: Key::Right, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(3.0 / 60.0);
        assert_eq!(rt.state.rows[1].range(), (0, 1));
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(4.0 / 60.0);
        rt.frame(5.0 / 60.0);
        assert_eq!((rt.state.rows[1].anchor, rt.state.rows[1].focus), (1, 1), "collapsed to its end");
    }

    #[derive(Default)]
    struct Hooks { ix: Ix, edit: TextEdit, submits: u32, escapes: u32 }
    impl HasIx for Hooks {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    #[test]
    fn submit_and_key_preview_hooks() {
        fn hooks_view(s: &Hooks, _: &mut Cx<Hooks>) -> El {
            let f = TextField::new("hooked").on_edit(|s: &mut Hooks| &mut s.edit)
                .on_submit(|s: &mut Hooks, _| s.submits += 1)
                // Escape clears the field and is taken; every other key goes on to the editor.
                .on_key_preview(|s: &mut Hooks, k, _| {
                    if k.key != Key::Escape { return false }
                    s.escapes += 1;
                    s.edit = TextEdit::new("");
                    true
                });
            col().padding(8.0).child(f.view(&Theme::light(), &s.edit).w(160.0))
        }
        let s = Hooks { edit: TextEdit::new("query"), ..Hooks::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, hooks_view, (200.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        rt.frame(2.0 / 60.0);
        assert_eq!((rt.state.submits, rt.state.edit.text.as_str()), (1, "query"), "Return submits and adds no line");
        rt.key(KeyEvent { key: Key::Backspace, mods: Mods::default() });
        rt.frame(3.0 / 60.0);
        assert_eq!(rt.state.edit.text, "quer", "keys the preview doesn't take reach the editor");
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(4.0 / 60.0);
        assert_eq!((rt.state.escapes, rt.state.edit.text.as_str()), (1, ""));
    }

    #[test]
    fn outline_of_prefers_error() {
        assert_eq!(Outline::of(true, true), Outline::Error);
        assert_eq!(Outline::of(true, false), Outline::Warning);
        assert_eq!(Outline::of(false, false), Outline::None);
    }

    #[test]
    fn text_field_exposes_single_line_role_and_strips_line_breaks() {
        fn collect_roles(node: &serde_json::Value, out: &mut Vec<String>) {
            if let Some(r) = node.get("role").and_then(|v| v.as_str()) { out.push(r.to_owned()); }
            if let Some(cs) = node.get("children").and_then(|v| v.as_array()) {
                for c in cs { collect_roles(c, out); }
            }
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (200.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let mut roles = Vec::new();
        collect_roles(&rt.accessibility_json(), &mut roles);
        assert!(roles.iter().any(|r| r == "text-input"), "{roles:?}");
        assert!(!roles.iter().any(|r| r == "multiline-text-input"), "{roles:?}");

        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.paste("hello\nworld");
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent { key: Key::Enter, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.edit.text, "helloworld");
    }
}
