//! Behaviour parity: for every fixture, interprets every scenarios/<fixture>/*.json against the Rune
//! port on its virtual clock, through real input (pointer hit-testing, Tab focus traversal, key
//! routing), and records an observation after every step for `parity` to compare with the Jewel
//! oracle's. Writes out/rune/<fixture>/steps_<scenario>.json.
//!
//! After every step, the shadow bypass check (`ruwel::memo::Shadow`) builds the settled state again
//! with every `memo_pure` bypassed and compares the elements and the pixels.
use crate::fixtures::{self, Spec};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

#[path = "popup_hosts.rs"]
pub mod popup_hosts;

const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../out/rune");
pub(crate) const SCENARIOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios");

pub fn runtime<S: Spec>() -> Runtime<S> { runtime_with(|_| ()) }

/// The same, with `set_up` before the first frame.
pub fn runtime_with<S: Spec>(set_up: fn(&mut Runtime<S>)) -> Runtime<S> {
    // A caret holds still in the parity runs, as the oracles' does (`NoCaretBlink`, #239).
    ruwel::caret::set_blink(false);
    let mut rt = ruwel::fonts::runtime(S::default(), S::view, S::SIZE, Env::new(false, 2.0));
    // A clocked fixture's poll hook passes the frame clock to Spec::tick (#168), as in the
    // tooling's runs; without it a clock step would move nothing.
    if crate::fixtures::paused_clock::<S>() { rt.poll = crate::fixtures::spec::<S>().poll; }
    set_up(&mut rt);
    rt.frame(0.0);
    rt
}

pub fn settle<S: 'static>(rt: &mut Runtime<S>) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }

fn point<S: 'static>(rt: &Runtime<S>, step: &Value) -> (f32, f32) {
    if let Some(k) = step["key"].as_str() { return rt.find(k).unwrap_or_else(|| panic!("no element {k}")); }
    let a = step["at"].as_array().expect("step needs key or at");
    (a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32)
}

/// The key of the focused element or, when it has none, of its nearest keyed ancestor, as the
/// oracle's `focusedKey` reports Jewel's focus: a tree's chevron has no key of its own (#212). A
/// keyed ancestor with no role of its own ("presentation" or "none"), as a scrollable container's
/// content is, is passed over, as the accessibility tree passes over it. The box of a text field is not: it has the field's
/// key, and it is the closest around the input, but for the content of what scrolls a text area (#980).
fn focused_key(els: &[rune::ElementInfo]) -> Option<String> {
    let f = els.iter().find(|e| e.focused)?;
    if f.key.is_some() { return f.key.clone() }
    let mut around: Vec<_> = els.iter().filter(|e| e.key.is_some() && f.path.starts_with(&format!("{}/", e.path))).collect();
    around.sort_by_key(|e| std::cmp::Reverse(e.path.len()));
    let field = around.iter().find(|e| e.role != "presentation").filter(|e| f.role == "textbox" && e.role == "none");
    field.or_else(|| around.iter().find(|e| !presentational(e.role))).and_then(|e| e.key.clone())
}

/// A role that leaves the element out of the accessibility tree.
fn presentational(role: &str) -> bool { matches!(role, "presentation" | "none") }

fn observe<S: Spec>(rt: &mut Runtime<S>) -> Value {
    let elements = popup_hosts::elements(rt);
    let mut o = Map::new();
    rt.state.observe(&mut o);
    let ix = rt.state.ix();
    o.insert("focused".into(), json!(focused_key(&elements)));
    o.insert("pressed".into(), json!(ix.pressed.as_deref()));
    // Hover as the component draws it: a press that has left its element does not hover it.
    o.insert("hovered".into(), json!(ix.hovered.as_deref().filter(|k| ix.press_left.as_deref() != Some(*k))));
    o.insert("window_active".into(), json!(ix.window_active));
    Value::Object(o)
}

/// How far one notch of a wheel step scrolls, in points, as Compose scrolls a notch on macOS
/// (`MacOSCocoaConfig`). The Jewel oracle's `Wheel.kt` checks the same distance.
pub const WHEEL_NOTCH_PT: f32 = 10.0;

/// The notches of a `{"op": "wheel", "dx": M, "dy": N}` step, positive toward the end (right or
/// down), with the oracle's rules: one axis, not zero.
pub fn wheel_notches(step: &Value) -> (i64, i64) {
    let n = |k: &str| step[k].as_i64().unwrap_or(0);
    let (dx, dy) = (n("dx"), n("dy"));
    assert!(dx != 0 || dy != 0, "a wheel step needs a non-zero \"dx\" or \"dy\"");
    assert!(dx == 0 || dy == 0, "a wheel step scrolls one axis: give \"dx\" or \"dy\", not both");
    (dx, dy)
}

/// The button of a `{"op": "click", "button": "secondary"}` step, or of a `down` or `up` step
/// (#201, #299): primary without one. Only these steps take a button, as in the oracle's
/// `clickButton` and `scenarios/to_rune_script.py`. On macOS a primary click with `ctrl` in its
/// `mods` is a secondary one, as Compose's window and Rune's make it on screen (#483).
pub fn click_button(step: &Value) -> rune::PointerButton { click_button_on(step, cfg!(target_os = "macos")) }

/// [`click_button`] on macOS (`mac`) or another host.
pub fn click_button_on(step: &Value, mac: bool) -> rune::PointerButton {
    let Some(name) = step.get("button").and_then(Value::as_str) else {
        let ctrl_click = mac && step["op"].as_str() == Some("click") && step_mods(step).ctrl;
        return if ctrl_click { rune::PointerButton::Secondary } else { rune::PointerButton::Primary };
    };
    let op = step["op"].as_str().unwrap_or("");
    assert!(matches!(op, "click" | "down" | "up"), "only a click, down or up step takes a \"button\", not a {op} step");
    match name {
        "primary" => rune::PointerButton::Primary,
        "secondary" => rune::PointerButton::Secondary,
        "middle" => rune::PointerButton::Middle,
        other => panic!("unknown button \"{other}\": a step takes \"primary\", \"secondary\" or \"middle\""),
    }
}

/// Checks that each `up` lets go of the button its `down` held, as the oracle's `checkHeldButtons`
/// does. Panics with the step's number.
pub fn check_held_buttons(steps: &[Value]) {
    let mut held: Option<rune::PointerButton> = None;
    for (i, st) in steps.iter().enumerate() {
        match st["op"].as_str().unwrap_or("") {
            "down" => held = Some(click_button(st)),
            "up" => {
                let b = click_button(st);
                if let Some(h) = held { assert!(h == b, "step {} (up): it lets go of the {b:?} button, but {h:?} is down", i + 1); }
                held = None;
            }
            _ => {}
        }
    }
}

/// The window activation that a `{"op": "window", "state": ...}` step asks for.
pub fn window_active(step: &Value) -> bool {
    match step["state"].as_str() {
        Some("active") => true,
        Some("inactive") => false,
        s => panic!("a window step needs \"state\": \"active\" or \"inactive\", not {s:?}"),
    }
}

