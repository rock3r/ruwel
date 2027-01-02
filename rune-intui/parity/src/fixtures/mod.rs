//! Parity fixtures, one module per component. Each module declares its state, its view (the same
//! layout as the Jewel oracle's fixture of the same name), its forced-state scenes and what the
//! scenario runner observes. `docs/ADDING_A_COMPONENT.md` shows how to add one.

use rune::{Cx, El};
use ruwel::HasIx;
use serde_json::{Map, Value};

/// A forced-state scene: its name and how it changes the initial state.
pub type Scene<S> = (&'static str, fn(&mut S));

/// A component fixture. The Jewel side declares the same name, size, keys and scenes in
/// `jewel-oracle/src/main/kotlin/fixtures/`.
pub trait Spec: HasIx + Default + Sized {
    /// Directory name in `scenarios/` and `out/`; the Jewel fixture has the same name.
    const NAME: &'static str;
    /// Window size in points.
    const SIZE: (f32, f32) = (240.0, 112.0);
    /// Forced-state scenes: each changes the initial state. The tree is dumped from `normal`.
    const SCENES: &'static [Scene<Self>];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El;
    /// An animated fixture drawn at fixed times (#168): Rune's tooling runs it at
    /// [`CLOCKED_FPS`], one frame every 16 ms as Compose's test clock, and [`Spec::tick`] gets the
    /// frame clock. Its scenarios take only clock steps (scenarios/to_rune_script.py).
    const CLOCKED: bool = false;
    /// A fixture whose behaviour waits on the clock, as a tooltip's show delay does (#282): it runs
    /// as a clocked fixture does, and its scenarios mix clock steps with pointer and window steps,
    /// each two 16 ms frames (jewel-oracle Clock.kt, scenarios/to_rune_script.py).
    const TIMED: bool = false;
    /// A clocked or timed fixture's frame clock, in ms since the first frame. Returns whether the
    /// fixture's state changed: a clocked fixture's animation always does, a timed fixture's
    /// timers only now and then.
    fn tick(&mut self, _clock_ms: f64) -> bool { false }
    /// A timed fixture's next deadline, in ms on the frame clock, for its poll to wake at: a timed
    /// fixture wakes only when its timers ask, a clocked one every frame.
    fn next_tick_ms(&self) -> Option<f64> { None }
    /// Starts again with the window's waker, in a browser, where the first frame cannot wait for a load.
    fn start_web(&mut self, _: rune::Waker) {}
    /// Fixture-specific fields of a scenario observation (the runner adds focus, press and hover).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn observe(&self, into: &mut Map<String, Value>);
}

#[cfg(test)]
pub type LintFrames = Vec<(String, Vec<ruwel::layout_lint::Violation>)>;

/// A registry entry: one fixture, with its state type erased.
pub struct Fixture {
    pub name: &'static str,
    pub scenes: fn() -> Vec<&'static str>,
    /// Runs the fixture through Rune's tooling (`--snap`, `--scene`, `--tree`, `--script`, ...).
    pub run: fn(Vec<String>),
    /// Writes the pictures and the trees of one part of the fixture (`record.rs`).
    #[cfg(not(target_arch = "wasm32"))]
    pub record: fn(&crate::record::Part, crate::record::Host, &std::path::Path),
    /// Plays a shared scenario through Rune's `Runtime` and returns one observation per step.
    #[cfg(test)]
    pub scenario: fn(&Value) -> Vec<Value>,
    /// Plays a scenario with Rune's own popup host too (`popup_hosts.rs`), or `None` if it opens no popup.
    #[cfg(test)]
    pub both_hosts: fn(&Value) -> Option<crate::tests::popup_hosts::Compared>,
    /// Lints the fixture's `normal` scene and every scenario snap (`ruwel::layout_lint`).
    #[cfg(test)]
    pub lint: fn(&[Value]) -> LintFrames,
    /// Calls the function with the drawing of each settled frame of one part of the fixture, until it returns false.
    #[cfg(test)]
    pub drawn: fn(&crate::theme_use::Part, &mut dyn FnMut(crate::theme_use::Drawn) -> bool),
}

/// The app a fixture runs as through Rune's tooling (`--snap`, `--tree`, `--script`): its scenes,
/// and Jewel's Inter faces, so the parity run draws text as Jewel does (#172), sized to whole
/// device pixels and wrapped as Compose does it ([`ruwel::fonts::compose_text`]).
pub fn spec<S: Spec>() -> rune::AppSpec<S> {
    ruwel::fonts::compose_text();
    let poll: Option<fn(&mut S, f64, &mut rune::Tx) -> bool> = paused_clock::<S>().then_some(tick::<S>);
    rune::AppSpec::<S> { scenes: S::SCENES, fonts: ruwel::fonts::JEWEL_FONTS, families: ruwel::fonts::FAMILIES, poll, setup: cfg!(target_arch = "wasm32").then_some(S::start_web), ..rune::AppSpec::new("Int UI on Rune", S::SIZE, S::default, S::view) }
}

/// The frame rate of a clocked fixture's runs: one frame every 16 ms, as Compose's test clock draws
/// them (jewel-oracle/src/main/kotlin/Clock.kt), so a clock step lands on a frame on both sides.
pub const CLOCKED_FPS: &str = "62.5";

/// A clocked or timed fixture's poll hook: the frame clock to [`Spec::tick`], and the next wake: a
/// clocked fixture's next frame, or a timed fixture's next deadline ([`Spec::next_tick_ms`]). It
/// reports a change only when the fixture's state changed. The commit is instant: Rune would
/// otherwise ease each frame's change, and the drawing would lag behind the clock.
fn tick<S: Spec>(s: &mut S, clock: f64, tx: &mut rune::Tx) -> bool {
    tx.instant();
    let changed = s.tick(clock * 1000.0);
    if S::CLOCKED { tx.wake_after(std::time::Duration::from_millis(16)) }
    else if let Some(ms) = s.next_tick_ms() { tx.wake_at(ms / 1000.0) }
    changed
}

/// Whether `S` runs on the frame clock of a clocked fixture: a clocked or a timed fixture.
pub fn paused_clock<S: Spec>() -> bool { S::CLOCKED || S::TIMED }

/// The tooling arguments of a run of `S`. Every run stands in for a native popup host, as the
/// headless oracle does (#389): `--popup-screen` places the popups on a virtual screen that reaches
/// [`ruwel::popup::HEADLESS_SCREEN_MARGIN`] points past each window edge, the window draws none of
/// them, and `--snap` writes each popup as a frame of its own, with `<snap>.popups.json`. A clocked
/// or timed fixture's runs draw at [`CLOCKED_FPS`].
fn run_args<S: Spec>(args: Vec<String>) -> Vec<String> {
    let host = ["--popup-screen".to_string(), ruwel::popup::HEADLESS_SCREEN_MARGIN.to_string()];
    let clock = paused_clock::<S>().then(|| ["--fps".to_string(), CLOCKED_FPS.to_string()]);
    host.into_iter().chain(clock.into_iter().flatten()).chain(args).collect()
}

impl Fixture {
    pub const fn of<S: Spec>() -> Fixture {
        Fixture {
            name: S::NAME,
            scenes: || S::SCENES.iter().map(|(n, _)| *n).collect(),
            run: |args| ruwel::fonts::app_with_patches(spec::<S>()).args(run_args::<S>(args)).try_run().unwrap_or_else(|e| panic!("{e}")),
            #[cfg(not(target_arch = "wasm32"))]
            record: crate::record::record::<S>,
            #[cfg(test)]
            scenario: crate::tests::observed::<S>,
            #[cfg(test)]
            both_hosts: crate::tests::popup_hosts::both::<S>,
            #[cfg(test)]
            lint: crate::tests::lint_fixture::<S>,
            #[cfg(test)]
            drawn: crate::theme_use::drawn::<S>,
        }
    }
}

/// Lists the fixture modules. Adding a component adds one line here.
macro_rules! registry {
    ($($(#[$a:meta])* $m:ident),* $(,)?) => {
        $($(#[$a])* pub mod $m;)*
        pub const ALL: &[Fixture] = &[$($(#[$a])* Fixture::of::<$m::State>()),*];
    };
}

registry! {
    badges,
    banners,
    buttons,
    #[cfg(not(target_arch = "wasm32"))]
    icons,
    checkboxes,
    chips,
    dividers,
    group_headers,
    icon_buttons,
    selectable_icon_buttons,
    segmented_controls,
    icon_action_buttons,
    info_texts,
    inline_banners,
    links,
    progress_bars,
    indeterminate_progress_bars,
    circular_progress_indicators,
    radios,
    scroll_containers,
    overlay_scrollbars,
    two_way_scrolling,
    scroll_indicators,
    overlay_indicators,
    slim_buttons,
    tab_strips,
    selectable_lists,
    trees,
    sliders,
    split_layouts,
    title_bar,
    popups,
    dialogs,
    combo_boxes,
    combo_box_heights,
    list_combo_boxes,
    popup_menus,
    popup_submenus,
    popup_submenus_narrow,
    split_buttons,
    popup_wide,
    dropdown_links,
    icon_button_slots,
    chip_slots,
    button_slots,
    checkbox_slots,
    search_text_fields,
    remount,
    disable,
    animated_section,
    tinted_icons,
    matched_text,
    banner_more,
    speed_search_lists,
    speed_search_trees,
    tooltips,
    icon_action_tooltips,
    tooltip_text_field,
    context_menus,
    context_submenus,
    scrolled_popups,
    got_it_balloon,
    got_it_content,
    got_it_behaviour,
    got_it_timeout,
    got_it_body,
    got_it_inline,
    got_it_image,
    async_image,
    async_image_scale,
    text_context_menu,
    text_fields,
    text_field_slots,
    text_areas,
    glyph_offsets,
    baseline_row,
    #[cfg(not(target_arch = "wasm32"))]
    typography,
    on_off_buttons,
    markdown_text,
    markdown_headings,
    markdown_html,
    markdown_embedded_html,
    markdown_images,
    markdown_failed_images,
    markdown_highlighted_code,
    markdown_loading,
    markdown_lists,
    markdown_quotes,
    markdown_strikethrough,
    markdown_alerts,
    markdown_tables,
    markdown_front_matter,
    markdown_autolinks,
    markdown_code,
    markdown_selection,
    markdown_lazy,
    markdown_editor_preview,
    theme_switch,
}

pub fn find(name: &str) -> Option<&'static Fixture> { ALL.iter().find(|f| f.name == name) }

#[cfg(test)]
mod font_tests {
    use super::*;

    /// The fixtures draw with Jewel's Inter, not Rune's: the spec the parity run uses carries
    /// Jewel's faces, whose version is the one Jewel ships, and they measure "Settings" at Inter 13
    /// and 2x as Compose does. A fixture that went back to Rune's built-in Inter (4.001) fails here.
    /// The mono family is Jewel's JetBrains Mono, its editor text style's: "01" at 13 and 2x is two
    /// of its 1229/2000 em advances, 32 px, the 16 pt Jewel's Got It step measures, where Inter's
    /// digits are narrower.
    #[test]
    fn fixtures_draw_with_jewels_inter() {
        let spec = spec::<buttons::State>();
        assert!(!spec.fonts.is_empty(), "the fixture spec has no fonts, so Rune's built-in Inter draws");
        assert_eq!(spec.fonts.len(), ruwel::fonts::JEWEL_INTER.len() + ruwel::fonts::JEWEL_MONO.len());
        for face in &spec.fonts[..ruwel::fonts::JEWEL_INTER.len()] {
            assert_eq!(ruwel::fonts::version(face).as_deref(), Some(ruwel::fonts::JEWEL_INTER_VERSION));
        }
        assert_eq!(spec.families, ruwel::fonts::FAMILIES);
        let _families = rune::text::with_families(spec.families.0, spec.families.1);
        let _text = rune::text::TextSystem::new(spec.fonts, spec.families);
        let (w, _) = rune::text::measure("Settings", &[], rune::TextStyle::new(26.0, 400.0), None);
        assert_eq!(w, 100.0);
        let mono = rune::TextStyle { family: rune::Family::Mono, ..rune::TextStyle::new(26.0, 400.0) };
        let (w, _) = rune::text::measure("01", &[], mono, None);
        assert_eq!(w, 32.0);
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;

    /// A clocked fixture's runs draw one frame every 16 ms, as Compose's test clock (#168); the
    /// others keep Rune's default frame rate. Every run stands in for a native popup host (#389).
    #[test]
    fn a_clocked_fixtures_runs_draw_a_frame_every_16_ms() {
        let args = vec!["--snap".to_string(), "x.png".to_string()];
        assert_eq!(run_args::<indeterminate_progress_bars::State>(args.clone()), ["--popup-screen", "1000", "--fps", "62.5", "--snap", "x.png"]);
        assert_eq!(run_args::<progress_bars::State>(args.clone()), ["--popup-screen", "1000", "--snap", "x.png"]);
        assert_eq!(1000.0 / CLOCKED_FPS.parse::<f64>().unwrap(), 16.0);
    }
}
