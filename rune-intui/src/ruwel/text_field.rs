//! TextField (Jewel's `TextField.kt`, styled by `theme.text_field`): a bordered field with a focus
//! outline over the focused border, or a validation [`Outline`] in place of both.
//!
//! [`TextField`] is the builder with every option: an owned key and placeholder, a closure for the
//! edit binding, read-only, and Jewel's validation outlines. [`text_field`] and
//! [`text_field_with_menu`] are the older forms, kept as thin wrappers.
use std::rc::Rc;

use super::scrollable_container::{HasScrolls, ScrollKeys, scrollbar_content_safe_padding, text_area_scrollable_container};
use super::text_context_menu::{HasTextMenu, TextMenuKeys, text_menu_area};
use super::theme::{Padding, ScrollbarStyle};
use super::{ChainHandlers, HasIx, Theme, UiKey};
use rune::{Color, Cx, El, KeyEvent, TextEdit, Tx, col, el, row, text, text_input};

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
/// A change hook: the state and the field's new text.
pub(crate) type Change<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;
/// A key preview hook: sees each key of the focused field before the editor, and takes it by
/// returning true.
type KeyPreview<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;
/// A paste hook: sees what is pasted before the editor, and takes it by returning true.
type Paste<S> = Rc<dyn Fn(&mut S, &rune::ClipboardContent, &mut Tx) -> bool>;

/// A text field with Jewel's options. Build it, then draw it with [`TextField::view`]:
///
/// ```ignore
/// TextField::new(format!("name_{row}"))
///     .placeholder("Name")
///     .outline(if invalid { Outline::Error } else { Outline::None })
///     .on_edit(move |s: &mut App| &mut s.rows[row].name)
///     .view(s, t, &s.rows[row].name)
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
    change: Option<Change<S>>,
    submit: Option<Submit<S>>,
    key_preview: Option<KeyPreview<S>>,
    paste: Option<Paste<S>>,
    label: Option<String>,
    active_descendant: Option<String>,
    leading: Option<Slot>,
    trailing: Option<Slot>,
    /// A [`TextArea`]: several lines, in Jewel's text area style.
    area: bool,
    /// A text area's device pixels per point, for Compose's line spacing.
    scale: f32,
    /// Jewel's `undecorated`: no background, border, focus outline, content padding or minimum size.
    undecorated: bool,
    /// The content and caret colour in every state, in place of the style's: the search field's
    /// foreground or error colour (`withSearchInputStyle`, `SearchTextField.kt` 371-398).
    foreground: Option<Color>,
    /// The content padding in place of the style's, as the search field's (`withSearchInputStyle`).
    content_padding: Option<Padding>,
}