/// Checks a scenario's held-key steps before they run, with the rules of the Jewel oracle's
/// `checkHeldKeys` and `scenarios/to_rune_script.py`: a `key_down` of a key that is not down, a
/// `key_repeat` (with a `count` of at least 1) only of the one key that is down, a `key_up` only of
/// a key that is down, a `key` tap only of a key that is not held, and no key down at the end.
/// Panics with the step's number and what is wrong.
pub fn check_held_keys(steps: &[Value]) {
    let mut down: Vec<&str> = Vec::new();
    for (i, st) in steps.iter().enumerate() {
        let (op, name) = (st["op"].as_str().unwrap_or(""), st["name"].as_str().unwrap_or(""));
        let at = format!("step {} ({op} {name})", i + 1);
        match op {
            "key" => assert!(!down.contains(&name), "{at}: {name} is held down; release it with key_up first"),
            "key_down" => {
                assert!(!down.contains(&name), "{at}: {name} is already down");
                down.push(name);
            }
            "key_repeat" => {
                assert!(down.contains(&name), "{at}: {name} is not down; a key_repeat needs a key_down before it");
                assert!(down.len() == 1, "{at}: {} are down; a key repeats only while it is the only key held", down.join(", "));
                let count = st["count"].as_i64().unwrap_or_else(|| panic!("{at}: a key_repeat needs a \"count\""));
                assert!(count >= 1, "{at}: the count must be at least 1, not {count}");
            }
            "key_up" => {
                let i = down.iter().position(|k| *k == name).unwrap_or_else(|| panic!("{at}: {name} is not down; a key_up needs a key_down before it"));
                down.remove(i);
            }
            _ => {}
        }
    }
    assert!(down.is_empty(), "the scenario ends with {} still down; end each held key with key_up", down.join(", "));
}

/// Every key name a scenario step can use: the same names as the oracle's `SCENARIO_KEY_NAMES`
/// (`jewel-oracle/src/main/kotlin/ScenarioKeys.kt`) and `scenarios/to_rune_script.py`'s `KEYS`, which
/// `the_runners_name_the_same_keys` checks.
const SCENARIO_KEY_NAMES: &[&str] = &["Tab", "Space", "Enter", "Left", "Right", "Up", "Down", "Home", "End", "PageUp", "PageDown", "Escape",
    "Backspace", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y",
    "Z"];

/// The key a scenario step names, with the step's modifiers. A letter types its lower-case
/// character (#239), or its capital with Shift; with ⌘ it arrives as `Key::Command`, as Rune's
/// script and window give ⌘A, and with Control it types nothing, as the oracles' `letterChar`.
fn scenario_key(step: &Value) -> KeyEvent {
    let mods = step_mods(step);
    let key = match step["name"].as_str().unwrap() {
        "Tab" => Key::Tab, "Space" => Key::Text(" ".into()), "Enter" => Key::Enter, "Left" => Key::Left, "Right" => Key::Right,
        "Up" => Key::Up, "Down" => Key::Down, "Home" => Key::Home, "End" => Key::End, "PageUp" => Key::PageUp, "PageDown" => Key::PageDown,
        "Escape" => Key::Escape, "Backspace" => Key::Backspace,
        n if n.len() == 1 && n.as_bytes()[0].is_ascii_uppercase() => {
            let c = n.as_bytes()[0].to_ascii_lowercase() as char;
            match () {
                _ if mods.cmd => Key::Command(c),
                // Rune's window gives Control with a letter as the letter's text, which a field
                // ignores; ⌘ takes `Command` above. Either way no character is typed.
                _ if mods.ctrl => Key::Text(c.to_string()),
                _ if mods.shift => Key::Text(c.to_ascii_uppercase().to_string()),
                _ => Key::Text(c.to_string()),
            }
        }
        n => panic!("key {n}") };
    KeyEvent { key, mods }
}

/// The modifier keys of a click or key step (#207): `"mods": ["shift", "ctrl", "meta", "alt"]`, with
/// macOS's names, where the oracle runs ("meta" is ⌘). As the oracle's `stepMods` and
/// `scenarios/to_rune_script.py`: only a click and a key take them, and an unknown name panics.
pub fn step_mods(step: &Value) -> Mods {
    let Some(names) = step.get("mods").and_then(Value::as_array) else { return Mods::default() };
    let op = step["op"].as_str().unwrap_or("");
    assert!(op == "click" || op == "key", "only a click or a key step takes \"mods\", not a {op} step");
    let mut m = Mods::default();
    for n in names {
        match n.as_str().unwrap_or("") {
            "shift" => m.shift = true,
            "ctrl" => m.ctrl = true,
            "meta" => { m.cmd = true; m.logo = cfg!(target_os = "macos"); }
            "alt" => m.alt = true,
            other => panic!("unknown modifier \"{other}\": use shift, ctrl, meta or alt"),
        }
    }
    m
}

/// Click timing (#212), as the oracle's `ClickSpacing.kt` and `scenarios/to_rune_script.py` have it:
/// a click starts `CLICK_GAP` seconds after the last one ended at the earliest, which is more than
/// Jewel's 500 ms double-click delay, and a `double_click` taps twice `DOUBLE_CLICK_GAP` apart.
pub const CLICK_GAP: f64 = 0.6;
pub const DOUBLE_CLICK_GAP: f64 = 0.1;

/// The clock steps (#168, #282), as the oracle's `Clock.kt` and `scenarios/to_rune_script.py` check
/// them: a clocked fixture's scenario takes only clock steps, each a whole number of 16 ms frames; a
/// timed fixture's takes at least one, and otherwise only the steps in [`TIMED_OPS`], with clicks
/// [`CLICK_GAP`] apart on its clock; another fixture's takes none. Returns each step's ms on the
/// clock: a clock step's own, [`TIMED_STEP_MS`] for a timed fixture's other steps, else 0.
pub fn clock_steps(fixture: &str, clocked: bool, steps: &[Value]) -> Vec<u64> { timed_steps(fixture, clocked, false, steps) }

/// A timed fixture's steps besides clock steps: none takes time of its own (the oracle's `TIMED_OPS`).
pub const TIMED_OPS: &[&str] = &["move", "down", "up", "click", "window"];
/// The clock a timed fixture's non-clock step moves on: two frames, its input after the first, as
/// Compose's mouse input delivers it (the oracle's `TIMED_INPUT_MS` and `TIMED_STEP_MS`).
pub const TIMED_STEP_MS: u64 = 32;

/// [`clock_steps`] for a fixture that may be timed.
pub fn timed_steps(fixture: &str, clocked: bool, timed: bool, steps: &[Value]) -> Vec<u64> {
    assert!(!(clocked && timed), "{fixture}: a fixture is clocked or timed, not both");
    if timed {
        assert!(steps.iter().any(|st| st["op"] == "clock"), "{fixture}: a timed fixture's scenario takes at least one clock step, so every runner reads it as timed");
    }
    let (mut now, mut last_click) = (0u64, None::<u64>);
    steps.iter().enumerate().map(|(i, st)| {
        let op = st["op"].as_str().unwrap_or("");
        let at = format!("{fixture}, step {} ({op})", i + 1);
        if !clocked && !timed {
            assert!(op != "clock", "{at}: only a clocked or timed fixture takes clock steps; its runs keep the clock paused");
            return 0;
        }
        if op != "clock" {
            assert!(timed, "{at}: a clocked fixture's scenario takes only clock steps; any other step moves the clock 500 ms");
            assert!(TIMED_OPS.contains(&op), "{at}: a timed fixture's scenario takes clock steps and {} steps only; this one takes time of its own", TIMED_OPS.join(", "));
            if matches!(op, "click" | "down" | "up") {
                assert!(click_button(st) == rune::PointerButton::Primary, "{at}: a timed fixture's {op} is a primary one");
            }
            if op == "click" {
                assert!(step_mods(st) == Mods::default(), "{at}: a timed fixture's click holds no modifiers");
                if let Some(last) = last_click {
                    assert!(now - last >= (CLICK_GAP * 1000.0) as u64, "{at}: a click {} ms after the last one; put a clock step between them", now - last);
                }
                last_click = Some(now);
            }
            now += TIMED_STEP_MS;
            return TIMED_STEP_MS;
        }
        let ms = st["ms"].as_u64().unwrap_or_else(|| panic!("{at}: a clock step needs a whole number of ms, 0 or more, in \"ms\""));
        assert!(ms % 16 == 0, "{at}: a clock step moves the clock whole frames of 16 ms: \"ms\" is {ms}");
        now += ms;
        ms
    }).collect()
}

