//! Behaviour parity: interprets every scenarios/*.json against the Rune port on its virtual clock,
//! through real input (pointer hit-testing, Tab focus traversal, key routing), and records an
//! observation after every step for `parity` to compare with the Jewel oracle's.
use super::*;
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Value, json};

const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../out/rune");
const SCENARIOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios");

fn settle(rt: &mut Runtime<State>) { for _ in 0..30 { rt.frame(1.0 / 60.0); } }

fn point(rt: &Runtime<State>, step: &Value) -> (f32, f32) {
    if let Some(k) = step["key"].as_str() { return rt.find(k).unwrap_or_else(|| panic!("no element {k}")); }
    let a = step["at"].as_array().expect("step needs key or at");
    (a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32)
}

fn observe(rt: &Runtime<State>) -> Value {
    let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
    json!({"clicks_ok": rt.state.clicks_ok, "clicks_cancel": rt.state.clicks_cancel, "focused": focused,
           "pressed": rt.state.ix.pressed, "hovered": rt.state.ix.hovered})
}

pub fn run(sc: &Value) -> Vec<Value> {
    let mut rt = Runtime::new(State::default(), view, (240.0, 112.0), Env::new(false, 2.0));
    rt.frame(0.0);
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
            op => panic!("unknown op {op}"),
        }
        settle(&mut rt);
        obs.push(observe(&rt));
    }
    obs
}

#[test]
fn scenarios_record_per_step_observations() {
    std::fs::create_dir_all(OUT).unwrap();
    let mut names = vec![];
    for e in std::fs::read_dir(SCENARIOS).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_none_or(|x| x != "json") { continue; }
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let name = sc["name"].as_str().unwrap().to_owned();
        let obs = run(&sc);
        std::fs::write(format!("{OUT}/steps_{name}.json"), serde_json::to_string_pretty(&obs).unwrap()).unwrap();
        names.push(name);
    }
    assert!(!names.is_empty(), "no scenarios found");
}

#[test]
fn a_real_press_drives_the_pressed_style_and_focus() {
    let mut rt = Runtime::new(State::default(), view, (240.0, 112.0), Env::new(false, 2.0));
    rt.frame(0.0);
    let (x, y) = rt.find("ok").unwrap();
    rt.pointer_move(x, y); rt.pointer_down(x, y); settle(&mut rt);
    assert_eq!(rt.state.ix.pressed, Some("ok"), "pointer held inside: pressed");
    assert_eq!(rt.state.ix.focused, Some("ok"), "a press focuses the button, as in Jewel");
    rt.pointer_move(2.0, 2.0); settle(&mut rt);
    assert_eq!(rt.state.ix.pressed, None, "dragging out cancels the press");
    rt.pointer_up(2.0, 2.0); settle(&mut rt);
    assert_eq!(rt.state.clicks_ok, 0, "release outside does not click");
}
