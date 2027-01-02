//! The page where the user changes the keymap. See `docs/actions.md`.
use ruwel::ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, fonts, theme::{AppTexts, KeymapTexts, Texts}};
use ruwel_app::keymap_page::{self, HasKeymapPage, KeymapPage};
use ruwel_test::TestWindow;
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::UserKeymap};
use rune::{render::Kind, Cx, El, Env, Key, KeyEvent, KeyPlatform, Mods, Color, Runtime, Tx, col};

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, page: KeymapPage, dark: bool,
             /// What the app saved at each change.
             saved: Vec<String>,
             texts: AppTexts }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasKeymapPage for App {
    fn keymap_page(&self) -> &KeymapPage { &self.page }
    fn keymap_page_mut(&mut self) -> &mut KeymapPage { &mut self.page }
    fn keymap_changed(&mut self, _: &mut Tx) { self.saved.push(self.page.user().to_string()) }
}

fn theme(dark: bool) -> Theme { if dark { Theme::dark() } else { Theme::light() } }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = theme(s.dark).with_texts(Texts { app: s.texts.clone().into(), ..Texts::default() });
    let page = keymap_page::view(s, cx, &t, &s.icons);
    col().w_full().h_full().fill(t.global_colors.panel_background).child(page.page.h_full()).children(page.popups)
}

fn settle(rt: &mut Runtime<App>) { for _ in 0..8 { rt.frame(1.0 / 60.0); } }

fn open(saved: &str) -> Runtime<App> { open_in(saved, false) }
/// Opens it in its theme: a change of theme fades the colours.
fn open_in(saved: &str, dark: bool) -> Runtime<App> { open_with(actions(), saved, dark) }
fn actions() -> Actions {
    let mut actions = Actions::new();
    for action in [
        Action::new("save", "Save").in_group("File").with_shortcuts(&["mod+s"]),
        Action::new("open", "Open").in_group("File").with_shortcuts(&["mod+o"]),
        Action::new("comment", "Comment").in_group("Edit").with_shortcuts(&["mod+k mod+c"]),
    ] { actions.register(action).unwrap(); }
    actions
}
fn open_with(actions: Actions, saved: &str, dark: bool) -> Runtime<App> { open_sized(actions, saved, dark, (600.0, 500.0)) }
fn open_sized(actions: Actions, saved: &str, dark: bool, size: (f32, f32)) -> Runtime<App> {
    let app = app(actions, saved, dark);
    let mut rt = fonts::runtime(app, view, size, Env::new(false, 2.0));
    rt.set_key_platform(KeyPlatform::Linux);
    settle(&mut rt);
    rt
}
fn app(actions: Actions, saved: &str, dark: bool) -> App {
    let (user, errors) = UserKeymap::read(saved);
    App { ix: Ix::default(), scrolls: Scrolls::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), page: KeymapPage::new(actions, user, errors, Os::Linux), dark, saved: vec![], texts: AppTexts::default() }
}

fn click(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn press(rt: &mut Runtime<App>, key: Key, ctrl: bool) {
    let mods = Mods { ctrl, cmd: ctrl && cfg!(not(target_os = "macos")), ..Mods::default() };
    rt.key(KeyEvent { key: key.clone(), mods });
    settle(rt);
    rt.key_up(KeyEvent { key, mods });
    settle(rt);
}

/// What a screen reader says for each row of the list.
fn listed(rt: &Runtime<App>) -> Vec<String> {
    rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("keymap_page.row."))).filter_map(|e| e.label).collect()
}
fn focus(rt: &Runtime<App>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.path.split('/').rev().find(|part| !part.starts_with('#')).map(str::to_owned))
}
fn shows(rt: &Runtime<App>, text: &str) -> bool { rt.elements().iter().any(|e| e.text.as_deref() == Some(text)) }