pub fn run<S: Spec>(sc: &Value) -> Vec<Value> { play::<S>(sc).0 }

pub(crate) fn play_with<S: Spec>(sc: &Value, on_step: impl FnMut(&Value, usize, &mut Runtime<S>)) -> (Vec<Value>, Runtime<S>) {
    play_in(runtime::<S>(), &mut popup_hosts::Hand::default(), sc, on_step)
}

/// [`play_with`] in `rt`, with the pointer in `hand`.
pub(crate) fn play_in<S: Spec>(mut rt: Runtime<S>, hand: &mut popup_hosts::Hand, sc: &Value, mut on_step: impl FnMut(&Value, usize, &mut Runtime<S>)) -> (Vec<Value>, Runtime<S>) {
    check_held_keys(sc["steps"].as_array().unwrap());
    check_held_buttons(sc["steps"].as_array().unwrap());
    let clock = timed_steps(S::NAME, S::CLOCKED, S::TIMED, sc["steps"].as_array().unwrap());
    let mut obs = vec![];
    let mut last_click: Option<f64> = None;
    for (step, ms) in sc["steps"].as_array().unwrap().iter().zip(clock) {
        let op = step["op"].as_str().unwrap();
        // A timed fixture's clicks are CLICK_GAP apart already, from their steps' starts
        // (`timed_steps`), so they never wait: the wait would move its clock past the steps' sum.
        if let (true, Some(last)) = (!S::TIMED && (op == "click" || op == "double_click"), last_click) {
            while rt.clock < last + CLICK_GAP { rt.frame(1.0 / 60.0); }
        }
        // A timed fixture's input goes in one frame after the step's start, as in the oracle.
        if S::TIMED && op != "clock" { rt.frame(0.016); }
        match op {
            "move" => { let at = hand.point(&mut rt, step); hand.move_to(&mut rt, at); }
            "down" => { let at = hand.point(&mut rt, step); hand.move_to(&mut rt, at); hand.button(&mut rt, at, click_button(step), true); }
            "up" => { let at = hand.point(&mut rt, step); hand.move_to(&mut rt, at); hand.button(&mut rt, at, click_button(step), false); }
            "click" => {
                let at = hand.point(&mut rt, step);
                // The step's modifiers are held around the press, as the window reports them
                // (Tx::mods reads them), and let go after it.
                let mods = step_mods(step);
                if mods != Mods::default() { rt.physical_input(rune::PhysicalInput::Modifiers(mods)); }
                hand.move_to(&mut rt, at);
                hand.button(&mut rt, at, click_button(step), true);
                hand.button(&mut rt, at, click_button(step), false);
                // The press is handled at the next frame, which must still see the modifiers.
                if mods != Mods::default() { settle(&mut rt); rt.physical_input(rune::PhysicalInput::Modifiers(Mods::default())); }
                last_click = Some(rt.clock);
            }
            // Two primary taps at one point, `DOUBLE_CLICK_GAP` apart on the virtual clock.
            "double_click" => {
                let at = hand.point(&mut rt, step);
                hand.move_to(&mut rt, at);
                for down in [true, false] { hand.button(&mut rt, at, rune::PointerButton::Primary, down); }
                let second = rt.clock + DOUBLE_CLICK_GAP;
                while rt.clock < second { rt.frame(1.0 / 60.0); }
                for down in [true, false] { hand.button(&mut rt, at, rune::PointerButton::Primary, down); }
                last_click = Some(rt.clock);
            }
            // A tap, and the held-key steps (#116): down, `count` auto-repeats, up.
            // A tap goes down and comes up, as Compose's `pressKey` does; a control that activates
            // on release needs the release.
            "key" => { rt.key(scenario_key(step)); rt.key_up(scenario_key(step)); }
            "key_down" => rt.key(scenario_key(step)),
            "key_repeat" => for _ in 0..step["count"].as_u64().unwrap() { rt.repeat_key(scenario_key(step)) },
            "key_up" => { rt.key_up(scenario_key(step)); }
            // Another app takes focus ("inactive") or gives it back ("active"). Losing it does what
            // Rune's window does on a real focus loss (window/events.rs): the runtime loses focus,
            // then every open popup is dismissed as `ParentDeactivated`. Jewel closes its popups on
            // an app switch too (#623), and the oracle models that in its simulated window step.
            // `popup_turn` first notes the popups the last frame painted, as the window does after
            // each frame: a headless run never calls it, and Rune dismisses only popups it noted.
            "window" => {
                let active = window_active(step);
                if !active { rt.popup_turn(); }
                rt.window_focus(active);
                if !active && rt.popup_dismissed(None, rune::runtime::popup_api::DismissReason::ParentDeactivated) { rt.deliver_popup_events(); }
            }
            // Rune's positive delta moves the content down and right: toward the start.
            "wheel" => {
                let at = hand.point(&mut rt, step);
                let (dx, dy) = wheel_notches(step);
                hand.move_to(&mut rt, at);
                hand.wheel(&mut rt, at, -WHEEL_NOTCH_PT * dx as f32, -WHEEL_NOTCH_PT * dy as f32);
            }
            // The step's ms on the frame clock, in 16 ms frames as a clocked fixture draws them.
            "clock" => for _ in 0..ms / 16 { rt.frame(0.016); },
            op => panic!("unknown op {op}"),
        }
        // A clock step moves the clock only by its own ms. A timed fixture's other steps put their
        // input in after one frame, and one more frame shows it.
        if S::TIMED && op != "clock" { rt.frame(0.016); }
        else if op != "clock" { settle(&mut rt); }
        obs.push(observe(&mut rt));
        on_step(step, obs.len(), &mut rt);
    }
    (obs, rt)
}

/// [`run`], and the runtime as the scenario left it.
pub fn play<S: Spec>(sc: &Value) -> (Vec<Value>, Runtime<S>) {
    let mut shadow = ruwel::memo::Shadow::new();
    let name = sc["name"].as_str().unwrap_or("?");
    play_with::<S>(sc, |_, step_n, rt| {
        if let Err(e) = shadow.check(rt) { panic!("{}/{name}, step {step_n}: {e}", S::NAME); }
    })
}

pub(crate) fn settled_scene_runtime<S: Spec>(scale: f32, setup: fn(&mut S)) -> Runtime<S> {
    ruwel::caret::set_blink(false);
    let mut state = S::default();
    setup(&mut state);
    let mut rt = ruwel::fonts::runtime(state, S::view, S::SIZE, Env::new(false, scale));
    if crate::fixtures::paused_clock::<S>() { rt.poll = crate::fixtures::spec::<S>().poll; }
    rt.frame(0.0);
    if crate::fixtures::paused_clock::<S>() { rt.frame(0.0); } else { settle(&mut rt); }
    rt
}

