//! A text field as a screen reader and a test get it: one element, also with buttons in it (#980).
use rune::{Cx, El, TextEdit, col, text_input};
use ruwel::search_text_field::{SearchKeys, SearchTextField};
use ruwel::{HasIx, Icons, Ix, TextField, Theme};
use ruwel_test::{TestWindow, Ui, role};

struct App { ix: Ix, icons: Icons, name: TextEdit, city: TextEdit, query: TextEdit, off: TextEdit, first: TextEdit, second: TextEdit }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn open(view: fn(&App, &mut Cx<App>) -> El) -> Ui<App> {
    let edit = TextEdit::new;
    TestWindow::new(260.0, 200.0).open(App { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), name: edit("Ada"), city: edit("Rome"), query: edit("Tea"),
                                             off: edit("Milk"), first: edit("1"), second: edit("2") }, view)
}

#[test]
fn a_field_is_one_element_and_its_buttons_are_their_own() {
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let t = Theme::light();
        let search = |field, clear| SearchTextField::new(SearchKeys { field, history: "history", clear }).placeholder("Search");
        col().w_full().h_full().padding(8.0).gap(8.0)
            .child(TextField::new("name").placeholder("Name").on_edit(|s: &mut App| &mut s.name).view(s, &t, &s.name).w(200.0))
            .child(TextField::new("city").label("City").view(s, &t, &s.city).w(200.0))
            .child(search("query", "query.clear").on_edit(|s: &mut App| &mut s.query).view(s, &t, &s.icons, 2.0, &s.query).w(200.0))
            .child(search("off", "off.clear").enabled(false).on_edit(|s: &mut App| &mut s.off).view(s, &t, &s.icons, 2.0, &s.off).w(200.0))
    }
    let mut ui = open(view);
    assert_eq!(ui.tree().lines().skip(1).collect::<Vec<_>>(), [
        r#"  text-input "Name" key="name" value="Ada""#,
        r#"  text-input "City" key="city" value="Rome" [read-only]"#,
        r#"  text-input "Search" key="query" value="Tea""#,
        r#"  button "Clear" key="query.clear""#,
        r#"  text-input "Search" key="off" value="Milk" [disabled, read-only]"#,
        r#"  button "Clear" key="off.clear""#,
    ]);
    let (name, city, off) = (ui.get("name"), ui.get("city"), ui.get("off"));
    assert_eq!((name.role.as_str(), name.name.as_str(), name.value.as_str()), ("text-input", "Name", "Ada"));
    assert!(name.is("enabled") && city.is("read-only") && off.is("disabled"));
    // Its place is the whole field, where the pointer gets to it.
    assert_eq!((name.bounds[2], name.bounds[3]), (200.0, 28.0));
    ui.click("name");
    ui.type_text("!");
    assert_eq!((ui.focused().as_deref(), ui.get("name").value.as_str()), (Some("name"), "Ada!"));
}

/// A key that the tree leaves out is a field's only when the field is all that it is the closest key of.
#[test]
fn a_panel_around_fields_does_not_give_them_its_key() {
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let t = Theme::light();
        let raw = |edit: &TextEdit, name: &str| text_input(edit, t.body()).single_line().label(name).w(100.0);
        col().w_full().h_full().padding(8.0).gap(8.0)
            .child(col().key("around").role("none").child(TextField::new("name").label("Name").on_edit(|s: &mut App| &mut s.name).view(s, &t, &s.name).w(200.0)))
            .child(col().key("two").role("none").child(raw(&s.first, "First").on_edit(|s: &mut App| &mut s.first)).child(raw(&s.second, "Second").on_edit(|s: &mut App| &mut s.second)))
    }
    let ui = open(view);
    assert_eq!(ui.tree().lines().skip(1).collect::<Vec<_>>(), [
        r#"  text-input "Name" key="name" value="Ada""#,
        r#"  text-input "First" value="1""#,
        r#"  text-input "Second" value="2""#,
    ]);
    assert_eq!(ui.get(role("textbox", "First")).key, "");
}