#[test]
fn a_user_gives_an_action_a_shortcut_takes_one_away_and_resets() {
    let mut rt = open("");
    assert_eq!(listed(&rt), ["Save, Ctrl+S", "Open, Ctrl+O", "Comment, Ctrl+K Ctrl+C"]);
    click(&mut rt, "keymap_page.row.save");
    click(&mut rt, "keymap_page.record");
    press(&mut rt, Key::Command('k'), true);
    let conflict = "Ctrl+K hides Ctrl+K Ctrl+C of Comment where both can run.";
    assert!(shows(&rt, conflict), "before the user adds it");
    click(&mut rt, "keymap_page.add");
    assert_eq!(rt.state.saved, ["add mod+k -> save\n"]);
    assert_eq!(listed(&rt), ["Save, Ctrl+S, Ctrl+K, changed, conflict with Comment", "Open, Ctrl+O", "Comment, Ctrl+K Ctrl+C, conflict with Save"]);
    press(&mut rt, Key::Command('k'), true);
    assert_eq!(rt.elements().iter().filter(|e| e.text.as_deref() == Some(conflict)).count(), 1, "once, also when the user presses it again");

    click(&mut rt, "keymap_page.remove.0");
    assert_eq!(listed(&rt)[0], "Save, Ctrl+K, changed, conflict with Comment");
    click(&mut rt, "keymap_page.reset");
    assert_eq!(listed(&rt), ["Save, Ctrl+S", "Open, Ctrl+O", "Comment, Ctrl+K Ctrl+C"]);
    assert_eq!(rt.state.saved.last().unwrap(), "", "the app is told of each change");
}

/// With the keyboard: the focus is always somewhere useful after a change.
#[test]
fn the_page_is_used_with_the_keyboard_and_searched_by_name_and_by_keys() {
    let mut ui = TestWindow::new(600.0, 500.0).open(app(actions(), "", false), view);
    ui.rt.set_key_platform(KeyPlatform::Linux);
    ui.click("keymap_page.row.save");
    for key in [Key::Down, Key::Down, Key::Down] { press(&mut ui.rt, key, false); }
    ui.click("keymap_page.remove.0");
    assert_eq!(ui.rt.state.saved, ["hide mod+k mod+c -> comment\n"], "past the header of a group, to the last action");
    assert_eq!(ui.focused().as_deref(), Some("keymap_page.list"));
    press(&mut ui.rt, Key::Home, false);
    ui.click("keymap_page.record");
    press(&mut ui.rt, Key::Function(5), false);
    ui.click("keymap_page.add");
    assert_eq!(ui.focused().as_deref(), Some("keymap_page.record"));
    assert_eq!(listed(&ui.rt)[0], "Save, Ctrl+S, F5, changed");

    ui.click("keymap_page.pressed");
    press(&mut ui.rt, Key::Command('o'), true);
    assert_eq!(listed(&ui.rt), ["Open, Ctrl+O"]);
    ui.click("keymap_page.reset");
    assert_eq!(ui.rt.state.saved.last().unwrap(), "hide mod+k mod+c -> comment\n", "Save is selected still, and the search hides it");
    ui.click("keymap_page.pressed.add");
    ui.click("keymap_page.pressed.add.clear");
    ui.click("keymap_page.search");
    for c in "edit".chars() { press(&mut ui.rt, Key::Text(c.to_string()), false); }
    assert_eq!(listed(&ui.rt), ["Comment, changed"], "by the name of its group");
}

#[test]
fn reset_all_leaves_the_lines_that_cant_be_read_and_the_page_shows_them() {
    let mut rt = open("add f5 -> save\nmove f6 -> open\nhide mod+o -> open\n");
    assert_eq!(listed(&rt)[..2], ["Save, Ctrl+S, F5, changed", "Open, changed"]);
    let line = "line 2: it doesn't start with `add` or `hide`";
    assert!(shows(&rt, line));
    click(&mut rt, "keymap_page.reset_all");
    assert_eq!(rt.state.saved, ["move f6 -> open\n"]);
    assert_eq!(listed(&rt)[..2], ["Save, Ctrl+S", "Open, Ctrl+O"]);
    assert!(shows(&rt, line));
}

#[test]
fn an_action_is_not_in_conflict_with_itself() {
    let rt = open("add mod+k -> comment\n");
    assert_eq!(listed(&rt)[2], "Comment, Ctrl+K Ctrl+C, Ctrl+K, changed");
}