/// Lints `S`'s settled `normal` scene, every forced scene in `S::SCENES`, `normal@1x` at `1.0x`
/// display scale, and every scenario step that marks a `snap` (#278, #314, #315).
pub fn lint_fixture<S: Spec>(scenarios: &[Value]) -> Vec<(String, Vec<ruwel::layout_lint::Violation>)> {
    let mut frames = Vec::new();
    let mut saw_normal = false;
    for &(name, setup) in S::SCENES {
        let rt = settled_scene_runtime::<S>(2.0, setup);
        let key = if name == "normal" {
            saw_normal = true;
            "normal".to_owned()
        } else {
            format!("scene:{name}")
        };
        frames.push((key, ruwel::layout_lint::lint_runtime(&rt, S::SIZE)));
    }
    if !saw_normal {
        let rt = settled_scene_runtime::<S>(2.0, |_| {});
        frames.insert(0, ("normal".to_owned(), ruwel::layout_lint::lint_runtime(&rt, S::SIZE)));
    }
    let rt_1x = settled_scene_runtime::<S>(1.0, |_| {});
    frames.push(("normal@1x".to_owned(), ruwel::layout_lint::lint_runtime(&rt_1x, S::SIZE)));
    for sc in scenarios {
        play_with::<S>(sc, |step, _, rt| {
            if let Some(snap) = step["snap"].as_str() {
                frames.push((snap.to_owned(), ruwel::layout_lint::lint_runtime(rt, S::SIZE)));
            }
        });
    }
    frames
}

/// A row that counts what Ruwel's tree reads as single and double clicks (`ruwel::tree::ClickHolder`
/// on the frame's clock), for the click-timing tests.
#[derive(Default)]
struct ClickProbe { ix: ruwel::Ix, holder: ruwel::tree::ClickHolder, clicks: u32, doubles: u32 }
impl ruwel::HasIx for ClickProbe {
    fn ix(&self) -> &ruwel::Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut ruwel::Ix { &mut self.ix }
}
impl Spec for ClickProbe {
    const NAME: &'static str = "click_probe";
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(_s: &Self, _cx: &mut rune::Cx<Self>) -> rune::El {
        rune::col().w_full().h_full().child(rune::row().w(100.0).h(24.0).key("a").on_press(|s: &mut ClickProbe, tx: &mut rune::Tx| {
            match s.holder.click("a", tx.clock()) {
                ruwel::tree::Click::Single => s.clicks += 1,
                ruwel::tree::Click::Double => s.doubles += 1,
            }
        }))
    }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("clicks".into(), json!(self.clicks));
        into.insert("double_clicks".into(), json!(self.doubles));
    }
}

fn probe(steps: Value) -> (u64, u64) {
    let obs = run::<ClickProbe>(&json!({"name": "probe", "steps": steps}));
    let last = obs.last().unwrap();
    (last["clicks"].as_u64().unwrap(), last["double_clicks"].as_u64().unwrap())
}

/// Fails if the runner leaves two click steps within the 500 ms double-click delay (#212), also
/// when the first holds modifiers, which settles once more.
#[test]
fn two_click_steps_on_one_row_are_two_single_clicks() {
    const { assert!(CLICK_GAP > ruwel::tree::DOUBLE_CLICK) };
    assert_eq!(probe(json!([{"op": "click", "key": "a"}, {"op": "click", "key": "a"}])), (2, 0));
    assert_eq!(probe(json!([{"op": "click", "key": "a", "mods": ["shift"]}, {"op": "click", "key": "a"}])), (2, 0));
}

#[test]
fn a_double_click_step_is_a_double_click() {
    assert_eq!(probe(json!([{"op": "double_click", "key": "a"}])), (1, 1));
    assert_eq!(probe(json!([{"op": "click", "key": "a"}, {"op": "double_click", "key": "a"}])), (2, 1), "the click before it stays apart");
    assert_eq!(probe(json!([{"op": "double_click", "key": "a"}, {"op": "click", "key": "a"}])), (2, 1), "so does the click after it");
}

pub(crate) fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default();
    v.retain(|p| p.extension().is_some_and(|x| x == "json"));
    v.sort();
    v
}

/// The arrow keys a segmented control takes (#111) reach Rune as its Left and Right keys.
#[test]
fn scenario_steps_name_the_arrow_keys() {
    assert_eq!(scenario_key(&json!({"op": "key", "name": "Left"})).key, Key::Left);
    assert_eq!(scenario_key(&json!({"op": "key_down", "name": "Right"})).key, Key::Right);
}

/// Escape, which closes a popup (#233), reaches Rune by its name.
#[test]
fn scenario_steps_name_escape() {
    assert_eq!(scenario_key(&json!({"op": "key", "name": "Escape"})).key, Key::Escape);
}

/// Every key name the Jewel oracles take (`SCENARIO_KEY_NAMES` in the oracle's ScenarioKeys.kt)
/// reaches Rune too (#233).
#[test]
fn scenario_steps_take_every_key_name_of_the_oracles() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../jewel-oracle/src/main/kotlin/ScenarioKeys.kt")).unwrap();
    let list = src.split("val SCENARIO_KEY_NAMES = listOf(").nth(1).unwrap().split(')').next().unwrap();
    let names: Vec<&str> = list.split(',').map(|n| n.trim().trim_matches('"')).collect();
    assert!(names.len() >= 13 && names.contains(&"Escape"), "{names:?}");
    for n in names {
        scenario_key(&json!({"op": "key", "name": n}));
    }
}

/// The keys a slider takes (#112) reach Rune by the same names.
#[test]
fn scenario_steps_name_the_slider_keys() {
    for (name, key) in [("Up", Key::Up), ("Down", Key::Down), ("Home", Key::Home), ("End", Key::End), ("PageUp", Key::PageUp), ("PageDown", Key::PageDown)] {
        assert_eq!(scenario_key(&json!({"op": "key", "name": name})).key, key, "{name}");
    }
}

/// A click or key step names its modifiers (#207), with macOS's names; other steps take none.
#[test]
fn scenario_steps_name_their_modifiers() {
    assert_eq!(step_mods(&json!({"op": "click", "at": [1, 2]})), Mods::default());
    let m = step_mods(&json!({"op": "click", "key": "k", "mods": ["shift", "meta"]}));
    assert!(m.shift && m.cmd && !m.ctrl);
    assert_eq!(scenario_key(&json!({"op": "key", "name": "A", "mods": ["meta"]})).key, Key::Command('a'));
    assert_eq!(scenario_key(&json!({"op": "key", "name": "A", "mods": ["ctrl"]})).key, Key::Text("a".into()));
    assert_eq!(scenario_key(&json!({"op": "key", "name": "S"})).key, Key::Text("s".into()));
    assert_eq!(scenario_key(&json!({"op": "key", "name": "Backspace"})).key, Key::Backspace);
    assert_eq!(scenario_key(&json!({"op": "key", "name": "B", "mods": ["shift"]})).key, Key::Text("B".into()));
    assert_eq!(scenario_key(&json!({"op": "key", "name": "S", "mods": ["meta"]})).key, Key::Command('s'));
    assert!(std::panic::catch_unwind(|| step_mods(&json!({"op": "click", "key": "k", "mods": ["cmd"]}))).is_err());
    assert!(std::panic::catch_unwind(|| step_mods(&json!({"op": "move", "key": "k", "mods": ["shift"]}))).is_err());
}

