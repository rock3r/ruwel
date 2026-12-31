//! What Rune's popup patches add for a native popup with a loop in it, such as a blinking caret, and
//! for text that is typed into one (#927). `tools/wayland/run_popup_check.sh` checks the same on a
//! real window.
use rune::render::{Gpu, Instance, OFFSCREEN_FORMAT, Offscreen};
use rune::runtime::popup_surface::{PopupPaint, PopupRenderer, Split, surface_pixels};
use rune::text::ATLAS_SIZE;
use rune::{Color, Cx, Cycle, El, Env, FontSmoothing, Runtime, SmoothingSupport, Transition, el, text};
use std::time::{Duration, Instant};

fn grey(v: f32) -> Color { Color { r: v, g: v, b: v, a: 1.0 } }

/// Whether the popups are open, and the text in the first.
struct State { open: [bool; 2], text: String }

/// A square that fades out again and again, a loop as a caret's blink is.
fn blinker(y: f32) -> El {
    el().size(8.0, 8.0).absolute(4.0, y).fill(grey(0.8))
        .cycle(Cycle { period: 1.0, phase: 0.0, stops: &[(0.0, 1.0), (1.0, 0.2)], still: 1.0, fps: 60.0 }).a11y_hidden()
}

/// A window with a loop before its popups and one after them, and two popups with a loop in each.
fn view(s: &State, _: &mut Cx<State>) -> El {
    let popup = |k: usize| el().absolute(20.0 + 150.0 * k as f32, 40.0).size(140.0, 60.0).fill(grey(0.2))
        .child(text(s.text.clone()).color(grey(0.95)).absolute(8.0, 8.0)).child(blinker(40.0)).native_popup(&format!("popup{k}")).transition(Transition::none());
    el().size(400.0, 200.0).fill(grey(0.1)).child(blinker(4.0))
        .children((0..2).filter(|&k| s.open[k]).map(popup))
        .child(el().size(400.0, 20.0).absolute(0.0, 180.0).child(blinker(4.0)))
}

fn runtime(open: [bool; 2]) -> Runtime<State> {
    let mut rt = Runtime::new(State { open, text: "Dig".into() }, view, (400.0, 200.0), Env::new(true, 1.0));
    // Loops step on the wall clock, which a headless runtime has none of.
    rt.wall_start = Some(Instant::now());
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<State>) { for _ in 0..60 { rt.frame(1.0 / 60.0); } }

/// `stream` as text, which can be compared.
fn shown(stream: &[Instance]) -> Vec<String> { stream.iter().map(|i| format!("{i:?}")).collect() }

fn window_part(rt: &Runtime<State>) -> Vec<String> {
    shown(rt.popup_runs.window_instances(&rt.instances, &mut Vec::new()))
}

/// A loop-only step names the instances it changed by their place in the whole stream, and the window
/// draws the stream without its popups. Rune's damage pass indexes the window's part with the
/// list, so a place that isn't mapped is out of bounds, or another instance.
#[test]
fn a_loop_steps_changes_are_named_by_their_place_in_the_windows_part() {
    for open in [[false, false], [true, false], [false, true], [true, true]] {
        let mut rt = runtime(open);
        // The second round closes a popup while the loops run.
        for round in 0..2 {
            if round == 1 { rt.update(|s, _| s.open[0] = false); settle(&mut rt); }
            let popups = rt.popup_runs.popups().len();
            assert_eq!(popups, if round == 1 { usize::from(open[1]) } else { open.iter().filter(|o| **o).count() });
            let (before, whole) = (window_part(&rt), shown(&rt.instances));
            // The window's clock started 100 ms earlier: this step is 100 ms after the frame.
            rt.wall_start = rt.wall_start.map(|t| t - Duration::from_millis(100));
            let mut looped = rt.loop_step(0.1).expect("only loops run");
            assert!(looped.len() >= 2 + popups, "each square changed: {looped:?} with {popups} popups");
            for (i, (a, b)) in whole.iter().zip(&shown(&rt.instances)).enumerate() {
                assert_eq!(a != b, looped.contains(&(i as u32)), "instance {i} of the whole stream");
            }
            rt.popup_runs.window_loops(&mut looped);
            let after = window_part(&rt);
            assert_eq!(before.len(), after.len());
            looped.sort_unstable();
            let changed: Vec<u32> = (0..after.len()).filter(|&i| before[i] != after[i]).map(|i| i as u32).collect();
            assert_eq!(looped, changed, "open {open:?}, round {round}");
        }
    }
}

