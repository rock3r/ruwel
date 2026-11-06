//! Ruwel showcase: a few Int UI components on Rune, laid out like the Components view of Jewel's
//! standalone sample. Runs natively (`cargo run --bin showcase`) and in the browser (the wasm
//! `start` export in lib.rs).

use super::{BASELINE_SHIM, BODY, ButtonKind, HasIx, Icons, Ix, Theme, button, checkbox, interactive, link, radio, text_field};
use rune::{App as RuneApp, AppSpec, Chrome, Color, Cx, El, Family, TextEdit, TextStyle, col, el, row, text};

const SECTIONS: [&str; 5] = ["Buttons", "Checkboxes", "Radio buttons", "Links", "Text fields"];
const H1: TextStyle = TextStyle { size: 20.0, weight: 600.0, family: Family::Sans, line_height: 24.0, ..TextStyle::new(20.0, 600.0) };

/// Jewel standalone's theme cycle: Light (dark header) -> Light with light header -> Dark.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode { #[default] Light, LightHeader, Dark }

struct App {
    ix: Ix,
    icons: Option<Icons>,
    mode: Mode,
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
        App { ix: Ix::default(), icons: None, mode: Mode::Light, section: 0, clicks: 0, checks: [true, false], choice: 0, link_clicks: 0,
              name: TextEdit::new(""), locked: TextEdit::new("Read-only value") }
    }
}

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn name_edit(s: &mut App) -> &mut TextEdit { &mut s.name }
fn locked_edit(s: &mut App) -> &mut TextEdit { &mut s.locked }

fn times(what: &str, n: u32) -> String { format!("{what} {n} {}", if n == 1 { "time" } else { "times" }) }

fn caption(t: Theme, s: String) -> El { text(s).font(BODY).color(t.text_info()).offset(0.0, BASELINE_SHIM) }

