//! Measures the native popup host prototype (`rune-popup-macos.patch`, with
//! `rune-popup-probe.patch` for the measuring; macOS only).
//!
//! `cargo run --bin popup_host_probe` opens a 720x360 pt window with an anchor near its bottom
//! edge and drives it from a second thread, printing what it measures to stdout:
//!
//! 1. Placement before the first frame: five opens of a 220x300 pt popup 2 pt below the anchor,
//!    reaching past the window's bottom edge. For each, the panel's frame when it was ordered in
//!    and when its first frame was presented, against the rect the anchor asks for, and every
//!    later present's frame.
//! 2. Following owner moves: 31 programmatic moves (`AppHandle::set_position`), 16.7 ms apart,
//!    with both windows' frames sampled after each, from AppKit and from the window server.
//! 3. The cost of a panel: memory (`phys_footprint`, resident size) and time to make the panel,
//!    its surface and first present, for 1, 2 and 3 panels opened at once.
//! 4. Owner window recreation: the app releases its window when hidden
//!    (`App::release_gpu_when_closed`), so a hide and a show make a new native window. What
//!    the panel does across that.
//! 5. A real title-bar drag needs a person: with `--drag`, the probe asks for one and records
//!    the panel's lag during `windowDidMove` and from the window server for 10 s.
//!
//! 6. `--menu 10|20|mixed`: the time to a menu popup's first frame.
//! 7. `--input`: input on a popup placed with `popup_api::place` (hover, a click, the wheel, keys
//!    under a grab) and each way it is dismissed. The probe posts mouse and key events to its own
//!    event queue (`NSApp postEvent:atStart:`), deactivates itself and closes its own window.
//!
//! On macOS it never moves the cursor or sends input to another app. On Linux it measures the
//! X11 and Wayland hosts on a private server, with synthetic input (see `linux` below). On Windows,
//! `popup_host_probe/windows.rs` measures the Windows host. Elsewhere it says so and exits.

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn main() { println!("popup_host_probe: the native popup hosts are measured on macOS, Linux and Windows only"); }

#[cfg(target_os = "linux")]
fn main() { linux::main(); }

#[cfg(target_os = "windows")]
#[path = "popup_host_probe/windows.rs"]
mod windows;
#[cfg(target_os = "windows")]
fn main() { windows::main(); }

#[cfg(target_os = "macos")]
fn main() { mac::main(); }

#[cfg(target_os = "macos")]
mod mac {
    use rune::native_popup_probe::{self as probe, Event, Frame, Snapshot};
    use rune::runtime::popup_api;
    use rune::{App as RuneApp, AppHandle, AppSpec, Color, Cx, El, el, text};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    const WINDOW: (f32, f32) = (720.0, 360.0);
    /// The anchor button: near the window's bottom edge.
    const ANCHOR: [f32; 4] = [20.0, 300.0, 120.0, 28.0];
    const POPUP: (f32, f32) = (220.0, 300.0);
    const GAP: f32 = 2.0;
    /// Popups after the first sit this far to the right of the one before.
    const STEP: f32 = 230.0;

    #[derive(Default)]
    struct State {
        popups: usize,
        /// The popups' content: `None` for the default rows, else a menu (`--menu`).
        menu: Option<Menu>,
        /// `--input`: the anchor opens a popup through `popup_api::place`.
        input: Option<Input>,
    }

    /// What the `--input` phase counts.
    #[derive(Default, Clone, Debug)]
    struct Input {
        /// The next opening grabs (`PopupInput::Grab`).
        grab: bool,
        open: bool,
        token: Option<popup_api::InputToken>,
        anchor_presses: usize,
        /// Presses that reached the window's background.
        window_presses: usize,
        item_presses: usize,
        item_hovered: bool,
        hover_changes: usize,
        wheel: f32,
        /// Keys the popup's focused item saw, and keys the window saw.
        item_keys: Vec<String>,
        window_keys: Vec<String>,
        dismissed: Vec<popup_api::DismissReason>,
        placed: usize,
    }

    /// A typical menu (`--menu 10|20|mixed`): text items 24 pt tall in a 260 pt popup.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Menu { Items10, Items20, Mixed }

    /// Longer labels, as an IDE's context menu has them.
    const MIXED: [&str; 14] = ["Cut", "Copy", "Copy Path/Reference…", "Paste", "Paste from History…", "Find Usages",
        "Go to Declaration or Usages", "Refactor ▸ Rename…", "Reformat Code", "Optimize Imports", "Run 'popup_host_probe'",
        "Debug 'popup_host_probe'", "Open In ▸ Terminal", "Compare with Clipboard"];

    impl Menu {
        fn labels(self) -> Vec<String> {
            match self {
                Menu::Items10 => (1..=10).map(|k| format!("Item {k}")).collect(),
                Menu::Items20 => (1..=20).map(|k| format!("Item {k}")).collect(),
                Menu::Mixed => MIXED.iter().map(|l| l.to_string()).collect(),
            }
        }
        fn size(self) -> (f32, f32) { (260.0, 16.0 + 24.0 * self.labels().len() as f32) }
    }

    fn grey(v: f32) -> Color { Color { r: v, g: v, b: v, a: 1.0 } }

    /// Popup `i`'s rect in window points.
    fn popup_rect(i: usize) -> [f32; 4] {
        [ANCHOR[0] + i as f32 * STEP, ANCHOR[1] + ANCHOR[3] + GAP, POPUP.0, POPUP.1]
    }

    fn menu_popup(menu: Menu) -> El {
        let (w, h) = menu.size();
        let rows = menu.labels().into_iter().map(move |l| el().size(w - 16.0, 24.0).padding(4.0).child(text(l).color(grey(0.9))));
        el().absolute(ANCHOR[0], ANCHOR[1] + ANCHOR[3] + GAP).size(w, h).fill(grey(0.17)).radius(6.0).border(1.0, grey(0.4))
            .child(rune::col().absolute(8.0, 8.0).children(rows))
            .native_popup("menu")
    }

    fn popup(i: usize) -> El {
        let r = popup_rect(i);
        let rows = (0..8).map(move |k| el().size(POPUP.0 - 16.0, 28.0).fill(grey(if k % 2 == 0 { 0.30 } else { 0.26 }))
            .child(text(format!("Popup {i} item {k}")).color(grey(0.9))));
        el().absolute(r[0], r[1]).size(r[2], r[3]).fill(grey(0.17)).radius(6.0).border(1.0, grey(0.4))
            .child(rune::col().absolute(8.0, 8.0).gap(4.0).children(rows))
            .native_popup(&format!("p{i}"))
    }

    fn inp(s: &mut State) -> &mut Input { s.input.get_or_insert_with(Input::default) }

    fn on_popup(s: &mut State, _: &str, event: popup_api::PopupEvent, _: &mut rune::Tx) {
        let i = inp(s);
        match event {
            popup_api::PopupEvent::Dismissed(reason) => {
                // Printed here too: a close ends the app before the driver can read the state.
                println!("  (on_event: Dismissed({reason:?}))");
                i.dismissed.push(reason);
                i.open = false;
            }
            popup_api::PopupEvent::Placed(_) => i.placed += 1,
            popup_api::PopupEvent::InWindow => {}
        }
    }

    /// The popup's item: 8 pt in from the popup's top-left, 200x28 pt.
    const ITEM: [f32; 4] = [8.0, 8.0, 200.0, 28.0];

    /// `--input`: the window's background and the anchor take presses; a press on the anchor
    /// opens a popup below it, placed by `popup_api::place`, with one item that counts presses,
    /// hover and keys, and a root that counts the wheel.
    fn input_view(s: &State, cx: &mut Cx<State>) -> El {
        let i = s.input.clone().unwrap_or_default();
        let mut root = el().size(WINDOW.0, WINDOW.1).fill(grey(0.12))
            .on_press(|s: &mut State| inp(s).window_presses += 1)
            .on_key(|s: &mut State, k: &rune::KeyEvent, _| { inp(s).window_keys.push(format!("{:?}", k.key)); false })
            .child(el().absolute(ANCHOR[0], ANCHOR[1]).size(ANCHOR[2], ANCHOR[3]).fill(grey(0.35)).radius(4.0).key("anchor")
                .child(text("Anchor").color(grey(0.95)))
                .on_press(|s: &mut State, tx: &mut rune::Tx| {
                    let i = inp(s);
                    i.anchor_presses += 1;
                    i.token = popup_api::input_token();
                    i.open = true;
                    if i.grab { tx.focus("item", false); }
                }));
        if i.open {
            let input = match (i.grab, i.token) {
                (true, Some(t)) => popup_api::PopupInput::Grab(t),
                _ => popup_api::PopupInput::None,
            };
            let request = popup_api::PopupRequest::new(popup_api::Anchor::Key("anchor".into()), popup_api::PopupPosition::below(GAP),
                [POPUP.0, POPUP.1]).input(input);
            if let Some(p) = popup_api::place(cx, "input", &request, Some(on_popup)) {
                root = root.child(el().absolute(p.rect[0], p.rect[1]).size(p.rect[2], p.rect[3]).fill(grey(0.17)).radius(6.0)
                    .on_wheel(|s: &mut State, w: rune::WheelEvent, _| { inp(s).wheel += w.dy; true })
                    .child(el().absolute(ITEM[0], ITEM[1]).size(ITEM[2], ITEM[3]).key("item").focusable(true)
                        .fill(grey(if i.item_hovered { 0.40 } else { 0.30 }))
                        .child(text("Item").color(grey(0.9)))
                        .on_press(|s: &mut State| inp(s).item_presses += 1)
                        .on_hover_change(|s: &mut State, h, _| { let i = inp(s); i.item_hovered = h; i.hover_changes += 1; })
                        .on_key(|s: &mut State, k: &rune::KeyEvent, _| { inp(s).item_keys.push(format!("{:?}", k.key)); true }))
                    .native_popup("input"));
            }
        }
        root
    }

    fn view(s: &State, cx: &mut Cx<State>) -> El {
        if s.input.is_some() { return input_view(s, cx); }
        el().size(WINDOW.0, WINDOW.1).fill(grey(0.12))
            .child(el().absolute(ANCHOR[0], ANCHOR[1]).size(ANCHOR[2], ANCHOR[3]).fill(grey(0.35)).radius(4.0)
                .child(text("Anchor").color(grey(0.95))))
            .children((0..s.popups).filter(|_| s.menu.is_none()).map(popup))
            .children(s.menu.filter(|_| s.popups > 0).map(menu_popup))
    }

    static READY: AtomicBool = AtomicBool::new(false);
    /// `--input`: run only the input and dismissal phase (7).
    static ONLY_INPUT: AtomicBool = AtomicBool::new(false);

