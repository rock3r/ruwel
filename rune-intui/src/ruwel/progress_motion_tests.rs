//! The spinners and the indeterminate bar move by themselves (#432): a tiny app shows one, with no
//! poll hook and no clock, and a runtime steps it as a window does, a frame only when Rune asks for
//! one.
use super::*;
use rune::{Cx, El, Env, Runtime, col, el};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Show { Nothing, Spinner, Big, Bar, SpinnerAt(f64), BigAt(f64) }

struct App { show: Show, offscreen: bool, frozen: bool }

const SCALE: f32 = 2.0;

fn view(s: &App, _: &mut Cx<App>) -> El {
    let t = Theme::light();
    let shown = match s.show {
        Show::Nothing => None,
        Show::Spinner => Some(circular_progress_indicator(&t)),
        Show::Big => Some(circular_progress_indicator_big(&t)),
        Show::Bar => Some(indeterminate_horizontal_progress_bar(&t, 240.0, SCALE)),
        Show::SpinnerAt(ms) => Some(circular_progress_indicator_at(&t, ms)),
        Show::BigAt(ms) => Some(circular_progress_indicator_big_at(&t, ms)),
    };
    let mut root = col().w_full().h_full().fill(t.palette.gray(14));
    if let Some(e) = shown {
        let mut holder = el().absolute(8.0, if s.offscreen { 2000.0 } else { 8.0 }).child(e);
        if s.frozen { holder = holder.time_scale(0.0); }
        root = root.child(holder);
    }
    root
}

fn runtime(show: Show) -> Runtime<App> {
    let mut rt = fonts::runtime(App { show, offscreen: false, frozen: false }, view, (320.0, 120.0), Env::new(false, SCALE));
    rt.frame(0.0);
    rt
}

/// What the runtime draws, as numbers that compare exactly.
fn drawing(rt: &Runtime<App>) -> Vec<u32> {
    rt.instances.iter().flat_map(|i| i.rect.iter().chain(&i.radii).chain(&i.fill).chain(&i.border).chain(&i.params).chain(&i.uv).chain(&i.clip)
        .map(|v| v.to_bits()).chain(i.fade)).collect()
}

/// Steps `rt` for `secs` seconds at 60 frames a second as a window with no input does: a frame
/// only while the last frame moved or once the clock reaches the wake it asked for. Returns the
/// frames drawn and how many times the drawing changed. A window that rests draws nothing more,
/// so the time passes without frames. `rt.frame` alone draws on every call and would hide a
/// missing request.
fn run_as_window(rt: &mut Runtime<App>, secs: f64) -> (usize, usize) {
    let (mut frames, mut changes, mut last) = (0, 0, drawing(rt));
    let mut moving = rt.frame(1.0 / 60.0);
    let (start, mut drawn) = (1.0 / 60.0, 1.0 / 60.0);
    for tick in 1..=(secs * 60.0).round() as usize {
        let clock = start + tick as f64 / 60.0;
        if !(moving || rt.wake_deadline().is_some_and(|w| w <= clock)) { continue }
        moving = rt.frame(clock - drawn);
        drawn = clock;
        frames += 1;
        let now = drawing(rt);
        if now != last { changes += 1; last = now; }
    }
    (frames, changes)
}

/// The turns of the segments drawn in the spinner's square, whose top left corner is at (8, 8)
/// points: each turned layer's angle, in drawing order. Frames of the strip outside the square are
/// clipped away.
fn visible_turns(rt: &Runtime<App>) -> Vec<u32> {
    let at = 8.0 * SCALE;
    rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_LAYER && i.rect[0] == at && i.rect[1] == at)
        .map(|i| i.border[1].to_bits()).collect()
}

/// The spinner turns by itself, with no poll and no clock from the app, and each drawn frame is
/// the frame Jewel's spinner shows at that moment (`circular_progress_indicator_at`): one step
/// every 125 ms, eight to a turn.
#[test]
fn the_spinner_turns_by_itself_at_jewels_pace() {
    for (show, at) in [(Show::Spinner, Show::SpinnerAt as fn(f64) -> Show), (Show::Big, Show::BigAt)] {
        let mut rt = runtime(show);
        let first = drawing(&rt);
        let (frames, changes) = run_as_window(&mut rt, 0.25);
        assert_ne!(drawing(&rt), first, "{show:?}: the spinner turns in 250 ms with no poll");
        assert_eq!((frames, changes), (2, 2), "{show:?}: a frame for each new step, every 125 ms, and none between");
        // Frame by frame against the fixed moments, over a turn and a half.
        let mut rt = runtime(show);
        for n in 1..=90 {
            rt.frame(1.0 / 60.0);
            let ms = n as f64 * 1000.0 / 60.0;
            let still = runtime(at(ms));
            assert_eq!(visible_turns(&rt), visible_turns(&still), "{show:?} at {ms:.1} ms");
        }
    }
}