/// A click, down or up step names its button (#201, #299); without one it uses the primary button.
#[test]
fn scenario_clicks_name_their_button() {
    assert_eq!(click_button(&json!({"op": "click", "at": [1, 2]})), rune::PointerButton::Primary);
    assert_eq!(click_button(&json!({"op": "click", "key": "k", "button": "primary"})), rune::PointerButton::Primary);
    assert_eq!(click_button(&json!({"op": "click", "key": "k", "button": "middle"})), rune::PointerButton::Middle);
    assert_eq!(click_button(&json!({"op": "click", "key": "k", "button": "secondary"})), rune::PointerButton::Secondary);
    assert_eq!(click_button(&json!({"op": "down", "key": "k", "button": "secondary"})), rune::PointerButton::Secondary);
    assert_eq!(click_button(&json!({"op": "up", "key": "k", "button": "middle"})), rune::PointerButton::Middle);
    assert!(std::panic::catch_unwind(|| click_button(&json!({"op": "click", "key": "k", "button": "back"}))).is_err());
    assert!(std::panic::catch_unwind(|| click_button(&json!({"op": "move", "key": "k", "button": "middle"}))).is_err());
    let held = |steps: Value| std::panic::catch_unwind(|| check_held_buttons(steps.as_array().unwrap())).is_ok();
    assert!(held(json!([{"op": "down", "at": [1, 2], "button": "secondary"}, {"op": "up", "at": [1, 2], "button": "secondary"}])));
    assert!(!held(json!([{"op": "down", "at": [1, 2], "button": "secondary"}, {"op": "up", "at": [1, 2]}])), "an up lets go of the button its down held");
}

/// On macOS a primary click with Control held is a secondary click, as Compose's window and Rune's
/// make it on screen (#483); elsewhere, and with another button named, it stays as it is.
#[test]
fn a_ctrl_click_is_a_secondary_click_on_macos_only() {
    let ctrl = json!({"op": "click", "key": "k", "mods": ["shift", "ctrl"]});
    assert_eq!(click_button_on(&ctrl, true), rune::PointerButton::Secondary);
    assert_eq!(click_button_on(&ctrl, false), rune::PointerButton::Primary);
    assert_eq!(click_button_on(&json!({"op": "click", "key": "k", "mods": ["meta"]}), true), rune::PointerButton::Primary);
    assert_eq!(click_button_on(&json!({"op": "click", "key": "k", "button": "middle", "mods": ["ctrl"]}), true), rune::PointerButton::Middle);
}

/// Runs `check` on every case, on all cores, and returns the results in the order of the cases.
/// Each case makes its own runtime, so they don't depend on each other. A case that panics
/// doesn't stop the others, and the panic at the end names each one.
fn on_all_cores<C: Sync, R: Send>(cases: &[(String, C)], check: impl Fn(&str, &C) -> R + Sync) -> Vec<R> {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut done = vec![];
        while let Some((name, case)) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let result = catch_unwind(AssertUnwindSafe(|| check(name, case))).map_err(|e| {
                let message = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                format!("{name}: {}", message.unwrap_or_default())
            });
            done.push((name, result));
        }
        done
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(cases.len());
    let done: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let mut done: std::collections::HashMap<&String, _> = done.into_iter().collect();
    assert_eq!(done.len(), cases.len(), "each case has its own name, and ran");
    let (mut results, mut panics) = (vec![], vec![]);
    for (name, _) in cases {
        match done.remove(name).unwrap() { Ok(r) => results.push(r), Err(e) => panics.push(e) }
    }
    assert!(panics.is_empty(), "these cases panicked:\n{}", panics.join("\n"));
    results
}

/// Every scenario of every fixture under `root`, named `<fixture>/<file>`.
fn all_scenarios(root: &Path) -> Vec<(String, (&'static fixtures::Fixture, PathBuf))> {
    fixtures::ALL.iter().flat_map(|f| json_files(&root.join(f.name)).into_iter()
        .map(move |p| (format!("{}/{}", f.name, p.file_name().unwrap().to_string_lossy()), (f, p)))).collect()
}

/// Every scenario of every fixture runs, and its observations are written for `parity`. The same
/// runs print no unexpected Rune warning (`ruwel::perf_warn`), so they are in a child process.
#[test]
fn scenarios_record_per_step_observations() {
    const TEST: &str = "tests::scenarios_record_per_step_observations";
    /// Names the one scenario to run, when the test looks for the scenarios behind a warning.
    const ONLY: &str = "RUWEL_SCENARIO_ONLY";
    // `probe.sh --vs-rune` (#370) points these at a scratch directory that holds one scenario.
    let probe = std::env::var("RUWEL_PROBE_SCENARIOS").ok();
    let out_root = std::env::var("RUWEL_PROBE_OUT").unwrap_or_else(|_| OUT.to_owned());
    let record = || {
        let mut scenarios = all_scenarios(Path::new(probe.as_deref().unwrap_or(SCENARIOS)));
        if let Ok(only) = std::env::var(ONLY) { scenarios.retain(|(name, _)| *name == only); }
        assert!(!scenarios.is_empty(), "no scenarios found");
        for f in fixtures::ALL { std::fs::create_dir_all(Path::new(&out_root).join(f.name)).unwrap(); }
        on_all_cores(&scenarios, |_, (f, p)| {
            let sc: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
            let name = sc["name"].as_str().unwrap();
            let obs = (f.scenario)(&sc);
            std::fs::write(Path::new(&out_root).join(f.name).join(format!("steps_{name}.json")), serde_json::to_string_pretty(&obs).unwrap()).unwrap();
        });
    };
    // A probe only wants the observations.
    if probe.is_some() { return record(); }
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { ruwel::perf_warn::check_in_child(TEST, record); }));
    let Err(failure) = run else { return };
    if !failure.downcast_ref::<String>().is_some_and(|m| m.starts_with("unexpected Rune warnings")) {
        std::panic::resume_unwind(failure);
    }
    // A warning doesn't say which scenario printed it, so each scenario runs again in its own process.
    let warnings = on_all_cores(&all_scenarios(Path::new(SCENARIOS)), |name, _| {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([TEST, "--exact", "--nocapture", "--test-threads=1"])
            .env("RUWEL_PERF_WARN_CHILD", TEST).env(ONLY, name).env_remove("RUNE_PERF_WARN")
            .output().unwrap();
        let report = ruwel::perf_warn::Report::scan(&String::from_utf8_lossy(&out.stderr));
        report.unexpected.iter().map(|w| format!("{name}: {w}\n")).collect::<String>()
    }).concat();
    panic!("{}\nper scenario:\n{warnings}", failure.downcast_ref::<String>().unwrap());
}

