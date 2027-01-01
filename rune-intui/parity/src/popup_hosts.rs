//! Plays the scenarios with Rune's own popup host (`ruwel::shared_popup`), and compares each step with the same step through the
//! patches, which the parity run compares with Jewel (#1076).
use super::{SCENARIOS, all_scenarios, on_all_cores, play_in, point};
use crate::fixtures::{self, Spec};
use rune::{ElementInfo, Env, PointerButton, PopupAnchorRect, PopupId, Runtime};
use rune::render::cpu_boot::{CpuPainter, Scene, Target};
use rune::runtime::popup_api::{Monitor, ScreenGeometry};
use rune::runtime::popup_surface::{shift_into, surface_pixels};
use serde_json::Value;
use std::collections::BTreeMap;

/// A place for the pointer: in the window or, in that popup's own points, in a popup of Rune's host.
pub type Place = (Option<PopupId>, f32, f32);

/// The pointer of a scenario. Rune's host gives each popup its own pointer events, as the system does.
#[derive(Default)]
pub struct Hand { over: Option<PopupId> }

impl Hand {
    pub fn point<S: Spec>(&self, rt: &mut Runtime<S>, step: &Value) -> Place {
        let open = ruwel::shared_popup::open::<S>();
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

    pub fn move_to<S: Spec>(&mut self, rt: &mut Runtime<S>, (popup, x, y): Place) {
        if self.over != popup {
            match self.over { Some(old) => { rt.state.ix_mut().popups.host().simulate_pointer_leave(old); } None => rt.pointer_leave() }
            self.over = popup;
        }
        match popup { Some(id) => { rt.state.ix_mut().popups.host().simulate_pointer_move(id, x, y); } None => rt.pointer_move(x, y) }
    }

    pub fn button<S: Spec>(&self, rt: &mut Runtime<S>, (popup, x, y): Place, button: PointerButton, down: bool) {
        match (popup, button, down) {
            (Some(id), ..) => { rt.state.ix_mut().popups.host().simulate_pointer_button(id, x, y, button, down); }
            (None, PointerButton::Primary, true) => rt.pointer_down(x, y),
            (None, PointerButton::Primary, false) => rt.pointer_up(x, y),
            (None, b, true) => rt.button_down(x, y, b),
            (None, b, false) => rt.button_up(x, y, b),
        }
        // `App::on_window_event` tells an app of it, and a headless run has none.
        if popup.is_none() && !down { ruwel::shared_popup::note_release(button); rt.invalidate(); }
    }

    pub fn wheel<S: Spec>(&self, rt: &mut Runtime<S>, (popup, x, y): Place, dx: f32, dy: f32) {
        match popup { Some(id) => { rt.state.ix_mut().popups.host().simulate_wheel(id, x, y, dx, dy); } None => rt.wheel_xy(x, y, dx, dy) }
    }
}

/// The elements of the window and of the popups of Rune's host, in the window's points.
pub fn elements<S: Spec>(rt: &mut Runtime<S>) -> Vec<ElementInfo> {
    let mut all = rt.elements();
    for (key, id) in ruwel::shared_popup::open::<S>() {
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

/// What is compared of an element: its box, and what it says and is.
type Shown = ([f32; 4], String);

/// The keyed elements with a box, without what only one of the two ways has: the popups' roots and their key layers.
fn shown(all: &[ElementInfo]) -> BTreeMap<String, Shown> {
    all.iter().filter_map(|e| {
        let key = e.key.as_deref()?;
        let own = key.starts_with("rune.native_popup/") || key.ends_with("__native") || key.ends_with("__layer") || key.ends_with("__keys") || key.ends_with("__popups") || key.ends_with("__dialog");
        (!own && e.rect[2] > 0.0 && e.rect[3] > 0.0).then(|| (key.to_owned(), (e.rect, format!("{} {:?} focused={}", e.role, e.text, e.focused))))
    }).collect()
}

fn native_popups(all: &[ElementInfo]) -> bool { all.iter().any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("rune.native_popup/"))) }

/// The pixels of an open popup: its width, its height, and straight sRGB RGBA8.
type Picture = (u32, u32, Vec<u8>);

/// The popups that the patches show, each on a surface of its own as `--popup-screen` draws it, but with Rune's CPU
/// painter: `PopupHost::capture_popup` has no other.
fn patched_pictures<S: Spec>(rt: &mut Runtime<S>) -> BTreeMap<String, Picture> {
    let paints: Vec<_> = rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| (p.name.clone(), p.rect, p.range.clone())).collect();
    paints.into_iter().map(|(name, rect, range)| {
        let ([x, y], (w, h)) = surface_pixels(rect, 2.0);
        let mut own = Vec::new();
        shift_into(&rt.instances[range], (-x, -y), &mut own);
        let mut painter = CpuPainter::new(1);
        if rt.text.atlas.has_pending_fills() { painter.fill_masks(&mut rt.text.atlas); }
        let mut px = vec![0; (w * h * 4) as usize];
        let scene = Scene::new(&own, &rt.text.atlas, &rt.images, (w, h), [0.0; 4]).lcd(false).srgb_blend(rt.srgb_blend()).dither(rt.dither())
            .fade_stops(rt.fade_stops()).compositor(false).font_smoothing(rt.font_smoothing());
        painter.paint(&scene, &mut Target::new(&mut px, w, h)).unwrap_or_else(|e| panic!("the CPU painter cannot draw {name}: {}", e.name()));
        rune::render::surface_alpha::premul_to_straight_rgba(&mut px, true, false);
        (name, (w, h, px))
    }).collect()
}

