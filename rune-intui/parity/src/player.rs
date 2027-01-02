//! Plays a scenario (`scenarios/<fixture>/*.json`) against the Rune port of a fixture, on a virtual clock and through real
//! input: pointer hit-testing, Tab focus traversal and key routing. The tests and the recorder (`record.rs`) use it.
use crate::fixtures::Spec;
use rune::{ElementInfo, Env, Key, KeyEvent, Mods, PointerButton, PopupAnchorRect, PopupId, Runtime};
use rune::runtime::popup_api::{Monitor, ScreenGeometry};
use serde_json::{Map, Value, json};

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

/// An app of the fixture whose popups Rune's own host shows, on the same virtual screen as [`runtime`]. `set_up` runs before the
/// first frame.
pub fn shared_runtime<S: Spec>(scale: f32, set_up: impl FnOnce(&mut Runtime<S>)) -> Runtime<S> {
    ruwel::caret::set_blink(false);
    let mut rt = ruwel::fonts::app(crate::fixtures::spec::<S>()).headless_runtime(S::SIZE, Env::new(false, scale));
    set_up(&mut rt);
    // The popups that don't go to Rune's host yet.
    ruwel::popup::headless_host(&mut rt);
    let m = ruwel::popup::HEADLESS_SCREEN_MARGIN;
    rt.state.ix_mut().popups.host().bind_simulated(PopupAnchorRect::new(-m, -m, S::SIZE.0 + 2.0 * m, S::SIZE.1 + 2.0 * m));
    let work = [0.0, 0.0, S::SIZE.0 + 2.0 * m, S::SIZE.1 + 2.0 * m];
    ruwel::shared_popup::headless_screen(&rt, ScreenGeometry { origin: [m, m], monitors: vec![Monitor::new(work, scale)] });
    rt.frame(0.0);
    rt
}

/// Waits until nothing moves. On macOS a scroll bar goes some time after a scroll, by the scenario's clock in a patched popup and by the real
/// one in a popup of Rune's host.
pub fn rest<S: Spec>(rt: &mut Runtime<S>) {
    for _ in 0..150 {
        let popups = rt.state.ix_mut().popups.host().next_motion_delay();
        if popups.is_none() && !rt.animating() && rt.next_wake().is_none() { break }
        if let Some(delay) = popups { std::thread::sleep(std::time::Duration::from_secs_f64(delay.min(0.02))) }
        rt.frame(1.0 / 60.0);
    }
}

pub fn settle<S: 'static>(rt: &mut Runtime<S>) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }

pub(crate) fn point<S: 'static>(rt: &Runtime<S>, step: &Value) -> (f32, f32) {
    if let Some(k) = step["key"].as_str() { return rt.find(k).unwrap_or_else(|| panic!("no element {k}")); }
    let a = step["at"].as_array().expect("step needs key or at");
    (a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32)
}

/// The key of the focused element or, when it has none, of its nearest keyed ancestor, as the
/// oracle's `focusedKey` reports Jewel's focus: a tree's chevron has no key of its own (#212). A
/// keyed ancestor with no role of its own ("presentation" or "none"), as a scrollable container's
/// content is, is passed over, as the accessibility tree passes over it. The box of a text field is not: it has the field's
/// key, and it is the closest around the input, but for the content of what scrolls a text area (#980).
pub(crate) fn focused_key(els: &[rune::ElementInfo]) -> Option<String> {
    let f = els.iter().find(|e| e.focused)?;
    if f.key.is_some() { return f.key.clone() }
    let mut around: Vec<_> = els.iter().filter(|e| e.key.is_some() && f.path.starts_with(&format!("{}/", e.path))).collect();
    around.sort_by_key(|e| std::cmp::Reverse(e.path.len()));
    let field = around.iter().find(|e| e.role != "presentation").filter(|e| f.role == "textbox" && e.role == "none");
    field.or_else(|| around.iter().find(|e| !presentational(e.role))).and_then(|e| e.key.clone())
}

/// A role that leaves the element out of the accessibility tree.
pub(crate) fn presentational(role: &str) -> bool { matches!(role, "presentation" | "none") }