/// Every parity fixture's settled `normal` scene and every scenario snap passes `layout_lint`
/// (or is recorded in `parity/allowed_lint.json` with a reason and an open owner issue), and writes
/// `out/rune/<fixture>/lint.json` for `parity` to include in `out/report.json` (#278).
#[test]
fn fixtures_pass_layout_lint() {
    use ruwel::layout_lint::{LintLedger, Scope, frames_to_json, load_allowances};
    let allowed_path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/allowed_lint.json"));
    let entries = load_allowances(allowed_path).unwrap();
    let mut ledger = LintLedger::new(&entries, Scope::Fixture);
    let mut failures = Vec::new();
    let cases: Vec<_> = fixtures::ALL.iter().map(|f| (f.name.to_owned(), f)).collect();
    let linted = on_all_cores(&cases, |_, f| {
        let out = Path::new(OUT).join(f.name);
        std::fs::create_dir_all(&out).unwrap();
        let scenarios: Vec<Value> = json_files(&Path::new(SCENARIOS).join(f.name))
            .iter()
            .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
            .collect();
        let frames = (f.lint)(&scenarios);
        std::fs::write(out.join("lint.json"), serde_json::to_string_pretty(&frames_to_json(&frames)).unwrap()).unwrap();
        frames
    });
    for (f, frames) in fixtures::ALL.iter().zip(linted) {
        for (scene, vs) in &frames {
            for v in vs {
                if !ledger.judge(Some(f.name), scene, v).ok {
                    failures.push(format!(
                        "{}/{scene} [{}] key={:?} display={} path={} ({:.1}pt): {}",
                        f.name, v.rule, v.element_key, v.key, v.path, v.overflow_pt, v.detail
                    ));
                }
            }
        }
    }
    let bad_entries: Vec<String> = ledger
        .report()
        .into_iter()
        .filter(|r| r["ok"] != true)
        .map(|r| format!("{}: {}", r["id"].as_str().unwrap_or("?"), r["status"].as_str().unwrap_or("?")))
        .collect();
    assert!(
        failures.is_empty() && bad_entries.is_empty(),
        "fixture layout lint failed:\nunallowed violations ({}):\n  {}\nbad allowed_lint.json fixture entries ({}):\n  {}",
        failures.len(),
        failures.join("\n  "),
        bad_entries.len(),
        bad_entries.join("\n  ")
    );
}

/// Both runners find scenarios through the fixture names, so a scenario directory without a
/// fixture, or a scenario file outside a fixture directory, would be skipped without a word.
#[test]
fn every_scenario_belongs_to_a_registered_fixture() {
    let mut seen = std::collections::HashSet::new();
    for f in fixtures::ALL {
        assert!(seen.insert(f.name), "fixture {} is registered twice", f.name);
        assert!((f.scenes)().contains(&"normal"), "fixture {} needs a \"normal\" scene: the tree is dumped from it", f.name);
    }
    for e in std::fs::read_dir(SCENARIOS).unwrap() {
        let p = e.unwrap().path();
        let n = p.file_name().unwrap().to_str().unwrap().to_owned();
        if p.is_dir() && !is_tool_cache(&n) {
            assert!(fixtures::find(&n).is_some(), "scenarios/{n}/ has no fixture of that name in src/fixtures/mod.rs");
        } else {
            assert!(p.extension().is_none_or(|x| x != "json"), "scenarios/{n} must be in a fixture directory: scenarios/<fixture>/{n}");
        }
    }
}

/// A directory in `scenarios/` that a tool makes, not a fixture: Python's bytecode cache, which the
/// tests of `scenarios/to_rune_script.py` leave there. The nightly Linux job runs them before the
/// Rust tests, which then failed on `scenarios/__pycache__/`.
fn is_tool_cache(dir: &str) -> bool {
    dir == "__pycache__"
}

#[test]
fn python_cache_in_scenarios_is_not_a_fixture() {
    assert!(is_tool_cache("__pycache__"));
    assert!(!is_tool_cache("buttons"));
}

/// The Rust step interpreter refuses held-key steps that do not fit, as the other runners do.
#[test]
fn invalid_held_key_steps_are_refused_with_a_clear_error() {
    fn refused(json: &str) -> String {
        let steps: Vec<Value> = serde_json::from_str(json).unwrap();
        let err = std::panic::catch_unwind(|| check_held_keys(&steps)).expect_err("refused");
        err.downcast_ref::<String>().cloned().unwrap_or_default()
    }
    let k = |op: &str, name: &str| format!(r#"{{"op":"{op}","name":"{name}"}}"#);
    let r = |name: &str, count: i64| format!(r#"{{"op":"key_repeat","name":"{name}","count":{count}}}"#);
    assert!(refused(&format!("[{}]", k("key_up", "Space"))).contains("Space is not down; a key_up needs a key_down before it"));
    assert!(refused(&format!("[{}]", r("Space", 1))).contains("a key_repeat needs a key_down"));
    assert!(refused(&format!("[{},{},{}]", k("key_down", "Space"), k("key_down", "Space"), k("key_up", "Space"))).contains("already down"));
    assert!(refused(&format!("[{}]", k("key_down", "Enter"))).contains("still down"));
    assert!(refused(&format!("[{},{},{}]", k("key_down", "Space"), k("key", "Space"), k("key_up", "Space"))).contains("held down"));
    assert!(refused(&format!("[{},{},{}]", k("key_down", "Space"), r("Space", 0), k("key_up", "Space"))).contains("at least 1"));
    assert!(refused(&format!("[{},{},{},{},{}]", k("key_down", "Space"), k("key_down", "Enter"), r("Enter", 2), k("key_up", "Enter"), k("key_up", "Space")))
        .contains("only key held"));
    let ok: Vec<Value> = serde_json::from_str(&format!("[{},{},{}]", k("key_down", "Space"), r("Space", 3), k("key_up", "Space"))).unwrap();
    check_held_keys(&ok);
}

/// A control that activates when its key comes up, as a checkbox does in Jewel.
#[derive(Default)]
struct OnRelease { ix: ruwel::Ix, activations: u32 }
impl ruwel::HasIx for OnRelease {
    fn ix(&self) -> &ruwel::Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut ruwel::Ix { &mut self.ix }
}
impl Spec for OnRelease {
    const NAME: &'static str = "on_release_test";
    const SCENES: &'static [fixtures::Scene<Self>] = &[("normal", |_| {})];
    fn view(_: &Self, _: &mut rune::Cx<Self>) -> rune::El {
        rune::col().child(rune::el().key("c").size(40.0, 20.0).focusable(true)
            .on_key_up(|s: &mut OnRelease, k, _| { if k.key == Key::Text(" ".into()) { s.activations += 1; true } else { false } }))
    }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("activations".into(), self.activations.into()); }
}

/// A `key` step is a tap, as Compose's `pressKey`: the key goes down and comes up, so a control
/// that activates on release activates once.
#[test]
fn a_key_tap_goes_down_and_comes_up() {
    let sc = json!({ "steps": [{ "op": "key", "name": "Tab" }, { "op": "key", "name": "Space" }] });
    let obs = run::<OnRelease>(&sc);
    assert_eq!(obs.last().unwrap()["focused"], json!("c"));
    assert_eq!(obs.last().unwrap()["activations"], json!(1));
}

/// A keyed box holding a keyed column that has no role of its own, as a scrollable container's
/// content does, and inside it a focusable element with no key.
#[derive(Default)]
struct Presentational { ix: ruwel::Ix }
impl ruwel::HasIx for Presentational {
    fn ix(&self) -> &ruwel::Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut ruwel::Ix { &mut self.ix }
}
impl Spec for Presentational {
    const NAME: &'static str = "presentational_test";
    const SCENES: &'static [fixtures::Scene<Self>] = &[("normal", |_| {})];
    fn view(_: &Self, _: &mut rune::Cx<Self>) -> rune::El {
        rune::col().child(rune::col().key("box").child(rune::col().key("box_content").role("presentation")
            .child(rune::el().size(40.0, 20.0).focusable(true))))
    }
    fn observe(&self, _: &mut Map<String, Value>) {}
}

/// A keyed ancestor that is presentational, as a scrollable container's content is, is passed over
/// as the accessibility tree passes over it: the focus inside it is reported under the control
/// around it, as the oracle reports Jewel's.
#[test]
fn the_focus_is_reported_past_a_presentational_key() {
    let sc = json!({ "steps": [{ "op": "key", "name": "Tab" }] });
    let obs = run::<Presentational>(&sc);
    assert_eq!(obs.last().unwrap()["focused"], json!("box"));
}

/// A vertical list 100 pt tall over 480 pt of rows, and a horizontal one 100 pt wide over 480 pt:
/// the Jewel oracle's `WheelTest` fixture.
mod wheel {
    use super::*;
    use rune::{Cx, El, ScrollSpec, col, row, text};
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Default)]
    pub struct Wheel { ix: ruwel::Ix, down: Rc<Cell<f32>>, across: Rc<Cell<f32>> }
    impl ruwel::HasIx for Wheel {
        fn ix(&self) -> &ruwel::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut ruwel::Ix { &mut self.ix }
    }
    impl Spec for Wheel {
        const NAME: &'static str = "wheel_test";
        const SIZE: (f32, f32) = (240.0, 240.0);
        const SCENES: &'static [fixtures::Scene<Self>] = &[("normal", |_| {})];
        fn view(s: &Self, _: &mut Cx<Self>) -> El {
            let (down, across) = (s.down.clone(), s.across.clone());
            let mut rows = col();
            for n in 1..=20 { rows = rows.child(text(format!("Row {n}")).h(24.0)); }
            let mut cols = row();
            for n in 1..=6 { cols = cols.child(text(format!("Column {n}")).w(80.0)); }
            col().items_start()
                .child(col().key("down").w(100.0).h(100.0).scroll(ScrollSpec { stick_bottom: false }).child(rows)
                    .on_scroll_offset(move |at| down.set(at.offset[1])))
                .child(row().key("across").w(100.0).h(40.0).scroll_x().child(cols)
                    .on_scroll_offset(move |at| across.set(at.offset[0])))
        }
        fn observe(&self, into: &mut Map<String, Value>) {
            into.insert("down_offset".into(), json!(self.down.get()));
            into.insert("across_offset".into(), json!(self.across.get()));
        }
    }

    fn offsets(steps: Value) -> Vec<(f64, f64)> {
        run::<Wheel>(&json!({"name": "wheel", "steps": steps})).iter()
            .map(|o| (o["down_offset"].as_f64().unwrap(), o["across_offset"].as_f64().unwrap())).collect()
    }

    #[test]
    fn a_notch_scrolls_10_pt_toward_the_end_and_back() {
        assert_eq!(offsets(json!([
            {"op": "wheel", "key": "down", "dy": 3},
            {"op": "wheel", "key": "down", "dy": -2},
            {"op": "wheel", "key": "across", "dx": 2},
        ])), vec![(30.0, 0.0), (10.0, 0.0), (10.0, 20.0)]);
    }

    #[test]
    fn a_wheel_stops_at_the_end() {
        assert_eq!(offsets(json!([{"op": "wheel", "key": "down", "dy": 50}])), vec![(380.0, 0.0)]);
    }

    #[test]
    #[should_panic(expected = "a wheel step scrolls one axis")]
    fn a_wheel_step_scrolls_one_axis() {
        offsets(json!([{"op": "wheel", "key": "down", "dx": 1, "dy": 1}]));
    }
}

