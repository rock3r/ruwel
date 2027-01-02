//! The showcase's Actions page (#894, #895, #398, #412): menus, buttons and a command palette made from actions, and the page that changes their keymap, over two panes that bind the same ones. Jewel has no
//! list of actions. The page is not in `showcase/`, because hot reload has `actions_missing.rs` in its place.
use ruwel::context_menu::{context_menu, context_menu_area};
use ruwel::menu::{Dismiss, MenuEntry, MenuProps, MenuState};
use ruwel::menu_bar::{BarEntry, BarMenu, MenuBarState, window_bar};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::segmented_control::segmented_control;
use ruwel::{HasIx, Icons, Theme, UiKey, popup};
use ruwel::icons::AllIconsKeys;
use ruwel_app::command_palette::{self, CommandPalette, HasCommandPalette};
use ruwel_app::menu::ActionMenu;
use ruwel_app::keymap_page::{self, HasKeymapPage, KeymapPage};
use ruwel_app::toolbar::ActionToolbar;
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{ClaimKey, Keys, UseKeys};
use ruwel_app_core::palette::RecentActions;
use ruwel_app_core::scope::{BindAction, Binding, DataKey, ProvideData, ReadData};
use rune::{Cx, El, Tx, col, row, text};
use std::rc::Rc;

const BINDINGS: [Binding; 3] = [Binding::Enabled, Binding::Disabled, Binding::Blocking];
const BINDING_BUTTONS: [(UiKey, &str); 3] = [(UiKey::lit("ac_enabled"), "Enabled"), (UiKey::lit("ac_disabled"), "Disabled"), (UiKey::lit("ac_blocking"), "Blocking")];

pub struct ActionsPage<S: 'static> {
    actions: Actions,
    keymap: KeymapPage,
    keys: Keys,
    /// Whether the window has the shortcuts of `keys`.
    installed: bool,
    left: usize,
    ran: Option<String>,
    bar: MenuBarState<S>,
    bar_actions: ActionMenu,
    at: Option<(f32, f32)>,
    menu: MenuState,
    menu_actions: ActionMenu,
    toolbar: ActionToolbar,
    wrap: bool,
    palette: CommandPalette,
}

/// The palette covers the window, so the window's app has it. This is here because hot reload can't use `ruwel-app`.
impl HasCommandPalette for crate::showcase::App {
    fn command_palette(&self) -> &CommandPalette { &self.actions_page().palette }
    fn command_palette_mut(&mut self) -> &mut CommandPalette { &mut self.actions_page_mut().palette }
    fn actions(&self) -> &Actions { &self.actions_page().actions }
    fn keymap(&self) -> &Keymap { self.actions_page().keymap.keymap() }
}

impl HasKeymapPage for crate::showcase::App {
    fn keymap_page(&self) -> &KeymapPage { &self.actions_page().keymap }
    fn keymap_page_mut(&mut self) -> &mut KeymapPage { &mut self.actions_page_mut().keymap }
    fn keymap_changed(&mut self, tx: &mut Tx) {
        let p = self.actions_page_mut();
        p.keys = Keys::new(p.keymap.keymap());
        let keymap = p.keys.rune();
        popup::set_keymap(self, keymap, tx);
    }
}

/// The Keymap page, and its open menus.
pub fn keymap<S: HasKeymapPage>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> (El, Vec<El>) {
    let view = keymap_page::view(s, cx, t, icons);
    let line = |label: String, color| text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(color).wrap();
    let saved = s.keymap_page().user().to_string();
    let page = col().w_full().gap(12.0)
        .child(line("These are the shortcuts of the Actions page. Pick an action to change its own.".into(), t.global_colors.text.info))
        .child(view.page.h(360.0))
        .child(line("What an app saves:".into(), t.global_colors.text.info))
        .child(line(if saved.is_empty() { "nothing yet".into() } else { saved }, t.content_color));
    (page, view.popups)
}

pub trait HasActionsPage: HasIx + Sized + 'static {
    fn actions_page(&self) -> &ActionsPage<Self>;
    fn actions_page_mut(&mut self) -> &mut ActionsPage<Self>;
}