/// Waits until nothing moves. On macOS a scroll bar goes some time after a scroll, by the scenario's clock in a patched popup and by the real
/// one in a popup of Rune's host.
fn rest<S: Spec>(rt: &mut Runtime<S>) {
    for _ in 0..150 {
        let popups = rt.state.ix_mut().popups.host().next_motion_delay();
        if popups.is_none() && !rt.animating() && rt.next_wake().is_none() { break }
        if let Some(delay) = popups { std::thread::sleep(std::time::Duration::from_secs_f64(delay.min(0.02))) }
        rt.frame(1.0 / 60.0);
    }
}

fn shared_pictures<S: Spec>(rt: &mut Runtime<S>) -> BTreeMap<String, Picture> {
    ruwel::shared_popup::open::<S>().into_iter().map(|(key, id)| {
        let f = rt.state.ix_mut().popups.host().capture_popup(id).unwrap_or_else(|e| panic!("{key}: {e}"));
        (key.to_string(), (f.width, f.height, f.rgba.to_vec()))
    }).collect()
}

fn pixels_apart(a: &Picture, b: &Picture) -> Option<String> {
    if (a.0, a.1) != (b.0, b.1) { return Some(format!("{} x {} px, and not {} x {}", b.0, b.1, a.0, a.1)) }
    let apart: Vec<u8> = a.2.chunks(4).zip(b.2.chunks(4)).filter(|(p, q)| p != q).map(|(p, q)| p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).max().unwrap()).collect();
    (!apart.is_empty()).then(|| format!("{} of {} pixels differ, by up to {}", apart.len(), a.0 * a.1, apart.iter().max().unwrap()))
}

/// What the two ways to play a scenario gave.
pub struct Compared {
    /// Whether Rune's own host showed a popup.
    shared: bool,
    differences: Vec<String>,
}

/// A step: what the scenario observes, what is shown, whether a popup is open through the patches and through Rune's host, and
/// the pixels of the popups of each.
type Steps = Vec<(Value, BTreeMap<String, Shown>, [bool; 2], [BTreeMap<String, Picture>; 2])>;

fn steps<S: Spec>(rt: Runtime<S>, sc: &Value) -> Steps {
    let mut seen = Vec::new();
    let (obs, _) = play_in::<S>(rt, &mut Hand::default(), sc, |_, _, rt| {
        let shared = !ruwel::shared_popup::open::<S>().is_empty();
        let all = elements(rt);
        let patched = native_popups(&all);
        if patched || shared { rest(rt) }
        seen.push((shown(&all), [patched, shared], [patched_pictures(rt), shared_pictures(rt)]));
    });
    obs.into_iter().zip(seen).map(|(o, (e, p, x))| (o, e, p, x)).collect()
}

/// A popup of Rune's host doesn't get this setting of the window (docs/popups.md). It moves letters by less than a pixel on macOS. A run
/// calls this before its first frame, because Rune keeps the places of the letters of a text that it has drawn.
fn no_skia_pens<S: 'static>(rt: &mut Runtime<S>) { rt.text.set_skia_pens(false) }