/// The four runners name the same keys (#239): this runner's names, the oracle's
/// `SCENARIO_KEY_NAMES`, which both Kotlin runners take (`ScenarioKeysTest`), and the keys of
/// `scenarios/to_rune_script.py`. Each name maps here too.
#[test]
fn the_runners_name_the_same_keys() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let kotlin = std::fs::read_to_string(format!("{root}/jewel-oracle/src/main/kotlin/ScenarioKeys.kt")).unwrap();
    let list = &kotlin[kotlin.find("val SCENARIO_KEY_NAMES = listOf(").expect("the oracle's names")..];
    let list = &list[..list.find(')').unwrap()];
    let quoted = |s: &str| s.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
    let python = std::fs::read_to_string(format!("{root}/scenarios/to_rune_script.py")).unwrap();
    let keys = &python[python.find("KEYS = {").expect("the script's keys")..];
    let keys = &keys[..keys.find('}').unwrap()];
    let py: Vec<String> = keys.split(',').filter_map(|e| quoted(e).first().cloned()).collect();
    let mut ours: Vec<String> = SCENARIO_KEY_NAMES.iter().map(|s| s.to_string()).collect();
    let (mut kt, mut py) = (quoted(list), py);
    for v in [&mut ours, &mut kt, &mut py] { v.sort() }
    assert_eq!(kt, ours, "the oracle's SCENARIO_KEY_NAMES and this runner's names");
    assert_eq!(py, ours, "to_rune_script.py's KEYS and this runner's names");
    for n in SCENARIO_KEY_NAMES { scenario_key(&json!({"op": "key", "name": n})); }
}

/// A key on "S" types 's' into a focused field, as the oracle's does (#239).
#[test]
fn a_letter_types_into_a_field() {
    struct F { edit: rune::TextEdit }
    fn view(s: &F, _: &mut rune::Cx<F>) -> rune::El {
        rune::col().child(rune::text_input(&s.edit, ruwel::Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).key("field").on_edit(|s: &mut F| &mut s.edit).w(100.0))
    }
    let mut rt = ruwel::fonts::runtime(F { edit: rune::TextEdit::new("") }, view, (200.0, 100.0), Env::new(false, 2.0));
    rt.frame(1.0 / 60.0);
    rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
    for n in ["S", "E", "T", "Backspace"] {
        let k = scenario_key(&json!({"op": "key", "name": n}));
        rt.key(k.clone());
        rt.key_up(k);
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.edit.text, "se");
    // Shift types the capital; ⌘S and Ctrl+S type nothing.
    for st in [json!({"op": "key", "name": "B", "mods": ["shift"]}), json!({"op": "key", "name": "S", "mods": ["meta"]}),
               json!({"op": "key", "name": "S", "mods": ["ctrl"]})] {
        let k = scenario_key(&st);
        rt.key(k.clone());
        rt.key_up(k);
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.edit.text, "seB");
}

/// Clock steps (#168): only a clocked fixture takes them, it takes nothing else, and each moves
/// the clock whole 16 ms frames.
#[test]
fn clock_steps_fit_only_a_clocked_fixture() {
    let steps = |v: Value| v.as_array().unwrap().clone();
    assert_eq!(clock_steps("f", true, &steps(json!([{"op": "clock", "ms": 0}, {"op": "clock", "ms": 208}]))), vec![0, 208]);
    assert_eq!(clock_steps("f", false, &steps(json!([{"op": "move", "key": "a"}]))), vec![0]);
    for (clocked, bad) in [(false, json!([{"op": "clock", "ms": 16}])), (true, json!([{"op": "move", "key": "a"}])),
                           (true, json!([{"op": "clock", "ms": 20}])), (true, json!([{"op": "clock", "ms": -16}])), (true, json!([{"op": "clock"}]))] {
        let bad = steps(bad);
        assert!(std::panic::catch_unwind(|| clock_steps("f", clocked, &bad)).is_err(), "{bad:?} on a fixture clocked {clocked}");
    }
}