impl<S: 'static> Default for ActionsPage<S> {
    fn default() -> Self {
        let mut actions = Actions::new();
        for action in [
            Action::new("duplicate", "Duplicate").in_group("Edit").with_shortcuts(&["f7"]),
            Action::new("comment", "Comment").in_group("Edit").with_shortcuts(&["f8 f8"]),
            Action::new("rename", "Rename").in_group("Refactor").with_shortcuts(&["f9"]),
            Action::new("wrap", "Wrap Lines").in_group("View"),
            Action::new("paste", "Paste").in_group("Edit"),
            Action::new("find", "Find Action…").with_shortcuts(&["mod+shift+a"]),
        ] { actions.register(action).expect("the page's actions are valid"); }
        // An app reads what it saved here.
        let keymap = KeymapPage::new(actions.clone(), UserKeymap::new(), Vec::new(), os());
        let keys = Keys::new(keymap.keymap());
        Self { actions, keymap, keys, installed: false, left: 0, ran: None, bar: MenuBarState::default(), bar_actions: ActionMenu::new("ac_bar_item"),
            at: None, menu: MenuState::default(), menu_actions: ActionMenu::new("ac_item"),
            toolbar: ActionToolbar::new("ac_toolbar"), wrap: false, palette: CommandPalette::new("find", RecentActions::default()) }
    }
}

fn os() -> Os {
    match rune::KeyPlatform::current() { rune::KeyPlatform::Mac => Os::MacOs, rune::KeyPlatform::Windows => Os::Windows, _ => Os::Linux }
}

impl<S: 'static> ActionsPage<S> {
    /// An app gives its keymap to `rune::App::keymap`. The showcase has shortcuts only on this page, so the page does it.
    pub fn poll(&mut self, t: &Theme, clock: f64, presses: u32, tx: &mut Tx) -> bool {
        let (changed, next) = self.toolbar.poll(&t.tooltip, clock, presses);
        if let Some(at) = next { tx.wake_at(at) }
        if self.installed { return changed }
        self.installed = true;
        tx.set_keymap(self.keys.rune());
        true
    }

    /// The same for the Keymap page.
    pub fn poll_keymap(&mut self, t: &Theme, clock: f64, presses: u32, tx: &mut Tx) -> bool {
        let (changed, next) = self.keymap.poll(&t.tooltip, clock, presses);
        if let Some(at) = next { tx.wake_at(at) }
        changed
    }
}

/// The file of the pane with the focus. The page binds Rename once, for both panes.
fn file<S: HasActionsPage>() -> DataKey<S, &'static str> {
    DataKey::new("file", |_, pane| match pane { "ac_left" => Some("left.txt"), "ac_right" => Some("right.txt"), _ => None })
}

fn bind<S: HasActionsPage>(el: El, place: &'static str, binding: Binding) -> El {
    [("duplicate", "Duplicate"), ("comment", "Comment")].into_iter()
        .fold(el, |el, (id, title)| el.bind_action(id, binding, move |s: &mut S, _| s.actions_page_mut().ran = Some(format!("{title}, in {place}"))))
}

