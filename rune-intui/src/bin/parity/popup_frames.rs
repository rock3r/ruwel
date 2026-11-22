//! Native popups in the comparison (#389). Both sides draw each popup in a window of its own, so a
//! snap is a main frame plus one frame per open popup, listed in `<snap>.popups.json` with its key,
//! its rectangle in points relative to the main window, and its frame's file:
//!
//! - the oracle's on-screen capture (#388, docs/ON_SCREEN_CAPTURE.md, "Native popups"): `"window":
//!   "native"`, or `"in_frame"` for a clocked or timed fixture, whose popups stay in its scene frame;
//! - Ruwel's headless run (`--popup-screen`, rune-popup-headless.patch): always `"native"`.
//!
//! The comparator judges a snap on a canvas that holds the main window and every popup of either
//! side: each side's main frame at the window's place, with each of its popup frames drawn over it at
//! the popup's rectangle. A popup can lie past the window's edge, so the canvas can be larger than the
//! window. Each control is then judged at its box as before, moved by the canvas's origin. A headless
//! oracle run (`--headless`) writes no `popups.json`, and a clocked or timed fixture's says
//! `in_frame`: the oracle's frame holds its popups, cut to the window, so the canvas is the window
//! and Ruwel's popups are drawn over Ruwel's main frame cut to it ([`canvas_for`]).
//!
//! Each popup's rectangle is checked too: the same keys on both sides, within
//! [`POPUP_RECT_TOL_PT`], as the oracle checks its own capture against its headless run.
use super::{Img, load};
use super::allowed::{Ledger, Measure, Target};
use serde_json::{Value, json};
use std::path::Path;

/// How far a popup's rectangle may lie from the oracle's, in points. Jewel places its native popup
/// window at whole points (`JDialogRenderer` rounds down), Rune at whole device pixels, so the
/// rectangles can differ by less than a point; the oracle's own check of a capture against its
/// headless run allows one point (`OnScreenOracle.kt`).
pub const POPUP_RECT_TOL_PT: f64 = 1.0;

/// One open popup of a snap: its key, its rectangle in points relative to the main window, and its
/// frame's file name, `None` when the popup is drawn in the snap's own frame (`in_frame`).
#[derive(Clone, Debug, PartialEq)]
pub struct Popup { pub key: String, pub bounds: [f64; 4], pub frame: Option<String> }

/// A snap's `<snap>.popups.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Frames { pub window: String, pub popups: Vec<Popup> }

impl Frames {
    pub fn parse(v: &Value) -> Option<Frames> {
        let window = v["window"].as_str()?.to_string();
        let popups = v["popups"].as_array()?.iter().filter_map(|p| {
            let b: Vec<f64> = p["bounds"].as_array()?.iter().filter_map(Value::as_f64).collect();
            (b.len() == 4).then(|| Popup { key: p["key"].as_str().unwrap_or("").into(), bounds: [b[0], b[1], b[2], b[3]],
                frame: p["frame"].as_str().map(str::to_string) })
        }).collect();
        Some(Frames { window, popups })
    }
}

/// The `<snap>.popups.json` in `dir`, if there is one.
pub fn read(dir: &Path, snap: &str) -> Option<Frames> {
    let s = std::fs::read_to_string(dir.join(format!("{snap}.popups.json"))).ok()?;
    Frames::parse(&serde_json::from_str(&s).ok()?)
}

/// The canvas a snap is judged on, `[x, y, w, h]` in points relative to the main window: the window
/// (`size`) and every popup of either side, grown out to whole points.
pub fn canvas(size: (f64, f64), sides: &[Option<&Frames>]) -> [f64; 4] {
    let (mut l, mut t, mut r, mut b) = (0.0f64, 0.0f64, size.0, size.1);
    for p in sides.iter().flatten().flat_map(|f| &f.popups) {
        l = l.min(p.bounds[0].floor());
        t = t.min(p.bounds[1].floor());
        r = r.max((p.bounds[0] + p.bounds[2]).ceil());
        b = b.max((p.bounds[1] + p.bounds[3]).ceil());
    }
    [l, t, r - l, b - t]
}

