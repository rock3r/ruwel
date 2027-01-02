//! Writes the Ruwel side of a parity run: a picture and an element tree of each forced scene, and of each step of a scenario
//! with a `snap`. A scenario is played once for all its snaps.
//!
//! Each open popup is a picture of its own (`<snap>.popup.<name>.png`), and `<snap>.popups.json` lists them, as the oracle's
//! on-screen capture does (`bin/parity/popup_frames.rs`).
use crate::fixtures::{self, Spec};
use crate::player::{Hand, play_in, rest, runtime, scene_runtime, settle, settled_scene_runtime, shared_runtime};
use rune::Runtime;
use rune::render::surface_alpha::{straight_alpha, straight_alpha_encoded};
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::runtime::popup_surface::render_offscreen;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A part of a fixture that one thread records.
pub enum Part {
    Scene(&'static str),
    Scenario(PathBuf),
}

/// What shows the popups.
#[derive(Clone, Copy, PartialEq)]
pub enum Host {
    /// Ruwel's patches to Rune.
    Patches,
    /// Rune's own popup host (`ruwel::shared_popup`).
    Rune,
}

thread_local! {
    /// Each thread draws with its own device.
    static GPU: RefCell<Option<Gpu>> = const { RefCell::new(None) };
}

/// Draws the frames of one runtime.
struct Camera { renderer: Option<(Renderer, Offscreen, bool)> }

impl Camera {
    /// Writes the last frame as `<name>.png`, and its popups.
    fn take<S: Spec>(&mut self, rt: &mut Runtime<S>, dir: &Path, name: &str) {
        GPU.with_borrow_mut(|gpu| self.take_with(gpu.get_or_insert_with(Gpu::headless), rt, dir, name));
    }

    fn take_with<S: Spec>(&mut self, gpu: &Gpu, rt: &mut Runtime<S>, dir: &Path, name: &str) {
        let (scale, srgb) = (rt.env.scale, rt.srgb_blend());
        let size = ((rt.viewport.0 * scale).round() as u32, (rt.viewport.1 * scale).round() as u32);
        let format = if srgb { OFFSCREEN_FORMAT.remove_srgb_suffix() } else { OFFSCREEN_FORMAT };
        if self.renderer.as_ref().is_none_or(|(_, t, s)| (t.width, t.height) != size || *s != srgb) {
            let mut renderer = Renderer::new(&gpu.device, format);
            renderer.set_srgb_blend(srgb);
            self.renderer = Some((renderer, Offscreen::with_format(&gpu.device, size.0, size.1, format), srgb));
        }
        let (renderer, target, _) = self.renderer.as_mut().expect("a renderer");
        // The window doesn't draw its popups.
        let mut own = Vec::new();
        let own = rt.core().popup_runs.window_instances(&rt.instances, &mut own).to_vec();
        // The frames between two pictures are not drawn, so this uploads the whole frame, with the settings that Rune's
        // `draw_default_ui` gives its renderer. `prepare_ui` rounds the colours to bytes, as on the screen; `prepare` doesn't.
        let core = rt.core_mut();
        renderer.set_fade_stops(core.fade_stops());
        renderer.set_dither(core.dither());
        renderer.set_element_shaders(core.element_shaders());
        renderer.set_layer_masks(core.layer_masks());
        renderer.set_layer_motion_blurs(core.layer_motion_blurs());
        renderer.set_layer_drop_shadows(core.layer_drop_shadows());
        renderer.set_layer_render_effects(core.layer_render_effects());
        renderer.set_backdrop_filters(core.backdrop_filters());
        renderer.set_effect_backdrops(core.effect_backdrops());
        renderer.set_spatial_nodes(core.spatial_nodes());
        renderer.upload_images(&gpu.device, &gpu.queue, &mut core.images);
        renderer.prepare_ui(&gpu.device, &gpu.queue, &mut core.text.atlas, &own, size);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&mut encoder, &target.view, core.clear_color_for([size.0 as f32, size.1 as f32]));
        target.copy(&mut encoder);
        renderer.submit(&gpu.queue, encoder);
        write_png(&dir.join(format!("{name}.png")), size, &target.read(&gpu.device));