pub(crate) fn observe<S: Spec>(rt: &mut Runtime<S>) -> Value {
    let elements = elements(rt);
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
        let named = |n: &str| step["mods"].as_array().is_some_and(|m| m.iter().any(|m| m == n));
        let ctrl_click = mac && step["op"].as_str() == Some("click") && named("ctrl");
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
#[cfg(test)]
pub(crate) const SCENARIO_KEY_NAMES: &[&str] = &["Tab", "Space", "Enter", "Left", "Right", "Up", "Down", "Home", "End", "PageUp", "PageDown", "Escape",
    "Backspace", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y",
    "Z"];

/// The key a scenario step names, with the step's modifiers. A letter types its lower-case
/// character (#239), or its capital with Shift; with ⌘ it arrives as `Key::Command`, as Rune's
/// script and window give ⌘A, and with Control it types nothing, as the oracles' `letterChar`.
pub(crate) fn scenario_key(step: &Value) -> KeyEvent {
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
            // The app's shortcut key: ⌘ on macOS, Ctrl elsewhere.
            "meta" => { m.cmd = true; if cfg!(target_os = "macos") { m.logo = true } else { m.ctrl = true } }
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
#[cfg(test)]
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

/// [`settled_scene_runtime`], with the popups in Rune's own host.
pub(crate) fn settled_shared_runtime<S: Spec>(scale: f32, setup: fn(&mut S)) -> Runtime<S> {
    let mut rt = shared_runtime::<S>(scale, |rt| setup(&mut rt.state));
    if crate::fixtures::paused_clock::<S>() { for _ in 0..3 { rt.frame(0.0); } } else { settle(&mut rt) }
    rest_popups(&mut rt);
    rt
}

/// Lets the popups of Rune's own host come and get to rest. A clocked fixture's clock stands still.
pub(crate) fn rest_popups<S: Spec>(rt: &mut Runtime<S>) {
    if !crate::fixtures::paused_clock::<S>() && !ruwel::shared_popup::open(&rt.state).is_empty() { rest(rt) }
}

#[cfg(test)]
pub(crate) fn play_with<S: Spec>(sc: &Value, on_step: impl FnMut(&Value, usize, &mut Runtime<S>)) -> (Vec<Value>, Runtime<S>) {
    play_in(runtime::<S>(), &mut Hand::default(), sc, on_step)
}

/// [`play_with`] in `rt`, with the pointer in `hand`.
pub(crate) fn play_in<S: Spec>(mut rt: Runtime<S>, hand: &mut Hand, sc: &Value, mut on_step: impl FnMut(&Value, usize, &mut Runtime<S>)) -> (Vec<Value>, Runtime<S>) {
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

pub(crate) fn settled_scene_runtime<S: Spec>(scale: f32, setup: fn(&mut S)) -> Runtime<S> {
    let mut rt = scene_runtime(scale, setup);
    if crate::fixtures::paused_clock::<S>() { rt.frame(0.0); } else { settle(&mut rt); }
    rt
}

/// The first frame of a forced scene.
pub(crate) fn scene_runtime<S: Spec>(scale: f32, setup: fn(&mut S)) -> Runtime<S> {
    ruwel::caret::set_blink(false);
    let mut state = S::default();
    setup(&mut state);
    let mut rt = ruwel::fonts::runtime(state, S::view, S::SIZE, Env::new(false, scale));
    if crate::fixtures::paused_clock::<S>() { rt.poll = crate::fixtures::spec::<S>().poll; }
    rt.frame(0.0);
    rt
}

/// A place for the pointer: in the window or, in that popup's own points, in a popup of Rune's host.
pub type Place = (Option<PopupId>, f32, f32);

/// The pointer of a scenario. Rune's host gives each popup its own pointer events, as the system does. While a button is down, they
/// all go to the popup where it went down.
#[derive(Default)]
pub struct Hand { over: Option<PopupId>, held: Option<PopupId> }

impl Hand {
    pub fn point<S: Spec>(&self, rt: &mut Runtime<S>, step: &Value) -> Place {
        let open = ruwel::shared_popup::open(&rt.state);
        if open.is_empty() { let (x, y) = point(rt, step); return (None, x, y) }
        let key = step["key"].as_str();
        if let Some(at) = key.and_then(|k| rt.find(k)) { return (None, at.0, at.1) }
        let at = if key.is_none() { point(rt, step) } else { (0.0, 0.0) };
        let host = rt.state.ix_mut().popups.host();
        for (_, id) in open.iter().rev() {
            if let Some(key) = key {
                if let Some((x, y)) = host.popup_find(*id, key) { return (Some(*id), x, y) }
            } else if let Some(r) = host.root_relative_rect(*id) && at.0 >= r.x() && at.1 >= r.y() && at.0 < r.x() + r.width() && at.1 < r.y() + r.height() {
                return (Some(*id), at.0 - r.x(), at.1 - r.y())
            }
        }
        assert!(key.is_none(), "no element {key:?}");
        (None, at.0, at.1)
    }

    /// `place` in the points of the popup that holds the pointer, if one does.
    fn held_at<S: Spec>(&self, rt: &mut Runtime<S>, (popup, x, y): Place) -> Option<(PopupId, f32, f32)> {
        let held = self.held?;
        let host = rt.state.ix_mut().popups.host();
        let corner = |id| host.root_relative_rect(id).map_or((0.0, 0.0), |r| (r.x(), r.y()));
        let to = corner(held);
        let from = popup.map_or((0.0, 0.0), corner);
        Some((held, x + from.0 - to.0, y + from.1 - to.1))
    }

    pub fn move_to<S: Spec>(&mut self, rt: &mut Runtime<S>, (popup, x, y): Place) {
        if let Some((id, x, y)) = self.held_at(rt, (popup, x, y)) { rt.state.ix_mut().popups.host().simulate_pointer_move(id, x, y); return }
        if self.over != popup {
            match self.over { Some(old) => { rt.state.ix_mut().popups.host().simulate_pointer_leave(old); } None => rt.pointer_leave() }
            self.over = popup;
        }
        match popup { Some(id) => { rt.state.ix_mut().popups.host().simulate_pointer_move(id, x, y); } None => rt.pointer_move(x, y) }
    }

    pub fn button<S: Spec>(&mut self, rt: &mut Runtime<S>, (popup, x, y): Place, button: PointerButton, down: bool) {
        if let Some((id, held_x, held_y)) = self.held_at(rt, (popup, x, y)) && !down {
            rt.state.ix_mut().popups.host().simulate_pointer_button(id, held_x, held_y, button, false);
            self.held = None;
            if popup != Some(id) { self.move_to(rt, (popup, x, y)) }
            return;
        }
        if down { self.held = popup }
        match (popup, button, down) {
            (Some(id), ..) => { rt.state.ix_mut().popups.host().simulate_pointer_button(id, x, y, button, down); }
            (None, PointerButton::Primary, true) => rt.pointer_down(x, y),
            (None, PointerButton::Primary, false) => rt.pointer_up(x, y),
            (None, b, true) => rt.button_down(x, y, b),
            (None, b, false) => rt.button_up(x, y, b),
        }
    }

    pub fn wheel<S: Spec>(&self, rt: &mut Runtime<S>, (popup, x, y): Place, dx: f32, dy: f32) {
        match popup { Some(id) => { rt.state.ix_mut().popups.host().simulate_wheel(id, x, y, dx, dy); } None => rt.wheel_xy(x, y, dx, dy) }
    }
}

/// The elements of the window and of the popups of Rune's host, in the window's points.
pub fn elements<S: Spec>(rt: &mut Runtime<S>) -> Vec<ElementInfo> {
    let mut all = rt.elements();
    for (key, id) in ruwel::shared_popup::open(&rt.state) {
        let host = rt.state.ix_mut().popups.host();
        let Some(at) = host.root_relative_rect(id) else { continue };
        all.extend(host.popup_elements(id).into_iter().map(|mut e| {
            e.rect[0] += at.x();
            e.rect[1] += at.y();
            e.path = format!("{key}:{}", e.path);
            e
        }));
    }
    all
}