/// `TestWindow` checks the layout and the keys of the elements after each step, as in the tests of an app with this page.
#[test]
fn two_actions_in_conflict_pass_the_layout_check() {
    let mut actions = Actions::new();
    for (id, title) in [("save", "Save"), ("open", "Open")] { actions.register(Action::new(id, title).with_shortcuts(&["mod+k"])).unwrap(); }
    let mut ui = TestWindow::new(600.0, 500.0).open(app(actions, "", false), view);
    ui.click("keymap_page.row.save");
    ui.get("keymap_page.warning.0");
}

#[test]
fn many_shortcuts_stay_in_a_narrow_window() {
    let (width, height) = (360.0, 400.0);
    let mut actions = Actions::new();
    actions.register(Action::new("save", "Save").with_shortcuts(&["mod+k mod+a", "mod+k mod+b", "mod+k mod+c", "mod+k mod+d", "mod+k mod+e", "mod+k mod+f"])).unwrap();
    let mut rt = open_sized(actions, "", false, (width, height));
    click(&mut rt, "keymap_page.row.save");
    for i in 0..6 {
        let ([x, y, w, h], button) = (rect(&rt, &format!("keymap_page.shortcut.{i}")), rect(&rt, &format!("keymap_page.remove.{i}")));
        assert!(x >= 0.0 && x + w <= width && y + h <= height, "shortcut {i} at {:?}", [x, y, w, h]);
        assert!(button[1] >= y && button[1] + button[3] <= y + h, "the button of shortcut {i} is in its line");
    }
    let [_, top, _, tall] = rect(&rt, "keymap_page.list");
    assert!(tall > 100.0 && top + tall <= rect(&rt, "keymap_page.details")[1], "the list has {tall} pt");
    click(&mut rt, "keymap_page.remove.5");
    assert_eq!(listed(&rt), ["Save, Ctrl+K Ctrl+A, Ctrl+K Ctrl+B, Ctrl+K Ctrl+C, Ctrl+K Ctrl+D, Ctrl+K Ctrl+E, changed"]);
}

/// The field records `mod+k` for the keys that the app wrote as `ctrl+k`.
#[test]
fn a_shortcut_that_the_action_has_already_changes_nothing_however_it_is_written() {
    let mut actions = Actions::new();
    for (id, title) in [("save", "Save"), ("open", "Open")] { actions.register(Action::new(id, title).with_shortcuts(&["ctrl+k"])).unwrap(); }
    let mut rt = open_with(actions, "", false);
    click(&mut rt, "keymap_page.row.save");
    click(&mut rt, "keymap_page.record");
    press(&mut rt, Key::Command('k'), true);
    let warnings: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).filter(|text| text.contains(" is also ")).collect();
    assert_eq!(warnings, ["Ctrl+K is also the shortcut of Open. Only one runs where both can."]);
    click(&mut rt, "keymap_page.add");
    assert_eq!(listed(&rt)[0], "Save, Ctrl+K, conflict with Open");
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect }

#[test]
fn the_list_keeps_its_height_for_an_action_without_shortcuts() {
    let mut rt = open("hide mod+o -> open\n");
    click(&mut rt, "keymap_page.row.save");
    let with = rect(&rt, "keymap_page.list");
    click(&mut rt, "keymap_page.row.open");
    assert_eq!(rect(&rt, "keymap_page.list"), with);
}

/// The rows out of view aren't built.
#[test]
fn the_keys_bring_a_row_far_away_into_view() {
    let mut actions = Actions::new();
    for i in 0..200 { actions.register(Action::new(format!("a{i}"), format!("Action {i}"))).unwrap(); }
    let mut rt = open_with(actions, "", false);
    click(&mut rt, "keymap_page.row.a0");
    for (key, row) in [(Key::End, "a199"), (Key::PageUp, "a189"), (Key::Home, "a0"), (Key::PageDown, "a10")] {
        press(&mut rt, key.clone(), false);
        let ([_, top, _, height], view) = (rect(&rt, &format!("keymap_page.row.{row}")), rect(&rt, "keymap_page.view"));
        assert!(top >= view[1] && top + height <= view[1] + view[3], "{key:?}: {top} in {view:?}");
        let selected = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("keymap_page.details")).and_then(|e| e.label);
        assert_eq!(selected, Some(row.replace('a', "Action ")), "{key:?}");
    }
}