        let paints: Vec<_> = core.popup_paints().iter().filter(|p| !p.exiting).cloned().collect();
        let mut popups: Vec<Value> = paints.iter().map(|p| {
            let (mut px, size) = render_offscreen(gpu, core, renderer, p);
            if srgb { straight_alpha_encoded(&mut px) } else { straight_alpha(&mut px) }
            let frame = format!("{name}.popup.{}.png", p.name);
            write_png(&dir.join(&frame), size, &px);
            json!({ "key": p.name, "bounds": p.rect, "frame": frame })
        }).collect();
        // Rune draws a popup of its own host on the CPU here: `capture_popup` has no other way.
        for (key, id) in ruwel::shared_popup::open(&rt.state) {
            let host = rt.state.ix_mut().popups.host();
            let Some(at) = host.root_relative_rect(id) else { continue };
            let picture = host.capture_popup(id).unwrap_or_else(|e| panic!("{name}: {key}: {e}"));
            let frame = format!("{name}.popup.{key}.png");
            write_png(&dir.join(&frame), (picture.width, picture.height), &picture.rgba);
            popups.push(json!({ "key": key.as_str(), "bounds": [at.x(), at.y(), at.width(), at.height()], "frame": frame }));
        }
        write(&dir.join(format!("{name}.popups.json")), &json!({ "window": "native", "popups": popups }).to_string());
    }
}

fn write(path: &Path, text: &str) { std::fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display())) }

