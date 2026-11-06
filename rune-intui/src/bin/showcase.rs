//! Ruwel showcase: a few Int UI components on Rune, laid out like the Components view of Jewel's
//! standalone sample. `cargo run --bin showcase` opens the window;
//! `-- --snap out.png --scene checkboxes-dark --scale 2` renders one section headless.

use rune::{AppSpec, Cx, El, Family, TextEdit, TextStyle, col, el, row, text};
use ruwel::{BASELINE_SHIM, BODY, ButtonKind, HasIx, Ix, Theme, button, checkbox, link, radio, text_field};

const SECTIONS: [&str; 5] = ["Buttons", "Checkboxes", "Radio buttons", "Links", "Text fields"];
const H1: TextStyle = TextStyle { size: 20.0, weight: 600.0, family: Family::Sans, line_height: 24.0, ..TextStyle::new(20.0, 600.0) };

struct App {
    ix: Ix,
    dark: bool,
    section: usize,
    clicks: u32,
    checks: [bool; 2],
    choice: usize,
    link_clicks: u32,
    name: TextEdit,
    locked: TextEdit,
}

impl Default for App {
    fn default() -> Self {
        App { ix: Ix::default(), dark: false, section: 0, clicks: 0, checks: [true, false], choice: 0, link_clicks: 0,
              name: TextEdit::new(""), locked: TextEdit::new("Read-only value") }
    }
}

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn name_edit(s: &mut App) -> &mut TextEdit { &mut s.name }
fn locked_edit(s: &mut App) -> &mut TextEdit { &mut s.locked }

fn caption(t: Theme, s: String) -> El { text(s).font(BODY).color(t.text_info()).offset(0.0, BASELINE_SHIM) }

fn demo(s: &App, t: Theme) -> El {
    let body = col().gap(12.0);
    match s.section {
        0 => body
            .child(row().gap(8.0)
                .child(button(s, t, "ok", "OK", ButtonKind::Default, true, |s| s.clicks += 1))
                .child(button(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, |s| s.clicks += 1)))
            .child(row().gap(8.0)
                .child(button(s, t, "ok_off", "OK", ButtonKind::Default, false, |_| {}))
                .child(button(s, t, "cancel_off", "Cancel", ButtonKind::Outlined, false, |_| {})))
            .child(caption(t, format!("Clicked {} times", s.clicks))),
        1 => body
            .child(checkbox(s, t, "cb_updates", "Check for updates", s.checks[0], true, |s| s.checks[0] = !s.checks[0]))
            .child(checkbox(s, t, "cb_beta", "Include beta versions", s.checks[1], true, |s| s.checks[1] = !s.checks[1]))
            .child(checkbox(s, t, "cb_on_off", "Disabled, checked", true, false, |_| {}))
            .child(checkbox(s, t, "cb_off_off", "Disabled, unchecked", false, false, |_| {})),
        2 => body
            .child(radio(s, t, "r_small", "Small", s.choice == 0, true, |s| s.choice = 0))
            .child(radio(s, t, "r_medium", "Medium", s.choice == 1, true, |s| s.choice = 1))
            .child(radio(s, t, "r_large", "Large", s.choice == 2, true, |s| s.choice = 2))
            .child(radio(s, t, "r_off", "Disabled", false, false, |_| {})),
        3 => body
            .child(link(s, t, "lnk_docs", "Open the documentation", true, |s| s.link_clicks += 1))
            .child(link(s, t, "lnk_off", "Disabled link", false, |_| {}))
            .child(caption(t, format!("Link opened {} times", s.link_clicks))),
        _ => body
            .child(row().w(240.0).child(text_field::<App>(t, "tf_name", &s.name, "Your name", true, name_edit)))
            .child(row().w(240.0).child(text_field::<App>(t, "tf_locked", &s.locked, "", false, locked_edit))),
    }
}

fn nav_item(s: &App, t: Theme, i: usize) -> El {
    let key = ["nav0", "nav1", "nav2", "nav3", "nav4"][i];
    let selected = s.section == i;
    let hovered = s.ix.hovered == Some(key);
    // Jewel's list selection: blue 11 (light) / blue 2 (dark); hover: gray 12 / gray 3.
    let bg = if selected { Some(if t.dark { t.blue(2) } else { t.blue(11) }) }
        else if hovered { Some(if t.dark { t.gray(3) } else { t.gray(12) }) } else { None };
    let mut r = row().key(key).role("tab").label(SECTIONS[i]).checked(selected).h(28.0).px(10.0).radius(4.0).center_y()
        .child(text(SECTIONS[i]).font(BODY).color(t.text()).offset(0.0, BASELINE_SHIM))
        .on_hover_change(move |s: &mut App, inside, _| {
            if inside { s.ix.hovered = Some(key) } else if s.ix.hovered == Some(key) { s.ix.hovered = None }
        })
        .on_press(move |s: &mut App| s.section = i);
    if let Some(bg) = bg { r = r.fill(bg); }
    r
}

fn view(s: &App, _cx: &mut Cx<App>) -> El {
    let t = Theme { dark: s.dark };
    let header_bg = if t.dark { t.gray(1) } else { t.gray(12) };
    let divider = if t.dark { t.gray(1) } else { t.gray(12) };
    let title_bar = row().h(40.0).w_full().px(12.0).fill(header_bg).center_y()
        .child(text("Components").font(BODY).color(t.text()).offset(0.0, BASELINE_SHIM))
        .child(row().grow(1.0).center().child(text("Ruwel showcase").font(BODY).color(t.text_info()).offset(0.0, BASELINE_SHIM)))
        .child(button(s, t, "theme", if s.dark { "Light theme" } else { "Dark theme" }, ButtonKind::Outlined, true,
                      |s| s.dark = !s.dark));
    let nav = col().w(180.0).h_full().padding(8.0).gap(2.0).fill(t.panel())
        .children((0..SECTIONS.len()).map(|i| nav_item(s, t, i)));
    let content = col().grow(1.0).h_full().padding(24.0).gap(24.0).fill(t.panel())
        .child(text(SECTIONS[s.section]).font(H1).color(t.text()))
        .child(demo(s, t));
    // Compose keeps focus when a press lands on nothing focusable; the root opts in (see the fixture).
    col().w_full().h_full().fill(t.panel()).on_press(|_: &mut App| {}).preserve_focus_on_press(true)
        .child(title_bar)
        .child(el().h(1.0).w_full().fill(divider))
        .child(row().grow(1.0).w_full().min_h(0.0)
            .child(nav)
            .child(el().w(1.0).h_full().fill(divider))
            .child(content))
}

fn main() {
    rune::run(AppSpec::<App> {
        scenes: &[
            ("buttons", |s| s.section = 0), ("checkboxes", |s| s.section = 1), ("radios", |s| s.section = 2),
            ("links", |s| s.section = 3), ("fields", |s| s.section = 4),
            ("buttons-dark", |s| { s.section = 0; s.dark = true }), ("checkboxes-dark", |s| { s.section = 1; s.dark = true }),
            ("radios-dark", |s| { s.section = 2; s.dark = true }), ("links-dark", |s| { s.section = 3; s.dark = true }),
            ("fields-dark", |s| { s.section = 4; s.dark = true }),
        ],
        ..AppSpec::new("Ruwel showcase", (720.0, 420.0), App::default, view)
    });
}
