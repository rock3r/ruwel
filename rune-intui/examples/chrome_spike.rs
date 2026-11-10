//! Spike for issue #39: a Jewel-style title bar in a borderless window on Windows and Linux.
//!
//! `cargo run --example chrome_spike` opens it. On macOS it keeps the native traffic lights, as
//! the showcase does. On Windows and Linux the window has no native frame: the app draws a 40 dp
//! bar, a 1 dp border and the minimise, maximise and close buttons, as Jewel's `TitleBarOnLinux`
//! does.
//!
//! Without a Rune change, the bar drags the window, a double click maximises and restores it, and
//! close works. Minimise, maximise, the resize edges and the window menu need
//! `rune-window-chrome.patch`. Apply it to `vendor/rune` and build with
//! `--features window-chrome-patch` to try them. See `docs/FINDING-window-chrome.md`.
//!
//! The colours are Jewel's dark title bar. The control buttons are drawn from plain shapes; they
//! are not checked against Jewel's icons or metrics yet (epic #4 owns that).

use rune::{App as RuneApp, AppSpec, Chrome, Color, Cx, El, WindowOptions, col, el, row, text};
use ruwel::{HasIx, Ix, Theme, interactive};

#[derive(Default)]
struct App {
    ix: Ix,
    active: bool,
    /// Without the patch the app cannot know the OS state, so it tracks its own guess.
    #[cfg(not(feature = "window-chrome-patch"))]
    maximized_guess: bool,
}

impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn hex(x: &str) -> Color { rune::color::hex(x).expect("hex") }

/// Jewel's dark title bar colours (IntUiTitleBarStyling, dark), as the showcase uses them.
struct Bar { bg: Color, content: Color, inactive: Color, border: Color, hover: Color, close_hover: Color }
fn bar() -> Bar {
    Bar { bg: hex("#2B2D30"), content: hex("#DFE1E5"), inactive: hex("#6F737A"), border: hex("#43454A"),
        hover: hex("#383A42"), close_hover: hex("#E81123") }
}

/// The bar height (Jewel's `TitleBarMetrics.height`) and the control button size.
const BAR_H: f32 = 40.0;
const BUTTON: f32 = 40.0;

#[derive(Clone, Copy, PartialEq)]
enum Control { Minimize, Maximize, Restore, Close }

/// The glyph inside a control button: a 10 dp line, box, double box or cross.
fn glyph(c: Control, color: Color) -> El {
    let line = |w: f32, h: f32| el().size(w, h).fill(color);
    let frame = |size: f32| el().size(size, size).border(1.0, color);
    match c {
        Control::Minimize => line(10.0, 1.0),
        Control::Maximize => frame(10.0),
        Control::Restore => el().size(10.0, 10.0)
            .child(frame(8.0).absolute(2.0, 0.0))
            .child(frame(8.0).absolute(0.0, 2.0).fill(bar().bg)),
        Control::Close => el().size(12.0, 12.0)
            .child(line(14.0, 1.0).absolute(-1.0, 5.5).rotate(std::f32::consts::FRAC_PI_4))
            .child(line(14.0, 1.0).absolute(-1.0, 5.5).rotate(-std::f32::consts::FRAC_PI_4)),
    }
}

fn control(s: &App, c: Control) -> El {
    let (key, label) = match c {
        Control::Minimize => ("ctl_min", "Minimize"),
        Control::Maximize => ("ctl_max", "Maximize"),
        Control::Restore => ("ctl_max", "Restore"),
        Control::Close => ("ctl_close", "Close"),
    };
    let b = bar();
    let f = s.ix.state(key, true);
    let hover = if c == Control::Close { b.close_hover } else { b.hover };
    let ink = if !s.active { b.inactive } else if f.hovered && c == Control::Close { Color::WHITE } else { b.content };
    let mut button = row().key(key).role("button").label(label).focusable(false)
        .size(BUTTON, BAR_H).center().child(glyph(c, ink))
        .on_press_tx(move |s: &mut App, tx| match c {
            Control::Close => tx.close_window(),
            Control::Minimize => tx.minimize(),
            Control::Maximize | Control::Restore => toggle_maximize(s, tx),
        });
    if f.hovered || f.pressed { button = button.fill(hover) }
    interactive::<App>(button, key, true)
}

#[cfg(feature = "window-chrome-patch")]
fn toggle_maximize(_: &mut App, tx: &mut rune::Tx) { tx.toggle_maximize() }
/// Unpatched Rune has no maximise request. The button only flips the app's guess, so the icon
/// changes and nothing else does: this is the gap the patch fills.
#[cfg(not(feature = "window-chrome-patch"))]
fn toggle_maximize(s: &mut App, _: &mut rune::Tx) { s.maximized_guess = !s.maximized_guess }

#[cfg(feature = "window-chrome-patch")]
fn maximized(_: &App, cx: &Cx<App>) -> bool { cx.window_maximized() }
#[cfg(not(feature = "window-chrome-patch"))]
fn maximized(s: &App, _: &Cx<App>) -> bool { s.maximized_guess }