    pub fn main() {
        let drag = std::env::args().any(|a| a == "--drag");
        let argv: Vec<String> = std::env::args().collect();
        let menu = argv.iter().position(|a| a == "--menu").and_then(|i| argv.get(i + 1)).map(|m| match m.as_str() {
            "10" => Menu::Items10, "20" => Menu::Items20, "mixed" => Menu::Mixed,
            other => panic!("--menu takes 10, 20 or mixed, not {other}"),
        });
        let only_cost = argv.iter().any(|a| a == "--cost");
        let rounds: usize = argv.iter().position(|a| a == "--rounds").and_then(|i| argv.get(i + 1)).and_then(|n| n.parse().ok()).unwrap_or(5);
        let only_placement = argv.iter().any(|a| a == "--placement");
        if argv.iter().any(|a| a == "--input") { ONLY_INPUT.store(true, Ordering::Release); }
        probe::enable(true);
        let spec = AppSpec::new("Popup host probe", WINDOW, State::default, view);
        let app = RuneApp::new(spec)
            .release_gpu_when_closed()
            .on_ready(|_| READY.store(true, Ordering::Release))
            .args(Vec::<String>::new());
        let handle = app.handle();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drive(&handle, drag, menu, only_cost, rounds, only_placement)));
            if result.is_err() { println!("probe: the driver panicked"); }
            handle.quit();
        });
        app.run();
    }

    /// Runs `f` on the UI thread and waits for what it returns.
    fn on_main<T: Send + 'static>(h: &AppHandle<State>, f: impl FnOnce(&mut State) -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        h.update_if(move |s, _| { let _ = tx.send(f(s)); false });
        rx.recv_timeout(Duration::from_secs(5)).ok()
    }

    fn set_popups(h: &AppHandle<State>, n: usize) { h.update(move |s, _| s.popups = n); }

    fn snapshot(h: &AppHandle<State>) -> Option<Snapshot> { on_main(h, |_| probe::snapshot().into_iter().next()).flatten() }

    fn ms(d: f64) -> String { format!("{d:.2}") }
    fn f(r: &Frame) -> String { format!("[{:.1}, {:.1}, {:.1}, {:.1}]", r[0], r[1], r[2], r[3]) }
    fn diff(a: &Frame, b: &Frame) -> [f64; 4] { [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]] }
    fn off(d: [f64; 4]) -> bool { d.iter().any(|v| v.abs() > 0.01) }

    /// Where popup `i` must be on screen, from the anchor and the owner's content origin.
    fn from_anchor(s: &Snapshot, i: usize) -> Frame {
        let r = popup_rect(i);
        [s.owner_content[0] + f64::from(r[0]), s.owner_content[1] + f64::from(r[1]), f64::from(r[2]), f64::from(r[3])]
    }

    fn sleep_ms(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }

    /// Polls the snapshot every 10 ms until `done` holds or `timeout_ms` passes: the snapshot
    /// then and how long it took. The machine may be loaded, so phases wait for what they need
    /// rather than for a fixed time.
    fn wait_for(h: &AppHandle<State>, timeout_ms: u64, done: impl Fn(&Option<Snapshot>) -> bool) -> (Option<Snapshot>, f64, bool) {
        let t0 = Instant::now();
        loop {
            let s = snapshot(h);
            let ok = done(&s);
            if ok || t0.elapsed() > Duration::from_millis(timeout_ms) { return (s, t0.elapsed().as_secs_f64() * 1000.0, ok); }
            sleep_ms(10);
        }
    }

    /// `n` panels, each on screen and presented at least once.
    fn shown(n: usize) -> impl Fn(&Option<Snapshot>) -> bool {
        move |s| s.as_ref().is_some_and(|s| s.panels.len() == n && s.panels.iter().all(|p| p.visible && p.presents > 0))
    }

    /// No panel left.
    fn none(s: &Option<Snapshot>) -> bool { s.as_ref().is_none_or(|s| s.panels.is_empty()) }

    fn drive(h: &AppHandle<State>, drag: bool, menu: Option<Menu>, only_cost: bool, rounds: usize, only_placement: bool) {
        let start = Instant::now();
        while !READY.load(Ordering::Acquire) {
            if start.elapsed() > Duration::from_secs(20) { println!("probe: the window never became ready"); return; }
            sleep_ms(20);
        }
        sleep_ms(500);
        println!("# popup_host_probe");
        println!("window {}x{} pt, anchor {:?}, popup {}x{} pt {} pt below the anchor, past the window's bottom edge by {} pt",
            WINDOW.0, WINDOW.1, ANCHOR, POPUP.0, POPUP.1, GAP, popup_rect(0)[1] + POPUP.1 - WINDOW.1);
        probe::take_events();
        if let Some(menu) = menu { menu_opens(h, menu); println!("\n# done"); return; }
        if only_cost { cost(h); println!("\n# done"); return; }
        if ONLY_INPUT.load(Ordering::Acquire) { input(h); println!("\n# done"); return; }
        placement(h, rounds);
        if only_placement { println!("\n# done"); return; }
        moves(h);
        cost(h);
        recreation(h);
        human_drag(h, drag);
        println!("\n# done");
    }

    // 1 ---------------------------------------------------------------------------------------

    fn placement(h: &AppHandle<State>, rounds: usize) {
        println!("\n## 1. placement before the first frame ({rounds} opens)");
        let mut wrong = 0;
        let mut summary = Vec::new();
        let mut closes = Vec::new();
        for round in 0..rounds {
            let asked = probe::now_ms();
            set_popups(h, 1);
            let (_, waited, ok) = wait_for(h, 5000, shown(1));
            if !ok { println!("round {round}: the panel did not come on screen within 5 s"); }
            // The popup's entrance motion runs for about 0.7 s: frames keep presenting meanwhile.
            sleep_ms(300);
            let snap = snapshot(h);
            let events = probe::take_events();
            let (mut presents, mut misplaced, mut glass, mut glass_none) = (0, 0, 0, 0);
            let Some(snap) = snap else { println!("round {round}: no snapshot"); continue };
            let anchor = from_anchor(&snap, 0);
            for e in &events {
                match e {
                    Event::Created { name, start_ms, surface_ms, first_present_ms, gpu_done_ms, ordered_in_ms, frame_at_order_in,
                        expected, frame_at_first_present, visible_after_order_in, presumed, size_px, scale } => {
                        let d_order = diff(frame_at_order_in, &anchor);
                        let d_first = diff(frame_at_first_present, &anchor);
                        wrong += usize::from(off(d_order)) + usize::from(off(d_first));
                        summary.push((round, start_ms - asked, ordered_in_ms - asked));
                        println!("round {round} {name}: asked {} ms, panel made +{} ms, surface +{}, first present +{}, gpu done +{}, ordered in +{} (from the ask)",
                            ms(asked), ms(start_ms - asked), ms(surface_ms - asked), ms(first_present_ms - asked), ms(gpu_done_ms - asked), ms(ordered_in_ms - asked));
                        println!("  from anchor        {}", f(&anchor));
                        println!("  host expected      {}  (diff {:?})", f(expected), diff(expected, &anchor));
                        println!("  frame at order-in  {}  (diff {:?})", f(frame_at_order_in), d_order);
                        println!("  frame at 1st pres. {}  (diff {:?})", f(frame_at_first_present), d_first);
                        println!("  visible right after order-in: {visible_after_order_in}; hidden drawable needed PresumeShown: {presumed}; {}x{} px at {scale}x",
                            size_px.0, size_px.1);
                    }
                    Event::Present { name, seq, ms: at, frame, visible, .. } => {
                        let d = diff(frame, &anchor);
                        presents += 1;
                        if off(d) || !visible {
                            misplaced += 1;
                            println!("  present {name} #{seq} +{} ms visible={visible} frame {} diff {:?}", ms(at - asked), f(frame), d);
                        }
                    }
                    Event::OnGlass { ms: at, seq, name } => {
                        glass += 1;
                        if at.is_none() { glass_none += 1; }
                        if *seq == 1 { println!("  {name} first drawable on glass: {}", at.map_or("not reported (presentedTime 0)".into(), |t| format!("+{} ms after the ask", ms(t - asked)))); }
                    }
                    other => println!("  {other:?}"),
                }
            }
            wrong += misplaced;
            println!("  panel on screen {} ms after the ask; {presents} later presents, {misplaced} of them at a wrong place or hidden; {glass} on-glass reports, {glass_none} with presentedTime 0",
                ms(waited));
            if let Some(p) = snap.panels.first() {
                println!("  now: panel {} visible={} parent={} (owner {}) diff {:?}", f(&p.frame), p.visible, p.parent, snap.owner, diff(&p.frame, &anchor));
            }
            let closing = probe::now_ms();
            set_popups(h, 0);
            let (_, waited, ok) = wait_for(h, 5000, none);
            let after = probe::take_events();
            let closed = after.iter().find_map(|e| match e { Event::Closed { ms, .. } => Some(*ms), _ => None });
            let late = after.iter().filter(|e| matches!(e, Event::Present { .. })).count();
            println!("  close: panel gone {} ms after the ask (ok={ok}), closed at +{}, {late} presents in between",
                ms(waited), closed.map_or("?".into(), |c| ms(c - closing)));
            if let Some(s) = snapshot(h) {
                println!("  the app now has {} NSWindows (owner occluded: {})", s.app_windows, s.owner_occluded);
            }
            closes.push(closed.map_or(f64::NAN, |c| c - closing));
        }
        println!("frames at a wrong place (order-in, first present, later presents): {wrong}");
        println!("per round, ask -> panel start / ask -> ordered in (ms): {}", summary.iter()
            .map(|(r, a, b)| format!("{r}: {a:.1} / {b:.1}")).collect::<Vec<_>>().join(", "));
        println!("per round, close ask -> panel closed (ms): {}", closes.iter().map(|c| format!("{c:.1}")).collect::<Vec<_>>().join(", "));
    }

    // 6 ---------------------------------------------------------------------------------------

    /// `--menu`: the time to the first frame of a menu popup's panel, opened three times: the
    /// first open draws glyphs nobody has drawn yet, the later ones glyphs the window's text
    /// system has (and, sharing the atlas, the panel's renderer can upload at once).
    fn menu_opens(h: &AppHandle<State>, menu: Menu) {
        let n = menu.labels().len();
        let (w, ht) = menu.size();
        println!("\n## 6. menu popup, {menu:?}: {n} text items, {w}x{ht} pt (run alone, in a fresh process, so the first open is cold)");
        h.update(move |s, _| s.menu = Some(menu));
        for open in 0..3 {
            sleep_ms(400);
            probe::take_events();
            let asked = probe::now_ms();
            set_popups(h, 1);
            let (_, waited, ok) = wait_for(h, 5000, shown(1));
            let events = probe::take_events();
            for e in &events {
                if let Event::Created { start_ms, surface_ms, first_present_ms, gpu_done_ms, ordered_in_ms, size_px, .. } = e {
                    println!("open {open} ({}): ask -> panel start {} ms (the window's frame: view, layout, shaping, glyphs); panel+surface+renderer {} ms; -> first present {} ms; -> GPU done {} ms; -> ordered in {} ms; ask -> on screen {} ms; {}x{} px",
                        if open == 0 { "cold" } else { "again" }, ms(start_ms - asked), ms(surface_ms - start_ms), ms(first_present_ms - start_ms),
                        ms(gpu_done_ms - start_ms), ms(ordered_in_ms - start_ms), ms(ordered_in_ms - asked), size_px.0, size_px.1);
                }
            }
            if !ok {
                println!("open {open}: the panel did not come on screen ({} ms); snapshot {:?}", ms(waited), snapshot(h));
                for e in events.iter().filter(|e| !matches!(e, Event::Present { .. } | Event::OnGlass { .. })) { println!("  {e:?}"); }
            }
            sleep_ms(900);
            set_popups(h, 0);
            wait_for(h, 5000, none);
        }
    }

    // 7 ---------------------------------------------------------------------------------------

    fn state(h: &AppHandle<State>) -> Input { on_main(h, |s| s.input.clone().unwrap_or_default()).unwrap_or_default() }

    /// Posts to this app's own event queue, on the main thread (`native_popup_probe::post`).
    fn post(h: &AppHandle<State>, f: impl FnOnce() -> bool + Send + 'static) -> bool { on_main(h, move |_| f()).unwrap_or(false) }

    fn click(h: &AppHandle<State>, window: i64, at: [f64; 2]) {
        post(h, move || probe::post::mouse(window, probe::post::MOVED, at));
        post(h, move || probe::post::mouse(window, probe::post::LEFT_DOWN, at));
        sleep_ms(30);
        post(h, move || probe::post::mouse(window, probe::post::LEFT_UP, at));
    }

    fn key(h: &AppHandle<State>, window: i64, code: u16, chars: &'static str) {
        post(h, move || probe::post::key(window, probe::post::KEY_DOWN, code, chars));
        sleep_ms(30);
        post(h, move || probe::post::key(window, probe::post::KEY_UP, code, chars));
    }

    /// Opens the popup with a posted press on the anchor; the snapshot once it is on screen.
    fn open_by_press(h: &AppHandle<State>, grab: bool) -> Option<Snapshot> {
        h.update(move |s, _| { let i = inp(s); i.grab = grab; i.dismissed.clear(); });
        sleep_ms(100);
        // The owner: the key window (this app's only window), as no panel is up yet.
        let owner = on_main(h, |_| probe::post::focus().1).unwrap_or(0);
        let content = on_main(h, move |_| probe::post::content(owner)).flatten().map_or([0.0; 2], |c| [c[0], c[1]]);
        let anchor = [content[0] + f64::from(ANCHOR[0] + ANCHOR[2] / 2.0), content[1] + f64::from(ANCHOR[1] + ANCHOR[3] / 2.0)];
        click(h, owner, anchor);
        let (s, _, ok) = wait_for(h, 5000, shown(1));
        if !ok { println!("  the popup did not open: {:?}", state(h)); }
        sleep_ms(300);
        s
    }

    /// Waits for the popup to close, then 300 ms more for a second report.
    fn closed(h: &AppHandle<State>) -> (bool, Input) {
        let (_, _, ok) = wait_for(h, 3000, none);
        sleep_ms(300);
        (ok, state(h))
    }

    fn row(what: &str, pass: bool, seen: String) { println!("| {what} | {} | {seen} |", if pass { "pass" } else { "FAIL" }); }

    /// `--input`: input on the popup and each dismissal, with events posted to this app's own
    /// queue (`NSApp postEvent:atStart:`). The cursor never moves; no other app gets an event.
    fn input(h: &AppHandle<State>) {
        use popup_api::DismissReason as R;
        println!("\n## 7. input and dismissal, with events posted to this app only");
        h.update(|s, _| s.input = Some(Input::default()));
        sleep_ms(500);
        println!("focus at the start (app active, key window): {:?}", on_main(h, |_| probe::post::focus()));
        println!("| What | Result | Seen |\n| --- | --- | --- |");
        // Pointer input on the popup, without a grab.
        let Some(s) = open_by_press(h, false) else { println!("no snapshot"); return };
        let i = state(h);
        row("open: a posted press on the anchor runs its handler once; the popup opens; Placed reported", i.anchor_presses == 1 && i.placed >= 1,
            format!("anchor presses {}, Placed {}, panels {}", i.anchor_presses, i.placed, s.panels.len()));
        let p = s.panels[0].clone();
        let item = [p.frame[0] + f64::from(ITEM[0] + 20.0), p.frame[1] + f64::from(ITEM[1] + ITEM[3] / 2.0)];
        let below_item = [p.frame[0] + 100.0, p.frame[1] + 150.0];
        post(h, move || probe::post::mouse(p.window_number, probe::post::MOVED, item));
        sleep_ms(200);
        let hovered = state(h).item_hovered;
        post(h, move || probe::post::mouse(p.window_number, probe::post::MOVED, below_item));
        sleep_ms(200);
        let i = state(h);
        row("hover: a move onto the item, then off it inside the popup", hovered && !i.item_hovered && i.hover_changes == 2,
            format!("hovered after the first move {hovered}, after the second {}, hover changes {}", i.item_hovered, i.hover_changes));
        let before = state(h);
        click(h, p.window_number, item);
        sleep_ms(300);
        let i = state(h);
        row("click on the item: its handler runs once; the window under the popup gets nothing", i.item_presses == 1 && i.window_presses == before.window_presses && i.anchor_presses == before.anchor_presses,
            format!("item presses {}, window presses {} (before {}), popup still open {}", i.item_presses, i.window_presses, before.window_presses, i.open));
        post(h, move || probe::post::scroll(item, -30));
        sleep_ms(300);
        let i = state(h);
        row("wheel over the popup: its on_wheel runs", i.wheel != 0.0, format!("wheel sum {} pt", i.wheel));
        // Outside press in the parent, without a grab: it reaches the window.
        let empty = [s.owner_content[0] + 600.0, s.owner_content[1] + 100.0];
        let before = state(h);
        click(h, s.owner, empty);
        let (ok, i) = closed(h);
        row("press in the parent, no grab: dismissed once with OutsideClick; the press reaches the window", ok && i.dismissed == [R::OutsideClick] && i.window_presses == before.window_presses + 1,
            format!("dismissed {:?}, window presses {} -> {}", i.dismissed, before.window_presses, i.window_presses));
        // With a grab: keys reach the popup's focused item; the outside press does not reach the window.
        let Some(_) = open_by_press(h, true) else { return };
        let i0 = state(h);
        key(h, s.owner, 125, "\u{F701}");
        sleep_ms(300);
        let i = state(h);
        row("Grab: a key goes to the popup's focused item, not the window", i.item_keys.len() > i0.item_keys.len() && i.window_keys.len() == i0.window_keys.len(),
            format!("token {:?}; item keys {:?}; window keys {:?}", i.token.map(|t| t.serial), i.item_keys, i.window_keys));
        let before = state(h);
        click(h, s.owner, empty);
        let (ok, i) = closed(h);
        row("press in the parent, Grab: dismissed once with OutsideClick; the press does not reach the window", ok && i.dismissed == [R::OutsideClick] && i.window_presses == before.window_presses,
            format!("dismissed {:?}, window presses {} -> {}", i.dismissed, before.window_presses, i.window_presses));
        // Escape.
        let Some(_) = open_by_press(h, false) else { return };
        let before = state(h);
        key(h, s.owner, 53, "\u{1b}");
        let (ok, i) = closed(h);
        row("Escape: dismissed once with Escape; the window's key handler does not see it", ok && i.dismissed == [R::Escape] && i.window_keys.len() == before.window_keys.len(),
            format!("dismissed {:?}, window keys {:?}", i.dismissed, i.window_keys));
        // The parent moves (macOS moves child windows with it: the popup stays open and follows).
        let Some(s1) = open_by_press(h, false) else { return };
        let scale = f64::from(s1.owner_scale);
        let o = s1.owner_frame;
        h.set_position((((o[0] + 40.0) * scale).round() as i32, ((o[1] + 20.0) * scale).round() as i32));
        sleep_ms(500);
        let s2 = snapshot(h);
        let i = state(h);
        let follows = s2.as_ref().and_then(|s2| s2.panels.first().map(|p2| (p2.frame[0] - s1.panels[0].frame[0], p2.frame[1] - s1.panels[0].frame[1])));
        row("parent moved by 40, 20 pt: no dismissal (AppKit moves the panel with it)", i.dismissed.is_empty() && i.open,
            format!("dismissed {:?}, panel moved by {follows:?}", i.dismissed));
        h.set_position(((o[0] * scale).round() as i32, (o[1] * scale).round() as i32));
        sleep_ms(300);
        // The parent resizes: again no dismissal on macOS.
        let owner = s1.owner;
        on_main(h, move |_| probe::post::grow(owner, 30.0, 20.0));
        sleep_ms(500);
        let i = state(h);
        row("parent resized by 30, 20 pt: no dismissal", i.dismissed.is_empty() && i.open, format!("dismissed {:?}, panels {:?}",
            i.dismissed, snapshot(h).map(|s| s.panels.len())));
        on_main(h, move |_| probe::post::grow(owner, -30.0, -20.0));
        sleep_ms(300);
        // Deactivation: AppKit gives the keyboard back to the app that had it before.
        on_main(h, |_| probe::post::deactivate());
        let (ok, i) = closed(h);
        row("this app deactivated: dismissed once with ParentDeactivated", ok && i.dismissed == [R::ParentDeactivated],
            format!("dismissed {:?}; focus now {:?}", i.dismissed, on_main(h, |_| probe::post::focus())));
        on_main(h, |_| probe::post::activate());
        sleep_ms(500);
        println!("focus after activating again: {:?}", on_main(h, |_| probe::post::focus()));
        // Close: performClose on the owner, which winit reports as CloseRequested.
        let Some(s3) = open_by_press(h, false) else { return };
        let owner = s3.owner;
        on_main(h, move |_| probe::post::close(owner));
        sleep_ms(800);
        let i = state(h);
        row("parent closed: dismissed once with ParentClosed", i.dismissed == [R::ParentClosed], format!("dismissed {:?}", i.dismissed));
        println!("(not posted: a press in another app or on the menu bar. The global monitor for it is built; this probe sends no input to other apps, so the deactivation row stands in for it.)");
    }

    // 2 ---------------------------------------------------------------------------------------

    fn moves(h: &AppHandle<State>) {
        println!("\n## 2. following owner moves (31 set_position steps, 16.7 ms apart)");
        set_popups(h, 1);
        wait_for(h, 5000, shown(1));
        sleep_ms(800);
        probe::take_events();
        let Some(s0) = snapshot(h) else { println!("no snapshot"); return };
        let Some(p0) = s0.panels.first().cloned() else { println!("no panel"); return };
        let scale = f64::from(s0.owner_scale);
        let offset = [p0.frame[0] - s0.owner_frame[0], p0.frame[1] - s0.owner_frame[1]];
        let ws0 = ws::bounds(&[s0.owner, p0.window_number]);
        let ws_offset = match (ws0.get(&s0.owner), ws0.get(&p0.window_number)) {
            (Some(o), Some(p)) => Some([p[0] - o[0], p[1] - o[1]]),
            _ => None,
        };
        println!("start: owner {} panel {} offset {:?} (window server offset {:?})", f(&s0.owner_frame), f(&p0.frame), offset, ws_offset);
        let mut worst_kit = 0.0f64;
        let mut worst_ws = 0.0f64;
        let t0 = Instant::now();
        for step in 0..31 {
            let target = (s0.owner_frame[0] + 6.0 * f64::from(step + 1), s0.owner_frame[1] + 3.0 * f64::from(step + 1));
            h.set_position(((target.0 * scale).round() as i32, (target.1 * scale).round() as i32));
            for (label, wait) in [("early", 2u64), ("late", 0)] {
                if wait > 0 { sleep_ms(wait); } else {
                    let next = Duration::from_secs_f64(16.7e-3 * f64::from(step + 1));
                    if let Some(rest) = next.checked_sub(t0.elapsed()) { std::thread::sleep(rest); }
                }
                let Some(s) = snapshot(h) else { continue };
                let Some(p) = s.panels.first() else { continue };
                let lag = [p.frame[0] - s.owner_frame[0] - offset[0], p.frame[1] - s.owner_frame[1] - offset[1]];
                worst_kit = worst_kit.max(lag[0].abs()).max(lag[1].abs());
                let ws = ws::bounds(&[s.owner, p.window_number]);
                let ws_lag = match (ws.get(&s.owner), ws.get(&p.window_number), ws_offset) {
                    (Some(o), Some(q), Some(w)) => Some([q[0] - o[0] - w[0], q[1] - o[1] - w[1]]),
                    _ => None,
                };
                if let Some(l) = ws_lag { worst_ws = worst_ws.max(l[0].abs()).max(l[1].abs()); }
                let moved = (s.owner_frame[0] - target.0).abs() < 0.01 && (s.owner_frame[1] - target.1).abs() < 0.01;
                println!("step {step:2} {label}: owner at target={moved} owner {} | appkit lag {:?} | window server lag {:?} | owner ws {:?}",
                    f(&s.owner_frame), lag, ws_lag, ws.get(&s.owner));
            }
        }
        let events = probe::take_events();
        let moved = events.iter().filter(|e| matches!(e, Event::OwnerMoved { .. })).count();
        let placed = events.iter().filter(|e| matches!(e, Event::Placed { .. })).count();
        println!("worst lag over the moves: AppKit {worst_kit:.2} pt, window server {worst_ws:.2} pt; windowDidMove seen {moved} times; host re-placements {placed}");
        h.set_position(((s0.owner_frame[0] * scale).round() as i32, (s0.owner_frame[1] * scale).round() as i32));
        sleep_ms(200);
        set_popups(h, 0);
        wait_for(h, 5000, none);
        probe::take_events();
    }

    // 3 ---------------------------------------------------------------------------------------

    fn cost(h: &AppHandle<State>) {
        println!("\n## 3. cost of panels (1, 2, 3 at once)");
        for n in 1..=3 {
            set_popups(h, 0);
            wait_for(h, 5000, none);
            sleep_ms(600);
            probe::take_events();
            let before = mem::now();
            let asked = probe::now_ms();
            set_popups(h, n);
            let (_, waited, ok) = wait_for(h, 5000, shown(n));
            let after = mem::now();
            println!("{n} panel(s): all on screen {} ms after the ask (ok={ok})", ms(waited));
            sleep_ms(2000);
            let settled = mem::now();
            let events = probe::take_events();
            let created: Vec<_> = events.iter().filter_map(|e| match e {
                Event::Created { name, start_ms, surface_ms, first_present_ms, gpu_done_ms, ordered_in_ms, .. } =>
                    Some((name.clone(), *start_ms, *surface_ms, *first_present_ms, *gpu_done_ms, *ordered_in_ms)),
                _ => None,
            }).collect();
            for (name, start, surface, first, gpu, ordered) in &created {
                let glass = events.iter().find_map(|e| match e {
                    Event::OnGlass { name: g, seq: 1, ms } if g == name => Some(*ms),
                    _ => None,
                }).flatten();
                println!("  {name}: panel+surface+renderer {} ms, to first present {} ms, to GPU done {} ms, to ordered in {} ms (each from the panel's start); start {} ms after the ask; first on glass {}",
                    ms(surface - start), ms(first - start), ms(gpu - start), ms(ordered - start), ms(start - asked),
                    glass.map_or("not reported".into(), |g| format!("+{} ms from the ask", ms(g - asked))));
            }
            if let Some((first, last)) = created.first().zip(created.last()) {
                println!("  all {n}: {} ms from the first panel's start to the last ordered in", ms(last.5 - first.1));
            }
            println!("  memory: phys_footprint {} -> {} when shown (+{:.1} MB) -> {} 2 s later (+{:.1} MB); resident {} -> {} (+{:.1} MB)",
                mem::mb(before.0), mem::mb(after.0), (after.0 as f64 - before.0 as f64) / 1048576.0,
                mem::mb(settled.0), (settled.0 as f64 - before.0 as f64) / 1048576.0,
                mem::mb(before.1), mem::mb(after.1), (after.1 as f64 - before.1 as f64) / 1048576.0);
        }
        set_popups(h, 0);
        wait_for(h, 5000, none);
        sleep_ms(600);
        let closed = mem::now();
        println!("  after closing all: phys_footprint {}, resident {}", mem::mb(closed.0), mem::mb(closed.1));
        probe::take_events();
    }

    // 4 ---------------------------------------------------------------------------------------

    fn print_snapshot(label: &str, s: Option<Snapshot>) {
        match s {
            None => println!("{label}: no host with panels (or the snapshot timed out)"),
            Some(s) => {
                println!("{label}: owner #{} visible={} occluded={} frame {}; the app has {} NSWindows", s.owner, s.owner_visible, s.owner_occluded, f(&s.owner_frame), s.app_windows);
                for p in &s.panels {
                    println!("  panel {} #{} visible={} parent=#{} frame {} presents {}", p.name, p.window_number, p.visible, p.parent, f(&p.frame), p.presents);
                }
            }
        }
    }

    fn recreation(h: &AppHandle<State>) {
        println!("\n## 4. owner window recreation (hide + show with App::release_gpu_when_closed)");
        set_popups(h, 1);
        wait_for(h, 5000, shown(1));
        sleep_ms(800);
        probe::take_events();
        print_snapshot("before", snapshot(h));
        h.hide();
        let (_, waited, ok) = wait_for(h, 5000, |s| s.as_ref().is_some_and(|s| s.owner == 0));
        println!("  (the owner's window went away {} ms after the hide; ok={ok})", ms(waited));
        sleep_ms(300);
        print_snapshot("hidden (window released)", snapshot(h));
        let windows = ws::app_windows();
        println!("  window server, this app's on-screen windows while hidden: {windows:?}");
        h.show();
        let (_, waited, ok) = wait_for(h, 5000, |s| s.as_ref().is_some_and(|s| s.owner != 0 && s.owner_visible));
        println!("  (a new owner window {} ms after the show; ok={ok})", ms(waited));
        sleep_ms(800);
        print_snapshot("shown again (a new window)", snapshot(h));
        for e in probe::take_events() {
            if matches!(e, Event::OwnerChanged { .. } | Event::Created { .. } | Event::Failed { .. } | Event::Closed { .. } | Event::Placed { .. }) { println!("  {e:?}"); }
        }
        println!("  window server, this app's on-screen windows now: {:?}", ws::app_windows());
        set_popups(h, 0);
        wait_for(h, 5000, none);
        print_snapshot("popup closed", snapshot(h));
        println!("  window server, this app's on-screen windows after closing it: {:?}", ws::app_windows());
        probe::take_events();
    }

    // 5 ---------------------------------------------------------------------------------------

    fn human_drag(h: &AppHandle<State>, drag: bool) {
        println!("\n## 5. a real title-bar drag (needs a person)");
        println!("Run with --drag. The probe opens the popup and records for 10 s: drag the window by its title bar");
        println!("in circles, fast and slow, then let go. Read off: the worst 'appkit lag' (the panel's frame against the");
        println!("owner's in each windowDidMove) and the worst 'window server lag' (both windows' bounds sampled every 4 ms).");
        println!("A lag of 0 means the panel moved with the owner in the same update.");
        if !drag { println!("(skipped: no --drag)"); return; }
        set_popups(h, 1);
        wait_for(h, 5000, shown(1));
        sleep_ms(800);
        let Some(s0) = snapshot(h) else { println!("no snapshot"); return };
        let Some(p0) = s0.panels.first().cloned() else { println!("no panel"); return };
        let offset = [p0.frame[0] - s0.owner_frame[0], p0.frame[1] - s0.owner_frame[1]];
        let ws0 = ws::bounds(&[s0.owner, p0.window_number]);
        let Some(ws_offset) = ws0.get(&s0.owner).zip(ws0.get(&p0.window_number)).map(|(o, p)| [p[0] - o[0], p[1] - o[1]]) else { println!("no window server bounds"); return };
        probe::take_events();
        println!(">>> drag the window now (10 s) <<<");
        let t0 = Instant::now();
        let (mut samples, mut moving, mut worst_ws) = (0, 0, 0.0f64);
        let mut last_owner = None;
        while t0.elapsed() < Duration::from_secs(10) {
            let b = ws::bounds(&[s0.owner, p0.window_number]);
            if let (Some(o), Some(p)) = (b.get(&s0.owner), b.get(&p0.window_number)) {
                samples += 1;
                if last_owner != Some(*o) { moving += 1; last_owner = Some(*o); }
                let lag = [p[0] - o[0] - ws_offset[0], p[1] - o[1] - ws_offset[1]];
                worst_ws = worst_ws.max(lag[0].abs()).max(lag[1].abs());
            }
            sleep_ms(4);
        }
        let events = probe::take_events();
        let mut worst_kit = 0.0f64;
        let mut moves = 0;
        for e in &events {
            if let Event::OwnerMoved { owner, panels, .. } = e && let Some((_, p)) = panels.first() {
                moves += 1;
                let lag = [p[0] - owner[0] - offset[0], p[1] - owner[1] - offset[1]];
                worst_kit = worst_kit.max(lag[0].abs()).max(lag[1].abs());
            }
        }
        println!("windowDidMove: {moves}, worst appkit lag {worst_kit:.2} pt; window server: {samples} samples, {moving} with the owner somewhere new, worst lag {worst_ws:.2} pt");
        set_popups(h, 0);
        sleep_ms(300);
    }

    /// Memory of this process.
    mod mem {
        #[allow(non_upper_case_globals)]
        unsafe extern "C" {
            static mach_task_self_: u32;
            fn task_info(task: u32, flavor: i32, info: *mut u64, count: *mut u32) -> i32;
        }
        const TASK_VM_INFO: i32 = 22;

        /// `(phys_footprint, resident_size)` in bytes (`task_vm_info`).
        pub fn now() -> (u64, u64) {
            let mut info = [0u64; 64];
            let mut count = (info.len() * 2) as u32;
            // SAFETY: the buffer holds `count` natural_t words; the kernel writes at most that.
            let ok = unsafe { task_info(mach_task_self_, TASK_VM_INFO, info.as_mut_ptr(), &mut count) } == 0;
            if !ok { return (0, 0); }
            (info[18], info[2])
        }

        pub fn mb(bytes: u64) -> String { format!("{:.1} MB", bytes as f64 / 1048576.0) }
    }

    /// Window bounds as the window server has them (`CGWindowListCreateDescriptionFromArray`),
    /// in top-down global points. Reading bounds needs no screen recording permission.
    mod ws {
        use std::collections::HashMap;
        use std::ffi::c_void;

        #[repr(C)]
        #[derive(Default, Clone, Copy)]
        struct CGRect { x: f64, y: f64, w: f64, h: f64 }

        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGWindowListCreateDescriptionFromArray(windows: *const c_void) -> *const c_void;
            fn CGWindowListCopyWindowInfo(option: u32, relative: u32) -> *const c_void;
            fn CGRectMakeWithDictionaryRepresentation(dict: *const c_void, rect: *mut CGRect) -> bool;
            static kCGWindowBounds: *const c_void;
            static kCGWindowNumber: *const c_void;
            static kCGWindowOwnerPID: *const c_void;
            static kCGWindowLayer: *const c_void;
        }
        #[link(name = "CoreFoundation", kind = "framework")]
        unsafe extern "C" {
            fn CFArrayCreate(alloc: *const c_void, values: *const *const c_void, count: isize, callbacks: *const c_void) -> *const c_void;
            fn CFArrayGetCount(array: *const c_void) -> isize;
            fn CFArrayGetValueAtIndex(array: *const c_void, i: isize) -> *const c_void;
            fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
            fn CFNumberGetValue(number: *const c_void, kind: isize, out: *mut c_void) -> bool;
            fn CFRelease(object: *const c_void);
        }
        const SINT64: isize = 4;

        fn number(dict: *const c_void, key: *const c_void) -> Option<i64> {
            let mut out = 0i64;
            // SAFETY: CF reads of a live dictionary; a missing key returns null.
            unsafe {
                let n = CFDictionaryGetValue(dict, key);
                (!n.is_null() && CFNumberGetValue(n, SINT64, (&mut out as *mut i64).cast())).then_some(out)
            }
        }

        fn rect(dict: *const c_void) -> Option<[f64; 4]> {
            let mut r = CGRect::default();
            // SAFETY: as above.
            unsafe {
                let b = CFDictionaryGetValue(dict, kCGWindowBounds);
                (!b.is_null() && CGRectMakeWithDictionaryRepresentation(b, &mut r)).then_some([r.x, r.y, r.w, r.h])
            }
        }

        /// The bounds of these windows, by number.
        pub fn bounds(windows: &[i64]) -> HashMap<i64, [f64; 4]> {
            let mut out = HashMap::new();
            let ids: Vec<*const c_void> = windows.iter().map(|&n| n as usize as *const c_void).collect();
            // SAFETY: an array of CGWindowID values (no callbacks), released with the result.
            unsafe {
                let array = CFArrayCreate(std::ptr::null(), ids.as_ptr(), ids.len() as isize, std::ptr::null());
                if array.is_null() { return out; }
                let list = CGWindowListCreateDescriptionFromArray(array);
                CFRelease(array);
                if list.is_null() { return out; }
                for i in 0..CFArrayGetCount(list) {
                    let d = CFArrayGetValueAtIndex(list, i);
                    if let (Some(n), Some(r)) = (number(d, kCGWindowNumber), rect(d)) { out.insert(n, r); }
                }
                CFRelease(list);
            }
            out
        }

        /// This process's on-screen windows: `(number, layer, bounds)`.
        pub fn app_windows() -> Vec<(i64, i64, [f64; 4])> {
            let pid = i64::from(std::process::id());
            let mut out = Vec::new();
            // SAFETY: as above; kCGWindowListOptionOnScreenOnly (1), every window.
            unsafe {
                let list = CGWindowListCopyWindowInfo(1, 0);
                if list.is_null() { return out; }
                for i in 0..CFArrayGetCount(list) {
                    let d = CFArrayGetValueAtIndex(list, i);
                    if number(d, kCGWindowOwnerPID) != Some(pid) { continue; }
                    if let (Some(n), Some(r)) = (number(d, kCGWindowNumber), rect(d)) {
                        out.push((n, number(d, kCGWindowLayer).unwrap_or(0), r));
                    }
                }
                CFRelease(list);
            }
            out
        }
    }
}

