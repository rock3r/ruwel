//! A small app and its tests, to copy. `cargo run -p ruwel-test --example todo` opens its window, and `cargo test`
//! runs the tests without one. `docs/testing-apps.md` explains them.
use rune::{AppSpec, Cx, El, TextEdit, col, row};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, HasIx, Icons, Ix, Theme, button, checkbox, icons::Embedded, text_field::TextField};
use std::sync::Arc;

struct Task { title: String, done: bool }

struct Todo { ix: Ix, icons: Icons, new: TextEdit, tasks: Vec<Task>, more: MenuButtonState }

impl HasIx for Todo {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl Todo {
    fn new(titles: &[&str]) -> Self {
        let tasks = titles.iter().map(|title| Task { title: (*title).to_owned(), done: false }).collect();
        // These icons are in the program, so they are there in the first frame.
        let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
        Self { ix: Ix::default(), icons, new: TextEdit::new(""), tasks, more: MenuButtonState::default() }
    }

    fn add(&mut self) {
        let title = std::mem::replace(&mut self.new, TextEdit::new("")).text.trim().to_owned();
        if !title.is_empty() { self.tasks.push(Task { title, done: false }) }
    }
}

fn view(app: &Todo, cx: &mut Cx<Todo>) -> El {
    let env = cx.env();
    let (theme, scale) = (if env.system_dark { Theme::dark() } else { Theme::light() }, env.scale);
    let new = TextField::new("new").label("New task").placeholder("What is there to do?")
        .on_edit(|app: &mut Todo| &mut app.new).on_submit(|app: &mut Todo, tx| { app.add(); tx.focus("new", false) }).view(app, &theme, &app.new).w(200.0);
    let add = button(app, &theme, "add", "Add", ButtonKind::Default, !app.new.text.trim().is_empty(), |app: &mut Todo| app.add());
    let more = MenuButton::new("more", "More", |app: &Todo| &app.more, |app: &mut Todo| &mut app.more).entries(vec![
        MenuEntry::Item(MenuItem::new("more.all", "Mark All as Done", |app: &mut Todo| app.tasks.iter_mut().for_each(|task| task.done = true))),
        MenuEntry::Item(MenuItem::new("more.clear", "Remove Done Tasks", |app: &mut Todo| app.tasks.retain(|task| !task.done))),
    ]).view(app, cx, &theme);
    let tasks = app.tasks.iter().enumerate().map(|(i, task)| {
        checkbox(app, &theme, &app.icons, scale, ("task", i), task.title.clone(), task.done, true, move |app: &mut Todo| app.tasks[i].done = !app.tasks[i].done)
    });
    col().w_full().h_full().px(16.0).py(16.0).gap(12.0).items_start().fill(theme.global_colors.panel_background)
        .child(row().gap(8.0).items_center().child(new).child(add).child(more.button))
        .children(tasks)
        // A menu is a window of its own, and it hangs from the root.
        .children(more.menu)
}

fn app() -> AppSpec<Todo> { AppSpec::new("Tasks", (420.0, 320.0), || Todo::new(&["Buy bread"]), view) }

fn main() { ruwel::fonts::app(app()).run() }

#[cfg(test)]
mod tests {
    use super::*;
    use ruwel_test::{TestWindow, Ui, key, role, text};

    fn open(titles: &[&str]) -> Ui<Todo> { TestWindow::new(420.0, 320.0).open(Todo::new(titles), view) }

    #[test]
    fn a_new_task_comes_last_and_the_field_is_empty_again() {
        let mut ui = open(&["Buy bread"]);
        assert!(ui.get(role("button", "Add")).is("disabled"), "there is nothing to add yet");
        ui.click("new");
        ui.type_text("Call Ada");
        ui.click(role("button", "Add"));
        assert!(ui.get(role("checkbox", "Call Ada")).is("unchecked"));
        assert_eq!(ui.get(role("textbox", "New task")).value, "");
        assert_eq!(ui.all(key("task_*")).len(), 2);
    }

    #[test]
    fn the_keyboard_adds_a_task_and_marks_it() {
        let mut ui = open(&[]);
        ui.press("tab");
        assert_eq!(ui.focused().as_deref(), Some("new"));
        ui.type_text("Call Ada");
        ui.press("enter");
        // Add is disabled again, so Tab goes from the field to More and to the task.
        for _ in 0..2 { ui.press("tab") }
        ui.press("space");
        assert!(ui.get(role("checkbox", "Call Ada")).is("checked"));
    }

    #[test]
    fn the_menu_removes_only_what_is_done() {
        let mut ui = open(&["Buy bread", "Call Ada"]);
        ui.click(role("checkbox", "Buy bread"));
        ui.click("more");
        ui.click(text("Remove Done Tasks"));
        assert!(!ui.has("more.menu") && !ui.has(role("checkbox", "Buy bread")));
        assert!(ui.has(role("checkbox", "Call Ada")));
    }

    #[test]
    fn a_screen_reader_gets_all_of_it() {
        let mut ui = open(&["Buy bread", "Call Ada"]);
        ui.click(role("checkbox", "Call Ada"));
        ui.click("more");
        ui.assert_snapshot("todo_with_its_menu");
    }

    #[test]
    fn a_screen_reader_and_a_keyboard_get_to_all_of_it() {
        // The check presses Tab, which moves the focus, so each state has a window of its own.
        for dark in [false, true] {
            let open = |titles: &[&str]| if dark { TestWindow::new(420.0, 320.0).dark() } else { TestWindow::new(420.0, 320.0) }.open(Todo::new(titles), view);
            open(&[]).check_accessibility();

            let mut writing = open(&["Buy bread"]);
            writing.click("new");
            writing.type_text("Call Ada");
            writing.check_accessibility();

            let mut done = open(&["Buy bread", "Call Ada"]);
            done.click(role("checkbox", "Buy bread"));
            done.check_accessibility();

            let mut menu = open(&["Buy bread"]);
            menu.click("more");
            menu.check_accessibility();
        }
    }

    #[test]
    fn a_long_title_fits_in_the_dark_theme_too() {
        // The layout is checked at each step, so a test that only opens a state is a test of its layout.
        TestWindow::new(420.0, 320.0).dark().scale(1.0).open(Todo::new(&["Ask what the longest word in the whole of the dictionary is"]), view);
    }

    #[test]
    fn the_app_starts_with_a_task() {
        let ui = TestWindow::new(420.0, 320.0).open_app(ruwel::fonts::app(app()));
        assert!(ui.has(role("checkbox", "Buy bread")));
    }
}