/// The bar's highlight moves by itself, two highlight widths (140 points at 2x) every 800 ms at
/// a constant speed, as Jewel's: its strip starts 140 points left of the bar and moves right.
#[test]
fn the_indeterminate_bar_moves_by_itself_at_jewels_pace() {
    let mut rt = runtime(Show::Bar);
    let first = drawing(&rt);
    let (frames, changes) = run_as_window(&mut rt, 0.25);
    assert_ne!(drawing(&rt), first, "the bar moves in 250 ms with no poll");
    assert_eq!((frames, changes), (15, 15), "a frame and a new drawing each 60th of a second");
    let t = Theme::light();
    let period = 2.0 * t.horizontal_progress_bar.metrics.indeterminate_highlight_width / SCALE;
    assert_eq!(period, 140.0);
    let strip_x = |rt: &Runtime<App>| rt.instances.iter().find(|i| i.rect[2] == (240.0 + period) * SCALE).map(|i| i.rect[0] / SCALE).unwrap();
    let mut rt = runtime(Show::Bar);
    assert_eq!(strip_x(&rt), 8.0 - period);
    for n in 1..=96 {
        rt.frame(1.0 / 60.0);
        let ms = n as f64 * 1000.0 / 60.0;
        let want = 8.0 - period + period * ((ms % 800.0) / 800.0) as f32;
        // At the end of a cycle, a strip one period further on draws the same colours.
        let off = (strip_x(&rt) - want).rem_euclid(period);
        assert!(off.min(period - off) < 0.01, "at {ms:.1} ms the strip is at {}, not {want}", strip_x(&rt));
    }
}

/// The same frames give the same drawing: the loops run on the runtime's clock, which is virtual
/// headless, never on the wall clock.
#[test]
fn the_same_frames_draw_the_same_pixels() {
    for show in [Show::Spinner, Show::Big, Show::Bar] {
        let (mut a, mut b) = (runtime(show), runtime(show));
        for n in 0..120 {
            let dt = if n % 7 == 3 { 0.05 } else { 1.0 / 60.0 };
            a.frame(dt);
            std::thread::sleep(std::time::Duration::from_millis(u64::from(n % 3 == 0)));
            b.frame(dt);
            assert_eq!(drawing(&a), drawing(&b), "{show:?}: frame {n}");
        }
    }
}

/// With nothing that moves on screen, the window asks for no frame. Once a spinner or bar goes,
/// its fade out ends and the window rests.
#[test]
fn nothing_moving_asks_for_no_frame() {
    assert_eq!(run_as_window(&mut runtime(Show::Nothing), 1.0).0, 0);
    for show in [Show::Spinner, Show::Big, Show::Bar] {
        let mut rt = runtime(show);
        run_as_window(&mut rt, 0.2);
        rt.update(|s, _| s.show = Show::Nothing);
        let (fading, _) = run_as_window(&mut rt, 0.5);
        assert!(fading <= 30, "{show:?}: {fading} frames to fade out");
        assert_eq!(run_as_window(&mut rt, 1.0), (0, 0), "{show:?}: no frame once it is gone");
    }
}

/// Off screen, in a hidden window, frozen with `El::time_scale(0.0)`, or under Reduce Motion, a
/// spinner or bar asks for no frame and its drawing stays still. A frozen one stays at its first
/// frame, the frame tests and goldens can rely on.
#[test]
fn hidden_frozen_or_off_screen_they_ask_for_no_frame() {
    let with = |show, offscreen, frozen| {
        let mut rt = fonts::runtime(App { show, offscreen, frozen }, view, (320.0, 120.0), Env::new(false, SCALE));
        rt.frame(0.0);
        rt
    };
    for show in [Show::Spinner, Show::Big, Show::Bar] {
        assert_eq!(run_as_window(&mut with(show, true, false), 1.0), (0, 0), "{show:?}: off screen");

        let mut rt = runtime(show);
        run_as_window(&mut rt, 0.1);
        rt.set_live_visible(false);
        rt.frame(1.0 / 60.0);
        assert_eq!(run_as_window(&mut rt, 1.0).0, 0, "{show:?}: in a hidden window");
        rt.set_live_visible(true);
        rt.frame(1.0 / 60.0);
        assert!(run_as_window(&mut rt, 0.5).1 > 0, "{show:?}: it moves again once the window shows");

        let mut rt = with(show, false, true);
        let first = drawing(&rt);
        assert_eq!(run_as_window(&mut rt, 1.0), (0, 0), "{show:?}: frozen");
        for _ in 0..30 { rt.frame(1.0 / 60.0); }
        assert_eq!(drawing(&rt), first, "{show:?}: frozen, it stays where it was");

        let mut rt = runtime(show);
        rt.set_system_reduced_motion(true);
        rt.frame(1.0 / 60.0);
        assert_eq!(run_as_window(&mut rt, 1.0), (0, 0), "{show:?}: under Reduce Motion");
    }
    // Frozen from its first moment, the spinner draws what the fixed moment 0 draws.
    assert_eq!(visible_turns(&with(Show::Spinner, false, true)), visible_turns(&runtime(Show::SpinnerAt(0.0))));
}