#[test]
fn the_warning_sign_says_what_is_wrong_under_the_pointer_and_a_press_on_it_selects_the_action() {
    let mut rt = open("add mod+k -> save\n");
    let conflict = "Ctrl+K hides Ctrl+K Ctrl+C of Comment where both can run.";
    let (x, y) = rt.find("keymap_page.sign.save").expect("a warning sign");
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert!(!shows(&rt, conflict));
    rt.update(|s, tx| { let at = tx.clock() + 5.0; s.page.poll(&Theme::light().tooltip, at, s.ix.presses); });
    settle(&mut rt);
    assert!(shows(&rt, conflict));
    click(&mut rt, "keymap_page.sign.save");
    assert!(rt.find("keymap_page.remove.0").is_some(), "Save is selected");
    assert_eq!(rt.elements().iter().filter(|e| e.text.as_deref() == Some(conflict)).count(), 1, "in the lower part, and the tooltip is gone");
}

type Rgba = [u8; 4];
fn colour(c: Color) -> Rgba { [rune::color::srgb_encode(c.r), rune::color::srgb_encode(c.g), rune::color::srgb_encode(c.b), c.a].map(|v| (v * 255.0).round() as u8) }

/// The colours of what a row draws: its background, and its letters from left to right without repeats.
fn drawing(rt: &Runtime<App>, row: &str) -> (Option<Rgba>, Vec<Rgba>) {
    let y = rt.find(row).unwrap().1 * 2.0;
    let of = |kind| rt.instances.iter().filter(move |i| i.kind() == Some(kind) && (y - (i.rect[1] + i.rect[3] / 2.0)).abs() < 12.0);
    let drawn = |c: [f32; 4]| c.map(|v| (v * 255.0).round() as u8);
    let mut letters: Vec<_> = of(Kind::Glyph).collect();
    letters.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
    let mut letters: Vec<_> = letters.into_iter().map(|i| drawn(i.fill)).collect();
    letters.dedup();
    (of(Kind::Rect).map(|i| drawn(i.fill)).find(|c| c[3] > 0), letters)
}

/// How wide the first four letters of a row are, in pixels.
fn width(rt: &Runtime<App>, row: &str) -> f32 {
    let y = rt.find(row).unwrap().1 * 2.0;
    let mut ends: Vec<_> = rt.instances.iter().filter(|i| i.kind() == Some(Kind::Glyph) && (y - (i.rect[1] + i.rect[3] / 2.0)).abs() < 12.0).map(|i| (i.rect[0], i.rect[0] + i.rect[2])).collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    ends[3].1 - ends[0].0
}

/// Only the look tells a user who sees the page which actions they changed, and which one is selected.
#[test]
fn changed_actions_and_the_selected_one_stand_out() {
    assert!(width(&open("add f5 -> save\n"), "keymap_page.row.save") > width(&open(""), "keymap_page.row.save"), "a changed action is bold");
    for dark in [false, true] {
        let mut rt = open_in("add f5 -> save\n", dark);
        let t = theme(dark);
        let (text, info, link) = (colour(t.content_color), colour(t.global_colors.text.info), colour(t.link.colors.content));
        assert_eq!(drawing(&rt, "keymap_page.group.File"), (None, vec![info]), "dark: {dark}");
        assert_eq!(drawing(&rt, "keymap_page.row.save"), (None, vec![link]), "dark: {dark}");
        assert_eq!(drawing(&rt, "keymap_page.row.open"), (None, vec![text, info]), "dark: {dark}");
        click(&mut rt, "keymap_page.row.save");
        let c = &t.simple_list_item.colors;
        assert_eq!(drawing(&rt, "keymap_page.row.save").0, c.background_selected_active.map(colour), "dark: {dark}");
        click(&mut rt, "keymap_page.search");
        assert_eq!(drawing(&rt, "keymap_page.row.save").0, c.background_selected.map(colour), "dark: {dark}, with the focus in the search");
    }
}

