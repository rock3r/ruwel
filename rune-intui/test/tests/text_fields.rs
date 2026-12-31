//! A text field as a screen reader and a test get it: one element, also with buttons in it (#980).
use rune::{Cx, El, TextEdit, col, text_input};
use ruwel::search_text_field::{SearchKeys, SearchTextField};
use ruwel::scrollable_container::{HasScrolls, ScrollKeys, vertically_scrollable_container};
use ruwel::{AccessibilityValue, HasIx, Icons, Ix, Scrolls, TextField, Theme, UiKey, text_field::TextArea};
use ruwel_test::{TestWindow, Ui, role};

struct App { ix: Ix, icons: Icons, name: TextEdit, city: TextEdit, query: TextEdit, off: TextEdit, first: TextEdit, second: TextEdit, notes: TextEdit, scrolls: Scrolls }

impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn open(view: fn(&App, &mut Cx<App>) -> El) -> Ui<App> {
    let edit = TextEdit::new;
    TestWindow::new(260.0, 200.0).open(App { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), name: edit("Ada"), city: edit("Rome"), query: edit("Tea"),
                                             off: edit("Milk"), first: edit("1"), second: edit("2"),
                                             notes: edit("1\n2\n3\n4\n5\n6"), scrolls: Scrolls::default() }, view)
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

const LONG: ScrollKeys = ScrollKeys { container: UiKey::lit("long"), content: UiKey::lit("long.content"), scrollbar: UiKey::lit("long.scrollbar") };
const OFF: ScrollKeys = ScrollKeys { container: UiKey::lit("off"), content: UiKey::lit("off.content"), scrollbar: UiKey::lit("off.scrollbar") };

/// An area is the text, in what scrolls it. The text is higher than the area here.
#[test]
fn a_text_area_is_one_element_in_what_scrolls_it() {
    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let t = Theme::light();
        col().w_full().h_full().padding(8.0).gap(8.0)
            .child(TextArea::new(LONG).placeholder("Notes").on_edit(|s: &mut App| &mut s.notes).view(s, cx, &t, &s.notes).w(200.0).h(64.0))
            .child(TextArea::new(OFF).label("Old notes").enabled(false).on_edit(|s: &mut App| &mut s.notes).view(s, cx, &t, &s.notes).w(200.0).h(64.0))
    }
    let mut ui = open(view);
    assert_eq!(ui.tree().lines().skip(1).collect::<Vec<_>>(), [
        "  scroll-view",
        r#"    multiline-text-input "Notes" key="long" value="1\n2\n3\n4\n5\n6""#,
        "  scroll-view",
        r#"    multiline-text-input "Old notes" key="off" value="1\n2\n3\n4\n5\n6" [disabled, read-only]"#,
    ]);
    let (long, off) = (ui.get("long"), ui.get("off"));
    assert_eq!((long.name.as_str(), long.bounds[3]), ("Notes", 64.0), "its place is the whole area");
    assert!(long.is("enabled") && off.is("disabled"));
    ui.click("long");
    ui.type_text("!");
    assert_eq!((ui.focused().as_deref(), ui.get("long").value.contains('!')), (Some("long"), true));

    // A long text in a disabled area can be read: a screen reader scrolls it as in Jewel, and the wheel does, which Jewel's doesn't (#1043).
    let tree = ui.rt.accessibility_value();
    let scrolls: Vec<_> = tree["children"].as_array().unwrap().iter().filter(|n| n["role"] == "scroll-view").map(|n| n["actions"].to_string()).collect();
    assert_eq!(scrolls, [r#"["scroll-up","scroll-down","set-scroll-offset"]"#; 2]);
    let top = |ui: &Ui<App>| ui.get("off.content").bounds[1];
    let start = top(&ui);
    ui.wheel("off", 0.0, 20.0);
    assert!(top(&ui) < start, "{} is not above {start}", top(&ui));
}

/// Neither Tab nor a click gives the focus to a disabled field or area. A button in the field is not disabled with it.
#[test]
fn a_disabled_field_takes_no_focus_and_its_button_does() {
    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let t = Theme::light();
        let keys = SearchKeys { field: "off", history: "history", clear: "off.clear" };
        col().w_full().h_full().padding(8.0).gap(8.0)
            .child(TextField::new("name").on_edit(|s: &mut App| &mut s.name).view(s, &t, &s.name).w(200.0))
            .child(SearchTextField::new(keys).enabled(false).on_edit(|s: &mut App| &mut s.off).view(s, &t, &s.icons, 2.0, &s.off).w(200.0))
            .child(TextArea::new(LONG).enabled(false).on_edit(|s: &mut App| &mut s.notes).view(s, cx, &t, &s.notes).w(200.0).h(64.0))
            .child(TextField::new("city").on_edit(|s: &mut App| &mut s.city).view(s, &t, &s.city).w(200.0))
    }
    let mut ui = open(view);
    assert_eq!(["off", "long", "off.clear"].map(|key| ui.get(key).is("disabled")), [true, true, false]);
    for key in ["off", "long"] {
        ui.click(key);
        assert_eq!(ui.focused(), None, "after a click on {key}");
    }
    let stops = [(); 4].map(|()| { ui.press("tab"); ui.focused().unwrap_or_default() });
    assert_eq!(stops, ["name", "off.clear", "city", "name"]);
    ui.click("off.clear");
    assert_eq!(ui.get("off").value, "");
}

/// The key of a panel around something that scrolls is not the key of the input in it: the container has a key of its own.
#[test]
fn a_panel_around_a_scrolled_input_does_not_give_it_its_key() {
    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let t = Theme::light();
        let input = text_input(&s.notes, t.body()).label("Raw").w(100.0).on_edit(|s: &mut App| &mut s.notes);
        let scrolled = vertically_scrollable_container(s, cx, &t, cx.env().scale, LONG, &t.scrollbar.system_style(cx), input);
        col().w_full().h_full().child(col().key("panel").role("none").child(scrolled.w(200.0).h(64.0)))
    }
    let ui = open(view);
    assert_eq!(ui.tree().lines().skip(1).collect::<Vec<_>>(), [
        r#"  group key="long""#,
        "    scroll-view",
        r#"      multiline-text-input "Raw" value="1\n2\n3\n4\n5\n6""#,
    ]);
}

/// A double-click takes the word under the pointer and no space, also on Windows, as in Compose.
#[test]
fn a_double_click_takes_the_word_alone() {
    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let t = Theme::light();
        col().w_full().h_full().padding(8.0).gap(8.0)
            .child(TextField::new("name").on_edit(|s: &mut App| &mut s.name).view(s, &t, &s.name).w(200.0))
            .child(TextArea::new(LONG).on_edit(|s: &mut App| &mut s.notes).view(s, cx, &t, &s.notes).w(200.0).h(64.0))
    }
    let mut ui = open(view);
    let text = "word ".repeat(40);
    (ui.rt.state.name, ui.rt.state.notes) = (TextEdit::new(&text), TextEdit::new(&text));
    ui.rt.frame(1.0);
    for key in ["name", "long"] {
        ui.double_click(key);
        let edit = if key == "name" { &ui.rt.state.name } else { &ui.rt.state.notes };
        let (from, to) = edit.range();
        assert_eq!(&edit.text[from..to], "word", "{key}");
    }
}