/// Timed fixtures (#282): clock steps mixed with the steps in `TIMED_OPS`, each two 16 ms frames;
/// clicks 600 ms apart on that clock; nothing that takes time of its own.
#[test]
fn timed_steps_mix_clock_steps_with_one_frame_steps() {
    let steps = |v: Value| v.as_array().unwrap().clone();
    assert_eq!(timed_steps("f", false, true, &steps(json!([{"op": "move", "key": "a"}, {"op": "clock", "ms": 400}, {"op": "click", "key": "a"},
        {"op": "clock", "ms": 592}, {"op": "click", "key": "a"}, {"op": "window", "state": "inactive"}]))), vec![32, 400, 32, 592, 32, 32]);
    for bad in [json!([{"op": "move", "key": "a"}]), json!([{"op": "clock", "ms": 0}, {"op": "key", "name": "Tab"}]),
                json!([{"op": "clock", "ms": 0}, {"op": "wheel", "key": "a", "dy": 1}]), json!([{"op": "clock", "ms": 0}, {"op": "double_click", "key": "a"}]),
                json!([{"op": "clock", "ms": 0}, {"op": "click", "key": "a", "mods": ["shift"]}]),
                json!([{"op": "click", "key": "a"}, {"op": "clock", "ms": 560}, {"op": "click", "key": "a"}])] {
        let bad = steps(bad);
        assert!(std::panic::catch_unwind(|| timed_steps("f", false, true, &bad)).is_err(), "{bad:?} on a timed fixture");
    }
    assert!(std::panic::catch_unwind(|| timed_steps("f", true, true, &[])).is_err(), "clocked and timed at once");
}

/// A timed fixture whose frame clock the observations report.
#[derive(Default)]
struct TimedProbe { ix: ruwel::Ix, clock_ms: f64 }
impl ruwel::HasIx for TimedProbe {
    fn ix(&self) -> &ruwel::Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut ruwel::Ix { &mut self.ix }
}
impl Spec for TimedProbe {
    const NAME: &'static str = "timed_probe";
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn tick(&mut self, clock_ms: f64) -> bool { self.clock_ms = clock_ms; true }
    fn view(_s: &Self, _cx: &mut rune::Cx<Self>) -> rune::El { rune::col().w_full().h_full().child(rune::row().w(100.0).h(24.0).key("a")) }
    fn observe(&self, into: &mut Map<String, Value>) { into.insert("clock_ms".into(), json!(self.clock_ms.round())); }
}

/// The in-process runner moves a timed fixture's clock as the oracle does: two frames for each
/// pointer step, a clock step's own ms, and nothing more.
#[test]
fn a_timed_fixtures_steps_move_its_clock_by_their_sum() {
    let obs = run::<TimedProbe>(&json!({"name": "timed", "steps": [{"op": "move", "key": "a"}, {"op": "clock", "ms": 400},
        {"op": "click", "key": "a"}, {"op": "clock", "ms": 112}, {"op": "down", "key": "a"}, {"op": "up", "key": "a"}]}));
    let clocks: Vec<f64> = obs.iter().map(|o| o["clock_ms"].as_f64().unwrap()).collect();
    assert_eq!(clocks, vec![32.0, 432.0, 464.0, 576.0, 608.0, 640.0]);
}

/// Two timed clicks 608 ms apart from their steps' starts, as `timed_steps` checks them, never wait
/// for the click gap: the wait would move the clock past the steps' sum.
#[test]
fn a_timed_fixtures_clicks_608_ms_apart_dont_wait() {
    let obs = run::<TimedProbe>(&json!({"name": "timed", "steps": [{"op": "click", "key": "a"}, {"op": "clock", "ms": 576}, {"op": "click", "key": "a"}]}));
    let clocks: Vec<f64> = obs.iter().map(|o| o["clock_ms"].as_f64().unwrap()).collect();
    assert_eq!(clocks, vec![32.0, 608.0, 640.0]);
}

/// The scenario runner's clock steps reach the clocked fixture through its poll hook: after the
/// scenario the fixture's clock is the sum of the steps, and the bars drawn then differ from the
/// ones at 0 ms (#168).
#[test]
fn a_clock_step_moves_the_indeterminate_bars() {
    use crate::fixtures::indeterminate_progress_bars::State;
    let play_ms = |ms: &[u64]| play::<State>(&json!({"name": "clock", "steps": ms.iter().map(|m| json!({"op": "clock", "ms": m})).collect::<Vec<_>>()})).1;
    let (start, moved) = (play_ms(&[0]), play_ms(&[0, 208]));
    assert_eq!(start.state.clock_ms, 0.0);
    assert!((moved.state.clock_ms - 208.0).abs() < 1e-6, "the clock steps reach Spec::tick: {}", moved.state.clock_ms);
    assert_ne!(format!("{:?}", moved.instances), format!("{:?}", start.instances), "the bars moved with the clock");
}

#[derive(Default)]
struct LintCoverageProbe { ix: ruwel::Ix, forced_hover: bool }
impl ruwel::HasIx for LintCoverageProbe {
    fn ix(&self) -> &ruwel::Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut ruwel::Ix { &mut self.ix }
}
impl Spec for LintCoverageProbe {
    const NAME: &'static str = "lint_coverage_probe";
    const SIZE: (f32, f32) = (160.0, 80.0);
    const SCENES: &'static [fixtures::Scene<Self>] = &[("normal", |_| {}), ("hovered", |s| s.forced_hover = true)];
    fn view(s: &Self, cx: &mut rune::Cx<Self>) -> rune::El {
        let w = if s.forced_hover || cx.env().scale < 1.5 { 220.0 } else { 120.0 };
        rune::col().w_full().h_full().fill(rune::Color::WHITE).padding(8.0)
            .child(rune::row().key("probe_btn").role("button").label("Action").w(w).h(28.0).child(rune::text("Action").color(rune::Color::BLACK)))
    }
    fn observe(&self, _: &mut Map<String, Value>) {}
}

#[test]
fn lint_fixture_checks_forced_scenes_and_1x_scale() {
    let frames: std::collections::HashMap<_, _> = lint_fixture::<LintCoverageProbe>(&[]).into_iter().collect();
    assert_eq!(frames.get("normal").map(Vec::len), Some(0), "normal at 2x must be clean: {frames:?}");
    assert!(
        frames.get("scene:hovered").is_some_and(|vs| vs.iter().any(|v| v.rule == "offscreen" && v.element_key.as_deref() == Some("probe_btn"))),
        "forced hovered scene must catch offscreen button: {frames:?}"
    );
    assert!(
        frames.get("normal@1x").is_some_and(|vs| vs.iter().any(|v| v.rule == "offscreen" && v.element_key.as_deref() == Some("probe_btn"))),
        "1x scale frame must catch 1x-only offscreen button: {frames:?}"
    );
}

/// A strike is centred on the font's strikeout position with the font's thickness, at fractional
/// pixels, as Skia draws Jewel's (#808, `rune-strike.patch`). Inter's thickness is 140 of 2048 units
/// per em: 1.777 px at 13 pt and 2x. Rounded, it was 2 px thick and started on a whole pixel.
#[test]
fn a_strike_takes_its_place_and_thickness_from_the_font() {
    let view = |_: &(), _: &mut rune::Cx<()>| rune::col().items_start().child(rune::rich("struck", Vec::new()).strikes([(0, 6, None)]));
    let mut rt = ruwel::fonts::runtime((), view, (100.0, 40.0), Env::new(false, 2.0));
    rt.frame(0.0);
    let strikes: Vec<[f32; 4]> = rt.instances.iter().map(|i| i.rect).filter(|r| r[2] > 20.0 && r[3] > 0.0 && r[3] < 5.0).collect();
    let [[_, top, _, thickness]] = strikes[..] else { panic!("{strikes:?}") };
    assert!((thickness - 26.0 * 140.0 / 2048.0).abs() < 1e-3, "{thickness}");
    assert!((top - 15.593).abs() < 0.01, "{top}");
}