/// An app of the fixture whose popups Rune's own host shows, on the same virtual screen as [`super::runtime`].
fn shared_runtime<S: Spec>() -> Runtime<S> {
    ruwel::caret::set_blink(false);
    let mut rt = ruwel::shared_popup::connect(ruwel::fonts::app(fixtures::spec::<S>())).headless_runtime(S::SIZE, Env::new(false, 2.0));
    no_skia_pens(&mut rt);
    // The dialogs and the other popups that don't go to Rune's host yet.
    ruwel::popup::headless_host(&mut rt);
    let m = ruwel::popup::HEADLESS_SCREEN_MARGIN;
    rt.state.ix_mut().popups.host().bind_simulated(PopupAnchorRect::new(-m, -m, S::SIZE.0 + 2.0 * m, S::SIZE.1 + 2.0 * m));
    let work = [0.0, 0.0, S::SIZE.0 + 2.0 * m, S::SIZE.1 + 2.0 * m];
    ruwel::shared_popup::headless_screen::<S>(ScreenGeometry { origin: [m, m], monitors: vec![Monitor::new(work, 2.0)] });
    rt.frame(0.0);
    rt
}

/// Plays `sc` both ways. `connect` lasts as long as its thread, so each way has its own.
pub fn both<S: Spec>(sc: &Value) -> Option<Compared> {
    let way = |f: fn() -> Runtime<S>| { let sc = sc.clone(); std::thread::Builder::new().stack_size(64 << 20).spawn(move || steps::<S>(f(), &sc)).unwrap().join() };
    let patched = way(|| super::runtime_with::<S>(no_skia_pens)).expect("the scenario through the patches");
    if !patched.iter().any(|s| s.2[0]) { return None }
    let shared = way(shared_runtime::<S>).expect("the scenario with Rune's host");
    let mut out = Vec::new();
    for (n, (a, b)) in patched.iter().zip(&shared).enumerate() {
        let n = n + 1;
        if let (Some(x), Some(y)) = (a.0.as_object(), b.0.as_object()) {
            for (k, v) in x { if y.get(k) != Some(v) { out.push(format!("step {n}: {k} is {} and not {v}", y.get(k).unwrap_or(&Value::Null))) } }
        }
        for (k, (at, what)) in &a.1 {
            match b.1.get(k) {
                None => out.push(format!("step {n}: {k} is missing")),
                Some((to, _)) if at.iter().zip(to).any(|(p, q)| (p - q).abs() > 0.01) => out.push(format!("step {n}: {k} is at {to:?} and not {at:?}")),
                Some((_, is)) if is != what => out.push(format!("step {n}: {k} is {is} and not {what}")),
                _ => {}
            }
        }
        for (name, picture) in &b.3[1] {
            match a.3[0].get(name) {
                None => out.push(format!("step {n}: the popup {name} is not one of {:?}", a.3[0].keys().collect::<Vec<_>>())),
                Some(p) => if let Some(d) = pixels_apart(p, picture) { out.push(format!("step {n}: the pixels of {name}: {d}")) }
            }
        }
        out.extend(b.1.keys().filter(|k| !a.1.contains_key(*k)).map(|k| format!("step {n}: {k} is only in Rune's host")));
    }
    Some(Compared { shared: shared.iter().any(|s| s.2[1]), differences: out })
}

/// The fixtures whose popups still take the way of the patches in every scenario (docs/popups.md, "Rune's own popup host").
const PATCHES_ONLY: &[&str] = &["got_it_balloon", "got_it_body", "got_it_content", "got_it_image", "got_it_inline", "got_it_timeout", "popups",
    "speed_search_lists", "speed_search_trees"];

#[test]
fn rune_host_shows_the_popups_as_the_patches_do() {
    let scenarios = all_scenarios(std::path::Path::new(SCENARIOS));
    let compared = on_all_cores(&scenarios, |_, (f, path)| (f.both_hosts)(&serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()));
    let (mut bad, mut shared, mut patches) = (Vec::new(), 0, std::collections::BTreeMap::new());
    for ((name, (f, _)), c) in scenarios.iter().zip(compared) {
        let Some(c) = c else { continue };
        *patches.entry(f.name).or_insert(true) &= !c.shared;
        shared += usize::from(c.shared);
        if !c.differences.is_empty() { bad.push(format!("{name}: {} differences\n  {}", c.differences.len(), c.differences.iter().take(12).cloned().collect::<Vec<_>>().join("\n  "))) }
    }
    assert!(bad.is_empty(), "{} scenarios differ, of {shared} with a popup of Rune's host:\n{}", bad.len(), bad.join("\n"));
    let patches: Vec<_> = patches.into_iter().filter(|p| p.1).map(|p| p.0).collect();
    assert_eq!(patches, PATCHES_ONLY, "the fixtures with no popup of Rune's host, next to {shared} scenarios with one");
}