/// The canvas a snap is judged on when the oracle wrote `jewel` and Ruwel `rune`: [`canvas`] when
/// the oracle's popups are native windows. When they are drawn in the snap's own frame (`in_frame`,
/// a clocked or timed fixture) or the oracle wrote no `popups.json` (a headless run), its frame holds
/// them cut to the window, so the canvas is the window, and Ruwel's popups are cut to it too.
pub fn canvas_for(size: (f64, f64), jewel: Option<&Frames>, rune: Option<&Frames>) -> [f64; 4] {
    match jewel {
        Some(j) if j.window == "native" => canvas(size, &[Some(j), rune]),
        _ => [0.0, 0.0, size.0, size.1],
    }
}

/// The canvas `c` (points) of one side at `scale`: its main frame `main` at the window's place, and
/// each popup frame listed in `frames` (files in `dir`) drawn over it at the popup's rectangle,
/// with its alpha (a popup's corners are transparent). Pixels that neither covers are clear.
pub fn compose(main: &Img, frames: Option<&Frames>, dir: &Path, c: [f64; 4], scale: f64) -> Img {
    let px = |v: f64| (v * scale).round() as i64;
    let (w, h) = (px(c[2]) as usize, px(c[3]) as usize);
    let mut out = Img { w, h, px: vec![[0, 0, 0, 0]; w * h] };
    let mut draw = |img: &Img, at: (i64, i64)| {
        for y in 0..img.h {
            for x in 0..img.w {
                let (ox, oy) = (at.0 + x as i64, at.1 + y as i64);
                if ox < 0 || oy < 0 || ox as usize >= w || oy as usize >= h { continue }
                let s = img.px[y * img.w + x];
                let d = &mut out.px[oy as usize * w + ox as usize];
                let a = s[3] as f64 / 255.0;
                for i in 0..3 { d[i] = (s[i] as f64 * a + d[i] as f64 * (1.0 - a)).round() as u8 }
                d[3] = (s[3] as f64 + d[3] as f64 * (1.0 - a)).round().min(255.0) as u8;
            }
        }
    };
    draw(main, (px(-c[0]), px(-c[1])));
    for p in frames.into_iter().flat_map(|f| &f.popups) {
        let Some(file) = &p.frame else { continue };
        draw(&load(&dir.join(file)), (px(p.bounds[0] - c[0]), px(p.bounds[1] - c[1])));
    }
    out
}