/// Popups that touch, one with nothing drawn, and one at the end of the stream.
#[test]
fn every_place_maps_to_the_same_instance() {
    let mut split = Split::default();
    split.popups = [2..4, 4..6, 7..7, 8..10].into_iter()
        .map(|range| PopupPaint { name: String::new(), node: 0, rect: [0.0; 4], range, exiting: false }).collect();
    let map = |at: u32| { let mut list = vec![at]; split.window_loops(&mut list); list };
    assert_eq!((0..10).map(map).collect::<Vec<_>>(), [vec![0], vec![1], vec![], vec![], vec![], vec![], vec![2], vec![3], vec![], vec![]]);
    let mut list = vec![6, 3, 0];
    split.window_loops(&mut list);
    assert_eq!(list, [2, 0], "in the list's own order");
}

/// Draws the first popup on its own surface with `popups`, at its window's scale or `scale`.
fn draw(gpu: &Gpu, rt: &mut Runtime<State>, popups: &mut PopupRenderer, scale: f32) -> Vec<u8> {
    let wants = [("popup0".to_owned(), scale)];
    rt.paint_popups_at(&wants);
    let popup = rt.popup_runs.popups()[0].clone();
    let scaled = rt.popup_runs.scaled("popup0");
    assert_eq!(scaled.is_some(), scale != 1.0);
    let size = surface_pixels(scaled.map_or(popup.rect, |(run, _)| run.rect), scale).1;
    let target = Offscreen::with_format(&gpu.device, size.0, size.1, OFFSCREEN_FORMAT.remove_srgb_suffix());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    match scaled {
        Some(scaled) => popups.draw_scaled(gpu, scaled, &[], &target.view, &mut encoder),
        None => popups.draw(gpu, &rt.text.atlas, &[], &rt.instances, &popup, scale, &target.view, &mut encoder),
    }
    target.copy(&mut encoder);
    popups.submit(&gpu.queue, encoder);
    target.read(&gpu.device)
}

/// Text whose masks the GPU fills has nothing in the atlas's CPU page. A new letter uploads the rows
/// it is copied to from that page, over the letters already there, so they must be filled again. The
/// popup then draws what one that has just opened does.
#[test]
fn letters_typed_into_a_popup_leave_the_ones_before_them() {
    let gpu = Gpu::test_headless().expect("a headless GPU");
    for scale in [1.0, 2.0] {
        let mut rt = runtime([true, false]);
        rt.text.set_font_smoothing(FontSmoothing::Windfoil);
        rt.text.atlas.outlines.set_support(rune::text::outline::Support::Drawn);
        settle(&mut rt);
        let new = || PopupRenderer::new(&gpu.device, OFFSCREEN_FORMAT.remove_srgb_suffix(), true);
        let mut popups = new();
        draw(&gpu, &mut rt, &mut popups, scale);
        if matches!(FontSmoothing::Windfoil.support(), SmoothingSupport::Fallback(_)) {
            eprintln!("skipped: this GPU can't build the outline shader");
            return;
        }
        for (n, typed) in ["Dig ", "Dig p", "Dig px", "Dig pxW", "Dig pxWq", "Dig pxWqh"].into_iter().enumerate() {
            rt.update(|s, _| s.text = typed.into());
            settle(&mut rt);
            // Once, the page is full: every mask is copied again, from its start.
            if n == 3 { popups.atlas.at = [0, ATLAS_SIZE - 1, 1]; }
            let kept = draw(&gpu, &mut rt, &mut popups, scale);
            let fresh = draw(&gpu, &mut rt, &mut new(), scale);
            assert!(fresh.as_chunks::<4>().0.iter().filter(|p| p[0] > 128).count() > 40, "{typed:?} is drawn at {scale}x");
            assert!(kept == fresh, "{typed:?} at {scale}x: {} bytes differ", kept.iter().zip(&fresh).filter(|(a, b)| a != b).count());
        }
        // One fill for each copy, also after the page started over: nothing piles up.
        let atlas = &mut popups.atlas;
        atlas.atlas.take_fills();
        atlas.atlas.rows_uploaded(0, (0, ATLAS_SIZE));
        let again: usize = atlas.atlas.take_fills().iter().map(|(_, fills)| fills.len()).sum();
        assert!(again <= atlas.copies.len(), "{again} fills for {} copies", atlas.copies.len());
        // For a software GPU, Rune fills the masks on the CPU, so the page has them and none is filled again.
        let software = gpu.adapter.get_info().device_type == rune::gpu::DeviceType::Cpu;
        assert_eq!(again == 0, software, "{again} fills");
    }
}
