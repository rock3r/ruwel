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
    /// Fixture-specific fields of a scenario observation (the runner adds focus, press and hover).
    #[cfg_attr(not(test), allow(dead_code))]
    fn observe(&self, into: &mut Map<String, Value>);
}

/// A registry entry: one fixture, with its state type erased.
pub struct Fixture {
    pub name: &'static str,
    pub scenes: fn() -> Vec<&'static str>,
    /// Runs the fixture through Rune's tooling (`--snap`, `--scene`, `--tree`, `--script`, ...).
    pub run: fn(Vec<String>),
    /// Plays a shared scenario through Rune's `Runtime` and returns one observation per step.
    #[cfg(test)]
    pub scenario: fn(&Value) -> Vec<Value>,
}

/// The app a fixture runs as through Rune's tooling (`--snap`, `--tree`, `--script`): its scenes,
/// and Jewel's Inter faces, so the parity run draws text as Jewel does (#172).
pub fn spec<S: Spec>() -> rune::AppSpec<S> {
    rune::AppSpec::<S> { scenes: S::SCENES, fonts: ruwel::fonts::JEWEL_INTER, ..rune::AppSpec::new("Int UI on Rune", S::SIZE, S::default, S::view) }
}

impl Fixture {
    pub const fn of<S: Spec>() -> Fixture {
        Fixture {
            name: S::NAME,
            scenes: || S::SCENES.iter().map(|(n, _)| *n).collect(),
            run: |args| rune::App::new(spec::<S>()).args(args).run(),
            #[cfg(test)]
            scenario: crate::tests::run::<S>,
        }
    }
}

/// Lists the fixture modules. Adding a component adds one line here.
macro_rules! registry {
    ($($m:ident),* $(,)?) => {
        $(pub mod $m;)*
        pub const ALL: &[Fixture] = &[$(Fixture::of::<$m::State>()),*];
    };
}

registry! {
    badges,
    banners,
    buttons,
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
    radios,
    scroll_containers,
    slim_buttons,
    tab_strips,
    selectable_lists,
    trees,
    sliders,
    split_layouts,
    title_bar,
    popups,
    combo_boxes,
    list_combo_boxes,
    speed_search_lists,
    speed_search_trees,
}

pub fn find(name: &str) -> Option<&'static Fixture> { ALL.iter().find(|f| f.name == name) }

#[cfg(test)]
mod font_tests {
    use super::*;

    /// The fixtures draw with Jewel's Inter, not Rune's: the spec the parity run uses carries
    /// Jewel's faces, whose version is the one Jewel ships, and they measure "Settings" at Inter 13
    /// and 2x as Compose does. A fixture that went back to Rune's built-in Inter (4.001) fails here.
    #[test]
    fn fixtures_draw_with_jewels_inter() {
        let spec = spec::<buttons::State>();
        assert!(!spec.fonts.is_empty(), "the fixture spec has no fonts, so Rune's built-in Inter draws");
        for face in spec.fonts {
            assert_eq!(ruwel::fonts::version(face).as_deref(), Some(ruwel::fonts::JEWEL_INTER_VERSION));
        }
        let _families = rune::text::with_families(spec.families.0, spec.families.1);
        let _text = rune::text::TextSystem::new(spec.fonts, spec.families);
        let (w, _) = rune::text::measure("Settings", &[], rune::TextStyle::new(26.0, 400.0), None);
        assert_eq!(w, 100.0);
    }
}