impl<S: HasIx + 'static> TextField<S> {
    /// A field with the key `key`, enabled, editable once it has [`TextField::on_edit`], with no
    /// placeholder and no outline.
    pub fn new(key: impl Into<String>) -> Self {
        TextField { key: key.into(), placeholder: String::new(), enabled: true, read_only: false, outline: Outline::None, access: None, change: None, submit: None, key_preview: None, paste: None, label: None, active_descendant: None,
                    leading: None, trailing: None, area: false, scale: 1.0, undecorated: false, foreground: None, content_padding: None }
    }
    /// Jewel's `undecorated`: the field draws no background, border or focus outline, and its
    /// decoration has no content padding and no minimum size, so the text and the slots sit at its
    /// edges. A validation outline still shows.
    pub fn undecorated(mut self, undecorated: bool) -> Self { self.undecorated = undecorated; self }
    /// The content and caret colour in every state, as the search field's foreground or error
    /// colour replaces the style's.
    pub(crate) fn foreground(mut self, color: Option<Color>) -> Self { self.foreground = color; self }
    /// The content padding in place of the style's, as the search field's.
    pub(crate) fn content_padding(mut self, padding: Padding) -> Self { self.content_padding = Some(padding); self }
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
    /// Called once after each edit by the user that changes the text, with the new text: typing,
    /// deleting, a paste, a cut, undo. The app's own changes to the `TextEdit` don't call it. Jewel
    /// has no such parameter: a Compose app observes the field's state instead
    /// (`snapshotFlow { state.text }`).
    pub fn on_change(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self { self.change = Some(Rc::new(f)); self }
    /// Jewel's `onKeyboardAction`: called when Return is pressed in the focused field. Without it,
    /// Return presses the window's default button, as Rune's fields do.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self { self.submit = Some(Rc::new(f)); self }
    /// Jewel's `leadingIcon`: content before the text, centred on the field's height, such as a
    /// search icon. The text starts after it. A press on it focuses the field, as in Jewel, unless
    /// the content takes the press itself.
    pub fn leading(mut self, content: El) -> Self { self.leading = Some(Slot::El(content)); self }
    /// [`TextField::leading`] with `text` in the field's text style and Jewel's text colour, with
    /// `gap` points between it and the field's text. As in Jewel, where a `Text` in a slot joins
    /// the field's semantics, the text is part of the field's accessible name.
    pub fn leading_text(mut self, text: impl Into<String>, gap: f32) -> Self { self.leading = Some(Slot::Text(text.into(), gap)); self }
    /// Jewel's `trailingIcon`: content after the text, at the field's end and centred on its
    /// height, such as a clear button, a reveal toggle or a unit label. A press on it focuses the
    /// field unless the content takes the press itself, as a clear button does.
    pub fn trailing(mut self, content: El) -> Self { self.trailing = Some(Slot::El(content)); self }
    /// [`TextField::trailing`] with `text`, such as a unit, as [`TextField::leading_text`] has it.
    pub fn trailing_text(mut self, text: impl Into<String>, gap: f32) -> Self { self.trailing = Some(Slot::Text(text.into(), gap)); self }
    /// Sees each key of the focused field before the field's editor, the window's `on_key` and a
    /// modal dialog's keys do; returns true to take the key. Use it for keys a form needs inside a
    /// dialog, for example Escape to clear the field or Down to move to a list of suggestions.
    pub fn on_key_preview(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self {
        self.key_preview = Some(Rc::new(f));
        self
    }
    /// The name that a screen reader says for the text when it gets the focus. Without it, the text has no name of its
    /// own, as in Jewel, and only the box around it is named, by its placeholder.
    pub fn label(mut self, label: impl Into<String>) -> Self { self.label = Some(label.into()); self }
    /// The key of the element that the field's keys act on while the field keeps the focus, such as the selected row of a
    /// list below it: a screen reader says that element. Give it only while the element is there.
    pub fn active_descendant(mut self, key: impl Into<String>) -> Self { self.active_descendant = Some(key.into()); self }
    /// Sees what the user pastes into the field first, such as an image or files, with any text that comes with them;
    /// returns true to take it. When it returns false, the field pastes the text as usual. A read-only field takes no
    /// paste. Jewel has no such parameter.
    pub fn on_paste(mut self, f: impl Fn(&mut S, &rune::ClipboardContent, &mut Tx) -> bool + 'static) -> Self { self.paste = Some(Rc::new(f)); self }
    /// The field, drawn from `edit`, the same `TextEdit` that [`TextField::on_edit`] returns. `s` keeps its hover and
    /// its press (`HasIx`).
    #[track_caller]
    pub fn view(self, s: &S, t: &Theme, edit: &TextEdit) -> El { field(s, t, self, edit, None, None) }
}

#[track_caller]
pub fn text_field<S: HasIx>(s: &S, t: &Theme, key: impl Into<super::UiKey>, edit: &TextEdit, placeholder: impl Into<super::Label>,
                              enabled: bool, access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> El {
    field(s, t, legacy(key, placeholder.into(), enabled, Rc::new(access)), edit, None, None)
}

/// [`text_field`] with Jewel's text context menu (`ruwel::text_context_menu`): a right press opens
/// it, and Rune's own field menu stays shut. The app attaches `text_context_menu` at the window
/// root.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn text_field_with_menu<S: HasTextMenu>(cx: &Cx<S>, s: &S, t: &Theme, keys: TextMenuKeys, edit: &TextEdit, placeholder: impl Into<super::Label>,
                                             enabled: bool, access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> El {
    let access: super::text_context_menu::EditAccess<S> = Rc::new(access);
    // While the field's own menu is open, the menu has the focus (hover and the arrows focus its
    // items), but the field keeps its selection for Cut and Copy, as Compose's does.
    let field_key = keys.field.clone();
    let menu_open: KeepSelection<S> = Rc::new(move |s: &S| s.text_menu().open.as_ref().is_some_and(|o| o.keys.field == field_key));
    let box_ = field(s, t, legacy(keys.field.clone(), placeholder.into(), enabled, access.clone()), edit, Some(menu_open), None);
    text_menu_area(cx, s, box_, keys, enabled, access)
}

fn legacy<S: HasIx>(key: impl Into<super::UiKey>, placeholder: super::Label, enabled: bool, access: Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut TextEdit>) -> TextField<S> {
    TextField { key: key.into().into(), placeholder: placeholder.into_owned(), enabled, read_only: false, outline: Outline::None,
                access: Some(access), change: None, submit: None, key_preview: None, paste: None, label: None, active_descendant: None,
                leading: None, trailing: None, area: false, scale: 1.0, undecorated: false, foreground: None, content_padding: None }
}

/// A leading or trailing slot: any content, or a text that names the field too.
enum Slot {
    El(El),
    /// The text, and the gap in points between it and the field's text.
    Text(String, f32),
}

/// Whether a field that lost the focus keeps its selection: true while its own menu has the focus.
type KeepSelection<S> = Rc<dyn Fn(&S) -> bool>;

thread_local! {
    /// The key of the field that took the focus last.
    static FOCUSED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// Collapses the selections of the fields that kept them as they lost the focus to a toolbar, or
    /// while a menu bar's menu was open: each field's key and a [`Collapse`] of the app's state.
    static KEPT: std::cell::RefCell<Vec<(String, Box<dyn std::any::Any>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The key context of a toolbar whose controls act on the content that had the focus before. A text field that loses
/// the focus to one keeps its selection, as it does for a menu, until [`leave_toolbar`].
pub const TOOLBAR: &str = "ruwel_toolbar";

/// The focus left a toolbar with the [`TOOLBAR`] context: the text fields that kept their selections for it, except one
/// that got the focus back, lose them now.
pub fn leave_toolbar<S: HasIx>(s: &mut S, tx: &Tx) {
    // A menu gives the focus back to the toolbar or to the field.
    if tx.has_key_context(TOOLBAR) || super::popup::menu_open(s) { return }
    KEPT.with(|k| k.borrow_mut().retain(|(key, _)| !tx.focus_within(key)));
    collapse_kept(s);
}

/// The key of the text field that has the focus as the view is drawn. `Ix` knows the focus of Ruwel's other controls.
pub fn focused_field<S>(cx: &rune::Cx<S>) -> Option<String> {
    FOCUSED.with(|f| f.borrow().clone()).filter(|_| cx.has_key_context("text_field"))
}

/// Collapses a field's selection to its end.
type Collapse<S> = Rc<dyn Fn(&mut S)>;

/// The focus went to something else for good, so the fields lose the selections they kept too.
pub(crate) fn collapse_kept<S: 'static>(s: &mut S) {
    for (_, collapse) in KEPT.with(|k| k.take()) {
        if let Ok(collapse) = collapse.downcast::<Collapse<S>>() { collapse(s) }
    }
}

/// The key of the field that has the focus. `Ix` knows the focus of Ruwel's controls only, and
/// `Tx::focused` gives a field's own input, which has no key.
pub fn focused(tx: &Tx) -> Option<String> { FOCUSED.with(|f| f.borrow().clone()).filter(|k| tx.focus_within(k)) }

/// The field. `menu` is set for a field with Jewel's text menu, which takes the secondary press:
/// it says whether that menu is open. `scroll` is set for a text area: it puts the area's input, in
/// a column, into the scrollable container that becomes the area's box.
#[track_caller]
fn field<S: HasIx>(s: &S, t: &Theme, f: TextField<S>, edit: &TextEdit, menu: Option<KeepSelection<S>>, scroll: Option<&dyn Fn(El) -> El>) -> El {
    let own_menu = menu.is_some();
    let caller = std::panic::Location::caller();
    let TextField { key, placeholder, enabled, read_only, outline, access, change, submit, key_preview, paste, label, active_descendant, leading, trailing, area, scale,
                    undecorated, foreground, content_padding } = f;
    // A field with no binding can't change its text: it is read-only.
    let read_only = read_only || access.is_none();
    let ix_key = UiKey::from(key.clone());
    let mut st = s.ix().state(&key, enabled);
    let held = super::interaction::take_held(&ix_key);
    // Rune keeps a field's focus in its `TextEdit`. The inspector can show another state.
    if !super::interaction::is_shown(&ix_key) { st.focused = edit.focused && enabled }
    let focused = st.focused;
    let (c, m) = if area { (&t.text_area.colors, &t.text_area.metrics) } else { (&t.text_field.colors, &t.text_field.metrics) };
    // Jewel's field state has no read-only flag: a read-only field has the same colours.
    let (border, content) = (c.border_for(st), foreground.unwrap_or_else(|| c.content_for(st)));
    // Compose shows no cursor in a read-only field.
    let caret = if read_only { Color::TRANSPARENT } else { foreground.unwrap_or_else(|| c.caret_for(st)) };
    // Jewel's disabled background is unspecified, and `InputField` draws no background then: the
    // panel shows through a disabled field (#444, checked on screen by the text_fields fixture).
    // An undecorated field draws none.
    let bg = if undecorated { None } else { c.background_for(st) };
    if !key.starts_with("__insp_") {
        let placeholder = placeholder.clone();
        super::inspector::record_component(&key, if area { "TextArea" } else { "TextField" }, caller, Some(st), || {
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
    // A text area's lines are spaced as Compose spaces wrapped text (`ruwel::wrapping`): Rune
    // spaces every line by one line height, Skia rounds each line on its own.
    // The area's input fills the area's content, at least the area's height, as Jewel's text field
    // does, so a press anywhere inside reaches it.
    let input = if area {
        super::wrapping::wrapping(&t.default_text_style, scale, text_input(edit, t.body())).grow(1.0)
    } else {
        text_input(edit, t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line()
    };
    // A field that gains the focus brings its caret into view, as Compose's text field does: Tab
    // into a scrolled area shows where the caret is (`El::reveal_caret_on_focus`, Rune's own since
    // 4918969f, which removed rune-caret-follow.patch; #452).
    let input = input.reveal_caret_on_focus(true);
    // On Windows, Rune's double-click also takes the spaces after the word. Compose takes the word alone
    // on every system (#680).
    let input = input.trailing_space_on_double_click(false);
    // A press on the field, or on a slot that leaves it to the field.
    let press_key = ix_key.clone();
    let press = move |s: &mut S, phase: rune::Phase, tx: &mut Tx| {
        tx.instant();
        super::interaction::note_press(s, phase);
        match phase {
            rune::Phase::Down => s.ix_mut().field_pressed = Some(press_key.clone()),
            rune::Phase::Move => {}
            rune::Phase::Up => end_press(s, &press_key),
        }
    };
    let (input_press, slot_press) = (press.clone(), move |s: &mut S, d: &mut rune::Drag, tx: &mut Tx| press(s, d.phase, tx));
    // The caret is Compose's cursor (`El::compose_caret`, rune-compose-caret.patch): the font's
    // ascent and descent around the baseline, scaled to the style's line height but where Compose
    // trims, and 2 px wide at 2x, centred on a pixel (#479).
    let mut input = input
        .color(content).caret(caret, t.extras.text_selection_background)
        .selection_style(rune::SelectionStyle::new(t.extras.text_selection_background).radius(0.0))
        .compose_caret(t.default_text_style.line_height).caret_blink(super::caret::blinks())
        .disabled(!enabled).w_full()
        .data(super::landed_press::TextInput);
    // Compose's text field draws its selection without the focus too, as after a right press on a field that doesn't take
    // the focus (`ruwel::text_context_menu`). Rune draws it only with the focus, so here it is a highlight of the same shape.
    let (from, to) = edit.range();
    if !edit.focused && from != to && edit.preedit().is_none() {
        input = input.text_highlight(rune::TextHighlight::new(from..to, t.extras.text_selection_background).pad(0.0).vpad(0.0).radius(0.0));
    }
    // An empty field focuses when the press comes up inside it, as Jewel's does: Compose's mouse selection has no text to start
    // on, so only its tap focuses the field. A field with text focuses on the press, as Rune's does (#292). A touch focuses
    // either as the finger lifts (`El::input_focus_empty_on_release`, rune-input-requests.patch).
    input = input.input_focus_empty_on_release();
    // The input tells of its press, down and up, and the field notes it as a control's press is (`note_press`): a press in the
    // field hides a tooltip around it (#285).
    input = input.on_pressing_change(move |s: &mut S, down, tx| input_press(s, if down { rune::Phase::Down } else { rune::Phase::Up }, tx));
    // Jewel's field is one node, and what it shows names it, in the decoration box's order: the text slots, then the placeholder,
    // which goes when there is text. Ruwel's field is one node too, the input, where the focus is. It has the label, or that name,
    // and there the placeholder stays: without it a field with text in it would have no name.
    let slot_text = |s: &Option<Slot>| match s { Some(Slot::Text(text, _)) => Some(text.clone()), _ => None };
    let input_name = label.unwrap_or_else(|| [slot_text(&leading), slot_text(&trailing), Some(placeholder_name.clone())].into_iter().flatten()
        .filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" "));
    if !input_name.is_empty() { input = input.label(input_name) }
    if let Some(key) = active_descendant { input = input.active_descendant(key) }
    // Rune's `disabled` is an accessibility state only: a disabled input with a binding still takes
    // the focus and the keys. So a disabled field has no binding at all, which keeps the focus and
    // every key away, as in Jewel.
    let access = if enabled { access } else { None };
    let slot_access = access.clone();
    let edit_access = access.clone();
    // Compose collapses a field's selection to its end when the field loses the focus, read-only
    // or not (`collapseSelectionToMax` in its `TextFieldDecoratorModifier`). A window that goes
    // inactive keeps it.
    if let Some(access) = access.clone() {
        let field_key = key.clone();
        let collapse: Collapse<S> = Rc::new(move |s| collapse_to_end(access(s)));
        input = input.chain_on_focus_change(move |s: &mut S, focused, tx| {
            tx.instant();
            if focused {
                FOCUSED.with(|f| f.replace(Some(field_key.clone())));
                // The focus came back, so there is nothing left to collapse.
                KEPT.with(|k| k.borrow_mut().retain(|(key, _)| *key != field_key));
            }
            if focused || menu.as_ref().is_some_and(|open| open(s)) { return }
            // An open menu bar takes the focus as a native popup of Jewel's doesn't (`menu_bar`).
            // So does a menu that gives the focus back to this field, as a toolbar's does.
            let comes_back = super::popup::menu_open(s) && s.ix().focused_behind.as_deref() == Some(field_key.as_str());
            if comes_back || super::menu_bar::is_open() || tx.has_key_context(TOOLBAR) { KEPT.with(|k| k.borrow_mut().push((field_key.clone(), Box::new(collapse.clone())))); } else { collapse(s) }
        });
    }
    match (read_only, access) {
        (false, Some(access)) => input = input.on_edit(move |s: &mut S| access(s)),
        // Rune's read-only input (`El::read_only`, Rune's own since 4918969f; #448) keeps its
        // binding, so the field takes the focus and its caret and selection move, while no key,
        // paste, cut, undo or input method changes its text.
        (true, Some(access)) => input = input.on_edit(move |s: &mut S| access(s)).read_only(true),
        // With no binding at all, Rune shows the text and reports the field read-only itself.
        (_, None) => {}
    }
    // Which keys of an app's keymap the field keeps (`ruwel_app_core::keys`, docs/actions.md).
    if enabled {
        input = input.key_context("text_field");
        if area { input = input.key_context("text_area"); }
        if read_only { input = input.key_context("read_only"); }
        if edit.preedit().is_some() { input = input.key_context("composing"); }
    }
    // A disabled field takes no keys, so its hooks stay off.
    if enabled {
        if let Some(f) = paste { input = input.on_input_paste(move |s: &mut S, content, tx| f(s, content, tx)); }
        if let Some(f) = submit { input = input.on_submit(move |s: &mut S, tx| f(s, tx)); }
        // Rune's multi-line field submits on a plain Return and breaks the line on Shift+Return;
        // Jewel's text area breaks the line on Return, and types a tab on Tab. So an editable area
        // takes a plain Return or Tab and inserts it, after the app's key preview, which sees
        // every key first.
        let area_return = if area && !read_only { edit_access.clone() } else { None };
        // Rune tells of the edits it makes itself.
        if let (Some(change), Some(access)) = (change.clone(), edit_access) {
            input = input.on_input_change(move |s: &mut S, tx| changed(s, &access, &change, tx));
        }
        if key_preview.is_some() || slot_access.is_some() {
            let access = slot_access.clone();
            input = input.on_input_key(move |s: &mut S, k: &KeyEvent, tx| {
                if key_preview.as_ref().is_some_and(|f| f(s, k, tx)) { return true }
                if let (rune::Key::Home | rune::Key::End, Some(access)) = (&k.key, &access) {
                    // On macOS, Compose's go to the ends of the line, or with Shift of the text, and it
                    // has no such keys with Ctrl or Alt. They leave a selection from its start or its end.
                    if tx.key_platform() == rune::KeyPlatform::Mac && (k.mods.ctrl || k.mods.alt) { return true }
                    let edit = access(s);
                    edit.set_line_home_end(!k.mods.shift);
                    if !k.mods.shift {
                        let (start, end) = edit.range();
                        let from = if k.key == rune::Key::Home { start } else { end };
                        edit.set_selection(from, from);
                    }
                    return false
                }
                let Some(access) = &area_return else { return false };
                let plain = !(k.mods.shift || k.mods.alt || k.mods.cmd || k.mods.ctrl || k.mods.logo);
                // As Compose's multi-line field, Tab types a tab; Shift+Tab still moves the focus.
                let typed = match k.key { rune::Key::Enter => "\n", rune::Key::Tab => "\t", _ => return false };
                if !plain || access(s).preedit().is_some() { return false }
                let before = access(s).text.clone();
                access(s).insert(typed);
                // This edit is Ruwel's, so Rune doesn't tell of it.
                if let Some(change) = change.as_ref().filter(|_| access(s).text != before) { changed(s, access, change, tx) }
                true
            });
        }
    }
    // A field with Jewel's menu takes the secondary press itself, so Rune's field menu, which
    // focuses the field and moves its caret, stays shut; the menu area opens Jewel's as the press
    // goes down.
    let input = if own_menu { input.on_secondary_press(|_: &mut S, _, _| {}) } else { input };
    // The placeholder is pinned over the input's own box, so its line sits where the input's does. The box around the two stays
    // when the placeholder goes, or the input would be another node to a screen reader after the first character.
    let input = if placeholder_name.is_empty() { input } else {
        let wrap = if area { col().w_full().grow(1.0) } else { el().w_full() };
        wrap.child(input).children(shown_placeholder.map(|p| {
            let shown = if area { super::wrapping::wrapping(&t.default_text_style, scale, text(p)) }
                        else { text(p).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content) };
            shown.color(c.placeholder).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().a11y_hidden()
        }))
    };
    // Jewel's decoration box pads the content only when the field is decorated.
    let p = &if undecorated { Padding::all(0.0) } else { content_padding.unwrap_or_else(|| m.content_padding.clone()) };
    // The key is on the field's box, as a test tag on Jewel's TextField marks the whole field: the
    // focus of the input inside is reported under it.
    // Jewel's decoration box lays the leading content, the text and the trailing content out in a
    // row, each centred on the field's height; the text takes what the two leave. A press on a
    // slot reaches the field's pointer input there, so it focuses the field: here it asks for the
    // focus of the field's key, whose first focusable child is the input.
    // The press focuses the field through its model, in the press's own change, as a click on the
    // text does: Rune applies `Tx::focus` only once the change is on screen, a frame later, so
    // the field that had the focus would draw it for one more frame.
    let slot = |content: El| {
        // No role of its own: a row with a press handler would be a button to assistive
        // technology, and the slot is the field's, not a control.
        let s = row().role("none").center_y().child(content);
        match slot_access.clone() {
            // The press is noted as a press on the input is (`note_press`, through its drag): a
            // press in the field hides a tooltip around it (#285), on a slot too.
            Some(access) => s.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); access(s).focused = true })
                .on_drag(slot_press.clone()),
            None => s,
        }
    };
    let text_slot = |slot: Slot, leading: bool| match slot {
        Slot::El(content) => content,
        Slot::Text(label, gap) => {
            let t = text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(t.global_colors.text.normal).a11y_hidden();
            if leading { t.pr(gap) } else { t.pl(gap) }
        }
    };
    // A search field's clear button comes and goes with the text. The key keeps its slot from passing for another part.
    let trailing_key = format!("{key}__trailing");
    let (leading, trailing) = (leading.map(|s| slot(text_slot(s, true))), trailing.map(|s| slot(text_slot(s, false)).key(trailing_key)));
    // A text area's box is its scrollable container, keyed with the area's key, which pads the
    // content itself; a text field's is a row.
    let (mut f, input) = match scroll {
        Some(scroll) => (scroll(input), None),
        None => (row().key(key), Some(input)),
    };
    // The box is not a node of its own to a screen reader (#980). `field_keys` finds the field by its key.
    f = f.role("none");
    // The box doesn't say that the field is disabled: the input does. Rune passes `aria_disabled` on to everything in an element,
    // and in Jewel a control in a disabled field stays enabled (#669), and a screen reader still scrolls a disabled area (#1043).
    f = f.radius(m.corner_size);
    if !undecorated { f = f.min_w(m.min_size.width).min_h(m.min_size.height) }
    if let Some(input) = input {
        f = f.pl(p.start).pr(p.end).pt(p.top).pb(p.bottom).center_y();
        if leading.is_none() && trailing.is_none() {
            f = f.child(input);
        } else {
            // The text takes the width the slots leave, as the decoration box measures it.
            let text = row().grow(1.0).shrink().center_y().child(input);
            // The text comes before the leading content, in a reversed row. So Tab reaches leading content that takes the focus
            // after the text, as in Jewel: Compose's text field takes the focus before the content of its decoration box. And the
            // field's baseline is the text's: a row takes it from its first child. This row is as high as the field's content,
            // so that each part is centred on the field, on the same pixels as without it.
            f = f.child(match leading {
                Some(leading) => rune::row_reverse().grow(1.0).shrink().self_stretch().center_y().child(text).child(leading),
                None => text,
            });
            if let Some(t) = trailing { f = f.child(t) }
        }
    }
    if let Some(bg) = bg { f = f.fill(bg) }
    f = super::interaction::forgets::<S>(f, &ix_key, enabled, held);
    if let Some(access) = slot_access {
        let hover_key = ix_key.clone();
        f = f.chain_on_hover_change(move |s: &mut S, inside, tx| {
            tx.instant();
            let hovered = &mut s.ix_mut().field_hovered;
            if inside { *hovered = Some(hover_key.clone()) } else if hovered.as_ref() == Some(&hover_key) { *hovered = None }
        });
        if area {
            // Jewel's scrollbar is inside the text field, so a press on it is one on the field too, and focuses it. The input
            // takes the presses on the text itself.
            super::release::waits::<S>();
            let (access, down) = (access.clone(), ix_key.clone());
            f = super::landed_press::on_landed_press(f, ix_key.as_str(), rune::PointerButton::Primary, move |s: &mut S, press, tx| {
                if press.on_input { return }
                tx.instant();
                access(s).focused = true;
                s.ix_mut().field_pressed = Some(down.clone());
            });
        }
        // As in Compose, the press of a field with text ends when the pointer moves, because a selection begins. Only a pressed
        // field listens, so that a move over the others draws nothing again.
        if s.ix().field_pressed.as_ref() == Some(&ix_key) {
            f = f.chain_on_pointer_move_local(move |s: &mut S, _, tx| {
                tx.instant();
                if !access(s).text.is_empty() { end_press(s, &ix_key) }
            });
        }
    }
    // Int UI doesn't animate the focus: the outline and the border change at once. Ruwel's own
    // handlers commit with `Tx::instant()`, but Rune moves the focus on Tab in a commit of its
    // own, which would fade the outline in and out over a few frames (#451).
    f = f.motion(rune::Spring::NONE);
    let w = t.global_metrics.outline_width;
    let o = &t.global_colors.outlines;
    // Jewel's `InputField` draws the border and the focus outline only with no validation outline;
    // a validation outline takes their place. Each outline is centred on the field's edge.
    f = match outline {
        Outline::None if undecorated => f,
        Outline::None => {
            f = f.border(m.border_width, border);
            if focused { f.outline(w, -w / 2.0, o.focused) } else { f }
        }
        Outline::Error => f.outline(w, -w / 2.0, if focused { o.focused_error } else { o.error }),
        Outline::Warning => f.outline(w, -w / 2.0, if focused { o.focused_warning } else { o.warning }),
    };
    f
}

/// Jewel's `TextArea`: a text field of several lines, in `theme.text_area`'s style. Return breaks
/// the line. It takes the options a [`TextField`] does, except the leading and trailing content and
/// the submit hook. Give it a height: its content starts at the top, and text taller than the area
/// scrolls, with Jewel's scrollbar inside the area's border (`TextAreaScrollableContainer`). The
/// caret stays in view as it moves and as the text changes, and while the text can scroll its end
/// keeps room for the scrollbar (`scrollbarContentSafePadding`).
pub struct TextArea<S>(TextField<S>, ScrollKeys, Option<ScrollbarStyle>);

impl<S: HasIx + 'static> TextArea<S> {
    /// An area keyed `keys.container`, enabled, editable once it has [`TextArea::on_edit`]. Its
    /// scrollable content is keyed `keys.content` and its scrollbar `keys.scrollbar`. The keys are
    /// `&'static str`, as every scrollable container's are, until [`ScrollKeys`] owns them (#441).
    pub fn new(keys: ScrollKeys) -> Self { let mut f = TextField::new(keys.container.clone()); f.area = true; TextArea(f, keys, None) }
    /// The scrollbar's style, as Jewel's `scrollbarStyle`: the system's, as `JewelTheme.scrollbarStyle`
    /// is, unless one is given.
    pub fn scrollbar(mut self, style: ScrollbarStyle) -> Self { self.2 = Some(style); self }
    /// The text shown, in Jewel's placeholder colour, at the top while the area is empty.
    pub fn placeholder(self, placeholder: impl Into<String>) -> Self { TextArea(self.0.placeholder(placeholder), self.1, self.2) }
    /// As [`TextField::enabled`].
    pub fn enabled(self, enabled: bool) -> Self { TextArea(self.0.enabled(enabled), self.1, self.2) }
    /// As [`TextField::read_only`].
    pub fn read_only(self, read_only: bool) -> Self { TextArea(self.0.read_only(read_only), self.1, self.2) }
    /// As [`TextField::outline`].
    pub fn outline(self, outline: Outline) -> Self { TextArea(self.0.outline(outline), self.1, self.2) }
    /// As [`TextField::on_edit`].
    pub fn on_edit(self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self { TextArea(self.0.on_edit(f), self.1, self.2) }
    /// As [`TextField::on_change`].
    pub fn on_change(self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self { TextArea(self.0.on_change(f), self.1, self.2) }
    /// As [`TextField::on_key_preview`]; it sees Return before the area breaks the line.
    pub fn on_key_preview(self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self { TextArea(self.0.on_key_preview(f), self.1, self.2) }
    /// As [`TextField::label`].
    pub fn label(self, label: impl Into<String>) -> Self { TextArea(self.0.label(label), self.1, self.2) }
    /// As [`TextField::on_paste`].
    pub fn on_paste(self, f: impl Fn(&mut S, &rune::ClipboardContent, &mut Tx) -> bool + 'static) -> Self { TextArea(self.0.on_paste(f), self.1, self.2) }
    /// The area, drawn from `edit`. `s` keeps the scroll offset (`HasScrolls`), and `cx` gives the
    /// display's scale, which Compose's line spacing depends on, and the area's last layout.
    #[track_caller]
    pub fn view(self, s: &S, cx: &Cx<S>, t: &Theme, edit: &TextEdit) -> El where S: HasScrolls {
        let TextArea(mut f, keys, style) = self;
        let scale = cx.env().scale;
        f.scale = scale;
        let style = style.unwrap_or_else(|| t.scrollbar.system_style(cx));
        let m = &t.text_area.metrics;
        let (p, b) = (&m.content_padding, m.border_width);
        // Jewel's `calculatePaddings`: while the text can scroll, its end keeps room for the
        // scrollbar too.
        // Jewel scrolls the text field inside the border and the content padding, which stay
        // still: the viewport is that far in from the area's edges.
        let along = 2.0 * b + p.top + p.bottom;
        let (viewport, content) = (cx.layout_size(&keys.container), cx.layout_size(&keys.content));
        let can_scroll = matches!((viewport, content), (Some(v), Some(c)) if c[1] - (v[1] - along) > 0.25);
        let end = p.end + if can_scroll { scrollbar_content_safe_padding(&style) } else { 0.0 };
        let edges = [b + p.start, b + p.top, b + end, b + p.bottom];
        // The text is at least as tall as the viewport, so a press anywhere in it reaches the input.
        let min_h = viewport.map_or(0.0, |v| (v[1] - along).max(0.0));
        let wrap = |input: El| {
            let content = col().w_full().min_h(min_h).child(input);
            text_area_scrollable_container(s, cx, t, scale, keys.clone(), &style, edges, content)
        };
        field(s, t, f, edit, None, Some(&wrap))
    }
}

/// The field `key` is not pressed any more.
fn end_press<S: HasIx>(s: &mut S, key: &UiKey) {
    let pressed = &mut s.ix_mut().field_pressed;
    if pressed.as_ref() == Some(key) { *pressed = None }
}

/// Calls a field's change hook with its text.
fn changed<S>(s: &mut S, access: &Access<S>, change: &Change<S>, tx: &mut Tx) {
    let text = access(s).text.clone();
    change(s, &text, tx);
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
    use crate::ruwel::AccessibilityValue;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, Key, KeyEvent, Mods, col};

    #[derive(Default)]
    struct S { ix: Ix, edit: TextEdit }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        col().padding(8.0).child(text_field(s, &Theme::light(), "tf", &s.edit, "Name", true, |s: &mut S| &mut s.edit).w(160.0))
    }

    /// The selection has square corners, and the same colour and box, to half a pixel, with the focus and without it, as in Compose.
    #[test]
    fn a_selection_has_the_same_square_box_with_and_without_the_focus() {
        let boxes = |focused: bool| {
            let mut state = S { edit: TextEdit::new("Ruwel"), ..Default::default() };
            state.edit.set_selection(1, 4);
            let mut rt = rune::Runtime::new(state, view, (200.0, 60.0), Env::new(true, 2.0));
            rt.frame(0.0);
            if focused {
                rt.update(|_, tx| tx.focus("tf", false));
                rt.frame(0.05);
                rt.update(|s, _| s.edit.set_selection(1, 4));
                for i in 1..4 { rt.frame(i as f64 * 0.1); }
            }
            assert_eq!(rt.state.edit.focused, focused);
            rt.frame_snapshot(0.5).snapshot.commands.iter().filter_map(|c| match c {
                rune::PaintCommand::Fill { role: "selection" | "highlight", shape, color, .. } => Some((shape.rect, shape.radii, *color)),
                _ => None,
            }).collect::<Vec<_>>()
        };
        // Rune puts the edges of a selection on whole pixels, and those of a highlight where the letters are.
        let (focused, unfocused) = (boxes(true), boxes(false));
        let ([(a, corners, color)], [(b, corners_b, color_b)]) = (&focused[..], &unfocused[..]) else { panic!("{focused:?} {unfocused:?}") };
        assert_eq!((corners, corners_b, color), (&[0.0; 4], &[0.0; 4], color_b));
        let edges = |r: &[f32; 4]| [r[0], r[1], r[0] + r[2], r[1] + r[3]];
        for (a, b) in edges(a).into_iter().zip(edges(b)) { assert!((a - b).abs() <= 0.25, "half a pixel at a scale of 2: {a} {b}"); }
    }

    #[derive(Default)]
    struct Coloured { ix: Ix, edit: TextEdit, scrolls: crate::ruwel::Scrolls, area: bool, disabled: bool, read_only: bool, gone: bool }
    impl HasIx for Coloured {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasScrolls for Coloured { fn scrolls(&self) -> &crate::ruwel::Scrolls { &self.scrolls } }
    const STATES: [(&str, u32); 5] = [("normal", 0xffff00), ("disabled", 0x00ffff), ("focused", 0x00ff00),
                                        ("pressed", 0xff0000), ("hovered", 0x0000ff)];
    /// A 200 by 60 point field or area at 8, 8, whose background has another colour in each state. The field has a 16 point button at its end.
    fn coloured_view(s: &Coloured, cx: &mut Cx<Coloured>) -> El {
        let mut t = Theme::light();
        let [normal, disabled, focused, pressed, hovered] = STATES.map(|(_, color)| Color::srgb(color));
        for c in [&mut t.text_field.colors, &mut t.text_area.colors] {
            (c.background, c.background_disabled, c.background_focused, c.background_pressed, c.background_hovered) = (normal, Some(disabled), focused, pressed, hovered);
        }
        fn edit(s: &mut Coloured) -> &mut TextEdit { &mut s.edit }
        let root = col().padding(8.0);
        if s.gone { return root }
        root.child(if s.area {
            let bar = t.scrollbar.style(crate::ruwel::theme::ScrollbarPlatform::MacOs, crate::ruwel::theme::VisibilityKind::AlwaysVisible,
                crate::ruwel::theme::TrackClickBehavior::NextPage);
            TextArea::new(ScrollKeys { container: "f".into(), content: "f_content".into(), scrollbar: "f_scrollbar".into() }).scrollbar(bar)
                .enabled(!s.disabled).read_only(s.read_only).on_edit(edit).view(s, cx, &t, &s.edit).w(200.0).h(60.0)
        } else {
            let button = crate::ruwel::interactive::<Coloured>(el().key("button").size(16.0, 16.0).on_press(|_: &mut Coloured| {}), "button", true);
            TextField::new("f").enabled(!s.disabled).read_only(s.read_only).trailing(button).on_edit(edit).view(s, &t, &s.edit).w(200.0).h(60.0)
        })
    }
    fn coloured(s: Coloured) -> rune::Runtime<Coloured> {
        let mut rt = crate::ruwel::fonts::runtime(s, coloured_view, (300.0, 200.0), Env::new(false, 2.0));
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        rt
    }
    /// The state whose colour the field has.
    fn look(rt: &mut rune::Runtime<Coloured>) -> &'static str {
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        let fill = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("f")).unwrap().fill;
        STATES.iter().find(|(_, color)| Color::srgb(*color) == fill).unwrap_or_else(|| panic!("{fill:?}")).0
    }
    const IN: (f32, f32) = (120.0, 38.0);
    const OUT: (f32, f32) = (280.0, 180.0);

    /// A field with text takes the focus as the button goes down. An empty one takes it as the button comes up inside it, as in
    /// Compose, where only a tap focuses it, and a drag out of it doesn't (#292).
    #[test]
    fn an_empty_field_takes_the_focus_when_the_press_comes_up_in_it() {
        for area in [false, true] { for (text, up, expected) in [("Ruwel", IN, (true, true)), ("", IN, (false, true)), ("", OUT, (false, false))] {
            let mut rt = coloured(Coloured { area, edit: TextEdit::new(text), ..Default::default() });
            rt.pointer_move(IN.0, IN.1);
            rt.pointer_down(IN.0, IN.1);
            rt.frame(0.1);
            let down = rt.state.edit.focused;
            rt.pointer_move(up.0, up.1);
            rt.pointer_up(up.0, up.1);
            rt.frame(0.2);
            assert_eq!((down, rt.state.edit.focused), expected, "area {area}, {text:?}, up at {up:?}");
        } }
    }

    /// A tap of a finger focuses a field, empty or not, and asks for the software keyboard.
    #[test]
    fn a_touch_tap_focuses_a_field_and_asks_for_the_keyboard() {
        for area in [false, true] { for text in ["Ruwel", ""] {
            let mut rt = coloured(Coloured { area, edit: TextEdit::new(text), ..Default::default() });
            rt.touch(1, rune::TouchPhase::Started, IN.0, IN.1, 1.0);
            rt.touch(1, rune::TouchPhase::Ended, IN.0, IN.1, 1.05);
            rt.frame(0.0);
            assert_eq!((rt.state.edit.focused, rt.core_mut().take_field_tap()), (true, true), "area {area}, {text:?}");
        } }
    }

    /// The place where the button comes up decides the focus of an empty field, not where the pointer is when the frame runs.
    #[test]
    fn an_empty_field_looks_at_the_place_of_the_release() {
        for area in [false, true] { for (up, then) in [(IN, OUT), (OUT, IN)] {
            let mut rt = coloured(Coloured { area, ..Default::default() });
            rt.pointer_move(IN.0, IN.1);
            rt.pointer_down(IN.0, IN.1);
            rt.frame(0.1);
            rt.pointer_up(up.0, up.1);
            rt.pointer_move(then.0, then.1);
            rt.frame(0.1);
            assert_eq!(rt.state.edit.focused, up == IN, "area {area}, up at {up:?}, then {then:?}");
        } }
    }

    /// As Jewel's `InputField`, measured in 0.42 with these steps. A drag outside sends Rune's elements no moves, so there
    /// Ruwel keeps the look until the button comes up (docs/text-fields.md).
    #[test]
    fn a_field_has_the_colours_of_the_pointer_over_it() {
        for area in [false, true] { for read_only in [false, true] { for text in ["Ruwel", ""] {
            let what = format!("area {area}, read only {read_only}, {text:?}");
            let mut rt = coloured(Coloured { area, read_only, edit: TextEdit::new(text), ..Default::default() });
            assert_eq!(look(&mut rt), "normal", "{what}");
            rt.pointer_move(IN.0, IN.1);
            assert_eq!(look(&mut rt), "hovered", "{what}");
            rt.pointer_down(IN.0, IN.1);
            assert_eq!(look(&mut rt), "pressed", "{what}: down");
            // With text, the first move begins a selection, which is no press any more.
            rt.pointer_move(IN.0 + 1.0, IN.1);
            assert_eq!(look(&mut rt), if text.is_empty() { "pressed" } else { "hovered" }, "{what}: a move with the button down");
            rt.pointer_up(IN.0 + 1.0, IN.1);
            assert_eq!(look(&mut rt), "hovered", "{what}: up");
            rt.pointer_move(OUT.0, OUT.1);
            assert_eq!(look(&mut rt), "focused", "{what}: away");
            rt.pointer_move(IN.0, IN.1);
            assert_eq!(look(&mut rt), "hovered", "{what}: back, with the focus");
            rt.pointer_down(IN.0, IN.1);
            rt.pointer_move(OUT.0, OUT.1);
            rt.pointer_up(OUT.0, OUT.1);
            assert_eq!(look(&mut rt), "focused", "{what}: up outside");
        } } }
    }

    #[test]
    fn a_button_in_a_field_leaves_the_field_hovered() {
        let mut rt = coloured(Coloured { edit: TextEdit::new("Ruwel"), ..Default::default() });
        let b = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("button")).unwrap().rect;
        let (x, y) = (b[0] + 8.0, b[1] + 8.0);
        rt.pointer_move(x, y);
        assert_eq!((look(&mut rt), rt.state.ix.hovered.as_deref()), ("hovered", Some("button")));
        rt.pointer_down(x, y);
        assert_eq!((look(&mut rt), rt.state.ix.pressed.as_deref()), ("hovered", Some("button")));
        rt.pointer_up(x, y);
        rt.pointer_move(IN.0, IN.1);
        assert_eq!((look(&mut rt), rt.state.ix.hovered.as_deref()), ("hovered", None));
    }

    /// The pointer stays where it is, so a field that comes back under it is hovered again only when it moves.
    #[test]
    fn a_field_that_goes_or_is_disabled_forgets_the_pointer() {
        let disable: fn(&mut Coloured, bool) = |s, on| s.disabled = on;
        let remove: fn(&mut Coloured, bool) = |s, on| s.gone = on;
        for area in [false, true] { for change in [disable, remove] { for held in [false, true] {
            let mut rt = coloured(Coloured { area, edit: TextEdit::new("Ruwel"), ..Default::default() });
            rt.pointer_move(IN.0, IN.1);
            if held { rt.pointer_down(IN.0, IN.1); }
            assert_eq!(look(&mut rt), if held { "pressed" } else { "hovered" });
            rt.update(|s, _| change(s, true));
            for _ in 0..4 { rt.frame(1.0 / 60.0); }
            if !rt.state.gone { assert_eq!(look(&mut rt), "disabled"); }
            if held { rt.pointer_up(OUT.0, OUT.1); }
            rt.pointer_move(OUT.0, OUT.1);
            for _ in 0..4 { rt.frame(1.0 / 60.0); }
            rt.update(|s, _| { change(s, false); s.edit.focused = false });
            assert_eq!(look(&mut rt), "normal", "area {area}, held {held}");
        } } }
    }

    /// Jewel's scrollbar is in the area's text field, whose pointer input sees the press too. Measured in 0.42.
    #[test]
    fn a_press_on_an_area_s_scrollbar_focuses_the_area() {
        let text = (1..=30).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let mut rt = coloured(Coloured { area: true, edit: TextEdit::new(text), ..Default::default() });
        let bar = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("f_scrollbar")).unwrap().rect;
        let (x, y) = (bar[0] + bar[2] / 2.0, bar[1] + bar[3] - 3.0);
        rt.pointer_move(x, y);
        assert_eq!(look(&mut rt), "hovered");
        rt.pointer_down(x, y);
        assert_eq!((look(&mut rt), rt.state.edit.focused), ("pressed", true));
        rt.pointer_up(x, y);
        assert_eq!(look(&mut rt), "hovered");
        assert_eq!(rt.state.scrolls.offset("f"), 50.0, "a page further, and not to the caret, which is at the end of the text");
    }

    /// The button can go up anywhere, also outside the window, and in an app that Rune's own host shows the popups of.
    #[test]
    fn a_press_on_an_area_s_scrollbar_ends_outside_the_window_too() {
        for connect in [false, true] {
            let app = crate::ruwel::fonts::app_with_patches(rune::AppSpec::new("area", (300.0, 200.0), Coloured::default, coloured_view))
                .init(|| Coloured { area: true, edit: TextEdit::new("line\n".repeat(30)), ..Default::default() });
            let app = if connect { crate::ruwel::shared_popup::connect(app) } else { app };
            let mut rt = app.headless_runtime((300.0, 200.0), Env::new(false, 2.0));
            for _ in 0..4 { rt.frame(1.0 / 60.0); }
            let bar = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("f_scrollbar")).unwrap().rect;
            let (x, y) = (bar[0] + bar[2] / 2.0, bar[1] + bar[3] - 3.0);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            assert_eq!(look(&mut rt), "pressed", "connected: {connect}");
            rt.pointer_move(-20.0, -20.0);
            assert_eq!(look(&mut rt), "pressed", "connected: {connect}");
            rt.pointer_up(-20.0, -20.0);
            assert_eq!(look(&mut rt), "focused", "connected: {connect}");
        }
    }

    #[test]
    fn the_pointer_builds_the_view_of_a_field_only_as_it_enters_and_leaves() {
        thread_local! { static BUILT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
        fn counted(s: &S, cx: &mut Cx<S>) -> El { BUILT.set(BUILT.get() + 1); view(s, cx) }
        let mut rt = rune::Runtime::new(S { edit: TextEdit::new("Ruwel"), ..Default::default() }, counted, (300.0, 100.0), Env::new(false, 2.0));
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        let mut built = |x: f32| { BUILT.set(0); rt.pointer_move(x, 20.0); for _ in 0..4 { rt.frame(1.0 / 60.0); } BUILT.get() };
        // As for each Ruwel control, the second one is for the handler that forgets the hover (`interaction::forgets`).
        assert_eq!(built(30.0), 2, "it enters");
        for x in [31.0, 50.0, 90.0] { assert_eq!(built(x), 0, "it moves inside"); }
        assert_eq!(built(250.0), 1, "it leaves");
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
            c = c.child(f.view(s, &t, edit).w(160.0));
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
        col().padding(8.0).child(f.view(s, &Theme::light(), &s.edit).w(160.0))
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

    /// The placeholder names the text that gets the focus, for a screen reader, also when there is text. It is no text of its own there.
    #[test]
    fn the_placeholder_names_the_text_that_gets_the_focus() {
        fn named(node: &serde_json::Value, out: &mut Vec<String>) {
            if ["name", "value", "label"].iter().any(|k| node[k] == "Your name") { out.push(node["role"].as_str().unwrap_or_default().to_owned()) }
            node["children"].as_array().into_iter().flatten().for_each(|c| named(c, out));
        }
        let mut rt = empty_runtime();
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        // Jewel's field has the placeholder for its name only while it is empty.
        for typed in ["", "A"] {
            rt.paste(typed);
            rt.frame(1.0);
            let mut found = Vec::new();
            named(&rt.accessibility_value(), &mut found);
            assert_eq!(found, ["text-input"], "with the text {typed:?}");
        }
    }

    /// A screen reader stays on the text while the user types: the text is the same node with the placeholder and without it.
    #[test]
    fn the_text_is_the_same_node_when_the_placeholder_goes() {
        let mut rt = empty_runtime();
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0);
        let before = rt.accessibility_tree().focus;
        rt.paste("A");
        rt.frame(1.0);
        assert_eq!(rt.accessibility_tree().focus, before);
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
            col().padding(8.0).child(f.view(s, &Theme::light(), &s.edit).w(160.0))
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

    /// A label names the text that gets the focus, also when there is text in it.
    #[test]
    fn a_label_names_the_text() {
        fn labelled(s: &S, _: &mut Cx<S>) -> El { col().child(TextField::new("tf").placeholder("Ann").label("Your name").on_edit(|s: &mut S| &mut s.edit).view(s, &Theme::light(), &s.edit)) }
        fn inputs(node: &serde_json::Value, found: &mut Vec<String>) {
            let says = |k: &str| node.get(k).and_then(|v| v.as_str()).unwrap_or_default();
            if says("role").ends_with("input") { found.push(says("name").to_owned()) }
            for c in node.get("children").and_then(|v| v.as_array()).into_iter().flatten() { inputs(c, found) }
        }
        for text in ["", "Bo"] {
            let mut rt = crate::ruwel::fonts::runtime(S { edit: TextEdit::new(text), ..S::default() }, labelled, (200.0, 60.0), Env::new(false, 2.0));
            rt.frame(0.0);
            let mut found = vec![];
            inputs(&rt.accessibility_value(), &mut found);
            assert_eq!(found, ["Your name"]);
        }
    }

    /// `on_paste` gets images and files with the text that comes with them, and text that it leaves goes into the field.
    /// A read-only or disabled field takes no paste.
    #[test]
    fn a_paste_hook_sees_images_and_files() {
        #[derive(Default)]
        struct Pastes { ix: Ix, scrolls: crate::ruwel::scrollable_container::Scrolls, edit: TextEdit, area: bool, locked: [bool; 2], seen: Vec<(usize, bool, String)> }
        impl HasIx for Pastes {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        impl HasScrolls for Pastes { fn scrolls(&self) -> &crate::ruwel::scrollable_container::Scrolls { &self.scrolls } }
        fn pastes_view(s: &Pastes, cx: &mut Cx<Pastes>) -> El {
            let t = Theme::light();
            fn edit(s: &mut Pastes) -> &mut TextEdit { &mut s.edit }
            let [read_only, disabled] = s.locked;
            let seen = |s: &mut Pastes, content: &rune::ClipboardContent, _: &mut Tx| {
                s.seen.push((content.files().len(), content.image().is_some(), content.text().to_owned()));
                !content.files().is_empty() || content.image().is_some()
            };
            let field = if s.area {
                TextArea::new(NOTES).read_only(read_only).enabled(!disabled).on_edit(edit).on_paste(seen).view(s, cx, &t, &s.edit).h(64.0)
            } else {
                TextField::new("f").read_only(read_only).enabled(!disabled).on_edit(edit).on_paste(seen).view(s, &t, &s.edit)
            };
            col().padding(8.0).child(field.w(160.0))
        }
        for area in [false, true] {
            for locked in [[false, false], [true, false], [false, true]] {
                let mut rt = crate::ruwel::fonts::runtime(Pastes { area, locked, ..Pastes::default() }, pastes_view, (200.0, 100.0), Env::new(false, 2.0));
                rt.frame(0.0);
                rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
                rt.frame(1.0 / 60.0);
                let image = rune::ClipboardImage::from_rgba(1, 1, &[255; 4]).unwrap();
                rt.paste_content(rune::ClipboardContent::new("a.txt").with_files(vec!["/a.txt".into()]));
                rt.paste_content(rune::ClipboardContent::new("").with_image(image));
                rt.paste("text");
                rt.frame(2.0 / 60.0);
                if locked == [false, false] {
                    assert_eq!(rt.state.seen, [(1, false, "a.txt".to_owned()), (0, true, String::new()), (0, false, "text".to_owned())]);
                    assert_eq!(rt.state.edit.text, "text");
                } else {
                    assert!(rt.state.seen.is_empty() && rt.state.edit.text.is_empty(), "{locked:?} {:?}", rt.state.seen);
                }
            }
        }
    }

    /// `on_change` runs once for each edit that changes the text, and for no other key (#444). The
    /// text area's own Return and Tab count too, and the app's changes don't.
    #[test]
    fn on_change_runs_once_for_each_edit() {
        #[derive(Default)]
        struct Changes { ix: Ix, scrolls: crate::ruwel::scrollable_container::Scrolls, edit: TextEdit, area: bool, read_only: bool, seen: Vec<String> }
        impl HasIx for Changes {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        impl HasScrolls for Changes {
            fn scrolls(&self) -> &crate::ruwel::scrollable_container::Scrolls { &self.scrolls }
        }
        fn changes_view(s: &Changes, cx: &mut Cx<Changes>) -> El {
            let t = Theme::light();
            let seen = |s: &mut Changes, text: &str, _: &mut Tx| {
                assert_eq!(s.edit.text, text);
                s.seen.push(text.into());
            };
            let field = if s.area {
                TextArea::new(NOTES).read_only(s.read_only).on_edit(|s: &mut Changes| &mut s.edit).on_change(seen).view(s, cx, &t, &s.edit).h(64.0)
            } else {
                TextField::new("f").read_only(s.read_only).on_edit(|s: &mut Changes| &mut s.edit).on_change(seen).view(s, &t, &s.edit)
            };
            col().padding(8.0).child(field.w(160.0))
        }
        for (area, read_only) in [(false, false), (true, false), (false, true), (true, true)] {
            let s = Changes { edit: TextEdit::new("ab"), area, read_only, ..Changes::default() };
            let mut rt = crate::ruwel::fonts::runtime(s, changes_view, (200.0, 100.0), Env::new(false, 2.0));
            rt.frame(0.0);
            let key = |rt: &mut rune::Runtime<Changes>, key, cmd| {
                rt.key(KeyEvent { key, mods: Mods { cmd, ctrl: cmd && !cfg!(target_os = "macos"), ..Mods::default() } });
                rt.frame(1.0 / 60.0);
                std::mem::take(&mut rt.state.seen)
            };
            let (none, edits): (Vec<String>, _) = (Vec::new(), !read_only);
            let when = |yes: bool, text: &str| if yes { vec![text.to_string()] } else { Vec::new() };
            assert_eq!(key(&mut rt, Key::Tab, false), none, "the focus");
            assert_eq!(key(&mut rt, Key::Text("c".into()), false), when(edits, "abc"), "typing");
            assert_eq!(key(&mut rt, Key::Left, false), none, "the caret");
            assert_eq!(key(&mut rt, Key::Right, false), none, "the caret");
            assert_eq!(key(&mut rt, Key::Delete, false), none, "nothing to delete");
            assert_eq!(key(&mut rt, Key::Backspace, false), when(edits, "ab"), "deleting");
            rt.paste("de");
            rt.frame(1.0 / 60.0);
            assert_eq!(std::mem::take(&mut rt.state.seen), when(edits, "abde"), "a paste");
            assert_eq!(key(&mut rt, Key::Command('z'), true), when(edits, "ab"), "undo");
            assert_eq!(key(&mut rt, Key::Command('a'), true), none, "select all");
            assert_eq!(key(&mut rt, Key::Command('x'), true), when(edits, ""), "a cut");
            assert_eq!(key(&mut rt, Key::Enter, false), when(edits && area, "\n"), "Return");
            if area && edits {
                assert_eq!(key(&mut rt, Key::Tab, false), when(true, "\n\t"), "Tab");
            }
            rt.update(|s, _| s.edit.replace_text("the app's"));
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.seen, none, "the app's change");
        }
    }

    /// Home and End go to the ends of the caret's line, also where the text wraps, and with Shift or
    /// Command to the ends of the text on macOS, where Ctrl and Alt stop them. Measured in Jewel's text area with the same text and width.
    #[test]
    fn home_and_end_in_an_area_go_where_jewels_do() {
        fn area<const READ_ONLY: bool>(s: &Area, cx: &mut Cx<Area>) -> El {
            col().child(TextArea::new(NOTES).read_only(READ_ONLY).on_edit(|s: &mut Area| &mut s.edit).view(s, cx, &Theme::light(), &s.edit).w(104.0).min_w(104.0).h(200.0))
        }
        let (home, end) = (Key::Home, Key::End);
        let (none, shift, cmd) = (Mods::default(), Mods { shift: true, ..Mods::default() }, Mods { cmd: true, ..Mods::default() });
        let line = |mac, other| if cfg!(target_os = "macos") { mac } else { other };
        for view in [area::<false>, area::<true>] {
            // The second line wraps after "Second has " and after "many words ".
            let s = Area { edit: TextEdit::new("First\nSecond has many words that wrap\nThird"), ..Area::default() };
            let mut rt = crate::ruwel::fonts::runtime(s, view, (200.0, 220.0), Env::new(false, 2.0));
            rt.frame(0.0);
            rt.key(KeyEvent { key: Key::Tab, mods: none });
            let mut go = |(from, key, mods): ((usize, usize), &Key, Mods)| {
                rt.update(move |s, _| (s.edit.anchor, s.edit.focus) = from);
                rt.frame(1.0 / 60.0);
                rt.key(KeyEvent { key: key.clone(), mods });
                rt.frame(1.0 / 60.0);
                (rt.state.edit.anchor, rt.state.edit.focus)
            };
            assert_eq!(go(((15, 15), &home, none)), (6, 6));
            assert_eq!(go(((20, 20), &home, none)), (17, 17));
            assert_eq!(go(((30, 30), &end, none)), (37, 37));
            // From the start or the end of a selection, whichever way it was made.
            assert_eq!(go(((20, 33), &home, none)), (17, 17));
            assert_eq!(go(((33, 20), &end, none)), (37, 37));
            assert_eq!(go(((15, 15), &home, shift)), (15, line(0, 6)));
            assert_eq!(go(((30, 30), &end, shift)), (30, line(43, 37)));
            // The key before doesn't matter.
            assert_eq!(go(((15, 15), &home, none)), (6, 6));
            if cfg!(target_os = "macos") {
                assert_eq!(go(((15, 15), &home, cmd)), (0, 0));
                assert_eq!(go(((15, 15), &end, cmd)), (43, 43));
                for ignored in [Mods { ctrl: true, ..none }, Mods { alt: true, ..none }, Mods { ctrl: true, ..shift }, Mods { alt: true, ..shift }] {
                    assert_eq!(go(((15, 15), &home, ignored)), (15, 15), "{ignored:?}");
                    assert_eq!(go(((15, 15), &end, ignored)), (15, 15), "{ignored:?}");
                }
            } else {
                assert_eq!(go(((15, 15), &home, Mods { ctrl: true, ..none })), (0, 0));
                assert_eq!(go(((15, 15), &end, Mods { ctrl: true, ..none })), (43, 43));
            }
        }
    }

    #[derive(Default)]
    struct Two { ix: Ix, a: TextEdit, b: TextEdit }
    impl HasIx for Two {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// A press on a field's slot moves the focus to it in the frame the press comes up in, as a
    /// press on its text does: the field that had the focus loses it in that frame, not the next
    /// (on screen, the frame in between was captured with both fields focused). Tab then goes on
    /// from the field the slot belongs to.
    #[test]
    fn a_press_on_a_slot_moves_the_focus_in_the_same_frame() {
        fn two_view(s: &Two, _: &mut Cx<Two>) -> El {
            let t = Theme::light();
            let a = TextField::new("a").on_edit(|s: &mut Two| &mut s.a).view(s, &t, &s.a).w(160.0);
            let b = TextField::new("b").trailing(el().key("unit").size(16.0, 16.0)).on_edit(|s: &mut Two| &mut s.b).view(s, &t, &s.b).w(160.0);
            col().padding(8.0).gap(8.0).role("none").on_press(|_: &mut Two| {}).preserve_focus_on_press(true).child(a).child(b)
        }
        let s = Two { a: TextEdit::new("first"), b: TextEdit::new("12"), ..Two::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, two_view, (200.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.a.focused && !rt.state.b.focused);
        let (x, y) = rt.find("unit").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(2.0 / 60.0);
        assert!(!rt.state.a.focused && rt.state.b.focused, "the focus moved in the press's frame");
        let els = rt.elements();
        let focused: Vec<_> = els.iter().filter(|e| e.focused).map(|e| e.path.clone()).collect();
        assert_eq!(focused.len(), 1, "{focused:?}");
        assert!(focused[0].contains("/b/"), "{focused:?}");
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(3.0 / 60.0);
        assert!(rt.state.a.focused && !rt.state.b.focused, "Shift+Tab goes back from the slot's field");
    }

    /// The focus moves at once, as in Int UI: a press on a slot, a press on the text and Tab start
    /// no paint animation, so the field that had the focus loses its focus outline in that frame.
    /// Animated, the outline faded out over the next frames and the gate's capture caught the old
    /// field's border tinted blue (#451).
    #[test]
    fn the_focus_moves_without_animating() {
        fn two_view(s: &Two, _: &mut Cx<Two>) -> El {
            let t = Theme::light();
            let a = TextField::new("a").on_edit(|s: &mut Two| &mut s.a).view(s, &t, &s.a).w(160.0);
            let b = TextField::new("b").trailing(el().key("unit").size(16.0, 16.0)).on_edit(|s: &mut Two| &mut s.b).view(s, &t, &s.b).w(160.0);
            col().padding(8.0).gap(8.0).role("none").on_press(|_: &mut Two| {}).preserve_focus_on_press(true).child(a).child(b)
        }
        let s = Two { a: TextEdit::new("first"), b: TextEdit::new("12"), ..Two::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, two_view, (200.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.frame(2.0 / 60.0);
        assert!(rt.state.a.focused);
        assert!(!rt.scene.store().running(), "Tab animates nothing");
        rt.frame(1.0);
        let (x, y) = rt.find("unit").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 + 1.0 / 60.0);
        rt.frame(1.0 + 2.0 / 60.0);
        assert!(rt.state.b.focused);
        assert!(!rt.scene.store().running(), "a press on a slot animates nothing");
        rt.frame(2.0);
        let (x, y) = rt.find("a").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(2.0 + 1.0 / 60.0);
        rt.frame(2.0 + 2.0 / 60.0);
        assert!(rt.state.a.focused);
        assert!(!rt.scene.store().running(), "a press on the text animates nothing");
    }

    /// A press on a slot hides a tooltip shown around the field, as a press on its text does.
    #[test]
    fn a_press_on_a_slot_hides_the_fields_tooltip() {
        use crate::ruwel::tooltip::{TooltipState, tooltip_area};
        #[derive(Default)]
        struct App { ix: Ix, tip: TooltipState, edit: TextEdit }
        impl HasIx for App {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &App, _: &mut Cx<App>) -> El {
            let t = Theme::light();
            let f = TextField::new("field").leading(el().key("icon").size(16.0, 16.0)).on_edit(|s: &mut App| &mut s.edit)
                .view(s, &t, &s.edit).w(160.0);
            col().padding(16.0).child(tooltip_area(&t.tooltip, |s: &mut App| &mut s.tip, f))
        }
        fn poll(s: &mut App, clock: f64, tx: &mut rune::Tx) -> bool {
            let (c, next) = s.tip.poll(&Theme::light().tooltip, clock, s.ix.presses);
            if let Some(at) = next { tx.wake_at(at) }
            c
        }
        let mut rt = crate::ruwel::fonts::runtime(App { edit: TextEdit::new("query"), ..App::default() }, view, (240.0, 120.0), Env::new(false, 2.0));
        rt.poll = Some(poll);
        let wait = |rt: &mut rune::Runtime<App>, secs: f64| for _ in 0..(secs * 60.0).round() as u32 { rt.frame(1.0 / 60.0); };
        wait(&mut rt, 0.1);
        let (x, y) = rt.find("icon").unwrap();
        rt.pointer_move(x, y);
        wait(&mut rt, 1.0);
        assert!(rt.state.tip.visible(rt.state.ix.presses), "the tooltip shows over the slot");
        rt.pointer_down(x, y);
        wait(&mut rt, 0.1);
        assert!(!rt.state.tip.visible(rt.state.ix.presses), "the press on the slot hid it");
        rt.pointer_up(x, y);
        wait(&mut rt, 0.1);
    }

    #[derive(Default)]
    struct Clear { ix: Ix, edit: TextEdit, clears: u32 }
    impl HasIx for Clear {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// A press on a button in the trailing slot is the button's: it runs, and the field doesn't
    /// take the focus from it first. A press on a plain slot focuses the field.
    #[test]
    fn a_button_in_a_slot_keeps_its_press() {
        fn clear_view(s: &Clear, _: &mut Cx<Clear>) -> El {
            let clear = row().key("clear").role("button").label("Clear").focusable(true).size(16.0, 16.0)
                .on_press(|s: &mut Clear| { s.clears += 1; s.edit = TextEdit::new("") });
            let f = TextField::new("search").leading(el().key("icon").size(16.0, 16.0)).trailing(clear)
                .on_edit(|s: &mut Clear| &mut s.edit);
            col().padding(8.0).child(f.view(s, &Theme::light(), &s.edit).w(160.0))
        }
        let s = Clear { edit: TextEdit::new("query"), ..Clear::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, clear_view, (200.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let click = |rt: &mut rune::Runtime<Clear>, key: &str, t: f64| {
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(t);
            rt.pointer_up(x, y);
            rt.frame(t + 1.0 / 60.0);
            rt.frame(t + 2.0 / 60.0);
        };
        click(&mut rt, "clear", 0.1);
        assert_eq!((rt.state.clears, rt.state.edit.text.as_str()), (1, ""));
        assert!(!rt.state.edit.focused, "the field didn't take the button's press");
        click(&mut rt, "icon", 0.2);
        assert!(rt.state.edit.focused, "a press on the plain leading slot focuses the field");
    }

    /// A text area breaks the line on Return, as Jewel's does, where Rune's multi-line field would
    /// submit, and it is a multi-line input for assistive technology.
    #[derive(Default)]
    struct Area { ix: Ix, edit: TextEdit, scrolls: crate::ruwel::Scrolls }
    impl HasIx for Area {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasScrolls for Area { fn scrolls(&self) -> &crate::ruwel::Scrolls { &self.scrolls } }
    const NOTES: ScrollKeys = ScrollKeys { container: crate::ruwel::UiKey::lit("notes"), content: crate::ruwel::UiKey::lit("notes_content"), scrollbar: crate::ruwel::UiKey::lit("notes_scrollbar") };
    /// A 160 by 64 point area keyed `notes`, with macOS's always visible scrollbar.
    fn area_view(s: &Area, cx: &mut Cx<Area>) -> El {
        let t = Theme::light();
        let bar = t.scrollbar.style(crate::ruwel::theme::ScrollbarPlatform::MacOs, crate::ruwel::theme::VisibilityKind::AlwaysVisible,
            crate::ruwel::theme::TrackClickBehavior::JumpToSpot);
        col().padding(8.0).child(TextArea::new(NOTES).scrollbar(bar).on_edit(|s: &mut Area| &mut s.edit).view(s, cx, &t, &s.edit).w(160.0).h(64.0))
    }
    fn area_runtime(text: &str) -> rune::Runtime<Area> {
        let s = Area { edit: TextEdit::new(text), ..Area::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, area_view, (200.0, 100.0), Env::new(false, 2.0));
        for i in 0..4 { rt.frame(f64::from(i) / 60.0); }
        rt
    }
    fn has(rt: &rune::Runtime<Area>, key: &str) -> bool { rt.elements().iter().any(|e| e.key.as_deref() == Some(key)) }

    /// Text taller than the area scrolls: the scrollbar shows only then, and the caret stays in view
    /// after Return at the end of the last line, which leaves the area scrolled to its end (#452).
    #[test]
    fn a_long_text_area_scrolls_and_follows_the_caret() {
        let mut rt = area_runtime("one");
        assert!(!has(&rt, "notes_scrollbar"), "short text shows no scrollbar");
        let mut rt2 = area_runtime(&(1..=8).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"));
        assert!(has(&rt2, "notes_scrollbar"), "text taller than the area shows the scrollbar");
        assert_eq!(rt2.state.scrolls.offset("notes"), 0.0);
        rt2.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt2.frame(5.0 / 60.0);
        let end = rt2.state.edit.text.len();
        rt2.state.edit.set_caret(end);
        // Return goes through the area's own key handler, which Rune follows the caret after too.
        rt2.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        for i in 6..12 { rt2.frame(f64::from(i) / 60.0); }
        assert!(rt2.state.edit.text.ends_with("line 8\n"), "{:?}", rt2.state.edit.text);
        let rect = |key: &str| rt2.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
        let (content, area) = (rect("notes_content"), rect("notes"));
        assert!(rt2.state.scrolls.offset("notes") > 0.0, "the area scrolled");
        // The new last line, the content's end, is in view above the bottom padding and the border,
        // which stay still, as Jewel's text field scrolls inside them.
        let m = &Theme::light().text_area.metrics;
        let view_bottom = area[1] + area[3] - m.border_width - m.content_padding.bottom;
        assert!(content[1] + content[3] <= view_bottom + 0.5, "the caret's line is in view: {} vs {view_bottom}", content[1] + content[3]);
        rt.frame(1.0);
    }

    /// Down past the area's bottom scrolls just far enough to show the caret's line as Compose
    /// boxes it, a middle line ending 0.5 pt higher than Rune lays it out (`ruwel::wrapping`'s line
    /// boxes, #464): 14.5, 32, 49.5 and 67 points for lines 4 to 7, as Jewel's area in the
    /// text_areas fixture scrolls.
    #[test]
    fn down_reveals_the_caret_s_line_as_compose_boxes_it() {
        let mut rt = area_runtime(&(1..=8).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"));
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("notes")).unwrap().rect;
        rt.pointer_down(r[0] + 40.0, r[1] + 8.0);
        rt.pointer_up(r[0] + 40.0, r[1] + 8.0);
        rt.frame(5.0 / 60.0);
        assert_eq!((rt.state.edit.range().0 <= "line 1".len(), rt.state.scrolls.offset("notes")), (true, 0.0), "the caret is on the first line");
        let mut offsets = Vec::new();
        for i in 0..6 {
            rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
            for f in 0..3 { rt.frame(f64::from(6 + 3 * i + f) / 60.0); }
            offsets.push(rt.state.scrolls.offset("notes"));
        }
        assert_eq!(offsets[2..], [14.5, 32.0, 49.5, 67.0], "{offsets:?}");
    }

    /// A one-line area's caret spans Compose's single line at 1.75x, 28 px, though the text is
    /// laid out at a 30 px middle line and takes a minimum height of 31 px less its margins
    /// (`ruwel::wrapping`): the line box stays inside the height the text shows, not its layout's.
    #[test]
    fn a_one_line_area_s_caret_is_compose_s_single_line_at_1_75x() {
        let s = Area { edit: TextEdit::new("one"), ..Area::default() };
        let mut rt = crate::ruwel::fonts::runtime(s, area_view, (200.0, 100.0), Env::new(false, 1.75));
        for i in 0..4 { rt.frame(f64::from(i) / 60.0); }
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        for i in 4..8 { rt.frame(f64::from(i) / 60.0); }
        let c = Theme::light().default_text_style.compose_lines(1.75).unwrap();
        assert_eq!((c.middle, c.single), (30.0, 28.0));
        let caret = rt.elements().into_iter().find_map(|e| e.caret).expect("a caret");
        assert_eq!((caret[3] * 1.75).round(), c.single, "{caret:?}");
    }

    #[test]
    fn a_text_area_breaks_the_line_on_return() {
        let mut rt = area_runtime("one");
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(5.0 / 60.0);
        rt.key(KeyEvent { key: Key::End, mods: Mods::default() });
        rt.frame(6.0 / 60.0);
        rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        rt.frame(7.0 / 60.0);
        rt.paste("two");
        rt.frame(8.0 / 60.0);
        assert_eq!(rt.state.edit.text, "one\ntwo");
        let tree = rt.accessibility_json().to_string();
        assert!(tree.contains("multiline-text-input"), "{tree}");
    }

    #[test]
    fn outline_of_prefers_error() {
        assert_eq!(Outline::of(true, true), Outline::Error);
        assert_eq!(Outline::of(true, false), Outline::Warning);
        assert_eq!(Outline::of(false, false), Outline::None);
    }

    #[test]
    fn text_field_exposes_single_line_role_and_joins_pasted_lines() {
        fn collect_roles(node: &serde_json::Value, out: &mut Vec<String>) {
            if let Some(r) = node.get("role").and_then(|v| v.as_str()) { out.push(r.to_owned()); }
            if let Some(cs) = node.get("children").and_then(|v| v.as_array()) {
                for c in cs { collect_roles(c, out); }
            }
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (200.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let mut roles = Vec::new();
        collect_roles(&rt.accessibility_value(), &mut roles);
        assert!(roles.iter().any(|r| r == "text-input"), "{roles:?}");
        assert!(!roles.iter().any(|r| r == "multiline-text-input"), "{roles:?}");

        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.paste("hello\nworld");
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent { key: Key::Enter, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(1.0 / 60.0);
        // Compose shows a pasted line break as a space in a single-line field
        // (`SingleLineCodepointTransformation`). Rune puts the space in the text.
        assert_eq!(rt.state.edit.text, "hello world");
    }
}
