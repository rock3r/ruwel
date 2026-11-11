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

impl Fixture {
    pub const fn of<S: Spec>() -> Fixture {
        Fixture {
            name: S::NAME,
            scenes: || S::SCENES.iter().map(|(n, _)| *n).collect(),
            run: |args| rune::App::new(rune::AppSpec::<S> { scenes: S::SCENES, ..rune::AppSpec::new("Int UI on Rune", S::SIZE, S::default, S::view) }).args(args).run(),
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
    links,
    radios,
    slim_buttons,
    sliders,
    title_bar,
}

pub fn find(name: &str) -> Option<&'static Fixture> { ALL.iter().find(|f| f.name == name) }