pub fn page<S: HasActionsPage + HasCommandPalette>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> El {
    let p = s.actions_page();
    let line = |label: String, color| text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(color).wrap();
    let caption = |label: &str| line(label.to_owned(), t.global_colors.text.info);
    let pane = |key: &'static str, title: &str, note: &str| {
        let focused = s.ix().focused.as_deref() == Some(key);
        let border = if focused { t.global_colors.outlines.focused } else { t.global_colors.borders.normal };
        let el = col().w(240.0).h(110.0).padding(12.0).gap(8.0).items_start().radius(4.0).border(1.0, border).role("group").label(title.to_owned()).focusable(true)
            .provide_data(&file::<S>(), key)
            .chain_on_focus_change(move |s: &mut S, on, _| {
                let ix = s.ix_mut();
                if on { ix.focused = Some(key.into()) } else if ix.focused.as_deref() == Some(key) { ix.focused = None }
            })
            .child(line(title.to_owned(), t.content_color)).child(caption(note));
        context_menu_area(cx, s, el, key, |s: &mut S, at| {
            let p = s.actions_page_mut();
            (p.at, p.menu) = (Some(at), MenuState::default());
            popup::opened(s, "ac_menu");
        })
    };
    let left = bind::<S>(pane("ac_left", "Left", "Its binding is the one chosen above."), "the left pane", BINDINGS[p.left]);
    let right = bind::<S>(pane("ac_right", "Right", "It claims the key of Rename for itself."), "the right pane", Binding::Enabled)
        .claim_key("f9".parse().expect("a key"), |s: &mut S, _| s.actions_page_mut().ran = Some("the claim of the right pane".into()));
    let (bar, bar_menu) = bar(s, cx, t, icons);
    let buttons = p.toolbar.buttons(s, cx, t, icons, &p.actions, p.keymap.keymap(), |s: &S| &s.actions_page().toolbar, |s: &mut S| &mut s.actions_page_mut().toolbar);
    let toolbar = buttons.bar(vec![buttons.split("duplicate", AllIconsKeys::Actions::Copy, "Other Edits", vec![MenuEntry::Item(buttons.item("comment")), MenuEntry::Item(buttons.item("rename"))]), buttons.button("rename", AllIconsKeys::Actions::Edit),
        buttons.button("paste", AllIconsKeys::Actions::MenuPaste), buttons.toggle("wrap", AllIconsKeys::Actions::ToggleSoftWrap, p.wrap),
        buttons.menu("more", "All Actions", AllIconsKeys::Actions::ListFiles, p.actions.iter().map(|a| MenuEntry::Item(buttons.item(a.id()))).collect()),
        buttons.button("find", AllIconsKeys::Actions::Find)]);
    let page = col().w_full().gap(12.0)
        .child(caption("Click a pane, then use a shortcut, the Edit menu, a button or a right-click. The menus and the buttons show what would run in the pane with the focus."))
        .child(row().child(row().fill(t.title_bar.colors.background).padding(5.0).radius(6.0).child(bar)))
        .child(toolbar)
        .child(caption("Tab reaches the buttons too. Space then runs the action in the pane you came from."))
        .child(caption("The last button opens the command palette. It lists what can run in the pane, and runs what you pick there."))
        .child(row().gap(12.0).center_y().child(line("Left binds them as".into(), t.content_color))
            .child(segmented_control(s, t, "ac_binding", &BINDING_BUTTONS, p.left, true, |s: &mut S, i| s.actions_page_mut().left = i)))
        .child(row().gap(12.0).child(left).child(right))
        .child(line(format!("Ran: {}", p.ran.as_deref().unwrap_or("nothing yet")), t.content_color))
        .child(caption("The Keymap page changes the shortcuts of these actions."))
        .children(bar_menu).children(buttons.popups());
    // An app does this on the window's root.
    bind::<S>(page, "the page", Binding::Enabled)
        .bind_action("find", Binding::Enabled, command_palette::open::<S>)
        .bind_action("rename", Binding::Enabled, |s: &mut S, tx| {
            let what = tx.data(&file::<S>(), s).map_or("Rename".to_owned(), |file| format!("Rename {file}"));
            s.actions_page_mut().ran = Some(format!("{what}, in the page"));
        })
        .bind_action("wrap", Binding::Enabled, |s: &mut S, _| { let p = s.actions_page_mut(); (p.wrap, p.ran) = (!p.wrap, Some("Wrap Lines, in the page".into())) })
        .use_keys::<S>(&p.keys)
}

fn bar<S: HasActionsPage>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> (El, Option<El>) {
    let p = s.actions_page();
    let items = p.bar_actions.items(cx, p.bar.open.is_some(), &p.actions, p.keymap.keymap());
    let menus = vec![BarMenu::new("Edit", p.actions.iter().map(|a| BarEntry::Item(items.bar_item(a.id()))).collect())];
    let bar = window_bar(cx, s, t, icons, "ac_bar", |s: &S| &s.actions_page().bar, |s: &mut S| &mut s.actions_page_mut().bar, menus);
    (bar.bar, bar.menu)
}

pub fn popup<S: HasActionsPage + HasCommandPalette>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> Option<El> {
    if let Some(palette) = command_palette::view(s, cx, t, icons) { return Some(palette) }
    let p = s.actions_page();
    let items = p.menu_actions.items(cx, p.at.is_some(), &p.actions, p.keymap.keymap());
    let entries = p.actions.iter().map(|a| MenuEntry::Item(items.item(a.id()))).collect();
    let on_dismiss: Dismiss<S> = Rc::new(|s: &mut S, _, tx| { s.actions_page_mut().at = None; popup::closed(s, tx) });
    let props = MenuProps::<S> { key: "ac_menu".into(), anchor: "ac_left".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false,
        container_key: None, state: |s| &s.actions_page().menu, state_mut: |s| &mut s.actions_page_mut().menu, on_dismiss };
    p.at.map(|at| context_menu(cx, s, t, icons, props, at, entries))
}
