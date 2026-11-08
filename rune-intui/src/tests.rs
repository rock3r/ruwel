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

const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../out/rune");
const SCENARIOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios");

pub fn runtime<S: Spec>() -> Runtime<S> {
    let mut rt = Runtime::new(S::default(), S::view, S::SIZE, Env::new(false, 2.0));
    rt.frame(0.0);
    rt
}

pub fn settle<S: 'static>(rt: &mut Runtime<S>) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }

fn point<S: 'static>(rt: &Runtime<S>, step: &Value) -> (f32, f32) {
    if let Some(k) = step["key"].as_str() { return rt.find(k).unwrap_or_else(|| panic!("no element {k}")); }
    let a = step["at"].as_array().expect("step needs key or at");
    (a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32)
}

fn observe<S: Spec>(rt: &Runtime<S>) -> Value {
    let mut o = Map::new();
    rt.state.observe(&mut o);
    let ix = rt.state.ix();
    o.insert("focused".into(), json!(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)));
    o.insert("pressed".into(), json!(ix.pressed));
    // Hover as the component draws it: a press that has left its element does not hover it.
    o.insert("hovered".into(), json!(ix.hovered.filter(|k| ix.press_left != Some(*k))));
    o.insert("window_active".into(), json!(ix.window_active));
    Value::Object(o)
}

/// The window activation that a `{"op": "window", "state": ...}` step asks for.
pub fn window_active(step: &Value) -> bool {
    match step["state"].as_str() {
        Some("active") => true,
        Some("inactive") => false,
        s => panic!("a window step needs \"state\": \"active\" or \"inactive\", not {s:?}"),
    }
}

pub fn run<S: Spec>(sc: &Value) -> Vec<Value> {
    let mut rt = runtime::<S>();
    let mut shadow = ruwel::memo::Shadow::new();
    let name = sc["name"].as_str().unwrap_or("?");
    let mut obs = vec![];
    for step in sc["steps"].as_array().unwrap() {
        match step["op"].as_str().unwrap() {
            "move" => { let (x, y) = point(&rt, step); rt.pointer_move(x, y); }
            "down" => { let (x, y) = point(&rt, step); rt.pointer_move(x, y); rt.pointer_down(x, y); }
            "up" => { let (x, y) = point(&rt, step); rt.pointer_move(x, y); rt.pointer_up(x, y); }
            "click" => { let (x, y) = point(&rt, step); rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); }
            "key" => {
                let key = match step["name"].as_str().unwrap() {
                    "Tab" => Key::Tab, "Space" => Key::Text(" ".into()), "Enter" => Key::Enter, n => panic!("key {n}") };
                rt.key(KeyEvent { key, mods: Mods::default() });
            }
            // Another window takes focus ("inactive") or gives it back ("active").
            "window" => rt.window_focus(window_active(step)),
            op => panic!("unknown op {op}"),
        }
        settle(&mut rt);
        obs.push(observe(&rt));
        if let Err(e) = shadow.check(&mut rt) { panic!("{}/{name}, step {}: {e}", S::NAME, obs.len()); }
    }
    obs
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default();
    v.retain(|p| p.extension().is_some_and(|x| x == "json"));
    v.sort();
    v
}

#[test]
fn scenarios_record_per_step_observations() {
    let mut names = vec![];
    for f in fixtures::ALL {
        let out = Path::new(OUT).join(f.name);
        std::fs::create_dir_all(&out).unwrap();
        for p in json_files(&Path::new(SCENARIOS).join(f.name)) {
            let sc: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            let name = sc["name"].as_str().unwrap().to_owned();
            let obs = (f.scenario)(&sc);
            std::fs::write(out.join(format!("steps_{name}.json")), serde_json::to_string_pretty(&obs).unwrap()).unwrap();
            names.push(name);
        }
    }
    assert!(!names.is_empty(), "no scenarios found");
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
        if p.is_dir() {
            assert!(fixtures::find(&n).is_some(), "scenarios/{n}/ has no fixture of that name in src/fixtures/mod.rs");
        } else {
            assert!(p.extension().is_none_or(|x| x != "json"), "scenarios/{n} must be in a fixture directory: scenarios/<fixture>/{n}");
        }
    }
}

/// Every scenario of every fixture prints no unexpected Rune warning (`ruwel::perf_warn`).
#[test]
fn scenarios_print_no_unexpected_rune_warnings() {
    ruwel::perf_warn::check_in_child("tests::scenarios_print_no_unexpected_rune_warnings", || {
        for f in fixtures::ALL {
            for p in json_files(&Path::new(SCENARIOS).join(f.name)) {
                let sc: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
                (f.scenario)(&sc);
            }
        }
    });
}
