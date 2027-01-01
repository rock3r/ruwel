//! The accessibility check, on small windows with one problem each.
use rune::{Color, Cx, El, Key, KeyEvent, TextEdit, TextStyle, Tx, col, el, text};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button, text_field::TextField};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel_test::{TestWindow, Ui};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Default)]
struct App { ix: Ix, name: TextEdit, menu: MenuButtonState }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn window(view: fn(&App, &mut Cx<App>) -> El) -> Ui<App> { TestWindow::new(340.0, 200.0).open(App::default(), view) }

/// A white page.
fn page() -> El { col().w_full().h_full().fill(Color::WHITE).padding(12.0).gap(8.0) }

fn dark(what: &'static str) -> El { text(what).color(Color::BLACK) }

/// The problems that the check finds, one for each line, without the heading.
fn problems(mut ui: Ui<App>) -> Vec<String> {
    let Err(why) = catch_unwind(AssertUnwindSafe(|| ui.check_accessibility())) else { return Vec::new() };
    let why = why.downcast_ref::<String>().expect("a message");
    why.lines().skip(1).map(|line| line.trim().to_owned()).collect()
}

fn hex(hex: &str) -> Color { rune::color::hex(hex).unwrap() }

#[test]
fn text_that_is_hard_to_read_is_a_problem() {
    fn view(app: &App, _: &mut Cx<App>) -> El {
        let t = Theme::light();
        page()
            .child(text("Pale").key("pale").color(hex("#8c8c8c")))
            .child(text("Pale and large").key("large").font(TextStyle::new(24.0, 400.0)).color(hex("#8c8c8c")))
            .child(text("Dark").key("dark").color(hex("#6e6e6e")))
            .child(col().key("off").role("button").label("Off").disabled(true).child(text("Off").color(hex("#8c8c8c"))))
            .child(TextField::new("name").label("Name").placeholder("A placeholder").on_edit(|app: &mut App| &mut app.name).view(app, &t, &app.name).w(200.0))
    }
    let found = problems(window(view));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("low-text-contrast: pale") && found[0].contains("3.36:1"), "{found:?}");
}

/// The contrast is the one of the colours that show: what is behind a translucent text or group shines through.
#[test]
fn translucent_text_that_is_hard_to_read_is_a_problem() {
    fn view(_: &App, _: &mut Cx<App>) -> El {
        page()
            .child(text("Translucent").key("colour").color(hex("#8c8c8ccc")))
            .child(text("Faded").key("faded").color(hex("#505050")).opacity(0.6))
            .child(col().layer_opacity(0.5).fill(hex("#d0d0d0")).child(text("In a faded card").key("card").color(hex("#202020"))))
            .child(text("Dark enough").key("dark").color(hex("#000000b3")))
            .child(text("Hidden").key("hidden").color(hex("#505050")).opacity(0.0))
    }
    let found = problems(window(view));
    let contrasts: Vec<_> = found.iter().map(|line| (line.split([':', ' ']).nth(2).unwrap(), line.split("the contrast is ").nth(1).unwrap().split(':').next().unwrap())).collect();
    assert_eq!(contrasts, [("colour", "2.52"), ("faded", "2.96"), ("card", "2.61")], "{found:?}");
}

#[test]
fn the_colours_of_jewels_components_are_not_a_problem_of_the_app() {
    fn view(app: &App, _: &mut Cx<App>) -> El {
        page().child(button(app, &Theme::light(), "ok", "OK", ButtonKind::Default, true, |_: &mut App| {}))
            .child(col().key("mine").fill(hex("#3574f1")).child(text("Nearly the same").color(Color::WHITE)))
    }
    let found = problems(window(view));
    assert!(matches!(&found[..], [one] if one.contains("on #3574f1")), "only the exact colours are allowed: {found:?}");
}