fn write_png(path: &Path, (w, h): (u32, u32), rgba: &[u8]) {
    let file = std::fs::File::create(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.set_compression(png::Compression::Fast);
    png.write_header().and_then(|mut to| to.write_image_data(rgba)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// The element tree of the last frame, as Rune's `--tree` writes it. The popups of Rune's own host are in it where the patches have
/// theirs: each in a root of its own, in the window's points.
fn write_tree<S: Spec>(rt: &mut Runtime<S>, dir: &Path, name: &str) {
    let mut tree = rune::tooling::tree_json_core(rt.core(), rt.clock);
    rune::tooling::sanitize_non_finite(&mut tree);
    let popups = ruwel::shared_popup::open(&rt.state);
    if popups.is_empty() { return write(&dir.join(format!("{name}.tree.json")), &tree.to_string()) }
    let mut tree: Value = serde_json::from_str(&tree.to_string()).expect("the tree");
    for (key, id) in popups {
        let host = rt.state.ix_mut().popups.host();
        let (Some(at), Some(own)) = (host.root_relative_rect(id), host.popup_accessibility_json(id)) else { continue };
        let mut own: Value = serde_json::from_str(&own.to_string()).expect("the popup's tree");
        move_by(&mut own, f64::from(at.x()), f64::from(at.y()));
        let root = json!({ "key": format!("rune.native_popup/{key}"), "role": "group", "bounds": [at.x(), at.y(), at.width(), at.height()], "children": [own] });
        push(&mut tree["accessibility"]["children"], root);
        // The comparison reads only these of an element.
        for e in host.popup_elements(id) {
            let rect = [e.rect[0] + at.x(), e.rect[1] + at.y(), e.rect[2], e.rect[3]];
            push(&mut tree["elements"], json!({ "path": format!("{key}:{}", e.path), "role": e.role, "rect": rect, "key": e.key, "text": e.text }));
        }
    }
    write(&dir.join(format!("{name}.tree.json")), &tree.to_string());
}

fn push(list: &mut Value, item: Value) {
    if list.is_null() { *list = json!([]) }
    list.as_array_mut().expect("a list").push(item);
}

/// Moves a popup's accessibility tree from the popup's points to the window's.
fn move_by(node: &mut Value, x: f64, y: f64) {
    if let Some(b) = node["bounds"].as_array_mut() {
        for (n, by) in [(0, x), (1, y)] { b[n] = json!(b[n].as_f64().expect("a number") + by) }
    }
    for child in node["children"].as_array_mut().into_iter().flatten() { move_by(child, x, y) }
}

/// Lets the popups of Rune's own host come and get to rest. A clocked fixture's clock stands still.
fn rest_popups<S: Spec>(rt: &mut Runtime<S>) {
    if !fixtures::paused_clock::<S>() && !ruwel::shared_popup::open(&rt.state).is_empty() { rest(rt) }
}

/// Records one part of a fixture into `dir`.
pub fn record<S: Spec>(part: &Part, host: Host, dir: &Path) {
    let mut camera = Camera { renderer: None };
    match part {
        Part::Scene(name) => {
            let setup = S::SCENES.iter().find(|(n, _)| n == name).expect("a scene of the fixture").1;
            let mut rt = match host {
                Host::Patches => settled_scene_runtime::<S>(2.0, setup),
                Host::Rune => {
                    let mut rt = shared_runtime::<S>(2.0, |rt| setup(&mut rt.state));
                    if fixtures::paused_clock::<S>() { for _ in 0..3 { rt.frame(0.0); } } else { settle(&mut rt) }
                    rest_popups(&mut rt);
                    rt
                }
            };
            camera.take(&mut rt, dir, name);
            // The tree at the start, as Rune's `--tree` writes it. A list mounts a few rows outside its viewport in the second
            // frame, which the files of allowed differences list, and more as time passes.
            if *name == "normal" {
                let mut start = match host { Host::Patches => scene_runtime::<S>(2.0, setup), Host::Rune => shared_runtime::<S>(2.0, |rt| setup(&mut rt.state)) };
                start.frame(0.0);
                write_tree(&mut start, dir, name);
            }
        }
        Part::Scenario(path) => {
            let rt = match host { Host::Patches => runtime::<S>(), Host::Rune => shared_runtime::<S>(2.0, |_| ()) };
            play_in(rt, &mut Hand::default(), &scenario(path), |step, _, rt| {
                let Some(name) = step["snap"].as_str() else { return };
                rest_popups(rt);
                camera.take(rt, dir, name);
                write_tree(rt, dir, name);
            });
        }
    }
}

fn scenario(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The scenarios of a fixture, in name order. They are recorded at the same time, so each snap needs a name of its own.
fn scenarios_of(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().map(|e| e.expect("a file").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    files
}

/// Records the fixtures into `out/<fixture>`, on all cores. `scenarios` has a folder of scenarios for each fixture.
pub fn record_all(fixtures: &[&fixtures::Fixture], host: Host, scenarios: &Path, out: &Path) {
    let mut parts = Vec::new();
    for f in fixtures {
        let dir = out.join(f.name);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        parts.extend((f.scenes)().into_iter().map(|s| (f.record, Part::Scene(s), dir.clone())));
        parts.extend(scenarios_of(&scenarios.join(f.name)).into_iter().map(|p| (f.record, Part::Scenario(p), dir.clone())));
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()).min(parts.len()) {
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(scope, || {
                while let Some((record, part, dir)) = parts.get(next.fetch_add(1, Ordering::Relaxed)) { record(part, host, dir) }
            }).expect("a thread");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// The pictures of a scenario's snaps, in the format that `bin/parity/popup_frames.rs` reads.
    #[test]
    fn a_scenario_gives_a_picture_of_the_window_and_of_each_popup() { gives_pictures(Host::Patches, "patches") }

    #[test]
    fn a_popup_of_runes_host_gives_the_same_files() { gives_pictures(Host::Rune, "rune") }

    fn gives_pictures(host: Host, folder: &str) {
        let out = std::env::temp_dir().join(format!("ruwel-record-{folder}-{}", std::process::id()));
        let fixture = fixtures::ALL.iter().find(|f| f.name == "popup_submenus").expect("the fixture");
        record_all(&[fixture], host, Path::new(crate::tests::SCENARIOS), &out);
        let dir = out.join("popup_submenus");
        let read = |name: &str| -> Value { serde_json::from_slice(&std::fs::read(dir.join(name)).expect(name)).expect("JSON") };
        let size = |name: &str| {
            let png = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(dir.join(name)).expect(name))).read_info().expect("a PNG");
            (f64::from(png.info().width), f64::from(png.info().height))
        };
        let closed = read("normal.popups.json");
        assert_eq!(closed["popups"], json!([]));
        assert!(read("normal.tree.json")["elements"].as_array().is_some_and(|e| !e.is_empty()));
        // Each level of the menu is a popup, 2 pixels a point.
        let open = read("real_submenus_end_format_hovered.popups.json");
        let popups = open["popups"].as_array().expect("popups");
        assert_eq!(popups.iter().map(|p| p["key"].as_str().unwrap()).collect::<Vec<_>>(), ["tools_menu", "end_export_menu", "end_format_menu"]);
        for p in popups {
            let (w, h) = size(p["frame"].as_str().unwrap());
            let at = |n: usize| p["bounds"][n].as_f64().unwrap();
            assert!((w - 2.0 * at(2)).abs() <= 1.0 && (h - 2.0 * at(3)).abs() <= 1.0, "{p}: {w} x {h}");
        }
        assert_eq!(size("normal.png"), size("real_submenus_end_format_hovered.png"));
        // The tree has each popup in a root of its own, in the window's points. A surface has whole points, so its panel can be half a point larger.
        let tree = read("real_submenus_end_format_hovered.tree.json");
        fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
            if v["key"] == key { return Some(v) }
            v["children"].as_array().into_iter().flatten().find_map(|c| find(c, key))
        }
        for p in popups {
            let key = p["key"].as_str().unwrap();
            let root = find(&tree["accessibility"], &format!("rune.native_popup/{key}")).expect("the popup's root");
            let panel = find(root, key).expect("the popup's panel");
            for n in 0..4 {
                let (is, at) = (panel["bounds"][n].as_f64().unwrap(), p["bounds"][n].as_f64().unwrap());
                assert!((is - at).abs() <= 0.5, "{key}: {} and not {}", panel["bounds"], p["bounds"]);
            }
        }
        std::fs::remove_dir_all(&out).expect("the pictures go");
    }

    /// A list mounts more rows outside its viewport as time passes. The allowed differences are for those of the start.
    #[test]
    fn the_tree_of_the_normal_scene_is_from_the_start() {
        let out = std::env::temp_dir().join(format!("ruwel-record-tree-{}", std::process::id()));
        std::fs::create_dir_all(&out).expect("a folder");
        let fixture = fixtures::ALL.iter().find(|f| f.name == "trees").expect("the fixture");
        (fixture.record)(&Part::Scene("normal"), Host::Patches, &out);
        let tree = std::fs::read_to_string(out.join("normal.tree.json")).expect("the tree");
        assert!(tree.contains("\"tree_icon4\"") && !tree.contains("\"tree_icon5\""));
        std::fs::remove_dir_all(&out).expect("the files go");
    }

    /// Two pictures with one name would overwrite each other, here and in the oracle, and the comparison would miss one of them.
    #[test]
    fn each_picture_of_a_fixture_has_a_name_of_its_own() {
        for f in fixtures::ALL {
            let mut names: HashSet<String> = (f.scenes)().into_iter().map(String::from).collect();
            for path in scenarios_of(&Path::new(crate::tests::SCENARIOS).join(f.name)) {
                for step in scenario(&path)["steps"].as_array().expect("steps") {
                    let Some(name) = step["snap"].as_str() else { continue };
                    assert!(names.insert(name.to_string()), "{}: the snap {name} is there twice", path.display());
                }
            }
        }
    }
}
