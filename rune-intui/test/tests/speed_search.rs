//! The search of a speed-searchable list works the same with both ways to show its input, in the window and in a dialog.
use rune::runtime::popup_api::{Monitor, ScreenGeometry};
use rune::{AppSpec, Cx, El, col};
use ruwel::dialog::{DialogSpec, closed, dialog_view, opened};
use ruwel::list_selection::SelectionMode;
use ruwel::selectable_list::{ListAccess, ListItem, SelectableList};
use ruwel::speed_search::{SearchAccess, SpeedSearch, speed_searchable_lazy_column};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button};
use ruwel_test::{TestWindow, Ui};

struct App { ix: Ix, icons: Icons, list: SelectableList, search: SpeedSearch, dialog: bool, others: Others }

/// The buttons around the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Others { Both, Before, None }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const LIST: ListAccess<App> = ListAccess::new(|s| &s.list, |s| &mut s.list);
const SEARCH: SearchAccess<App> = SearchAccess::new(|s| &s.search, |s| &mut s.search);

fn state() -> App {
    let items = ["apple", "pear", "peach", "plum"].map(|name| ListItem::new(name, name)).to_vec();
    App { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), list: SelectableList::new(items, SelectionMode::Single), search: SpeedSearch::default(), dialog: false, others: Others::Both }
}

/// A list, and the buttons before and after it.
fn page(s: &App, cx: &Cx<App>) -> El {
    let t = &Theme::light();
    let button = |key: &'static str| button(s, t, key, key, ButtonKind::Outlined, true, |_: &mut App| {});
    col().gap(40.0).children((s.others != Others::None).then(|| button("before"))).child(col().w(200.0).h(100.0).child(speed_searchable_lazy_column(s, cx, t, Some(&s.icons), cx.env().scale, "list", "input", LIST, SEARCH))).children((s.others == Others::Both).then(|| button("after")))
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let root = col().w_full().h_full().padding(8.0).fill(t.global_colors.panel_background);
    if !s.dialog { return root.child(page(s, cx)) }
    root.child(dialog_view(s, cx, t, DialogSpec::new("dlg", "Options", 260.0), |s: &mut App, tx| { s.dialog = false; closed(s, tx) }, page, |_, _| Vec::new()))
}

/// The list with "pe" in its search, in the window or in a dialog.
fn search(connect: bool, dialog: bool, others: Others) -> Ui<App> {
    let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (400.0, 400.0), state, view));
    let mut ui = TestWindow::new(400.0, 400.0).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
    ui.update(move |s, _| s.others = others);
    if dialog { ui.update(|s, _| { s.dialog = true; opened(s, "dlg") }) }
    ui.update(|_, tx| tx.focus("list", true));
    ui.type_text("p");
    ui.type_text("e");
    assert_eq!(ruwel::shared_popup::id(&ui.rt.state, "input").is_some(), connect, "Rune's host shows it");
    ui
}

#[test]
fn the_search_works_the_same_with_runes_own_popup_host() {
    type Step = (&'static str, fn(&mut Ui<App>));
    let steps: [Step; 12] = [("tab", |ui| ui.press("tab")), ("shift+tab", |ui| ui.press("shift+tab")), ("escape", |ui| ui.press("escape")), ("down", |ui| ui.press("down")),
        ("e", |ui| ui.type_text("e")), ("backspace", |ui| ui.press("backspace")), ("click on a row", |ui| ui.click("apple")), ("click on a button", |ui| ui.click("after")),
        ("focus elsewhere", |ui| ui.update(|_, tx| tx.focus("before", true))), ("tab, tab", |ui| for _ in 0..2 { ui.press("tab") }),
        ("escape, tab", |ui| for keys in ["escape", "tab"] { ui.press(keys) }), ("tab, back, p", |ui| { for keys in ["tab", "shift+tab"] { ui.press(keys) } ui.type_text("p") })];
    let run = |connect: bool| [(false, Others::Both), (true, Others::Both), (false, Others::Before), (true, Others::Before)].map(|(dialog, others)| steps.iter().filter(|(name, _)| others == Others::Both || name.contains("tab")).map(|(name, step)| {
        let mut ui = search(connect, dialog, others);
        let mut seen = Vec::new();
        let mut see = |ui: &mut Ui<App>| {
            let s = &ui.rt.state;
            let shown = (s.search.visible, s.search.input_text().to_owned(), s.list.selected_keys().into_iter().map(str::to_owned).collect::<Vec<_>>());
            let input = ui.has("input").then(|| ui.get("input").bounds);
            seen.push((ui.focused(), shown, input));
        };
        see(&mut ui);
        step(&mut ui);
        see(&mut ui);
        ((dialog, others), *name, seen)
    }).collect::<Vec<_>>());
    // The thread stays connected after the second one.
    let (patched, shared) = (run(false), run(true));
    let bad: Vec<_> = shared.iter().flatten().zip(patched.iter().flatten()).filter(|(a, b)| a != b).map(|(a, b)| format!("(dialog, buttons) {:?}, {}:\n  {:?} and not\n  {:?}", a.0, a.1, a.2, b.2)).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// There is no other control to go to. With the patches, Tab does nothing then, and the search stays.
#[test]
fn a_list_that_is_the_only_control_keeps_the_focus_after_tab() {
    for (dialog, keys) in [(false, "tab"), (false, "shift+tab"), (true, "tab"), (true, "shift+tab")] {
        let mut ui = search(true, dialog, Others::None);
        ui.press(keys);
        assert_eq!((ui.focused().as_deref(), ui.rt.state.search.visible), (Some("list"), false), "{keys}, in a dialog: {dialog}");
    }
}

/// The input stays on the screen: over a list at the screen's top and left edges it moves down and right.
#[test]
fn the_input_stays_on_the_screen() {
    let at = [false, true].map(|connect| {
        let screen = || ScreenGeometry { origin: [0.0, 0.0], monitors: vec![Monitor::new([20.0, 60.0, 800.0, 600.0], 2.0)] };
        let app = ruwel::fonts::app_with_patches(AppSpec::new("Test", (400.0, 400.0), state, view));
        let mut ui = TestWindow::new(400.0, 400.0).open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
        if connect { ruwel::shared_popup::headless_screen(&ui.rt, screen()) } else { ui.rt.set_popup_screen(Some(screen()), true, false) }
        ui.update(|_, tx| tx.focus("list", true));
        ui.type_text("p");
        let [x, y, ..] = ui.get("input").bounds;
        [x, y]
    });
    assert_eq!(at, [[20.0, 60.0]; 2], "the patches, and Rune's own host");
}