#[test]
fn a_control_or_an_image_without_a_name_is_a_problem() {
    fn view(app: &App, _: &mut Cx<App>) -> El {
        let t = Theme::light();
        let picture = || el().role("image").size(16.0, 16.0).fill(Color::BLACK);
        page()
            .child(col().key("card").child(picture()))
            .child(picture().label("A black square"))
            .child(picture().a11y_hidden())
            .child(TextField::new("name").on_edit(|app: &mut App| &mut app.name).view(app, &t, &app.name).w(200.0))
            .child(col().key("save").role("button").label("Confirm").on_press(|_: &mut App| {}).child(dark("Save")))
    }
    let found = problems(window(view));
    let at = |rule: &str, path: &str| found.iter().any(|line| line.starts_with(rule) && line.contains(path));
    assert!(at("unnamed-image", "(path ruwel_window/card/#0,"), "an image without a key is found by its place: {found:?}");
    assert!(at("unnamed-control", "(path ruwel_window/name"), "{found:?}");
    assert!(at("label-in-name-mismatch: save", "\"Save\""), "{found:?}");
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn a_problem_of_a_button_without_a_key_says_where_the_button_is() {
    fn view(_: &App, _: &mut Cx<App>) -> El {
        let button = || col().role("button").on_press(|_: &mut App| {});
        page().child(col().key("nameless").child(button().size(20.0, 20.0))).child(col().key("named").child(button().label("Confirm").child(dark("Save"))))
    }
    // The layout lint has a rule about the first one, which would stop here.
    let found = problems(TestWindow::new(340.0, 200.0).without_lint().open(App::default(), view));
    let at = |rule: &str, path: &str| found.iter().any(|line| line.starts_with(rule) && line.contains(path));
    assert!(at("unnamed-control", "(path ruwel_window/nameless/#0,") && at("label-in-name-mismatch", "(path ruwel_window/named/#0,"), "{found:?}");
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn a_press_that_a_screen_reader_does_not_announce_is_a_problem() {
    fn view(_: &App, _: &mut Cx<App>) -> El {
        let row = |key: &'static str| col().key(key).on_press(|_: &mut App| {}).child(dark(key));
        page().child(row("plain")).child(row("grouped").role("group")).child(row("button").role("button"))
            .child(col().key("still").role("group").child(dark("Not pressable")))
    }
    let found = problems(window(view));
    assert!(matches!(&found[..], [one] if one.starts_with("pressable-group: grouped")), "{found:?}");
}

#[test]
fn a_control_that_tab_does_not_reach_is_a_problem() {
    fn view(app: &App, _: &mut Cx<App>) -> El {
        let t = Theme::light();
        let button = |key: &'static str, enabled| button(app, &t, key, key, ButtonKind::Outlined, enabled, |_: &mut App| {});
        page().child(button("first", true)).child(button("off", false)).child(trap(app)).child(button("last", true))
    }
    let found = problems(window(view));
    assert!(matches!(&found[..], [trap, last] if trap.starts_with("focus-trap: trap") && last.starts_with("unreachable-control: last")), "{found:?}");
}

/// A button that keeps Tab and Shift+Tab for itself.
fn trap(app: &App) -> El {
    button(app, &Theme::light(), "trap", "Trap", ButtonKind::Outlined, true, |_: &mut App| {}).on_key(|_: &mut App, key: &KeyEvent, _: &mut Tx| key.key == Key::Tab)
}

#[test]
fn the_first_control_can_be_a_trap() {
    fn alone(app: &App, _: &mut Cx<App>) -> El { page().child(trap(app)) }
    fn before_another(app: &App, _: &mut Cx<App>) -> El {
        page().child(trap(app)).child(button(app, &Theme::light(), "last", "Last", ButtonKind::Outlined, true, |_: &mut App| {}))
    }
    for view in [alone, before_another] {
        let found = problems(window(view));
        assert!(found.iter().any(|line| line.starts_with("focus-trap: trap")), "{found:?}");
    }
}

#[test]
fn the_only_control_is_not_a_trap() {
    fn only(app: &App) -> El { button(app, &Theme::light(), "only", "Only", ButtonKind::Outlined, true, |_: &mut App| {}) }
    fn alone(app: &App, _: &mut Cx<App>) -> El { page().child(only(app)) }
    // Tab goes round in a dialog.
    fn in_a_dialog(app: &App, _: &mut Cx<App>) -> El { page().child(el().modal(false, |_: &mut App| {}).label("Dialog").child(only(app))) }
    for view in [alone, in_a_dialog] { assert_eq!(problems(window(view)), Vec::<String>::new()) }
}

#[test]
fn a_control_that_types_a_tab_is_left_with_shift_and_tab() {
    fn view(app: &App, _: &mut Cx<App>) -> El {
        let t = Theme::light();
        let button = |key: &'static str| button(app, &t, key, key, ButtonKind::Outlined, true, |_: &mut App| {});
        // As a text area does.
        let area = button("area").on_key(|_: &mut App, key: &KeyEvent, _: &mut Tx| key.key == Key::Tab && !key.mods.shift);
        page().child(button("first")).child(area).child(button("last"))
    }
    let found = problems(window(view));
    assert!(!found.iter().any(|line| line.contains("Tab")), "{found:?}");
}

#[test]
fn the_arrows_go_between_the_rows_of_a_list() {
    fn view(_: &App, _: &mut Cx<App>) -> El {
        let row = |key: &'static str, role: &'static str, index: i32| col().key(key).role(role).label(key).focusable(true).tab_index(index).child(dark(key));
        page().child(col().key("list").role("list").label("Rows").child(row("one", "listitem", 0)).child(row("two", "listitem", -1)))
            .child(col().key("lost").role("list").label("More").child(row("three", "listitem", -1)))
            .child(row("four", "button", -1))
    }
    let found = problems(window(view));
    assert!(matches!(&found[..], [three, four] if three.contains(": three") && four.contains(": four")), "a list needs one row that Tab gets to: {found:?}");
}

#[test]
fn an_open_menu_keeps_the_keyboard() {
    fn view(app: &App, cx: &mut Cx<App>) -> El {
        let t = Theme::light();
        let menu = MenuButton::new("menu", "Menu", |app: &App| &app.menu, |app: &mut App| &mut app.menu)
            .entries(vec![MenuEntry::Item(MenuItem::new("item", "Item", |_: &mut App| {}))]).view(app, cx, &t);
        page().child(menu.button).child(button(app, &t, "other", "Other", ButtonKind::Outlined, true, |_: &mut App| {})).children(menu.menu)
    }
    let mut ui = window(view);
    ui.click("menu");
    assert!(ui.has("item"));
    assert_eq!(problems(ui), Vec::<String>::new());
}