/// The checks of the popups of snap `s` of fixture `fx`: every popup the oracle lists must be one
/// that Ruwel lists, in a window of its own, at the oracle's rectangle within
/// [`POPUP_RECT_TOL_PT`]; a popup only Ruwel lists fails. Nothing to check when the oracle wrote no
/// `popups.json` (a headless run, whose tree checks the popups' boxes).
pub fn rect_checks(fx: &str, s: &str, jewel: Option<&Frames>, rune: Option<&Frames>, ledger: &mut Ledger) -> Vec<Value> {
    let Some(jewel) = jewel else { return vec![] };
    let empty = Frames { window: "native".into(), popups: vec![] };
    let rune = rune.unwrap_or(&empty);
    let mut out = vec![];
    if rune.window != "native" {
        out.push(json!({"fixture": fx, "snap": s, "key": "<popups>", "ok": false,
            "issues": [format!("Ruwel's popups are drawn {}, not in native windows", rune.window)]}));
    }
    for j in &jewel.popups {
        let target = |field: &str| Target::tree(&j.key, field);
        let Some(r) = rune.popups.iter().find(|r| r.key == j.key) else {
            let v = ledger.judge(&target("popup_window"), &Measure::Exact { jewel: json!("open"), rune: json!("closed") });
            out.push(json!({"fixture": fx, "snap": s, "key": j.key, "ok": v.ok, "issues": if v.ok { vec![] } else { vec!["popup open in Jewel, not in Ruwel".to_string()] },
                "allowed": v.allowed_by.into_iter().collect::<Vec<_>>()}));
            continue;
        };
        let v = ledger.judge(&target("popup_rect"), &Measure::Bounds { jewel: j.bounds, rune: r.bounds, tolerance: POPUP_RECT_TOL_PT });
        let issues: Vec<String> = if v.ok { vec![] } else { vec![format!("popup_rect: Rune {:?}, Jewel {:?}", r.bounds, j.bounds)] };
        out.push(json!({"fixture": fx, "snap": s, "key": j.key, "ok": v.ok, "issues": issues, "allowed": v.allowed_by.into_iter().collect::<Vec<_>>()}));
    }
    for r in rune.popups.iter().filter(|r| !jewel.popups.iter().any(|j| j.key == r.key)) {
        let v = ledger.judge(&Target::tree(&r.key, "popup_window"), &Measure::Exact { jewel: json!("closed"), rune: json!("open") });
        out.push(json!({"fixture": fx, "snap": s, "key": r.key, "ok": v.ok, "issues": if v.ok { vec![] } else { vec!["popup open in Ruwel, not in Jewel".to_string()] },
            "allowed": v.allowed_by.into_iter().collect::<Vec<_>>()}));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(window: &str, popups: &[(&str, [f64; 4], Option<&str>)]) -> Frames {
        Frames { window: window.into(), popups: popups.iter().map(|(k, b, f)| Popup { key: (*k).into(), bounds: *b, frame: f.map(str::to_string) }).collect() }
    }

    /// An allowed difference can name a popup's window (`popup_window`) and its rectangle
    /// (`popup_rect`), as a tree entry, for one fixture's known difference.
    #[test]
    fn an_allowed_difference_covers_a_popup_check() {
        let entries = super::super::allowed::parse(&json!({"version": 1, "entries": [
            {"id": "a", "check": "tree", "target": {"component": "tip", "field": "popup_window"}, "allow": {"rune": "closed"}, "reason": "r", "owner": "#1"},
            {"id": "b", "check": "tree", "target": {"component": "menu", "field": "popup_rect"}, "allow": {"rune": [20.0, 46.0, 88.0, 44.0]}, "reason": "r", "owner": "#1"}]}).to_string()).unwrap();
        let mut ledger = Ledger::new(&entries.entries);
        let j = frames("native", &[("tip", [1.0, 2.0, 3.0, 4.0], Some("s.popup.tip.png")), ("menu", [16.0, 46.0, 88.0, 44.0], Some("s.popup.menu.png"))]);
        let r = frames("native", &[("menu", [20.0, 46.0, 88.0, 44.0], Some("s.popup.menu.png"))]);
        let checks = rect_checks("fx", "s", Some(&j), Some(&r), &mut ledger);
        assert!(checks.iter().all(|c| c["ok"] == true), "{checks:?}");
    }

    #[test]
    fn popups_json_parses_as_both_sides_write_it() {
        let v: Value = serde_json::from_str(r#"{"window":"native","popups":[{"key":"menu","bounds":[16,46,88.5,44],"frame":"s.popup.menu.png"}]}"#).unwrap();
        assert_eq!(Frames::parse(&v), Some(frames("native", &[("menu", [16.0, 46.0, 88.5, 44.0], Some("s.popup.menu.png"))])));
        let v: Value = serde_json::from_str(r#"{"window":"in_frame","popups":[{"key":"tip","bounds":[1,2,3,4],"frame":null}]}"#).unwrap();
        assert_eq!(Frames::parse(&v).unwrap().popups[0].frame, None);
    }

    /// A clocked fixture's oracle frame holds its popups cut to the window (`in_frame`), as does a
    /// headless run's: the canvas is then the window, so a popup of Ruwel's past the window's edge
    /// is cut as the oracle's is.
    #[test]
    fn an_in_frame_or_missing_oracle_keeps_the_canvas_to_the_window() {
        let rune = frames("native", &[("tip", [127.0, 54.0, 580.5, 33.5], Some("s.popup.tip.png"))]);
        let in_frame = frames("in_frame", &[("tip", [127.0, 54.5, 580.5, 33.5], None)]);
        assert_eq!(canvas_for((360.0, 240.0), Some(&in_frame), Some(&rune)), [0.0, 0.0, 360.0, 240.0]);
        assert_eq!(canvas_for((360.0, 240.0), None, Some(&rune)), [0.0, 0.0, 360.0, 240.0]);
        let native = frames("native", &[("tip", [127.0, 54.0, 580.5, 33.5], Some("j.popup.tip.png"))]);
        assert_eq!(canvas_for((360.0, 240.0), Some(&native), Some(&rune)), [0.0, 0.0, 708.0, 240.0]);
    }

    /// The canvas holds the window and every popup of both sides, out to whole points.
    #[test]
    fn the_canvas_holds_the_window_and_every_popup() {
        let j = frames("native", &[("a", [200.0, 10.0, 40.5, 20.0], None)]);
        let r = frames("native", &[("a", [-3.5, 100.0, 10.0, 30.25], None)]);
        assert_eq!(canvas((220.0, 120.0), &[Some(&j), Some(&r)]), [-4.0, 0.0, 245.0, 131.0]);
        assert_eq!(canvas((220.0, 120.0), &[None, None]), [0.0, 0.0, 220.0, 120.0]);
    }

    /// Each popup frame is drawn over the main frame at its rectangle, with its alpha, past the
    /// window's edge too.
    #[test]
    fn popup_frames_are_drawn_over_the_main_frame_at_their_rectangles() {
        let dir = std::env::temp_dir().join(format!("ruwel-popup-frames-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A 2x1 popup frame: one opaque red pixel, one clear pixel.
        let f = std::fs::File::create(dir.join("p.png")).unwrap();
        let mut e = png::Encoder::new(f, 2, 1);
        e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&[255, 0, 0, 255, 0, 0, 0, 0]).unwrap();
        let main = Img { w: 2, h: 1, px: vec![[9, 9, 9, 255]; 2] };
        let fr = frames("native", &[("p", [1.0, 0.0, 2.0, 1.0], Some("p.png"))]);
        let c = canvas((2.0, 1.0), &[Some(&fr)]);
        let out = compose(&main, Some(&fr), &dir, c, 1.0);
        assert_eq!((out.w, out.h), (3, 1));
        assert_eq!(out.px, vec![[9, 9, 9, 255], [255, 0, 0, 255], [0, 0, 0, 0]], "red over the window's second pixel; the clear corner past it");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A popup is at the oracle's rectangle within a point, on both sides, and in a native window.
    #[test]
    fn popup_rectangles_are_checked_against_the_oracles() {
        let mut ledger = Ledger::new(&[]);
        let j = frames("native", &[("menu", [16.0, 46.0, 88.0, 44.0], None), ("sub", [100.0, 46.0, 50.0, 40.0], None)]);
        let r = frames("native", &[("menu", [16.5, 46.0, 88.5, 44.0], None), ("tip", [0.0; 4], None)]);
        let checks = rect_checks("fx", "s", Some(&j), Some(&r), &mut ledger);
        let ok: Vec<(&str, bool)> = checks.iter().map(|c| (c["key"].as_str().unwrap(), c["ok"] == true)).collect();
        assert_eq!(ok, [("menu", true), ("sub", false), ("tip", false)]);
        let far = frames("native", &[("menu", [18.0, 46.0, 88.0, 44.0], None), ("sub", [100.0, 46.0, 50.0, 40.0], None)]);
        assert_eq!(rect_checks("fx", "s", Some(&j), Some(&far), &mut ledger)[0]["ok"], false, "2 pt away");
        let in_window = Frames { window: "in_window".into(), ..j.clone() };
        assert_eq!(rect_checks("fx", "s", Some(&j), Some(&in_window), &mut ledger)[0]["ok"], false, "not a native window");
        assert!(rect_checks("fx", "s", None, Some(&r), &mut ledger).is_empty(), "a headless oracle run lists no popup frames");
    }
}