fn demo(s: &App, t: Theme, scale: f32) -> El {
    let body = col().gap(12.0);
    match s.section {
        0 => body
            .child(row().gap(8.0)
                .child(button(s, t, "ok", "OK", ButtonKind::Default, true, |s| s.clicks += 1))
                .child(button(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, |s| s.clicks += 1)))
            .child(row().gap(8.0)
                .child(button(s, t, "ok_off", "OK", ButtonKind::Default, false, |_| {}))
                .child(button(s, t, "cancel_off", "Cancel", ButtonKind::Outlined, false, |_| {})))
            .child(caption(t, times("Clicked", s.clicks))),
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
            .child(row().gap(2.0).center_y()
                .child(link(s, t, "lnk_docs", "Open the documentation", true, |s| s.link_clicks += 1))
                .child(icon(s, "expui/ide/externalLink.svg", t.dark, 16.0, scale)))
            .child(link(s, t, "lnk_off", "Disabled link", false, |_| {}))
            .child(caption(t, times("Link opened", s.link_clicks))),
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
        .on_hover_change(move |s: &mut App, inside, tx| {
            tx.instant();
            if inside { s.ix.hovered = Some(key) } else if s.ix.hovered == Some(key) { s.ix.hovered = None }
        })
        .on_press_tx(move |s: &mut App, tx| { tx.instant(); s.section = i });
    if let Some(bg) = bg { r = r.fill(bg); }
    r
}

fn icon(s: &App, path: &str, dark: bool, size: f32, scale: f32) -> El {
    match &s.icons { Some(i) => i.icon(path, dark, size, scale), None => el().size(size, size) }
}

/// Jewel's IntUiTitleBarStyling colours for each header mode.
struct Bar { bg: Color, content: Color, border: Color, project: Color, dark: bool, hover: Color, pressed: Color, drop_hover: Color }
fn bar(mode: Mode) -> Bar {
    let h = |x: &str| rune::color::hex(x).expect("hex");
    match mode {
        Mode::Light => Bar { bg: h("#27282E"), content: h("#EBECF0"), border: h("#494B57"), project: h("#654B40"), dark: true,
            hover: h("#383A42"), pressed: h("#383A42"), drop_hover: Color::WHITE.alpha(0.1) },
        Mode::LightHeader => Bar { bg: h("#F7F8FA"), content: h("#000000"), border: h("#DFE1E5"), project: h("#F5D4C1"), dark: false,
            hover: h("#EBECF0"), pressed: h("#DFE1E5"), drop_hover: Color::BLACK.alpha(0.05) },
        Mode::Dark => Bar { bg: h("#2B2D30"), content: h("#DFE1E5"), border: h("#43454A"), project: h("#654B40"), dark: true,
            hover: h("#383A42"), pressed: h("#383A42"), drop_hover: Color::WHITE.alpha(0.1) },
    }
}

/// Space the macOS traffic lights take (Chrome places them at 14, 13; three 14 pt buttons, 23 pt apart).
const LEFT_INSET: f32 = if cfg!(target_os = "macos") { 80.0 } else { 8.0 };

/// Jewel's DecoratedWindow title bar: 40 dp, a project-colour gradient from x = -100 to 400 dp,
/// a dropdown on the left, the title centred on the whole window, icon buttons on the right.
fn title_bar(s: &App, scale: f32) -> El {
    let b = bar(s.mode);
    let drop_f = s.ix.flags("tb_view", true);
    let dropdown = interactive::<App>(row().key("tb_view").role("button").label("Components").focusable(true).no_focus_ring()
        .h(30.0).pl(10.0).radius(6.0).gap(4.0).center_y()
        .child(icon(s, "expui/toolwindows/palette.svg", b.dark, 20.0, scale))
        .child(text("Components").font(BODY).color(b.content).offset(0.0, BASELINE_SHIM))
        .child(row().size(20.0, 24.0).center().child(icon(s, "expui/general/chevronDown.svg", b.dark, 16.0, scale))), "tb_view", true);
    let dropdown = if drop_f.hovered || drop_f.pressed { dropdown.fill(b.drop_hover) } else { dropdown };
    let theme_f = s.ix.flags("tb_theme", true);
    let next = match s.mode { Mode::Light => "Light with light header", Mode::LightHeader => "Dark", Mode::Dark => "Light" };
    let mut theme = row().key("tb_theme").role("button").label(next).focusable(true).no_focus_ring()
        .size(30.0, 30.0).radius(4.0).center()
        .child(icon(s, if s.mode == Mode::Dark { "expui/meetNewUi/darkTheme.svg" } else { "expui/meetNewUi/lightTheme.svg" }, b.dark, 20.0, scale))
        .on_press_tx(|s: &mut App, tx| { tx.instant(); s.mode = match s.mode { Mode::Light => Mode::LightHeader, Mode::LightHeader => Mode::Dark, Mode::Dark => Mode::Light } });
    if theme_f.pressed { theme = theme.fill(b.pressed) } else if theme_f.hovered { theme = theme.fill(b.hover) }
    let theme = interactive::<App>(theme, "tb_theme", true);
    row().h(40.0).w_full().fill(b.bg).window_drag().center_y().pl(LEFT_INSET).pr(5.0)
        // Gradient layer and centred title sit behind the controls and take no input.
        .child(el().absolute(-100.0, 0.0).w(500.0).h(40.0).inert()
            .linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, b.bg), (0.5, b.project), (1.0, b.bg)]))
        .child(row().absolute(0.0, 0.0).w_full().h(40.0).center().inert()
            .child(text("Ruwel showcase").font(BODY).color(b.content).offset(0.0, BASELINE_SHIM)))
        .child(dropdown)
        .child(el().grow(1.0))
        .child(row().size(40.0, 40.0).center().child(theme))
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme { dark: s.mode == Mode::Dark };
    let divider = if t.dark { t.gray(1) } else { t.gray(12) };
    let scale = cx.env().scale;
    let title_bar = col().w_full().child(title_bar(s, scale)).child(el().h(1.0).w_full().fill(bar(s.mode).border));
    let nav = col().w(180.0).h_full().padding(8.0).gap(2.0).fill(t.panel())
        .children((0..SECTIONS.len()).map(|i| nav_item(s, t, i)));
    let content = col().grow(1.0).h_full().padding(24.0).gap(24.0).fill(t.panel())
        .child(text(SECTIONS[s.section]).font(H1).color(t.text()))
        .child(demo(s, t, cx.env().scale));
    // Compose keeps focus when a press lands on nothing focusable; the root opts in (see the fixture).
    col().w_full().h_full().fill(t.panel()).on_press(|_: &mut App| {}).preserve_focus_on_press(true)
        .child(title_bar)
        .child(row().grow(1.0).w_full().min_h(0.0)
            .child(nav)
            .child(el().w(1.0).h_full().fill(divider))
            .child(content))
}

pub fn run() {
    let spec = AppSpec::<App> {
        scenes: &[
            ("buttons", |s| s.section = 0), ("checkboxes", |s| s.section = 1), ("radios", |s| s.section = 2),
            ("links", |s| s.section = 3), ("fields", |s| s.section = 4),
            ("buttons-dark", |s| { s.section = 0; s.mode = Mode::Dark }), ("checkboxes-dark", |s| { s.section = 1; s.mode = Mode::Dark }),
            ("radios-dark", |s| { s.section = 2; s.mode = Mode::Dark }), ("links-dark", |s| { s.section = 3; s.mode = Mode::Dark }),
            ("fields-dark", |s| { s.section = 4; s.mode = Mode::Dark }),
            ("links-lightheader", |s| { s.section = 3; s.mode = Mode::LightHeader }),
        ],
        setup: Some(|s, waker| s.icons = Some(Icons::new(waker))),
        ..AppSpec::new("Ruwel showcase", (720.0, 420.0), App::default, view)
    };
    // macOS: Jewel's DecoratedWindow look. A transparent title bar with the content under it, the
    // traffic lights inside our 40 dp bar, and only `.window_drag()` regions moving the window.
    RuneApp::new(spec)
        .chrome(Chrome { full_size_content: true, traffic_lights: Some((14.0, 13.0)), drag_regions: true })
        .run();
}