fn title_bar(s: &App, cx: &Cx<App>) -> El {
    let b = bar();
    let native_controls = cfg!(target_os = "macos");
    let left = if native_controls { 80.0 } else { 8.0 };
    let max = if maximized(s, cx) { Control::Restore } else { Control::Maximize };
    let title = text("Ruwel chrome spike").font(Theme::dark().body()).rounded_lines().color(if s.active { b.content } else { b.inactive });
    // Jewel's TitleBarOnLinux lays the controls out at the end: minimise, maximise, close.
    let controls = (!native_controls).then(|| row()
        .child(control(s, Control::Minimize))
        .child(control(s, max))
        .child(control(s, Control::Close)));
    row().key("title_bar").h(BAR_H).w_full().fill(b.bg).window_drag().center_y().pl(left)
        .child(row().absolute(0.0, 0.0).w_full().h(BAR_H).center().inert().child(title))
        .child(el().grow(1.0))
        .children(controls)
}

/// Invisible strips on the window's edges that resize it, as a native frame does. Only with the
/// patch; without it a borderless window cannot be resized with the pointer.
#[cfg(feature = "window-chrome-patch")]
fn resize_edges(maximized: bool) -> Vec<El> {
    use rune::WindowEdge as E;
    if maximized || cfg!(target_os = "macos") { return Vec::new(); }
    // 4 dp edges and 8 dp corners: the size of a native Windows 11 and GNOME resize border is
    // not measured yet (see the finding).
    const EDGE: f32 = 4.0;
    const CORNER: f32 = 8.0;
    let strip = |key: &'static str, edge: E| el().key(key).window_resize(edge);
    vec![
        strip("edge_n", E::North).pin(Some(CORNER), Some(0.0), Some(CORNER), None).h(EDGE),
        strip("edge_s", E::South).pin(Some(CORNER), None, Some(CORNER), Some(0.0)).h(EDGE),
        strip("edge_w", E::West).pin(Some(0.0), Some(CORNER), None, Some(CORNER)).w(EDGE),
        strip("edge_e", E::East).pin(None, Some(CORNER), Some(0.0), Some(CORNER)).w(EDGE),
        strip("edge_nw", E::NorthWest).pin(Some(0.0), Some(0.0), None, None).size(CORNER, CORNER),
        strip("edge_ne", E::NorthEast).pin(None, Some(0.0), Some(0.0), None).size(CORNER, CORNER),
        strip("edge_sw", E::SouthWest).pin(Some(0.0), None, None, Some(0.0)).size(CORNER, CORNER),
        strip("edge_se", E::SouthEast).pin(None, None, Some(0.0), Some(0.0)).size(CORNER, CORNER),
    ]
}
#[cfg(not(feature = "window-chrome-patch"))]
fn resize_edges(_: bool) -> Vec<El> { Vec::new() }

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::dark();
    let b = bar();
    let maximized = maximized(s, cx);
    let body = col().grow(1.0).w_full().padding(24.0).gap(8.0).fill(t.global_colors.panel_background)
        .child(text("Drag the bar. Double-click it. Right-click it for the window menu.").font(t.body()).rounded_lines().color(t.global_colors.text.normal))
        .child(text(if cfg!(feature = "window-chrome-patch") { "Built with rune-window-chrome.patch." }
            else { "Built against unpatched Rune: minimise, maximise, resize and the menu do nothing." })
            .font(t.body()).rounded_lines().color(t.global_colors.text.info));
    // Jewel's DecoratedWindow on Linux: a 1 dp border in the window's active or inactive colour,
    // dropped while maximised.
    let border = if maximized || cfg!(target_os = "macos") { 0.0 } else { 1.0 };
    let border_color = if s.active { b.border } else { b.border.alpha(0.6) };
    col().w_full().h_full().fill(t.global_colors.panel_background).border(border, border_color).padding(border)
        .on_window_focus(|s: &mut App, focused, _| s.active = focused)
        .child(title_bar(s, cx))
        .child(el().h(1.0).w_full().fill(b.border))
        .child(body)
        .children(resize_edges(maximized))
}

fn main() {
    let spec = AppSpec::<App> {
        scenes: &[
            ("active", |s| s.active = true),
            ("inactive", |s| s.active = false),
        ],
        ..AppSpec::new("Ruwel chrome spike", (640.0, 360.0), || App { active: true, ..App::default() }, view)
    };
    let app = RuneApp::new(spec);
    // macOS keeps its titled window with the content under a transparent title bar.
    // Windows and Linux get no native frame at all: the app draws it.
    let app = if cfg!(target_os = "macos") {
        app.chrome(Chrome { full_size_content: true, traffic_lights: Some((14.0, 13.0)), drag_regions: true })
    } else {
        app.window_options(WindowOptions { borderless: true, ..WindowOptions::default() })
            .chrome(Chrome { drag_regions: true, ..Chrome::DEFAULT })
    };
    app.run();
}
