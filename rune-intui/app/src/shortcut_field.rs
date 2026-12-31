//! A field that records a shortcut as the user presses it. See `docs/actions.md`.
use ruwel::ruwel::{HasIx, Icons, Theme, icon_button::IconButton, icons::AllIconsKeys, popup, interaction::interactive, text_field::TextField};
use ruwel::ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem, menu_opener, popup_menu};
use ruwel_app_core::{actions::{Os, Shortcut}, keys::{RECORDING, stroke}};
use rune::{Cx, El, Key, KeyEvent, Mods, TextEdit, Tx, col, el, row};

/// The width of the button at the end.
const BUTTON: f32 = 24.0;

/// What the field knows. The app keeps it in its state.
///
/// The field takes every key, also those of the app's shortcuts, except the ones that leave it: Tab, Escape, and Return
/// once there is a shortcut. Its menu adds those.
pub struct ShortcutField {
    key: String,
    os: Os,
    shortcut: Option<Shortcut>,
    menu: MenuButtonState,
}

impl ShortcutField {
    /// `os` is the one of the app's keymap.
    pub fn new(key: impl Into<String>, os: Os) -> Self {
        Self { key: key.into(), os, shortcut: None, menu: MenuButtonState::default() }
    }

    pub fn shortcut(&self) -> Option<&Shortcut> { self.shortcut.as_ref() }

    pub fn set(&mut self, shortcut: Option<Shortcut>) { self.shortcut = shortcut; }

    /// Adds a stroke. A third one starts a new shortcut.
    fn add(&mut self, stroke: Shortcut) {
        let first = self.shortcut.take().filter(|s| !s.as_str().contains(' '));
        self.shortcut = Some(match first {
            Some(first) => Shortcut::parse(&format!("{first} {stroke}")).expect("two strokes are a shortcut"),
            None => stroke,
        });
    }

    /// Records a key press. Returns whether the field took it.
    fn press(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let Mods { ctrl, alt, shift, logo, cmd } = ev.mods;
        let held = ctrl || alt || logo || cmd;
        let leaves = match ev.key {
            Key::Tab => !held,
            Key::Escape => !held && !shift,
            Key::Enter => !held && !shift && self.shortcut.is_some(),
            _ => false,
        };
        if leaves { return false }
        if !tx.key_repeat() && let Some(stroke) = stroke(ev, tx) { self.add(stroke) }
        true
    }

    /// The field. `label` is its name for a screen reader, and `this` and `this_mut` give it from the app's state.
    #[track_caller]
    #[allow(clippy::too_many_arguments)]
    pub fn view<S: HasIx>(&self, s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, label: &str, this: fn(&S) -> &ShortcutField, this_mut: fn(&mut S) -> &mut ShortcutField) -> ShortcutFieldView {
        let placeholder = &t.texts.app.shortcut_field.placeholder;
        let shown = self.shortcut.as_ref().map_or_else(String::new, |shortcut| shortcut.label(self.os));
        // Only the look of a text field. A real one drops Return when its text can't change, and would let an input method write.
        let mut edit = TextEdit::new(shown.as_str());
        edit.focused = s.ix().state(&self.key, true).focused;
        let look = TextField::<S>::new(format!("{}.look", self.key)).placeholder(placeholder.clone()).trailing(el().w(BUTTON)).view(s, t, &edit).w_full().inert().a11y_hidden();
        let end = t.text_field.metrics.content_padding.end;
        // It lies over the look, up to the button. Its preview comes before the window's keymap.
        let field = interactive::<S>(el().key(self.key.as_str()).focusable(true).no_focus_ring(), self.key.clone(), true)
            .role("textbox").label(label).a11y_value(if shown.is_empty() { &**placeholder } else { &shown })
            .key_context(RECORDING).on_key_preview(move |s: &mut S, ev, tx| this_mut(s).press(ev, tx))
            .pin(Some(0.0), Some(0.0), Some(end + BUTTON), Some(0.0));
        let (button, menu) = self.adder(s, cx, t, icons, this, this_mut);
        // Not inside the field, which would record the button's keys.
        let button = col().pin(None, Some(0.0), Some(end), Some(0.0)).center().child(button);
        ShortcutFieldView { field: row().child(look).child(field).child(button), menu }
    }

    /// The button at the end of the field, and its menu while it is open.
    #[track_caller]
    fn adder<S: HasIx>(&self, s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, this: fn(&S) -> &ShortcutField, this_mut: fn(&mut S) -> &mut ShortcutField) -> (El, Option<El>) {
        let texts = &t.texts.app.shortcut_field;
        let key = format!("{}.add", self.key);
        let item = |id: &str, title: String, change: fn(&mut ShortcutField)| {
            let field = self.key.clone();
            MenuEntry::Item(MenuItem::new(format!("{key}.{id}"), title, move |s: &mut S| {
                change(this_mut(s));
                // The menu gives the focus to this one as it closes.
                s.ix_mut().focused_behind = Some(field.clone().into());
            }))
        };
        // As the field shows them, but in words on macOS, where it shows only signs.
        let name = |key: &str, mac: &str| if self.os == Os::MacOs { mac.to_owned() } else { key_named(key).label(self.os) };
        let entries = || vec![
            item("enter", name("enter", &texts.return_key), |f| f.add(key_named("enter"))),
            item("escape", name("escape", &texts.escape_key), |f| f.add(key_named("escape"))),
            item("tab", name("tab", &texts.tab_key), |f| f.add(key_named("tab"))),
            item("shift_tab", name("shift+tab", &texts.shift_tab_keys), |f| f.add(key_named("shift+tab"))),
            MenuEntry::Separator,
            item("clear", texts.clear.to_string(), |f| f.shortcut = None),
        ];
        let mut props = MenuButton::new(key.clone(), texts.add_key.clone(), move |s: &S| &this(s).menu, move |s: &mut S| &mut this_mut(s).menu).props();
        props.focus_anchor_on_close = false;
        let popup = props.key.clone();
        let button = IconButton::new(key.clone(), texts.add_key.clone()).icon(AllIconsKeys::General::Add).on_click(move |s: &mut S| {
            if std::mem::replace(&mut this_mut(s).menu.open, true) { return }
            popup::opened(s, popup.clone());
        }).view(s, t, icons, cx.env().scale);
        let button = menu_opener(button, key.clone(), move |s: &S| this(s).menu.open, &props, entries());
        (button, self.menu.open.then(|| popup_menu(cx, s, t, icons, props, entries())))
    }
}

fn key_named(name: &str) -> Shortcut { Shortcut::parse(name).expect("a key's name is a shortcut") }

/// What [`ShortcutField::view`] makes: the field, and its menu while it is open. Put the menu where the popups of the
/// window, or of the dialog, are.
pub struct ShortcutFieldView {
    pub field: El,
    pub menu: Option<El>,
}