#[test]
fn the_list_shows_the_keyboards_focus_with_the_border_of_the_theme_only() {
    for dark in [false, true] {
        let mut rt = open_in("", dark);
        let borders = |rt: &Runtime<App>| -> Vec<_> {
            let list = rt.instances.iter().filter(|i| i.kind() == Some(Kind::Rect) && i.rect[2] > 1180.0 && i.rect[3] > 200.0 && i.params[0] > 0.0);
            let mut borders: Vec<_> = list.map(|i| (i.params[0] / 2.0, i.border.map(|v| (v * 255.0).round() as u8))).collect();
            borders.dedup(); // Rune can draw one border in pieces.
            borders
        };
        let c = theme(dark).global_colors;
        assert_eq!(borders(&rt), [(1.0, colour(c.borders.normal))], "dark: {dark}");
        click(&mut rt, "keymap_page.search");
        for _ in 0..10 {
            if focus(&rt).as_deref() == Some("keymap_page.list") { break }
            press(&mut rt, Key::Tab, false);
        }
        assert_eq!(focus(&rt).as_deref(), Some("keymap_page.list"));
        assert_eq!(borders(&rt), [(1.0, colour(c.outlines.focused))], "dark: {dark}");
    }
}

#[test]
fn the_app_translates_the_page() {
    let mut rt = open("add mod+k -> save\nadd mod+o -> comment\nnonsense\n");
    rt.update(|s, _| s.texts.keymap_page = KeymapTexts {
        search_by_name: "Cerca per nome".into(), search_by_shortcut: "Cerca per scorciatoia".into(), actions: "Azioni".into(), no_actions: "Nessuna azione trovata".into(),
        reset_all: "Ripristina tutto".into(), changed: "modificata".into(), conflict: "in conflitto con {actions}".into(), same_keys: "{action} ha anche {shortcut}.".into(),
        hides: "{shortcut} nasconde {hidden} di {action}.".into(), hidden: "{hidden_by} di {action} nasconde {shortcut}.".into(), remove: "Togli {shortcut}".into(),
        new_shortcut: "Nuova scorciatoia per {action}".into(), add: "Aggiungi".into(), reset: "Ripristina".into(), unreadable: "Righe illeggibili:".into(), unreadable_line: "riga {line} ({why})".into(),
    });
    settle(&mut rt);
    let named = |rt: &Runtime<App>, name: &str| rt.elements().iter().any(|e| e.label.as_deref() == Some(name));
    assert_eq!(listed(&rt), ["Save, Ctrl+S, Ctrl+K, modificata, in conflitto con Comment", "Open, Ctrl+O, in conflitto con Comment", "Comment, Ctrl+K Ctrl+C, Ctrl+O, modificata, in conflitto con Save, Open"]);
    for name in ["Cerca per nome", "Cerca per scorciatoia", "Azioni"] { assert!(named(&rt, name), "{name}"); }
    for text in ["Cerca per nome", "Ripristina tutto", "Righe illeggibili:", "riga 3 (it doesn't start with `add` or `hide`)"] { assert!(shows(&rt, text), "{text}"); }
    click(&mut rt, "keymap_page.row.comment");
    for text in ["Aggiungi", "Ripristina", "Open ha anche Ctrl+O.", "Ctrl+K di Save nasconde Ctrl+K Ctrl+C."] { assert!(shows(&rt, text), "{text}"); }
    for name in ["Togli Ctrl+O", "Nuova scorciatoia per Comment"] { assert!(named(&rt, name), "{name}"); }
    // The tooltip of a warning sign has the same words.
    let (x, y) = rt.find("keymap_page.sign.save").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt);
    rt.update(|s, tx| { let at = tx.clock() + 5.0; s.page.poll(&Theme::light().tooltip, at, s.ix.presses); });
    settle(&mut rt);
    assert!(shows(&rt, "Ctrl+K nasconde Ctrl+K Ctrl+C di Comment."));
    click(&mut rt, "keymap_page.search");
    press(&mut rt, Key::Text("zzz".into()), false);
    assert!(shows(&rt, "Nessuna azione trovata"));
}