/// The Linux part: the X11 and Wayland hosts (`rune-popup-x11.patch`, `rune-popup-wayland.patch`).
///
/// `cargo run --bin popup_host_probe` on a private X server (`DISPLAY`) or a private Wayland
/// compositor (`WAYLAND_DISPLAY`, sway; `--compositor kwin` for KWin) opens a 720x360 pt window
/// and drives it from a second thread. The hosts write `popup-trace` lines (when, where, what the
/// screen showed) to the file this probe names in `RUNE_POPUP_TRACE_FILE`, and the probe reads
/// them. Input goes only to the private server: XTEST on X11; on Wayland the helper named by
/// `POPUP_PROBE_WLINJ` (a virtual pointer and keyboard, and screen captures). Never run it on a
/// desktop that someone uses.
///
/// Sections: 1 placement, first frame and latency; 2 placement near the screen edges; 3 the
/// parent moving; 4 dismissal; 5 input into the popup (hover, click, wheel, drag, keys); 6 memory
/// per popup; 7 a popup while the parent moves to a display of another scale (needs
/// `POPUP_PROBE_SECOND_OUTPUT`); 8 ten opens, first and later (renderer reuse); 9 text ink in the
/// popup against the owner's own label (a screen capture of the private server). `--only N` runs one.
#[cfg(target_os = "linux")]
mod linux {
    use rune::native_popup_probe as probe;
    use rune::runtime::popup_api::{self as api, Anchor, Edge, InputToken, Monitor, Placement, PopupEvent, PopupInput, PopupPosition,
        PopupRequest, ScreenGeometry};
    use rune::{App as RuneApp, AppHandle, AppSpec, Color, Cx, El, ScrollSpec, el, text};
    use std::io::Read;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, mpsc};
    use std::time::{Duration, Instant};

    const WINDOW: (f32, f32) = (720.0, 360.0);
    /// The anchor button, near the window's bottom edge, as in the macOS probe.
    const ANCHOR: [f32; 4] = [20.0, 300.0, 120.0, 28.0];
    const ROW: f32 = 24.0;
    const KEY_ANCHOR: [f32; 4] = [160.0, 300.0, 60.0, 28.0];

    #[derive(Clone)]
    struct Req {
        name: String,
        anchor: [f32; 4],
        pos: PopupPosition,
        size: [f32; 2],
        grab: bool,
        token: Option<InputToken>,
        rows: usize,
    }

    #[derive(Default)]
    struct State {
        reqs: Vec<Req>,
        /// The next press on the anchor opens this popup, with that press's input token.
        armed: Option<Req>,
        /// What happened, with `probe::now_ms` times.
        log: Vec<(f64, String)>,
    }

    fn grey(v: f32) -> Color { Color { r: v, g: v, b: v, a: 1.0 } }

    fn note(s: &mut State, what: String) { s.log.push((probe::now_ms(), what)); }

    fn on_popup(s: &mut State, name: &str, event: PopupEvent, _: &mut rune::Tx) {
        let what = match event {
            PopupEvent::Placed(p) => format!("placed {name} {:?} fx={} fy={} constrained={} scale={}", p.rect, p.flipped_x, p.flipped_y, p.constrained, p.scale),
            PopupEvent::Dismissed(r) => {
                s.reqs.retain(|q| q.name != name);
                format!("dismissed {name} {r:?}")
            }
            PopupEvent::InWindow => format!("inwindow {name}"),
        };
        note(s, what);
    }

    fn popup_el(r: &Req, p: &Placement) -> El {
        let name = r.name.clone();
        let rows = (0..r.rows).map(|k| {
            let (n1, n2, n3) = (name.clone(), name.clone(), name.clone());
            let n4 = name.clone();
            el().key(format!("{name}-row{k}")).size(p.rect[2] - 16.0, ROW).fill(grey(if k % 2 == 0 { 0.30 } else { 0.26 }))
                .focusable(k == 0)
                .on_focus_change({ let n5 = name.clone(); move |s: &mut State, on, _| note(s, format!("focus {n5} row {k} {on}")) })
                .on_key(move |s: &mut State, e: &rune::KeyEvent, _| { note(s, format!("key {n4} row {k} {:?}", e.key)); true })
                .on_press(move |s: &mut State, _: &mut rune::Tx| note(s, format!("press {n1} row {k}")))
                .on_hover_change(move |s: &mut State, on, _| note(s, format!("hover {n2} row {k} {on}")))
                .on_pointer_move_local(move |s: &mut State, e, _| note(s, format!("move {n3} row {k} local {:.1},{:.1}", e.x, e.y)))
                .child(text(format!("Item {k}")).color(grey(0.9)).transition(fade()))
                .transition(fade())
        });
        let list = rune::col().key(format!("{name}-list")).absolute(8.0, 8.0).size(p.rect[2] - 16.0, (p.rect[3] - 16.0).max(1.0))
            .scroll(ScrollSpec { stick_bottom: false })
            .on_scroll_offset(|pos| { *SCROLLED.lock().unwrap() = pos.offset[1]; })
            .children(rows);
        el().absolute(p.rect[0], p.rect[1]).size(p.rect[2], p.rect[3]).fill(grey(0.17)).radius(6.0).border(1.0, grey(0.4))
            .child(list.transition(fade())).transition(fade())
            .native_popup(&r.name)
    }

    /// `--no-fade`: popups mount without Rune's default 0.2 s entrance fade, so the first frame
    /// is the whole popup.
    static NO_FADE: AtomicBool = AtomicBool::new(false);

    fn fade() -> rune::Transition {
        if NO_FADE.load(Ordering::Relaxed) { rune::Transition::none() } else { rune::Transition::opacity() }
    }

    static SCROLLED: Mutex<f32> = Mutex::new(0.0);

    fn view(s: &State, cx: &mut Cx<State>) -> El {
        let mut root = el().size(WINDOW.0, WINDOW.1).fill(grey(0.12))
            .on_press(|s: &mut State, _: &mut rune::Tx| note(s, "window-press".into()))
            .on_key(|s: &mut State, e: &rune::KeyEvent, _| { note(s, format!("window-key {:?}", e.key)); false })
            .child(el().key("anchor").absolute(ANCHOR[0], ANCHOR[1]).size(ANCHOR[2], ANCHOR[3]).fill(grey(0.35)).radius(4.0)
                .on_press(|s: &mut State, tx: &mut rune::Tx| {
                    // `on_press` runs at the release: the token is the press's (`input_release`).
                    let token = api::input_token();
                    note(s, format!("anchor-press token={token:?}"));
                    if let Some(mut r) = s.armed.take() {
                        r.token = token;
                        // A menu takes the keyboard focus: its first row.
                        if r.grab { tx.focus(format!("{}-row0", r.name), false); }
                        s.reqs.push(r);
                    }
                })
                .child(text("Anchor").color(grey(0.95))))
            // A key on this focused element opens the armed popup, with the key's token.
            .child(el().key("key-anchor").absolute(KEY_ANCHOR[0], KEY_ANCHOR[1]).size(KEY_ANCHOR[2], KEY_ANCHOR[3]).fill(grey(0.3)).radius(4.0)
                .focusable(true)
                .on_key(|s: &mut State, _, _| {
                    let token = api::input_token();
                    note(s, format!("anchor-key token={token:?}"));
                    match s.armed.take() { Some(mut r) => { r.token = token; s.reqs.push(r); true } None => false }
                }));
        for r in &s.reqs {
            let input = if r.grab { PopupInput::Grab(r.token.unwrap_or(InputToken { serial: 0, native: 0 })) } else { PopupInput::None };
            let request = PopupRequest::new(Anchor::Rect(r.anchor), r.pos, r.size).min_size([60.0, 40.0]).input(input);
            if let Some(p) = api::place(cx, &r.name, &request, Some(on_popup)) { root = root.child(popup_el(r, &p)); }
        }
        root
    }

    static READY: AtomicBool = AtomicBool::new(false);

    pub fn main() {
        let argv: Vec<String> = std::env::args().collect();
        NO_FADE.store(argv.iter().any(|a| a == "--no-fade"), Ordering::Relaxed);
        let only: Option<u32> = argv.iter().position(|a| a == "--only").and_then(|i| argv.get(i + 1)).and_then(|n| n.parse().ok());
        let trace = std::env::var("RUNE_POPUP_TRACE_FILE").unwrap_or_else(|_| {
            let path = std::env::temp_dir().join(format!("popup-trace-{}.log", std::process::id())).display().to_string();
            // SAFETY: before any other thread starts.
            unsafe { std::env::set_var("RUNE_POPUP_TRACE_FILE", &path); }
            path
        });
        if std::env::var_os("RUNE_POPUP_TRACE").is_none() {
            // SAFETY: as above.
            unsafe { std::env::set_var("RUNE_POPUP_TRACE", "2"); }
        }
        let _ = std::fs::remove_file(&trace);
        probe::enable(true);
        let spec = AppSpec::new("Popup host probe", WINDOW, State::default, view);
        let app = RuneApp::new(spec).on_ready(|_| READY.store(true, Ordering::Release)).args(Vec::<String>::new());
        let handle = app.handle();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drive(&handle, &trace, only)));
            if let Err(e) = result {
                let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                println!("probe: the driver panicked: {why}");
            }
            handle.quit();
        });
        app.run();
    }

    fn sleep_ms(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }

    fn on_main<T: Send + 'static>(h: &AppHandle<State>, f: impl FnOnce(&mut State) -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        h.update(move |s, _| { let _ = tx.send(f(s)); });
        rx.recv_timeout(Duration::from_secs(5)).ok()
    }

    /// The host's trace, read as it grows.
    struct Trace { path: String, seen: usize }

    impl Trace {
        fn lines(&mut self) -> Vec<String> {
            let mut text = String::new();
            if let Ok(mut f) = std::fs::File::open(&self.path) { let _ = f.read_to_string(&mut text); }
            let all: Vec<String> = text.lines().map(str::to_owned).collect();
            let new = all.get(self.seen..).map(<[String]>::to_vec).unwrap_or_default();
            self.seen = all.len();
            new
        }
    }

    /// `key=value` from a trace line.
    fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        line.split_whitespace().find_map(|w| w.strip_prefix(key).and_then(|v| v.strip_prefix('=')))
    }
    fn num(line: &str, key: &str) -> Option<f64> { field(line, key).and_then(|v| v.parse().ok()) }

    /// Log entries since `from` (state's log index).
    fn log_since(h: &AppHandle<State>, from: usize) -> Vec<(f64, String)> {
        on_main(h, move |s| s.log.get(from..).map(<[(f64, String)]>::to_vec).unwrap_or_default()).unwrap_or_default()
    }
    fn log_len(h: &AppHandle<State>) -> usize { on_main(h, |s| s.log.len()).unwrap_or(0) }

    /// Waits until the log since `from` has an entry that starts with `prefix`.
    fn wait_log(h: &AppHandle<State>, from: usize, prefix: &str, timeout_ms: u64) -> Option<(f64, String)> {
        let t0 = Instant::now();
        loop {
            if let Some(e) = log_since(h, from).into_iter().find(|(_, l)| l.starts_with(prefix)) { return Some(e); }
            if t0.elapsed() > Duration::from_millis(timeout_ms) { return None; }
            sleep_ms(5);
        }
    }

    /// Waits until a trace line (read from `tr`, kept in `got`) contains every one of `parts`.
    fn wait_trace(tr: &mut Trace, got: &mut Vec<String>, parts: &[&str], timeout_ms: u64) -> Option<String> {
        let t0 = Instant::now();
        loop {
            got.extend(tr.lines());
            // "mapped": the X11 host's map, or the Wayland host's first present.
            let has = |l: &str, p: &str| l.contains(p) || (p == "mapped" && l.contains("first-present "));
            if let Some(l) = got.iter().find(|l| parts.iter().all(|p| has(l, p))) { return Some(l.clone()); }
            if t0.elapsed() > Duration::from_millis(timeout_ms) { return None; }
            sleep_ms(5);
        }
    }

    fn open(h: &AppHandle<State>, r: Req) -> f64 {
        on_main(h, move |s| { s.reqs.push(r); probe::now_ms() }).unwrap_or(0.0)
    }
    fn close_all(h: &AppHandle<State>) -> f64 { on_main(h, |s| { s.reqs.clear(); probe::now_ms() }).unwrap_or(0.0) }
    fn arm(h: &AppHandle<State>, r: Req) {
        on_main(h, move |s| s.armed = Some(r));
    }

    fn menu(name: &str, anchor: [f32; 4], rows: usize, grab: bool) -> Req {
        Req { name: name.into(), anchor, pos: PopupPosition::below(2.0), size: [220.0, 16.0 + ROW * rows as f32], grab, token: None, rows }
    }

    /// Resident memory: `VmRSS` and `Pss` (smaps_rollup), in KiB.
    fn memory() -> (u64, u64) {
        let read = |path: &str, key: &str| std::fs::read_to_string(path).ok().and_then(|t| t.lines().find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse().ok())).unwrap_or(0);
        (read("/proc/self/status", "VmRSS:"), read("/proc/self/smaps_rollup", "Pss:"))
    }

    /// What drives input and reads the screen on one kind of server.
    trait Desk {
        fn name(&self) -> &'static str;
        /// The window's content top-left in screen pixels, when the server says.
        fn origin(&mut self) -> Option<(i32, i32)>;
        fn scale(&self) -> f32;
        /// Every monitor's work area, screen pixels.
        fn monitors(&mut self) -> Vec<[i32; 4]>;
        fn pointer(&mut self, x: i32, y: i32);
        fn button(&mut self, button: u8, down: bool);
        fn key(&mut self, name: &str);
        /// Moves the window's outer top-left to `at` (screen pixels), if the server lets an app.
        fn move_window(&mut self, h: &AppHandle<State>, at: (i32, i32)) -> bool;
        /// Gives keyboard focus to a window of another client, and back.
        fn steal_focus(&mut self) -> bool;
        fn return_focus(&mut self);
        /// Holds a pointer grab of another client, or lets it go.
        fn hold_grab(&mut self, on: bool) -> bool;
        fn settle(&mut self) {}
        /// A capture of the whole screen: width, height, RGB rows, and the capture's pixels per
        /// unit of `origin` and `monitors`.
        fn shot(&mut self) -> Option<(usize, usize, Vec<u8>, f32)>;
    }

    fn click(d: &mut dyn Desk, at: (i32, i32), button: u8) {
        d.pointer(at.0, at.1);
        sleep_ms(30);
        d.button(button, true);
        sleep_ms(30);
        d.button(button, false);
        d.settle();
    }

    fn drive(h: &AppHandle<State>, trace: &str, only: Option<u32>) {
        let start = Instant::now();
        while !READY.load(Ordering::Acquire) {
            if start.elapsed() > Duration::from_secs(20) { println!("probe: the window never became ready"); return; }
            sleep_ms(20);
        }
        sleep_ms(700);
        let mut desk: Box<dyn Desk> = if std::env::var_os("WAYLAND_DISPLAY").is_some() { Box::new(wl::Wl::new()) } else {
            match x::X::new("Popup host probe") { Some(d) => Box::new(d), None => { println!("probe: no X server or no window"); return; } }
        };
        let mut tr = Trace { path: trace.to_owned(), seen: 0 };
        println!("# popup_host_probe on {}", desk.name());
        println!("window {}x{} pt, scale {}, monitors (work areas, px) {:?}, content origin {:?}", WINDOW.0, WINDOW.1, desk.scale(), desk.monitors(), desk.origin());
        let run = |n: u32| only.is_none_or(|o| o == n);
        if run(1) { placement(h, &mut *desk, &mut tr); }
        if run(2) { edges(h, &mut *desk, &mut tr); }
        if run(3) { parent_moves(h, &mut *desk, &mut tr); }
        if run(4) { dismissal(h, &mut *desk, &mut tr); }
        if run(5) { input(h, &mut *desk, &mut tr); }
        if run(6) { cost(h, &mut *desk, &mut tr); }
        if run(7) { displays(h, &mut *desk, &mut tr); }
        if run(8) { reopen(h, &mut *desk, &mut tr); }
        if run(9) { ink(h, &mut *desk, &mut tr); }
        println!("\n# done");
    }

    /// The window-point rect `r` in screen pixels.
    fn to_px(d: &mut dyn Desk, r: [f32; 4]) -> Option<[i32; 4]> {
        let (ox, oy) = d.origin()?;
        let s = d.scale();
        Some([ox + (r[0] * s).round() as i32, oy + (r[1] * s).round() as i32, (r[2] * s).round() as i32, (r[3] * s).round() as i32])
    }

    fn placed(entry: &str) -> Option<[f32; 4]> {
        let a = entry.find('[')?;
        let b = entry.find(']')?;
        let v: Vec<f32> = entry[a + 1..b].split(',').filter_map(|n| n.trim().parse().ok()).collect();
        (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
    }

    // 1 -------------------------------------------------------------------------------------

    fn placement(h: &AppHandle<State>, d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 1. placement, first frame and latency (5 opens of a 220x256 pt menu below the anchor; no grab)");
        println!("| round | open: ask to mapped/configured (ms) | made to on screen (ms) | Placed rect (pt) | flips | window want (px) | window got (px) | screen under it at map: px changed of | last frame vs the map's: px changed of | close: ask to gone (ms) |");
        println!("|---|---|---|---|---|---|---|---|---|---|");
        for round in 0..5 {
            let from = log_len(h);
            let mut got = Vec::new();
            tr.lines();
            let asked = open(h, menu("menu", ANCHOR, 10, false));
            let shown = wait_trace(tr, &mut got, &["name=menu ", "mapped"], 5000);
            let p = wait_log(h, from, "placed menu", 3000);
            sleep_ms(1200);
            got.extend(tr.lines());
            let made = got.iter().find(|l| l.contains("made name=menu")).and_then(|l| num(l, "start"))
                .or_else(|| got.iter().find(|l| l.contains("get-popup name=menu")).and_then(|l| num(l, "t")));
            let at_map = got.iter().find(|l| l.contains("sample name=menu at=map")).map(|l| format!("{} of {}", field(l, "changed-from-under").unwrap_or("?"), field(l, "of").unwrap_or("?")));

            let (t_shown, want, gotpx) = match &shown {
                Some(l) => (num(l, "t"), field(l, "want").unwrap_or("?").to_owned(), field(l, "got").unwrap_or("?").to_owned()),
                None => (None, "?".into(), "never shown".into()),
            };
            let rect = p.as_ref().and_then(|(_, e)| placed(e));
            let flips = p.as_ref().map(|(_, e)| format!("x {} y {}", e.contains("fx=true"), e.contains("fy=true"))).unwrap_or_default();
            let closed = close_all(h);
            let mut got2 = Vec::new();
            let gone = wait_trace(tr, &mut got2, &["close name=menu"], 3000).and_then(|l| num(&l, "t"));
            let later = got2.iter().find(|l| l.contains("sample name=menu at=close")).map(|l| format!("{} of {}", field(l, "changed-from-map").unwrap_or("?"), field(l, "of").unwrap_or("?")));
            println!("| {round} | {} | {} | {rect:?} | {flips} | {want} | {gotpx} | {} | {} | {} |",
                t_shown.map_or("-".into(), |t| format!("{:.1}", t - asked)), t_shown.zip(made).map_or("-".into(), |(t, m)| format!("{:.1}", t - m)),
                at_map.unwrap_or("-".into()), later.unwrap_or("-".into()), gone.map_or("-".into(), |t| format!("{:.1}", t - closed)));
            if let Some(r) = rect && let Some(px) = to_px(d, r) {
                println!("|  | expected from Placed and the window's origin: {},{},{},{} |", px[0], px[1], px[2], px[3]);
            }
            for l in got.iter().filter(|l| l.contains("configure") || l.contains("failed") || l.contains("surface ")) { println!("|  | {} |", l.trim()); }
            sleep_ms(300);
        }
    }

    // 2 -------------------------------------------------------------------------------------

    /// What `place_in_window` gives for `req` with the screen as the probe reads it.
    fn predict(d: &mut dyn Desk, req: &Req) -> Option<Placement> {
        let (ox, oy) = d.origin()?;
        let s = d.scale();
        let monitors = d.monitors().iter().map(|m| Monitor::new([m[0] as f32 / s, m[1] as f32 / s, m[2] as f32 / s, m[3] as f32 / s], s)).collect();
        let geometry = ScreenGeometry { origin: [ox as f32 / s, oy as f32 / s], monitors };
        Some(api::place_in_window(&geometry, req.anchor, req.size, [60.0, 40.0], &req.pos))
    }

    fn edges(h: &AppHandle<State>, d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 2. placement near the screen edges");
        let mons = d.monitors();
        let Some(m) = mons.first().copied() else { println!("no monitor"); return };
        let s = d.scale();
        // The window's outer frame is about this much bigger than its content (decorations).
        let (w, hgt) = ((WINDOW.0 * s) as i32, (WINDOW.1 * s) as i32);
        // Window positions (outer top-left, px) that put the window, or its anchor, 10 px from an
        // edge or corner of the first monitor's work area.
        let spots: Vec<(&str, (i32, i32))> = vec![
            ("middle", (m[0] + (m[2] - w) / 2, m[1] + (m[3] - hgt) / 2)),
            ("bottom edge", (m[0] + (m[2] - w) / 2, m[1] + m[3] - hgt - 10)),
            ("top edge", (m[0] + (m[2] - w) / 2, m[1] + 10)),
            ("left edge", (m[0] + 10, m[1] + (m[3] - hgt) / 2)),
            ("right edge", (m[0] + m[2] - w - 10, m[1] + (m[3] - hgt) / 2)),
            ("bottom-right corner", (m[0] + m[2] - w - 10, m[1] + m[3] - hgt - 10)),
            ("bottom-left corner", (m[0] + 10, m[1] + m[3] - hgt - 10)),
            ("top-right corner", (m[0] + m[2] - w - 10, m[1] + 10)),
        ];
        // Each popup: a menu below the anchor; a submenu beside a row at the window's right edge;
        // a popup that only fits when it gets shorter.
        let right_anchor = [WINDOW.0 - 130.0, 150.0, 120.0, ROW];
        let top_anchor = [300.0, 8.0, 120.0, ROW];
        let kinds: Vec<Req> = vec![
            menu("below", ANCHOR, 10, false),
            Req { name: "beside".into(), anchor: right_anchor, pos: PopupPosition::beside(0.0), size: [220.0, 256.0], grab: false, token: None, rows: 10 },
            Req { name: "above".into(), anchor: top_anchor, pos: PopupPosition { anchor_edge: Edge::TopLeft, gravity: Edge::TopRight, offset: [0.0, -2.0],
                gap: [0.0; 2], adjust: api::Adjust::FLIP_Y | api::Adjust::SLIDE_X, reactive: false }, size: [220.0, 160.0], grab: false, token: None, rows: 6 },
            menu("tall", [300.0, 150.0, 120.0, ROW], 40, false),
        ];
        println!("| window at | popup | Placed rect (pt) | flips | place_in_window from the probe's own screen reading | same | window want = got (px) |");
        println!("|---|---|---|---|---|---|---|");
        for (where_, at) in spots {
            close_all(h);
            sleep_ms(150);
            if !d.move_window(h, at) { println!("| {where_} | the server does not let an app move its window |  |  |  |  |  |"); continue; }
            sleep_ms(400);
            println!("| {where_}: content origin {:?} |  |  |  |  |  |  |", d.origin());
            for k in &kinds {
                let from = log_len(h);
                let mut got = Vec::new();
                tr.lines();
                open(h, k.clone());
                let shown = wait_trace(tr, &mut got, &[&format!("name={} ", k.name), "mapped"], 4000)
                    .or_else(|| wait_trace(tr, &mut got, &[&format!("name={} ", k.name), "configure"], 100));
                let p = wait_log(h, from, &format!("placed {} ", k.name), 2000);
                sleep_ms(150);
                let pred = predict(d, k);
                let rect = p.as_ref().and_then(|(_, e)| placed(e));
                let flips = p.as_ref().map(|(_, e)| format!("x {} y {}", e.contains("fx=true"), e.contains("fy=true"))).unwrap_or("-".into());
                let same = match (rect, pred) { (Some(r), Some(q)) => r.iter().zip(q.rect).all(|(a, b)| (a - b).abs() < 0.01), _ => false };
                let win = shown.as_ref().map_or("-".into(), |l| format!("{} = {}", field(l, "want").unwrap_or("?"), field(l, "got").unwrap_or("?")));
                println!("| {where_} | {} | {rect:?} | {flips} | {:?} fx {} fy {} | {same} | {win} |", k.name, pred.map(|q| q.rect), pred.is_some_and(|q| q.flipped_x), pred.is_some_and(|q| q.flipped_y));
                close_all(h);
                let mut g2 = Vec::new();
                wait_trace(tr, &mut g2, &[&format!("close name={}", k.name)], 1500);
            }
        }
        let mid = (m[0] + (m[2] - w) / 2, m[1] + (m[3] - hgt) / 2);
        d.move_window(h, mid);
        sleep_ms(300);
    }

    // 3 -------------------------------------------------------------------------------------

    fn parent_moves(h: &AppHandle<State>, d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 3. the parent moves");
        let from = log_len(h);
        let mut got = Vec::new();
        tr.lines();
        open(h, menu("menu", ANCHOR, 10, false));
        wait_trace(tr, &mut got, &["name=menu", "mapped"], 4000).or_else(|| wait_trace(tr, &mut got, &["name=menu", "configure"], 100));
        sleep_ms(300);
        let o = d.origin();
        let moved_at = probe::now_ms();
        let ok = match o { Some((x, y)) => d.move_window(h, (x + 40, y + 30)), None => false };
        let dismissed = wait_log(h, from, "dismissed menu", 2000);
        sleep_ms(300);
        got.extend(tr.lines());
        println!("moved by code: {ok}; dismissed: {:?} after {:?} ms; later host lines: {:?}", dismissed.as_ref().map(|e| e.1.clone()),
            dismissed.as_ref().map(|e| (e.0 - moved_at).round()), got.iter().filter(|l| l.contains("place name") || l.contains("configure")).collect::<Vec<_>>());
        close_all(h);
        sleep_ms(300);
    }

    // 4 -------------------------------------------------------------------------------------

    fn dismissal(h: &AppHandle<State>, d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 4. dismissal");
        println!("| case | popup | reports | window saw the press |");
        println!("|---|---|---|---|");
        let s = d.scale();
        let pt = |d: &mut dyn Desk, x: f32, y: f32| d.origin().map(|(ox, oy)| (ox + (x * s) as i32, oy + (y * s) as i32));
        let anchor_px = pt(d, ANCHOR[0] + 30.0, ANCHOR[1] + 10.0);
        let blank_px = pt(d, 600.0, 60.0);
        let Some(anchor_px) = anchor_px else { println!("no window origin"); return };
        let blank_px = blank_px.unwrap_or((0, 0));
        let mons = d.monitors();
        let desktop = mons.first().map_or((5, 5), |m| (m[0] + m[2] - 5, m[1] + m[3] - 5));
        let mut case = |d: &mut dyn Desk, label: &str, grab: bool, act: &mut dyn FnMut(&mut dyn Desk)| {
            close_all(h);
            sleep_ms(200);
            if std::env::var_os("POPUP_PROBE_REENTER").is_some() {
                // Out of the window and back in: the window sees the pointer leave and enter.
                d.pointer(desktop.0, desktop.1);
                d.settle();
                sleep_ms(100);
            }
            let from = log_len(h);
            let mut got = Vec::new();
            tr.lines();
            arm(h, menu("menu", ANCHOR, 6, grab));
            click(d, anchor_px, 1);
            let shown = wait_trace(tr, &mut got, &["name=menu", "mapped"], 3000).or_else(|| wait_trace(tr, &mut got, &["name=menu", "configure"], 200));
            sleep_ms(250);
            let mark = log_len(h);
            if shown.is_some() { act(d); }
            sleep_ms(600);
            got.extend(tr.lines());
            let all = log_since(h, from);
            let reports: Vec<String> = all.iter().filter(|(_, l)| l.starts_with("dismissed")).map(|(_, l)| l.clone()).collect();
            let window = log_since(h, mark).iter().any(|(_, l)| l == "window-press");
            let grab_line = got.iter().find(|l| l.contains("grab name")).map(|l| l.split("x11 ").nth(1).unwrap_or(l).to_owned());
            let opened = all.iter().any(|(_, l)| l.starts_with("placed menu"));
            println!("| {label} | {} | {} | {window} |", if grab { format!("grab ({})", grab_line.unwrap_or_default()) } else { "no grab".into() },
                if opened { format!("{reports:?}") } else {
                    format!("did not open: {:?}", all.iter().filter(|(_, l)| !l.starts_with("move")).map(|(_, l)| l.clone()).collect::<Vec<_>>())
                });
        };
        for grab in [false, true] {
            case(d, "press in the parent", grab, &mut |d| click(d, blank_px, 1));
            case(d, "press on the desktop", grab, &mut |d| click(d, desktop, 1));
            case(d, "Escape", grab, &mut |d| d.key("Escape"));
            case(d, "another client's window takes the focus", grab, &mut |d| { d.steal_focus(); sleep_ms(300); d.return_focus(); });
        }
        case(d, "the parent minimised", false, &mut |_| { h.minimize(); });
        sleep_ms(300);
        h.focus();
        sleep_ms(800);
        // A grab without a fresh token: from code, not from a press.
        close_all(h);
        sleep_ms(200);
        let from = log_len(h);
        open(h, Req { token: None, ..menu("timer", ANCHOR, 6, true) });
        sleep_ms(600);
        println!("| grab opened from code (no press) | grab | {:?} | - |", log_since(h, from).iter().filter(|(_, l)| l.starts_with("dismissed")).map(|(_, l)| l.clone()).collect::<Vec<_>>());
        // A grab while another client holds one: opened from a key press, as the pointer is taken.
        close_all(h);
        sleep_ms(200);
        let from = log_len(h);
        let mut got = Vec::new();
        tr.lines();
        // A click focuses the key anchor; then the grab is taken and Space opens the popup.
        let key_px = (anchor_px.0 + ((KEY_ANCHOR[0] - ANCHOR[0]) * s) as i32, anchor_px.1);
        click(d, key_px, 1);
        sleep_ms(300);
        arm(h, menu("menu", ANCHOR, 6, true));
        let held = d.hold_grab(true);
        d.key("space");
        sleep_ms(800);
        d.hold_grab(false);
        got.extend(tr.lines());
        let all = log_since(h, from);
        println!("| grab while another client holds the pointer (held: {held}) | grab | {:?} | {:?} |",
            all.iter().filter(|(_, l)| l.starts_with("dismissed") || l.starts_with("anchor")).map(|(_, l)| l.clone()).collect::<Vec<_>>(),
            got.iter().filter(|l| l.contains("grab name")).map(|l| l.split("x11 ").nth(1).unwrap_or(l).to_owned()).collect::<Vec<_>>());
        close_all(h);
        sleep_ms(300);
    }

    // 5 -------------------------------------------------------------------------------------

    fn input(h: &AppHandle<State>, d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 5. input into the popup");
        let s = d.scale();
        let Some((ox, oy)) = d.origin() else { println!("no window origin"); return };
        let anchor_px = (ox + ((ANCHOR[0] + 30.0) * s) as i32, oy + ((ANCHOR[1] + 10.0) * s) as i32);
        for grab in [false, true] {
            close_all(h);
            sleep_ms(200);
            let from = log_len(h);
            let mut got = Vec::new();
            tr.lines();
            // 20 rows in a 200 pt popup: its list scrolls.
            arm(h, Req { size: [220.0, 200.0], ..menu("menu", ANCHOR, 20, grab) });
            click(d, anchor_px, 1);
            let p = wait_log(h, from, "placed menu", 3000);
            wait_trace(tr, &mut got, &["name=menu", "mapped"], 3000).or_else(|| wait_trace(tr, &mut got, &["name=menu", "configure"], 300));
            sleep_ms(300);
            let Some(rect) = p.as_ref().and_then(|(_, e)| placed(e)) else {
                println!("grab {grab}: no Placed; log: {:?}", log_since(h, from).iter().map(|(_, l)| l.clone()).collect::<Vec<_>>());
                continue
            };
            // Keys first, while the menu's first row has the focus (under a grab).
            let mark4 = log_len(h);
            d.key("Down");
            sleep_ms(200);
            d.key("a");
            sleep_ms(300);
            let keys = log_since(h, mark4);
            // Row 3's middle: 8 pt padding, 24 pt rows.
            let row = |k: f32| (ox + ((rect[0] + 40.0) * s).round() as i32, oy + ((rect[1] + 8.0 + ROW * k + ROW / 2.0) * s).round() as i32);
            let mark = log_len(h);
            d.pointer(row(3.0).0, row(3.0).1);
            d.settle();
            sleep_ms(250);
            d.pointer(row(4.0).0, row(4.0).1);
            d.settle();
            sleep_ms(250);
            let hover = log_since(h, mark);
            let mark = log_len(h);
            *SCROLLED.lock().unwrap() = 0.0;
            d.button(5, true);
            d.button(5, false);
            d.button(5, true);
            d.button(5, false);
            d.settle();
            sleep_ms(400);
            let scrolled = *SCROLLED.lock().unwrap();
            let mark2 = log_len(h);
            d.pointer(row(2.0).0, row(2.0).1);
            sleep_ms(100);
            click(d, row(2.0), 1);
            sleep_ms(400);
            let pressed = log_since(h, mark2);
            // A drag out: press on row 1, move out of the popup, release outside.
            let mark3 = log_len(h);
            d.pointer(row(1.0).0, row(1.0).1);
            sleep_ms(80);
            d.button(1, true);
            sleep_ms(80);
            d.pointer(row(1.0).0 + (300.0 * s) as i32, row(1.0).1);
            sleep_ms(80);
            d.button(1, false);
            d.settle();
            sleep_ms(400);
            let dragged = log_since(h, mark3);
            let still_open = !log_since(h, from).iter().any(|(_, l)| l.starts_with("dismissed"));
            // After the drag that ended over the parent: a click on the anchor, with no move out
            // of the window first. It must hit the anchor, not the point the window saw last.
            close_all(h);
            sleep_ms(300);
            let mark5 = log_len(h);
            click(d, anchor_px, 1);
            sleep_ms(300);
            let after_drag = log_since(h, mark5);
            println!("\n### {} (Placed {rect:?})", if grab { "grab" } else { "no grab" });
            println!("hover, moving onto row 3 then row 4: {:?}", hover.iter().filter(|(_, l)| l.starts_with("hover")).map(|(_, l)| l.clone()).collect::<Vec<_>>());
            println!("last local point on row 4: {:?}", hover.iter().rev().find(|(_, l)| l.starts_with("move menu row 4")).map(|(_, l)| l.clone()));
            println!("wheel: 2 clicks down; the list scrolled to {scrolled} pt; window events then: {:?}", log_since(h, mark).iter().filter(|(_, l)| l.starts_with("window")).count());
            println!("click on row 2 (after the scroll): {:?}", pressed.iter().filter(|(_, l)| !l.starts_with("move")).map(|(_, l)| l.clone()).collect::<Vec<_>>());
            println!("drag from row 1 to 300 pt right of it, release there: {:?}", dragged.iter().filter(|(_, l)| !l.starts_with("move ") || l.contains("row 1")).map(|(_, l)| l.clone()).collect::<Vec<_>>());
            println!("the Down key, then A: {:?}; popup still open: {still_open}", keys.iter().filter(|(_, l)| !l.starts_with("move") && !l.starts_with("hover")).map(|(_, l)| l.clone()).collect::<Vec<_>>());
            println!("then a click on the anchor, without leaving the window: {:?}", after_drag.iter().filter(|(_, l)| l.contains("press")).map(|(_, l)| l.clone()).collect::<Vec<_>>());
            let _ = mark;
        }
        close_all(h);
        sleep_ms(300);
    }

    // 6 -------------------------------------------------------------------------------------

    fn cost(h: &AppHandle<State>, _d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 6. memory per popup (KiB; VmRSS and Pss of this process)");
        println!("| popups | before rss / pss | at show rss / pss | 2 s later rss / pss | + rss at 2 s | + pss at 2 s |");
        println!("|---|---|---|---|---|---|");
        for n in 1..=3usize {
            close_all(h);
            sleep_ms(1500);
            let before = memory();
            let mut got = Vec::new();
            tr.lines();
            on_main(h, move |s| for i in 0..n {
                s.reqs.push(Req { name: format!("p{i}"), anchor: [20.0 + 230.0 * i as f32, 40.0, 120.0, ROW], ..menu("x", ANCHOR, 10, false) });
            });
            for i in 0..n {
                wait_trace(tr, &mut got, &[&format!("name=p{i} "), "mapped"], 4000).or_else(|| wait_trace(tr, &mut got, &[&format!("name=p{i} "), "configure"], 200));
            }
            let at_show = memory();
            sleep_ms(2000);
            let later = memory();
            println!("| {n} | {} / {} | {} / {} | {} / {} | {} | {} |", before.0, before.1, at_show.0, at_show.1, later.0, later.1,
                later.0 as i64 - before.0 as i64, later.1 as i64 - before.1 as i64);
        }
        close_all(h);
        sleep_ms(500);
    }

    // 7 -------------------------------------------------------------------------------------

    /// A popup open while its parent moves to a second display of another scale and back. The
    /// second display's top-left (layout points) is in `POPUP_PROBE_SECOND_OUTPUT` (`x,y`).
    fn displays(h: &AppHandle<State>, d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 7. a popup while its parent moves to a display of another scale");
        let Some(second) = std::env::var("POPUP_PROBE_SECOND_OUTPUT").ok()
            .map(|v| v.split(',').filter_map(|n| n.parse::<i32>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 2) else {
            println!("no second display (POPUP_PROBE_SECOND_OUTPUT)");
            return;
        };
        close_all(h);
        d.move_window(h, (10, 10));
        sleep_ms(500);
        let from = log_len(h);
        tr.lines();
        let mut got = Vec::new();
        open(h, menu("menu", ANCHOR, 6, false));
        wait_trace(tr, &mut got, &["name=menu", "mapped"], 4000);
        sleep_ms(800);
        got.extend(tr.lines());
        let show = |label: &str, lines: &[String], log: Vec<(f64, String)>| {
            let keep: Vec<String> = lines.iter().filter(|l| l.contains("preferred") || l.contains("buffer") || l.contains("first-present") || l.contains("configure"))
                .map(|l| l.split(" t=").nth(1).unwrap_or(l).to_owned()).collect();
            println!("{label}: host {keep:?}; app {:?}", log.iter().filter(|(_, l)| l.starts_with("placed") || l.starts_with("dismissed")).map(|(_, l)| l.clone()).collect::<Vec<_>>());
        };
        show("on the first display", &got, log_since(h, from));
        for (label, at) in [("moved to the second display", (second[0] + 10, second[1] + 10)), ("moved back", (10, 10))] {
            let from = log_len(h);
            d.move_window(h, at);
            sleep_ms(1200);
            let lines = tr.lines();
            show(label, &lines, log_since(h, from));
        }
        close_all(h);
        sleep_ms(300);
    }

    // 9 -------------------------------------------------------------------------------------

    /// Bright pixels (blue >= 0xc8) in `r` (capture pixels) of an RGB capture `w` wide.
    fn bright(px: &[u8], w: usize, h: usize, r: [i32; 4]) -> usize {
        let (x0, y0) = (r[0].max(0) as usize, r[1].max(0) as usize);
        let (x1, y1) = (((r[0] + r[2]).max(0) as usize).min(w), ((r[1] + r[3]).max(0) as usize).min(h));
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px[(y * w + x) * 3 + 2] >= 0xc8).count()
    }

    /// Saves the part `r` of a capture as a PPM in `POPUP_PROBE_DUMP`, when that is set.
    fn dump(name: &str, px: &[u8], w: usize, r: [i32; 4]) {
        let Ok(dir) = std::env::var("POPUP_PROBE_DUMP") else { return };
        let mut out = format!("P6\n{} {}\n255\n", r[2], r[3]).into_bytes();
        for y in r[1]..r[1] + r[3] { for x in r[0]..r[0] + r[2] { let o = (y as usize * w + x as usize) * 3; out.extend_from_slice(px.get(o..o + 3).unwrap_or(&[0, 0, 0])); } }
        let path = format!("{dir}/{name}.ppm");
        match std::fs::write(&path, out) { Ok(()) => println!("saved {path}"), Err(e) => println!("could not save {path}: {e}") }
    }

    /// Text in a popup: the bright pixels of the label "Item 0" (grey 0.9, in the band of item 0)
    /// against those of the owner's own label "Anchor" (grey 0.95), as the Windows probe counts them.
    fn ink(h: &AppHandle<State>, d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 9. text ink in the popup (220x112 pt menu below the anchor; labels \"Item 0\" and \"Anchor\")");
        close_all(h);
        sleep_ms(300);
        let from = log_len(h);
        let mut got = Vec::new();
        tr.lines();
        open(h, menu("ink", ANCHOR, 4, false));
        let shown = wait_trace(tr, &mut got, &["name=ink ", "mapped"], 5000);
        let p = wait_log(h, from, "placed ink", 3000);
        // After the entrance fade (0.2 s) when `--no-fade` is not given.
        sleep_ms(800);
        let rect = p.as_ref().and_then(|(_, e)| placed(e));
        let Some((w, hh, px, k)) = d.shot() else { println!("no capture"); close_all(h); return };
        let scaled = |r: [i32; 4]| [(r[0] as f32 * k).round() as i32, (r[1] as f32 * k).round() as i32, (r[2] as f32 * k).round() as i32, (r[3] as f32 * k).round() as i32];
        println!("shown {}; Placed {rect:?}; capture {w}x{hh} px, {k} px per unit", shown.is_some());
        if let Some(r) = rect && let Some(pr) = to_px(d, r) && let Some(item) = to_px(d, [r[0], r[1] + 8.0, r[2], ROW]) && let Some(anchor) = to_px(d, ANCHOR) {
            let (pr, item, anchor) = (scaled(pr), scaled(item), scaled(anchor));
            println!("| what | rect (capture px) | bright pixels |");
            println!("|---|---|---|");
            println!("| popup, label \"Item 0\" (item 0's band) | {item:?} | {} |", bright(&px, w, hh, item));
            println!("| popup, whole | {pr:?} | {} |", bright(&px, w, hh, pr));
            println!("| owner, label \"Anchor\" (the anchor) | {anchor:?} | {} |", bright(&px, w, hh, anchor));
            dump("ink-popup", &px, w, pr);
            dump("ink-anchor", &px, w, anchor);
        } else {
            println!("no Placed rect or no window origin");
        }
        close_all(h);
        sleep_ms(300);
    }

    // 8 -------------------------------------------------------------------------------------

    /// Ten opens of the same popup, one after the other: the first makes the popup's renderer,
    /// the others may take a closed popup's (`PopupRenderer` keeps spares).
    fn reopen(h: &AppHandle<State>, _d: &mut dyn Desk, tr: &mut Trace) {
        println!("\n## 8. open latency, first and later opens (ask to on screen, ms; renderers made)");
        println!("| open | ms | renderers made so far |");
        println!("|---|---|---|");
        for k in 0..10 {
            close_all(h);
            sleep_ms(300);
            tr.lines();
            let mut got = Vec::new();
            let asked = open(h, menu("menu", ANCHOR, 6, false));
            let shown = wait_trace(tr, &mut got, &["name=menu ", "mapped"], 5000).and_then(|l| num(&l, "t"));
            let made = on_main(h, |_| rune::runtime::popup_surface::renderers_made()).unwrap_or(0);
            println!("| {k} | {} | {made} |", shown.map_or("never".into(), |t| format!("{:.1}", t - asked)));
            sleep_ms(300);
        }
        close_all(h);
        sleep_ms(300);
    }

    // X11 -----------------------------------------------------------------------------------

    mod x {
        use super::*;
        use x11rb::connection::Connection;
        use x11rb::protocol::randr::ConnectionExt as _;
        use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, GrabMode, ImageFormat, InputFocus, WindowClass};
        use x11rb::protocol::xtest::ConnectionExt as _;
        use x11rb::wrapper::ConnectionExt as _;
        use x11rb::rust_connection::RustConnection;

        pub(super) struct X { c: RustConnection, root: u32, window: u32, other: Option<u32>, scale: f32 }

        impl X {
            pub(super) fn new(title: &str) -> Option<X> {
                let (c, n) = x11rb::connect(None).ok()?;
                let root = c.setup().roots[n].root;
                let t0 = Instant::now();
                let window = loop {
                    if let Some(w) = find(&c, root, title.as_bytes()) { break w; }
                    if t0.elapsed() > Duration::from_secs(5) { return None; }
                    sleep_ms(50);
                };
                let dpi = c.get_property(false, root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, 0, 1 << 16).ok()?.reply().ok()
                    .and_then(|r| String::from_utf8_lossy(&r.value).lines().find_map(|l| l.strip_prefix("Xft.dpi:")?.trim().parse::<f32>().ok()));
                let mut x = X { c, root, window, other: None, scale: std::env::var("WINIT_X11_SCALE_FACTOR").ok().and_then(|v| v.parse().ok()).unwrap_or(dpi.map_or(1.0, |d| d / 96.0)) };
                // No window manager: give the window the keyboard, as one would.
                let _ = x.c.set_input_focus(InputFocus::PARENT, window, x11rb::CURRENT_TIME);
                let _ = x.c.flush();
                x.settle();
                Some(x)
            }
        }

        /// The client window named `title`, under `w`.
        fn find(c: &RustConnection, w: u32, title: &[u8]) -> Option<u32> {
            let name = c.get_property(false, w, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 256).ok()?.reply().ok()?;
            if name.value == title { return Some(w); }
            let tree = c.query_tree(w).ok()?.reply().ok()?;
            tree.children.iter().find_map(|&k| find(c, k, title))
        }

        impl Desk for X {
            fn name(&self) -> &'static str { "X11" }
            fn origin(&mut self) -> Option<(i32, i32)> {
                let t = self.c.translate_coordinates(self.window, self.root, 0, 0).ok()?.reply().ok()?;
                Some((i32::from(t.dst_x), i32::from(t.dst_y)))
            }
            fn scale(&self) -> f32 { self.scale }
            fn monitors(&mut self) -> Vec<[i32; 4]> {
                let mons: Vec<[i32; 4]> = self.c.randr_get_monitors(self.root, true).ok().and_then(|r| r.reply().ok())
                    .map(|r| r.monitors.iter().map(|m| [i32::from(m.x), i32::from(m.y), i32::from(m.width), i32::from(m.height)]).collect()).unwrap_or_default();
                let wa = self.c.intern_atom(false, b"_NET_WORKAREA").ok().and_then(|r| r.reply().ok()).map(|r| r.atom);
                let work = wa.and_then(|a| self.c.get_property(false, self.root, a, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok())
                    .and_then(|r| { let v: Vec<u32> = r.value32()?.collect(); (v.len() == 4).then(|| [v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32]) });
                mons.into_iter().map(|m| match work {
                    Some(w) => {
                        let (x0, y0, x1, y1) = (m[0].max(w[0]), m[1].max(w[1]), (m[0] + m[2]).min(w[0] + w[2]), (m[1] + m[3]).min(w[1] + w[3]));
                        if x1 > x0 && y1 > y0 { [x0, y0, x1 - x0, y1 - y0] } else { m }
                    }
                    None => m,
                }).collect()
            }
            fn pointer(&mut self, x: i32, y: i32) {
                let _ = self.c.xtest_fake_input(6, 0, 0, self.root, x as i16, y as i16, 0);
                let _ = self.c.flush();
            }
            fn button(&mut self, button: u8, down: bool) {
                let _ = self.c.xtest_fake_input(if down { 4 } else { 5 }, button, 0, self.root, 0, 0, 0);
                let _ = self.c.flush();
            }
            fn key(&mut self, name: &str) {
                let sym = match name { "Escape" => 0xff1b, "space" => 0x20, "Tab" => 0xff09, "Down" => 0xff54, "a" => 0x61, _ => return };
                let (min, max) = (self.c.setup().min_keycode, self.c.setup().max_keycode);
                let Some(map) = self.c.get_keyboard_mapping(min, max - min + 1).ok().and_then(|r| r.reply().ok()) else { return };
                let per = map.keysyms_per_keycode as usize;
                let Some(i) = map.keysyms.iter().position(|&k| k == sym) else { return };
                let code = min + (i / per) as u8;
                let _ = self.c.xtest_fake_input(2, code, 0, self.root, 0, 0, 0);
                let _ = self.c.flush();
                sleep_ms(30);
                let _ = self.c.xtest_fake_input(3, code, 0, self.root, 0, 0, 0);
                self.settle();
            }
            fn move_window(&mut self, h: &AppHandle<State>, at: (i32, i32)) -> bool {
                h.set_position(at);
                sleep_ms(300);
                true
            }
            fn steal_focus(&mut self) -> bool {
                let Ok(w) = self.c.generate_id() else { return false };
                let aux = CreateWindowAux::new().background_pixel(0x334455);
                let _ = self.c.create_window(x11rb::COPY_DEPTH_FROM_PARENT, w, self.root, 0, 0, 80, 60, 0, WindowClass::INPUT_OUTPUT, x11rb::COPY_FROM_PARENT, &aux);
                let _ = self.c.map_window(w);
                self.settle();
                sleep_ms(100);
                let _ = self.c.set_input_focus(InputFocus::PARENT, w, x11rb::CURRENT_TIME);
                self.settle();
                self.other = Some(w);
                true
            }
            fn return_focus(&mut self) {
                if let Some(w) = self.other.take() { let _ = self.c.destroy_window(w); }
                let _ = self.c.set_input_focus(InputFocus::PARENT, self.window, x11rb::CURRENT_TIME);
                self.settle();
            }
            fn hold_grab(&mut self, on: bool) -> bool {
                if on {
                    let r = self.c.grab_pointer(false, self.root, EventMask::BUTTON_PRESS, GrabMode::ASYNC, GrabMode::ASYNC, x11rb::NONE, x11rb::NONE, x11rb::CURRENT_TIME)
                        .ok().and_then(|r| r.reply().ok());
                    r.is_some_and(|r| r.status == x11rb::protocol::xproto::GrabStatus::SUCCESS)
                } else {
                    let _ = self.c.ungrab_pointer(x11rb::CURRENT_TIME);
                    self.settle();
                    true
                }
            }
            fn settle(&mut self) { let _ = self.c.sync(); }
            fn shot(&mut self) -> Option<(usize, usize, Vec<u8>, f32)> {
                let g = self.c.get_geometry(self.root).ok()?.reply().ok()?;
                let (w, h) = (usize::from(g.width), usize::from(g.height));
                let img = self.c.get_image(ImageFormat::Z_PIXMAP, self.root, 0, 0, g.width, g.height, !0).ok()?.reply().ok()?;
                // Depth 24 in 32-bit pixels, BGRX.
                if img.data.len() < w * h * 4 { return None; }
                let rgb = img.data.as_chunks::<4>().0.iter().take(w * h).flat_map(|p| [p[2], p[1], p[0]]).collect();
                Some((w, h, rgb, 1.0))
            }
        }
    }

    // Wayland -------------------------------------------------------------------------------

    mod wl {
        use super::*;

        /// Wayland: a virtual pointer and keyboard through the helper daemon in `POPUP_PROBE_WLDEV`
        /// (it reads one command a line), and the window's place through sway's IPC with the
        /// helper in `POPUP_PROBE_WLINJ`.
        pub(super) struct Wl { helper: String, output: [i32; 4], dev: Option<(std::process::Child, mpsc::Receiver<String>)> }

        impl Wl {
            pub(super) fn new() -> Wl {
                let helper = std::env::var("POPUP_PROBE_WLINJ").unwrap_or_else(|_| "pwlinj".into());
                let output = std::env::var("POPUP_PROBE_OUTPUT").ok().map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<i32>>())
                    .filter(|v| v.len() == 4).map_or([0, 0, 1280, 800], |v| [v[0], v[1], v[2], v[3]]);
                // The pointer's extent: every output (`POPUP_PROBE_EXTENT`), else the first.
                let extent = std::env::var("POPUP_PROBE_EXTENT").unwrap_or_else(|_| format!("{},{}", output[2], output[3]));
                let dev = std::env::var("POPUP_PROBE_WLDEV").ok().and_then(|path| {
                    let mut child = std::process::Command::new(path).arg(extent)
                        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().ok()?;
                    // Its answers come through a thread, so a helper that stops answering costs a
                    // timeout, not the run.
                    let out = std::io::BufReader::new(child.stdout.take()?);
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        use std::io::BufRead;
                        for line in out.lines() { if tx.send(line.unwrap_or_default()).is_err() { break; } }
                    });
                    Some((child, rx))
                });
                sleep_ms(300);
                Wl { helper, output, dev }
            }
            fn run(&self, args: &[String]) -> String {
                std::process::Command::new(&self.helper).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
            }
            fn dev(&mut self, line: String) {
                use std::io::Write;
                let Some((child, out)) = self.dev.as_mut() else { return };
                if let Some(stdin) = child.stdin.as_mut() { let _ = writeln!(stdin, "{line}"); let _ = stdin.flush(); }
                if out.recv_timeout(Duration::from_secs(3)).is_err() { println!("probe: the input helper did not answer `{line}` in 3 s"); }
            }
        }

        impl Drop for Wl {
            fn drop(&mut self) { if let Some((child, _)) = self.dev.as_mut() { let _ = child.kill(); } }
        }

        impl Desk for Wl {
            fn name(&self) -> &'static str { "Wayland" }
            /// The content top-left in logical pixels, from the compositor's IPC.
            fn origin(&mut self) -> Option<(i32, i32)> {
                let out = self.run(&["origin:Popup host probe".into()]);
                let v: Vec<i32> = out.trim().split(',').filter_map(|n| n.parse().ok()).collect();
                (v.len() == 2).then(|| (v[0], v[1]))
            }
            /// Wayland positions are logical: one unit a point.
            fn scale(&self) -> f32 { 1.0 }
            fn monitors(&mut self) -> Vec<[i32; 4]> { vec![self.output] }
            fn pointer(&mut self, x: i32, y: i32) { self.dev(format!("move:{x},{y}")); }
            fn button(&mut self, button: u8, down: bool) {
                match (button, down) {
                    (4, true) => self.dev("wheel:-1".into()),
                    (5, true) => self.dev("wheel:1".into()),
                    (4 | 5, false) => {}
                    (b, true) => self.dev(format!("down:{b}")),
                    (b, false) => self.dev(format!("up:{b}")),
                }
            }
            fn key(&mut self, name: &str) { self.dev(format!("key:{}", if name == "space" { "Space" } else { name })); }
            fn move_window(&mut self, _: &AppHandle<State>, at: (i32, i32)) -> bool {
                let ok = !self.run(&[format!("place:Popup host probe:{},{}", at.0, at.1)]).contains("fail");
                sleep_ms(300);
                ok
            }
            fn steal_focus(&mut self) -> bool { !self.run(&["steal".into()]).contains("fail") }
            fn return_focus(&mut self) { self.run(&["unsteal:Popup host probe".into()]); }
            fn hold_grab(&mut self, _: bool) -> bool { false }
            /// The first output through `pwkey shot:` (wlr-screencopy), in buffer pixels.
            fn shot(&mut self) -> Option<(usize, usize, Vec<u8>, f32)> {
                let path = std::env::temp_dir().join(format!("popup-probe-shot-{}.ppm", std::process::id()));
                let tool = std::env::var("POPUP_PROBE_WLSHOT").unwrap_or_else(|_| "pwkey".into());
                std::process::Command::new(tool).arg(format!("shot:{}", path.display())).output().ok()?;
                let data = std::fs::read(&path).ok()?;
                let _ = std::fs::remove_file(&path);
                let mut parts = data.splitn(4, |&b| b == b'\n');
                let (_, size, _) = (parts.next()?, parts.next()?, parts.next()?);
                let px = parts.next()?.to_vec();
                let v: Vec<usize> = std::str::from_utf8(size).ok()?.split_whitespace().filter_map(|n| n.parse().ok()).collect();
                let (w, h) = (*v.first()?, *v.get(1)?);
                Some((w, h, px, w as f32 / self.output[2] as f32))
            }
        }
    }
}
