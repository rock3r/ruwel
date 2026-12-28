//! An app with the inspector and a component of its own. `docs/LAYOUT_INSPECTOR.md` explains it.
//!
//! `cargo run -p ruwel-test --example inspected` opens its window: press F12. With `-- --watch` it also prints each change as a
//! line of JSON, as an agent reads it.
use rune::{AppSpec, Cx, El, Waker, col, row, text};
use ruwel::inspector::{self, HasInspector, Inspector};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
use std::{cell::Cell, thread, time::Duration};

struct Person { name: &'static str, invited: bool }

/// `dark` is the theme of the last frame: the inspector's own window takes it too.
struct Guests { ix: Ix, dark: Cell<bool>, inspector: Inspector, people: Vec<Person> }

impl HasIx for Guests {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

impl HasInspector for Guests {
    fn inspector(&self) -> &Inspector { &self.inspector }
    fn inspector_mut(&mut self) -> &mut Inspector { &mut self.inspector }
}

impl Guests {
    fn new() -> Self {
        let people = ["Ada", "Grace", "Linus"].map(|name| Person { name, invited: false }).into();
        Self { ix: Ix::default(), dark: Cell::default(), inspector: Inspector::default(), people }
    }
}

/// A component of the app. With `#[track_caller]`, the inspector shows the line that called this function.
#[track_caller]
fn guest_row(app: &Guests, theme: &Theme, i: usize) -> El {
    let person = &app.people[i];
    let key = format!("guest{i}");
    inspector::component(&key, "GuestRow", || vec![("name", person.name.to_owned()), ("invited", person.invited.to_string())]);
    let title = if person.invited { "Take Back" } else { "Invite" };
    row().key(key).gap(8.0).items_center()
        .child(text(person.name).color(theme.content_color).w(80.0))
        .child(button(app, theme, format!("invite{i}"), title, ButtonKind::Outlined, true, move |app: &mut Guests| app.people[i].invited ^= true))
}

fn view(app: &Guests, cx: &mut Cx<Guests>) -> El {
    app.dark.set(cx.env().system_dark);
    let theme = if app.dark.get() { Theme::dark() } else { Theme::light() };
    inspector::wrap(app, cx, &theme, |app, _| {
        col().w_full().h_full().px(16.0).py(16.0).gap(8.0).items_start().fill(theme.global_colors.panel_background)
            .children((0..app.people.len()).map(|i| guest_row(app, &theme, i)))
    })
}

/// Prints what changed on the screen, until the app ends. It has all text on the screen, so an app must ask the user before it sends it away.
fn watch(app: &mut Guests, _: Waker) {
    if !std::env::args().any(|argument| argument == "--watch") { return }
    app.inspector.collect = true;
    let bridge = app.inspector.bridge.clone();
    thread::spawn(move || {
        let (mut last, mut before) = (0, bridge.snapshot());
        loop {
            let Some((number, now)) = bridge.changed(last, Duration::from_secs(60)) else { continue };
            println!("{}", now.changes_since(&before).to_json());
            (last, before) = (number, now);
        }
    });
}

fn main() {
    let app = AppSpec { setup: Some(watch), ..AppSpec::new("Guests", (900.0, 520.0), Guests::new, view) };
    inspector::attach(app, |app| app.dark.get()).run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruwel::inspector::Query;
    use ruwel_test::{TestWindow, Ui};

    fn open(change: impl FnOnce(&mut Inspector)) -> Ui<Guests> {
        let mut app = Guests { inspector: Inspector::enabled(), ..Guests::new() };
        change(&mut app.inspector);
        TestWindow::new(900.0, 520.0).open(app, view)
    }

    #[test]
    fn the_app_tells_the_inspector_its_theme() {
        assert!(TestWindow::new(900.0, 520.0).dark().open(Guests::new(), view).rt.state.dark.get());
        assert!(!TestWindow::new(900.0, 520.0).open(Guests::new(), view).rt.state.dark.get());
    }

    #[test]
    fn an_agent_reads_the_apps_own_component() {
        let mut ui = open(|inspector| inspector.collect = true);
        let before = inspector::sync_runtime(&mut ui.rt);
        ui.click("invite1");
        let now = inspector::sync_runtime(&mut ui.rt);
        let row = now.node_json(now.find("guest1").unwrap());
        assert_eq!(row["component"], "GuestRow");
        assert!(row["source"]["file"].as_str().unwrap().ends_with("inspected.rs"), "{row}");
        assert_eq!(row["props"], serde_json::json!({ "name": "Grace", "invited": "true" }));
        assert_eq!(now.query(&Query { role: Some("button".to_owned()), ..Query::text("Take Back") }).len(), 1);
        let changes = now.changes_since(&before);
        assert!(changes.changed.iter().any(|path| path.ends_with("guest1")) && !changes.changed.iter().any(|path| path.ends_with("guest0")), "{changes:?}");
    }

    #[test]
    fn the_panel_shows_the_same_as_the_data() {
        let mut ui = open(|inspector| { inspector.open = true; inspector.select("guest1") });
        let now = inspector::sync_runtime(&mut ui.rt);
        let row = now.node_json(now.find("guest1").unwrap());
        let shown: Vec<_> = ui.rt.elements().into_iter().filter(|e| e.path.contains("__insp")).filter_map(|e| e.text).collect();
        let state = row["sections"].as_array().unwrap().iter().find(|section| section["title"] == "State").unwrap();
        let of = |name: &str| state["rows"].as_array().unwrap().iter().find(|row| row["name"] == name).unwrap()["value"].as_str().unwrap();
        assert_eq!((of("Component"), of("Name"), of("Invited")), ("GuestRow", "Grace", "false"));
        for name in ["Component", "Source", "Name", "Invited"] {
            assert!(shown.windows(2).any(|two| two[0] == name && of(name).contains(&two[1])), "{name} is not in {shown:?}");
        }
    }
}
