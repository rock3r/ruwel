//! An action of the window that works on the pane with the focus, from a toolbar, a menu and the command palette. See `docs/actions.md`.
use ruwel::ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, icons::AllIconsKeys, interaction::interactive, menu::MenuEntry};
use ruwel_app::{command_palette::{self, CommandPalette, HasCommandPalette}, toolbar::ActionToolbar};
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, palette::RecentActions};
use ruwel_app_core::scope::{BindAction, Binding, DataKey, ProvideData, ReadData};
use ruwel_test::{TestWindow, Ui, key};
use rune::{Cx, El, col, el};

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, palette: CommandPalette, actions: Actions, keymap: Keymap, bar: ActionToolbar, files: [&'static str; 2], renamed: Vec<&'static str> }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasCommandPalette for App {
    fn command_palette(&self) -> &CommandPalette { &self.palette }
    fn command_palette_mut(&mut self) -> &mut CommandPalette { &mut self.palette }
    fn actions(&self) -> &Actions { &self.actions }
    fn keymap(&self) -> &Keymap { &self.keymap }
}

const FILE: DataKey<App, &'static str> = DataKey::new("file", |s, i| s.files.get(i.parse::<usize>().ok()?).copied());

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::light();
    let bar = s.bar.buttons(s, cx, &t, &s.icons, &s.actions, &s.keymap, |s| &s.bar, |s| &mut s.bar);
    let pane = |i: usize, key: &'static str| col().provide_data(&FILE, i)
        .child(interactive::<App>(el().key(key).label(s.files[i]).size(100.0, 40.0).focusable(true), key, true));
    // Rename is bound once, and only where there is a file.
    let rename = if cx.data(&FILE, s).is_some() { Binding::Enabled } else { Binding::Disabled };
    col().w_full().h_full()
        .bind_action("rename", rename, |s: &mut App, tx| if let Some(file) = tx.data(&FILE, s) { s.renamed.push(file) })
        .bind_action("find", Binding::Enabled, command_palette::open::<App>)
        .child(bar.bar(vec![bar.button("rename", AllIconsKeys::Actions::Edit), bar.menu("more", "More", AllIconsKeys::Actions::ListFiles, vec![MenuEntry::Item(bar.item("rename"))])]))
        .child(pane(0, "first")).child(pane(1, "second"))
        .children(bar.popups())
        .children(command_palette::view(s, cx, &t, &s.icons))
}

/// The app with the focus in the pane keyed `pane`.
fn open(pane: &'static str) -> Ui<App> {
    let mut actions = Actions::new();
    for action in [Action::new("rename", "Rename File"), Action::new("find", "Find Action")] { actions.register(action).unwrap(); }
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::Linux);
    let app = App { ix: Ix::default(), scrolls: Scrolls::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), palette: CommandPalette::new("find", RecentActions::default()),
                    actions, keymap, bar: ActionToolbar::new("bar"), files: ["a.txt", "b.txt"], renamed: vec![] };
    let mut ui = TestWindow::new(600.0, 500.0).open(app, view);
    ui.update(move |_, tx| tx.focus(pane, false));
    ui.settle();
    ui
}

fn renamed(ui: &Ui<App>) -> &[&'static str] { &ui.rt.state.renamed }

#[test]
fn a_toolbar_button_renames_the_file_of_the_pane_with_the_focus() {
    for (pane, file) in [("first", "a.txt"), ("second", "b.txt")] {
        let mut ui = open(pane);
        ui.click(key("bar.rename"));
        assert_eq!(renamed(&ui), [file]);
    }
}

#[test]
fn a_button_reached_with_tab_renames_the_file_of_the_pane_the_user_came_from() {
    let mut ui = open("second");
    for _ in 0..8 {
        if ui.rt.state.ix.focused.as_deref() == Some("bar.rename") { break }
        ui.press("shift+tab");
    }
    assert_eq!(ui.rt.state.ix.focused.as_deref(), Some("bar.rename"));
    ui.press("space");
    ui.settle();
    // Shift+Tab went over the first pane, so that is where the user came from.
    assert_eq!(renamed(&ui), ["a.txt"]);
}

#[test]
fn the_palette_renames_the_file_of_the_pane_it_was_opened_from() {
    let mut ui = open("second");
    ui.update(|_, tx| tx.dispatch_action("find"));
    ui.settle();
    ui.type_text("rename");
    ui.press("enter");
    ui.settle();
    assert_eq!(renamed(&ui), ["b.txt"]);
}
