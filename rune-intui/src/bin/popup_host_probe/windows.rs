//! The Windows half of `popup_host_probe`: measures the Windows popup host
//! (`rune-popup-windows.patch`, watched through `rune-popup-probe.patch`).
//!
//! It opens a 720x360 pt window and drives it from a second thread. It finds its own windows
//! with `EnumWindows` (this process only) and reads them with Win32. It prints:
//!
//! 1. Placement with `popup_api::place`: the owner is moved (by the probe, with `SetWindowPos`
//!    on its own window) so the anchor is in the middle of the work area, then 10 px from each
//!    edge. For each case: the popup window's rect when it was shown against the rect the rules
//!    give (worked out here on their own, in physical pixels), and the first-frame checks.
//! 2. Open and close latency, from the state change to `ShowWindow` and to the close.
//! 3. Following owner moves: 31 programmatic moves of a popup that is not dismissed (no
//!    `place`), and one move of a placed popup, which must be dismissed (`ParentMoved`).
//! 4. Input, posted to the popup window itself (`PostMessageW`): a move (hover), a press and
//!    release on an item, a wheel notch.
//! 5. Dismissal: a press in the parent, a press on its title bar, Escape (all posted to the
//!    probe's own window), and the parent losing activation to another process (a copy of the
//!    probe started with `--other-app`, which shows a window and asks for the foreground).
//! 6. Memory: working set and private bytes for 1, 2 and 3 popups, at show and 2 s later.
//! 7. Owner recreation: hide and show (`App::release_gpu_when_closed`).
//!
//! With `--real-input` it also clicks a popup item with `SendInput`, but only when the probe's
//! own window is the foreground window and the point is on its own popup window.

use rune::native_popup_probe::{self as probe, WinStep};
use rune::runtime::popup_api::{self, Anchor, DismissReason, Placement, PopupEvent, PopupPosition, PopupRequest};
use rune::{App as RuneApp, AppHandle, AppSpec, Color, Cx, El, Tx, el, text};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, GetPixel, ReleaseDC, SRCCOPY, SelectObject};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VK_DOWN, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WINDOW: (f32, f32) = (720.0, 360.0);
const ANCHOR: [f32; 4] = [300.0, 160.0, 120.0, 28.0];
const POPUP: (f32, f32) = (220.0, 200.0);
const GAP: f32 = 2.0;
const ITEMS: usize = 6;
const ITEM_H: f32 = 28.0;
const TITLE: &str = "Popup host probe";

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Mode {
    #[default]
    None,
    /// `n` popups at fixed rects (no `place`): they are never dismissed.
    Fixed(usize),
    /// One popup placed with `popup_api::place`, of this size.
    Placed([f32; 2]),
    /// The same, `reactive`: it stays open when the owner moves.
    Reactive([f32; 2]),
}

#[derive(Default)]
struct State {
    mode: Mode,
    events: Vec<String>,
    placement: Option<Placement>,
    dismissed: Vec<DismissReason>,
    pressed: Vec<usize>,
    hovered: Vec<usize>,
    wheel: f32,
    window_presses: u32,
    /// The anchor rect in window points (`None`: `ANCHOR`).
    anchor: Option<[f32; 4]>,
    /// Keys the popup's focusable item saw, and keys the window's root saw.
    item_keys: Vec<String>,
    window_keys: Vec<String>,
    /// The wheel the window's root saw (outside the popup).
    window_wheel: f32,
}

fn grey(v: f32) -> Color { Color { r: v, g: v, b: v, a: 1.0 } }

fn items(w: f32, tag: usize) -> Vec<El> {
    (0..ITEMS).map(move |k| el().size(w - 16.0, ITEM_H - 4.0).fill(grey(if k % 2 == 0 { 0.30 } else { 0.26 }))
        .key(format!("pitem{tag}-{k}")).focusable(k == 0)
        .on_key(|s: &mut State, e: &rune::KeyEvent, _| { s.item_keys.push(format!("{:?}", e.key)); true })
        .on_press(move |s: &mut State| s.pressed.push(tag * 100 + k))
        .on_hover(move |s: &mut State| s.hovered.push(tag * 100 + k))
        .child(text(format!("Item {k}")).color(grey(0.9)))).collect()
}

fn body(r: [f32; 4], name: &str, tag: usize) -> El {
    el().absolute(r[0], r[1]).size(r[2], r[3]).fill(grey(0.17)).radius(6.0).border(1.0, grey(0.4))
        .on_wheel(|s: &mut State, e, _| { s.wheel += e.dy; true })
        .child(rune::col().absolute(8.0, 8.0).gap(4.0).children(items(r[2], tag)))
        .native_popup(name)
}

fn fixed_rect(i: usize) -> [f32; 4] { [20.0 + i as f32 * 230.0, ANCHOR[1] + ANCHOR[3] + GAP, POPUP.0, POPUP.1] }

fn on_popup(s: &mut State, name: &str, e: PopupEvent, _: &mut Tx) {
    s.events.push(format!("{name}: {e:?}"));
    match e {
        PopupEvent::Placed(p) => s.placement = Some(p),
        PopupEvent::Dismissed(why) => { s.dismissed.push(why); s.mode = Mode::None; }
        PopupEvent::InWindow => {}
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let anchor = s.anchor.unwrap_or(ANCHOR);
    let mut root = el().size(WINDOW.0, WINDOW.1).fill(grey(0.12))
        .on_press(|s: &mut State| s.window_presses += 1)
        .on_wheel(|s: &mut State, e, _| { s.window_wheel += e.dy; true })
        .on_key(|s: &mut State, e: &rune::KeyEvent, _| { s.window_keys.push(format!("{:?}", e.key)); false })
        .child(el().absolute(anchor[0], anchor[1]).size(anchor[2], anchor[3]).fill(grey(0.35)).radius(4.0).child(text("Anchor").color(grey(0.95))));
    match s.mode {
        Mode::None => {}
        Mode::Fixed(n) => { root = root.children((0..n).map(|i| body(fixed_rect(i), &format!("p{i}"), i))); }
        Mode::Placed(size) | Mode::Reactive(size) => {
            let position = PopupPosition { reactive: matches!(s.mode, Mode::Reactive(_)), ..PopupPosition::below(GAP) };
            let req = PopupRequest::new(Anchor::Rect(anchor), position, size);
            if let Some(p) = popup_api::place(cx, "combo", &req, Some(on_popup)) {
                root = root.child(body(p.rect, "combo", 9));
            }
        }
    }
    root
}

static READY: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicU64 = AtomicU64::new(0);
static STEPS: Mutex<Vec<WinStep>> = Mutex::new(Vec::new());

pub fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.iter().any(|a| a == "--other-app") { other_app(); return; }
    let real = argv.iter().any(|a| a == "--real-input");
    let value = |flag: &str| argv.iter().position(|a| a == flag).and_then(|i| argv.get(i + 1)).cloned();
    let opts = Opts {
        real,
        touch: argv.iter().any(|a| a == "--touch"),
        on: value("--on").and_then(|v| v.parse().ok()),
        only: value("--only").map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect()),
        dump: value("--dump"),
        rounds: value("--rounds").and_then(|v| v.parse().ok()).unwrap_or(10),
    };
    probe::enable(true);
    let spec = AppSpec::new(TITLE, WINDOW, State::default, view);
    let mut app = RuneApp::new(spec).release_gpu_when_closed().on_ready(|_| READY.store(true, Ordering::Release)).args(Vec::<String>::new());
    // `--directwrite`: text from DirectWrite's glyph masks instead of the default (Windfoil,
    // drawn from outlines), to tell whether the popups' missing labels come from outline glyphs.
    if argv.iter().any(|a| a == "--directwrite") { app = app.font_smoothing(rune::FontSmoothing::DirectWrite); }
    let handle = app.handle();
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drive(&handle, &opts)));
        if result.is_err() { println!("probe: the driver panicked"); }
        handle.quit();
    });
    app.run();
}

// Win32 helpers ------------------------------------------------------------------------------

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn title_of(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// This process's top-level windows.
fn own_windows() -> Vec<usize> {
    unsafe extern "system" fn each(h: HWND, data: LPARAM) -> BOOL {
        let out = unsafe { &mut *(data as *mut Vec<usize>) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if pid == unsafe { GetCurrentProcessId() } { out.push(h as usize); }
        1
    }
    let mut v: Vec<usize> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut v as *mut _ as LPARAM) };
    v
}

fn owner() -> Option<HWND> {
    own_windows().into_iter().map(|h| h as HWND).find(|&h| title_of(h) == TITLE && class_of(h) != "RunePopup" && unsafe { IsWindowVisible(h) } != 0)
}

/// This process's popup windows: handle, rect, visible, owner.
fn popups() -> Vec<(usize, [i32; 4], bool, usize)> {
    own_windows().into_iter().map(|h| h as HWND).filter(|&h| class_of(h) == "RunePopup")
        .map(|h| (h as usize, rect(h), unsafe { IsWindowVisible(h) } != 0, unsafe { GetWindow(h, GW_OWNER) } as usize)).collect()
}

fn rect(h: HWND) -> [i32; 4] {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(h, &mut r) };
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}

fn client_origin(h: HWND) -> [i32; 2] {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { ClientToScreen(h, &mut p) };
    [p.x, p.y]
}

fn scale_of(h: HWND) -> f32 { unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h) as f32 / 96.0 } }

/// The work area of the display that holds `h`, in physical pixels.
fn work_area(h: HWND) -> [i32; 4] {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info) };
    let w = info.rcWork;
    [w.left, w.top, w.right - w.left, w.bottom - w.top]
}

fn displays() -> Vec<String> {
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let out = unsafe { &mut *(data as *mut Vec<String>) };
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        unsafe { GetMonitorInfoW(m, &mut info) };
        let (mut x, mut y) = (0, 0);
        unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(m, windows_sys::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut x, &mut y) };
        let (r, w) = (info.rcMonitor, info.rcWork);
        out.push(format!("monitor [{}, {}, {}, {}] work [{}, {}, {}, {}] scale {:.2}{}", r.left, r.top, r.right - r.left, r.bottom - r.top,
            w.left, w.top, w.right - w.left, w.bottom - w.top, x as f32 / 96.0, if info.dwFlags & 1 != 0 { " primary" } else { "" }));
        1
    }
    let mut v: Vec<String> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut v as *mut _ as LPARAM) };
    v
}

/// Moves the owner so its client area starts at `at` (physical pixels). `SetWindowPos` from this
/// thread waits for the UI thread to handle the move.
fn move_client_to(h: HWND, at: [i32; 2]) {
    let (r, o) = (rect(h), client_origin(h));
    let (fx, fy) = (o[0] - r[0], o[1] - r[1]);
    unsafe { SetWindowPos(h, std::ptr::null_mut(), at[0] - fx, at[1] - fy, 0, 0, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE) };
}

fn memory() -> (f64, f64) {
    let mut c: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, c.cb) };
    (c.WorkingSetSize as f64 / 1048576.0, c.PrivateUsage as f64 / 1048576.0)
}

/// The colour of the screen pixel at `p`, read from a 1x1 copy (the probe's own popup only).
fn pixel(p: [i32; 2]) -> u32 {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, 1, 1);
        let old = SelectObject(dc, bmp);
        BitBlt(dc, 0, 0, 1, 1, screen, p[0], p[1], SRCCOPY);
        let c = GetPixel(dc, 0, 0);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        c
    }
}

fn lparam(x: i32, y: i32) -> LPARAM { ((y as u16 as u32) << 16 | x as u16 as u32) as LPARAM }

fn post(h: HWND, msg: u32, wparam: usize, l: LPARAM) { unsafe { PostMessageW(h, msg, wparam, l) }; }

// Driving -------------------------------------------------------------------------------------

fn sleep_ms(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }

fn on_main<T: Send + 'static>(h: &AppHandle<State>, f: impl FnOnce(&mut State) -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    h.update_if(move |s, _| { let _ = tx.send(f(s)); false });
    rx.recv_timeout(Duration::from_secs(5)).ok()
}

fn set_mode(h: &AppHandle<State>, mode: Mode) {
    h.update(move |s, _| { ASKED.store(probe::now_ms().to_bits(), Ordering::Release); s.mode = mode; });
}

fn asked() -> f64 { f64::from_bits(ASKED.load(Ordering::Acquire)) }

fn steps() -> Vec<WinStep> {
    let mut all = STEPS.lock().unwrap();
    all.extend(probe::take_win_steps());
    all.clone()
}

fn clear_steps() { steps(); STEPS.lock().unwrap().clear(); }

fn wait_for(timeout_ms: u64, done: impl Fn() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_millis(timeout_ms) {
        if done() { return true; }
        sleep_ms(2);
    }
    done()
}

fn step<'a>(all: &'a [WinStep], name: &str, what: &str) -> Option<&'a WinStep> { all.iter().find(|s| s.name == name && s.what == what) }

fn shown(name: &'static str) -> impl Fn() -> bool { move || step(&steps(), name, "shown").is_some() }

fn close(h: &AppHandle<State>) -> Option<f64> {
    clear_steps();
    set_mode(h, Mode::None);
    let ok = wait_for(3000, || popups().is_empty());
    let t = asked();
    let gone = steps().iter().filter(|s| s.what == "closing").map(|s| s.ms).fold(None, |a: Option<f64>, m| Some(a.map_or(m, |a| a.max(m))));
    if !ok { println!("  close: a popup window is still there after 3 s"); }
    gone.map(|g| g - t)
}

/// What to run. `--on <scale>` first moves the owner to the display of that scale; `--only 1,8`
/// runs those sections (default 1 to 7); `--dump <dir>` saves captures of the probe's own popup
/// windows as BMP files; `--touch` (with `--real-input`) runs section 10.
#[derive(Clone, Default)]
struct Opts { real: bool, touch: bool, on: Option<f32>, only: Option<Vec<u32>>, dump: Option<String>, rounds: usize }

impl Opts { fn runs(&self, n: u32) -> bool { self.only.as_ref().map_or(n <= 7, |v| v.contains(&n)) } }

static DUMP: Mutex<Option<String>> = Mutex::new(None);

fn drive(h: &AppHandle<State>, opts: &Opts) {
    let real = opts.real;
    *DUMP.lock().unwrap() = opts.dump.clone();
    let start = Instant::now();
    while !READY.load(Ordering::Acquire) {
        if start.elapsed() > Duration::from_secs(30) { println!("probe: the window never became ready"); return; }
        sleep_ms(20);
    }
    sleep_ms(500);
    let Some(o) = owner() else { println!("probe: no owner window found"); return };
    println!("# popup_host_probe (Windows)");
    for d in displays() { println!("display: {d}"); }
    let fg = unsafe { GetForegroundWindow() };
    println!("owner: rect {:?} client origin {:?} scale {:.2}; foreground is the owner: {}", rect(o), client_origin(o), scale_of(o), fg == o);
    if let Some(scale) = opts.on {
        put_on(o, scale);
        println!("owner moved to the {scale}x display: rect {:?} client origin {:?} scale {:.2}; foreground is the owner: {}", rect(o), client_origin(o),
            scale_of(o), unsafe { GetForegroundWindow() } == o);
    }
    if opts.runs(1) { placement(h, o); }
    if opts.runs(2) { latency(h, o, opts.rounds); }
    if opts.runs(3) { follow(h, o); }
    if opts.runs(4) { input(h, o, real); }
    if opts.runs(5) { dismissal(h, o); }
    if opts.runs(6) { cost(h); }
    if opts.runs(7) { recreation(h); }
    if opts.runs(8) { mixed_edges(h, o); }
    if opts.runs(9) { across(h, o); }
    if opts.runs(10) { if real && opts.touch { touch(h, o); } else { println!("\n## 10. Touch: not run (needs --real-input --touch)"); } }
    println!("\n# done");
}

/// One display, in physical desktop pixels.
#[derive(Clone, Copy, Debug)]
struct Disp { mon: [i32; 4], work: [i32; 4], scale: f32, primary: bool }

/// Every display, primary first.
fn disps() -> Vec<Disp> {
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let out = unsafe { &mut *(data as *mut Vec<Disp>) };
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        unsafe { GetMonitorInfoW(m, &mut info) };
        let (mut x, mut y) = (96, 96);
        unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(m, windows_sys::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut x, &mut y) };
        let (r, w) = (info.rcMonitor, info.rcWork);
        out.push(Disp { mon: [r.left, r.top, r.right - r.left, r.bottom - r.top], work: [w.left, w.top, w.right - w.left, w.bottom - w.top],
            scale: x as f32 / 96.0, primary: info.dwFlags & 1 != 0 });
        1
    }
    let mut v: Vec<Disp> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut v as *mut _ as LPARAM) };
    v.sort_by_key(|d| !d.primary);
    v
}

fn disp_of_scale(scale: f32) -> Option<Disp> { disps().into_iter().find(|d| (d.scale - scale).abs() < 0.01) }

/// Where the rules put a `below(GAP)` popup of `size` points under `anchor` (window points),
/// worked out here on their own in physical pixels: the display whose work area holds the
/// anchor point (else the one the anchor overlaps most, else the primary), the popup at that
/// display's scale, flip above if it does not fit below and does above, slide into the work
/// area horizontally, then cut it to the work area vertically. Also the display's scale.
fn expected(o: HWND, anchor: [f32; 4], size: [f32; 2]) -> ([i32; 4], String, f32) {
    let s = scale_of(o);
    let c = client_origin(o);
    let px = |v: f32| (v * s).round() as i32;
    let (ax, aw) = (c[0] + px(anchor[0]), px(anchor[2]));
    let (gy, gh) = (c[1] + px(anchor[1] - GAP), px(anchor[3] + 2.0 * GAP));
    let point = [ax, gy + gh];
    let all = disps();
    let inside = |w: [i32; 4]| point[0] >= w[0] && point[0] < w[0] + w[2] && point[1] >= w[1] && point[1] < w[1] + w[3];
    let overlap = |w: [i32; 4]| {
        let x = ((ax + aw).min(w[0] + w[2]) - ax.max(w[0])).max(0) as i64;
        let y = ((gy + gh).min(w[1] + w[3]) - gy.max(w[1])).max(0) as i64;
        x * y
    };
    let d = all.iter().find(|d| inside(d.work)).or_else(|| all.iter().filter(|d| overlap(d.work) > 0).max_by_key(|d| overlap(d.work)))
        .or(all.first()).copied().unwrap_or(Disp { mon: [0; 4], work: [-100000, -100000, 200000, 200000], scale: s, primary: true });
    let wk = d.work;
    let (w, mut h) = ((size[0] * d.scale).round() as i32, (size[1] * d.scale).round() as i32);
    let (top, bottom, left, right) = (wk[1], wk[1] + wk[3], wk[0], wk[0] + wk[2]);
    let mut rule = Vec::new();
    let mut y = gy + gh;
    if y + h > bottom {
        let above = gy - h;
        if above >= top { y = above; rule.push("flipped above"); }
    }
    let mut x = ax;
    if x + w > right { x = right - w; rule.push("slid left"); }
    if x < left { x = left; rule.push("slid right"); }
    if y + h > bottom { h = bottom - y; rule.push("cut shorter"); }
    if rule.is_empty() { rule.push("below"); }
    ([x, y, w, h], format!("{} on the {}x display", rule.join(", "), d.scale), d.scale)
}

/// Moves the owner to the middle of the display of `scale`. A move to a display of another
/// scale changes the owner's size (`WM_DPICHANGED`), so it moves it again.
fn put_on(o: HWND, scale: f32) {
    let Some(d) = disp_of_scale(scale) else { println!("no {scale}x display"); return };
    for _ in 0..3 {
        let s = scale_of(o);
        let w = d.work;
        move_client_to(o, [w[0] + w[2] / 2 - (WINDOW.0 * s) as i32 / 2, w[1] + w[3] / 2 - (WINDOW.1 * s) as i32 / 2]);
        sleep_ms(300);
    }
}

/// A copy of the screen inside `r` (physical pixels), top row first, 0x00RRGGBB. Only ever
/// called with the rect of one of the probe's own popup windows.
fn capture(r: [i32; 4]) -> Vec<u32> {
    let (w, h) = (r[2].max(1), r[3].max(1));
    let mut buf = vec![0u32; (w * h) as usize];
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp);
        BitBlt(dc, 0, 0, w, h, screen, r[0], r[1], SRCCOPY);
        SelectObject(dc, old);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1,
            biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        GetDIBits(dc, bmp, 0, h as u32, buf.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
    buf
}

/// Saves a capture as a 32-bit top-down BMP in the `--dump` directory.
fn dump(name: &str, w: i32, h: i32, px: &[u32]) {
    let Some(dir) = DUMP.lock().unwrap().clone() else { return };
    let mut b: Vec<u8> = Vec::new();
    let size = 54 + px.len() as u32 * 4;
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&size.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&(-h).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&[0; 24]);
    for p in px { b.extend_from_slice(&p.to_le_bytes()); }
    let _ = std::fs::create_dir_all(&dir);
    let path = format!("{dir}\\{name}.bmp");
    match std::fs::write(&path, b) { Ok(()) => println!("  saved {path}"), Err(e) => println!("  could not save {path}: {e}") }
}

/// What a capture of the probe's popup shows of its scale: the width of its left border on the
/// middle row (1 pt), and the top and height of item 0 on the middle column (8 pt and 24 pt).
fn layout_check(name: &str, r: [i32; 4]) -> String {
    // After the popup root's entrance fade (0.2 s).
    sleep_ms(350);
    let px = capture(r);
    let (w, h) = (r[2], r[3]);
    dump(name, w, h, &px);
    let g = |x: i32, y: i32| (px[(y * w + x) as usize] & 0xff) as i32;
    let row = h / 2;
    let border = (0..w.min(12)).take_while(|&x| g(x, row) >= 0x90).count();
    let col = w / 2;
    let is_item = |v: i32| (v - 0x95).abs() <= 10;
    let top = (0..h).find(|&y| is_item(g(col, y)));
    let height = top.map(|t| (t..h).take_while(|&y| is_item(g(col, y))).count());
    let first: Vec<String> = (0..w.min(6)).map(|x| format!("{:02x}", g(x, row))).collect();
    // The label "Item 0" (grey 0.9): bright pixels inside item 0's band.
    let text = top.zip(height).map_or(0, |(t, hh)| (t..(t + hh as i32).min(h)).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| g(x, y) >= 0xc8).count());
    format!("border {border} px [{}], item 0 top {top:?} px, height {height:?} px, label pixels {text}", first.join(" "))
}

fn popup_dpi(hwnd: usize) -> f32 { unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd as HWND) as f32 / 96.0 } }

fn placement(h: &AppHandle<State>, o: HWND) {
    println!("\n## 1. Placement (popup_api::place, PopupPosition::below({GAP}), {}x{} pt)", POPUP.0, POPUP.1);
    println!("owner scale {:.2}, its display's work area {:?}", scale_of(o), work_area(o));
    println!("case | owner client origin | expected (px) | rule | shown at (px) | Placed rect (pt) | flipped_y | Placed scale | popup window DPI scale | presents before show | rect at make = rect at show | ok | capture");
    let wk = work_area(o);
    let s = scale_of(o);
    let px = |v: f32| (v * s).round() as i32;
    let (anchor_x, anchor_y) = (px(ANCHOR[0]), px(ANCHOR[1]));
    let (aw, ah) = (px(ANCHOR[2]), px(ANCHOR[3]));
    let mid = [wk[0] + wk[2] / 2 - anchor_x - aw / 2, wk[1] + wk[3] / 2 - anchor_y - ah / 2];
    let tall = [POPUP.0, (wk[3] as f32 / s) * 0.8];
    let cases: Vec<(&str, [i32; 2], [f32; 2])> = vec![
        ("middle", mid, [POPUP.0, POPUP.1]),
        ("bottom edge", [mid[0], wk[1] + wk[3] - 10 - anchor_y - ah], [POPUP.0, POPUP.1]),
        ("right edge", [wk[0] + wk[2] - 10 - anchor_x - aw, mid[1]], [POPUP.0, POPUP.1]),
        ("bottom-right corner", [wk[0] + wk[2] - 10 - anchor_x - aw, wk[1] + wk[3] - 10 - anchor_y - ah], [POPUP.0, POPUP.1]),
        ("left edge (anchor 10 px off it)", [wk[0] - 10 - anchor_x, mid[1]], [POPUP.0, POPUP.1]),
        ("top edge", [mid[0], wk[1] + 10 - anchor_y], [POPUP.0, POPUP.1]),
        ("taller than either side", mid, tall),
    ];
    for (name, at, size) in cases {
        let _ = close(h);
        move_client_to(o, at);
        sleep_ms(150);
        let (want, rule, want_scale) = expected(o, ANCHOR, size);
        clear_steps();
        on_main(h, |s| { s.placement = None; s.events.clear(); });
        set_mode(h, Mode::Placed(size));
        if !wait_for(3000, shown("combo")) { println!("{name} | not shown in 3 s; events {:?}", on_main(h, |s| s.events.clone())); continue; }
        sleep_ms(100);
        let all = steps();
        let made = step(&all, "combo", "made").map(|s| s.rect);
        let showing = step(&all, "combo", "showing").cloned();
        let shown_at = step(&all, "combo", "shown").map(|s| s.rect).unwrap_or_default();
        let hidden_presents = all.iter().filter(|s| s.name == "combo" && s.what == "presented-hidden").count();
        let p = on_main(h, |s| s.placement).flatten();
        let first_ok = made == Some(shown_at) && showing.as_ref().is_some_and(|s| s.rect == shown_at);
        let pdpi = popups().first().map_or(0.0, |p| popup_dpi(p.0));
        let ok = shown_at == want && hidden_presents >= 1 && first_ok && p.is_some_and(|p| (p.scale - want_scale).abs() < 0.01);
        let cap = layout_check(&format!("placement-{}x-{}", scale_of(o), name.split(' ').next().unwrap_or("x")), shown_at);
        println!("{name} | {:?} | {:?} | {rule} | {:?} | {} | {} | {} | {pdpi} | {hidden_presents} | {first_ok} | {} | {cap}", client_origin(o), want, shown_at,
            p.map_or("none".into(), |p| format!("{:?}", p.rect)), p.is_some_and(|p| p.flipped_y), p.map_or(0.0, |p| p.scale), if ok { "yes" } else { "NO" });
    }
    // The pixels of the first frame: the probe's own popup only, in the middle of the work area.
    let _ = close(h);
    move_client_to(o, mid);
    sleep_ms(150);
    clear_steps();
    set_mode(h, Mode::Placed([POPUP.0, POPUP.1]));
    if wait_for(3000, shown("combo")) {
        let r = step(&steps(), "combo", "shown").map(|s| s.rect).unwrap_or_default();
        // Item 0 starts 8 pt in; read 4 pt into it, and the popup's own fill between items.
        let item = [r[0] + px(20.0), r[1] + px(12.0)];
        let t0 = Instant::now();
        let mut seen = Vec::new();
        for at in [0u64, 8, 16, 33, 50, 83, 133, 200, 300, 500] {
            while t0.elapsed() < Duration::from_millis(at) { std::thread::sleep(Duration::from_micros(500)); }
            seen.push(format!("{:.0} ms 0x{:06x}", t0.elapsed().as_secs_f64() * 1000.0, pixel(item)));
        }
        println!("first frame pixels at {item:?} (item 0, fill 0.30), from the moment the probe saw `shown`: {}", seen.join(", "));
        // The owner's own "Anchor" label, for comparison with the popup's item labels.
        let c = client_origin(o);
        let ar = [c[0] + anchor_x, c[1] + anchor_y, aw, ah];
        let cap = capture(ar);
        dump(&format!("owner-anchor-{}x", s), ar[2], ar[3], &cap);
        println!("owner's anchor label: bright pixels {}", cap.iter().filter(|p| (**p & 0xff) >= 0xc8).count());
    }
}

fn latency(h: &AppHandle<State>, o: HWND, rounds: usize) {
    println!("\n## 2. Open and close latency (ms, from the state change on the UI thread); owner scale {:.2}", scale_of(o));
    println!("round | make | first present (hidden) | GPU done, showing | shown | close");
    let wk = work_area(o);
    let s = scale_of(o);
    move_client_to(o, [wk[0] + wk[2] / 2 - (WINDOW.0 * s) as i32 / 2, wk[1] + wk[3] / 2 - (WINDOW.1 * s) as i32 / 2]);
    sleep_ms(150);
    let mut opens = Vec::new();
    let mut closes = Vec::new();
    for round in 0..rounds {
        let _ = close(h);
        clear_steps();
        set_mode(h, Mode::Placed([POPUP.0, POPUP.1]));
        if !wait_for(3000, shown("combo")) { println!("{round} | not shown"); continue; }
        let t = asked();
        let all = steps();
        let at = |what| step(&all, "combo", what).map_or(f64::NAN, |s| s.ms - t);
        sleep_ms(300);
        let c = close(h).unwrap_or(f64::NAN);
        println!("{round} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2}", at("making"), at("presented-hidden"), at("showing"), at("shown"), c);
        opens.push(at("shown"));
        closes.push(c);
    }
    let med = |v: &mut Vec<f64>| { v.sort_by(|a, b| a.total_cmp(b)); v.get(v.len() / 2).copied().unwrap_or(f64::NAN) };
    println!("open: first {:.2} ms, median {:.2} ms; close: median {:.2} ms", opens.first().copied().unwrap_or(f64::NAN), med(&mut opens.clone()), med(&mut closes));
}

fn follow(h: &AppHandle<State>, o: HWND) {
    println!("\n## 3. Following owner moves");
    let _ = close(h);
    clear_steps();
    set_mode(h, Mode::Fixed(1));
    if !wait_for(3000, shown("p0")) { println!("fixed popup not shown"); return; }
    let s = scale_of(o);
    let off = [(fixed_rect(0)[0] * s).round() as i32, (fixed_rect(0)[1] * s).round() as i32];
    let start = client_origin(o);
    let mut worst = 0;
    let mut lagged = 0;
    for k in 0..31 {
        let at = [start[0] + (k % 8) * 7 - 21, start[1] + (k % 5) * 5 - 10];
        move_client_to(o, at);
        // Right after SetWindowPos returns, before any frame.
        let c = client_origin(o);
        let p = popups().first().map(|p| p.1).unwrap_or_default();
        let d = ((p[0] - c[0] - off[0]).abs()).max((p[1] - c[1] - off[1]).abs());
        if d > 0 { lagged += 1; }
        worst = worst.max(d);
        sleep_ms(17);
    }
    println!("fixed popup (no place, never dismissed): 31 moves, popup off its place right after SetWindowPos returned in {lagged}, worst {worst} px");
    move_client_to(o, start);
    let _ = close(h);
    clear_steps();
    on_main(h, |s| s.dismissed.clear());
    set_mode(h, Mode::Placed([POPUP.0, POPUP.1]));
    if !wait_for(3000, shown("combo")) { println!("placed popup not shown"); return; }
    let t0 = Instant::now();
    move_client_to(o, [start[0] + 30, start[1] + 20]);
    let gone = wait_for(3000, || popups().is_empty());
    println!("placed popup, one move: dismissed {:?}, window gone: {gone} after {:.1} ms", on_main(h, |s| s.dismissed.clone()), t0.elapsed().as_secs_f64() * 1000.0);
    move_client_to(o, start);
    sleep_ms(100);
    // A reactive popup stays open and moves with the owner.
    let _ = close(h);
    clear_steps();
    on_main(h, |s| s.dismissed.clear());
    set_mode(h, Mode::Reactive([POPUP.0, POPUP.1]));
    if !wait_for(3000, shown("combo")) { println!("reactive popup not shown"); return; }
    let first = popups().first().map(|p| p.1).unwrap_or_default();
    let rel = [first[0] - start[0], first[1] - start[1]];
    let (mut worst, mut lagged) = (0, 0);
    for k in 0..31 {
        move_client_to(o, [start[0] + (k % 8) * 7 - 21, start[1] + (k % 5) * 5 - 10]);
        let c = client_origin(o);
        let p = popups().first().map(|p| p.1).unwrap_or_default();
        let d = ((p[0] - c[0] - rel[0]).abs()).max((p[1] - c[1] - rel[1]).abs());
        if d > 0 { lagged += 1; }
        worst = worst.max(d);
        sleep_ms(17);
    }
    sleep_ms(200);
    println!("reactive popup: 31 moves, off its place right after SetWindowPos returned in {lagged}, worst {worst} px; dismissed {:?}; still shown {}",
        on_main(h, |s| s.dismissed.clone()).unwrap_or_default(), popups().iter().any(|p| p.2));
    move_client_to(o, start);
    sleep_ms(100);
}

fn input(h: &AppHandle<State>, o: HWND, real: bool) {
    println!("\n## 4. Input on the popup window (posted to the popup window)");
    let _ = close(h);
    clear_steps();
    on_main(h, |s| { s.pressed.clear(); s.hovered.clear(); s.wheel = 0.0; s.window_presses = 0; s.dismissed.clear(); });
    set_mode(h, Mode::Placed([POPUP.0, POPUP.1]));
    if !wait_for(3000, shown("combo")) { println!("not shown"); return; }
    let Some(&(ph, r, _, owner_of)) = popups().first() else { return };
    let p = ph as HWND;
    let s = scale_of(o);
    println!("popup window owner is the probe window: {}; ex-style has NOACTIVATE|TOOLWINDOW|NOREDIRECTIONBITMAP: {}", owner_of == o as usize,
        { let st = unsafe { GetWindowLongPtrW(p, GWL_EXSTYLE) } as u32; st & (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP) == WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP });
    // Item 2's centre, in the popup's client pixels.
    let item = |k: usize| [(40.0 * s) as i32, ((8.0 + k as f32 * ITEM_H + 12.0) * s) as i32];
    let i2 = item(2);
    post(p, WM_MOUSEMOVE, 0, lparam(i2[0], i2[1]));
    sleep_ms(150);
    post(p, WM_LBUTTONDOWN, 1, lparam(i2[0], i2[1]));
    post(p, WM_LBUTTONUP, 0, lparam(i2[0], i2[1]));
    sleep_ms(150);
    post(p, WM_MOUSEWHEEL, (-120i16 as u16 as usize) << 16, lparam(r[0] + i2[0], r[1] + i2[1]));
    sleep_ms(150);
    // A drag out of the popup: press on item 3, move outside (below the popup), release there.
    let i3 = item(3);
    post(p, WM_LBUTTONDOWN, 1, lparam(i3[0], i3[1]));
    post(p, WM_MOUSEMOVE, 1, lparam(i3[0], r[3] + 40));
    post(p, WM_LBUTTONUP, 0, lparam(i3[0], r[3] + 40));
    sleep_ms(200);
    let (pressed, hovered, wheel, wp, dis) = on_main(h, |s| (s.pressed.clone(), s.hovered.clone(), s.wheel, s.window_presses, s.dismissed.clone())).unwrap_or_default();
    println!("hover: items entered {hovered:?} (want item 902 first); press+release on item 2: pressed {pressed:?} (want [902]: a press released outside its item does not count);");
    // As far as the window scrolls for a notch: the system's lines a notch times 100/3 points.
    let mut lines = 3u32;
    // SAFETY: writes one UINT.
    unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0) };
    println!("wheel one notch down: {wheel} pt (want {}, {lines} lines); window presses {wp} (want 0); dismissed {dis:?} (want none)", -(lines as f32 * (100.0 / 3.0)));
    if real {
        let fg = unsafe { GetForegroundWindow() };
        let pt = POINT { x: r[0] + item(1)[0], y: r[1] + item(1)[1] };
        let under = unsafe { WindowFromPoint(pt) };
        if fg != o || under != p {
            println!("real input: skipped: the foreground window is not the probe's ({}) or the point is not on its popup ({})", fg == o, under == p);
        } else {
            let n = send_click(pt);
            sleep_ms(200);
            println!("real input: SendInput click on item 1 sent {n}; pressed now {:?}; foreground still the owner: {}; dismissed {:?}",
                on_main(h, |s| s.pressed.clone()), unsafe { GetForegroundWindow() } == o, on_main(h, |s| s.dismissed.clone()));
            // The wheel: one notch towards the user (down, mouseData -120), then one away, then a
            // posted WM_MOUSEWHEEL of -120 again; each delta on its own. A message hook on the UI
            // thread says which window took each WM_MOUSEWHEEL, and with what delta.
            // SAFETY: a hook on the UI thread, which on_main runs on; it lives as long as the probe.
            let hooked = on_main(h, |_| unsafe { !SetWindowsHookExW(WH_GETMESSAGE, Some(wheel_hook), std::ptr::null_mut(), GetCurrentThreadId()).is_null() });
            println!("real input: wheel message hook installed: {hooked:?}; ReverseMouseWheelDirection: {}", reverse_wheel_setting());
            WHEELS.lock().unwrap().clear();
            for (what, data, real_one) in [("SendInput, notch down (-120)", -120i32, true), ("SendInput, notch up (+120)", 120, true), ("posted WM_MOUSEWHEEL, -120", -120, false)] {
                let w0 = on_main(h, |s| s.wheel).unwrap_or(0.0);
                if !safe_at(o, pt, p) { break; }
                if real_one { send(&[mouse_input(pt, MOUSEEVENTF_MOVE, 0)]); sleep_ms(50); send(&[mouse_input(pt, MOUSEEVENTF_WHEEL, data as u32)]); }
                else { post(p, WM_MOUSEWHEEL, (data as i16 as u16 as usize) << 16, lparam(pt.x, pt.y)); }
                sleep_ms(250);
                println!("real input: wheel {what} on the popup: {} pt (Rune: positive moves content down); {}", on_main(h, |s| s.wheel).unwrap_or(0.0) - w0, take_wheels(o, p));
            }
            // The same notch down over the owner, outside the popup: the window's own path.
            let c = client_origin(o);
            let s = scale_of(o);
            let wpt = POINT { x: c[0] + (20.0 * s) as i32, y: c[1] + (20.0 * s) as i32 };
            if safe_at(o, wpt, o) {
                let w0 = on_main(h, |s| s.window_wheel).unwrap_or(0.0);
                send(&[mouse_input(wpt, MOUSEEVENTF_MOVE, 0)]);
                sleep_ms(50);
                send(&[mouse_input(wpt, MOUSEEVENTF_WHEEL, (-120i32) as u32)]);
                sleep_ms(250);
                println!("real input: wheel SendInput, notch down (-120) on the owner outside the popup: window root got {} pt; {}", on_main(h, |s| s.window_wheel).unwrap_or(0.0) - w0, take_wheels(o, p));
            }
        }
        real_keys(h, o, p);
    }
    let _ = close(h);
}

/// `SendInput` mouse input at `pt` (physical desktop pixels).
fn mouse_input(pt: POINT, flags: u32, data: u32) -> INPUT {
    let (vx, vy, vw, vh) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    let nx = (pt.x - vx) * 65535 / (vw - 1);
    let ny = (pt.y - vy) * 65535 / (vh - 1);
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: nx, dy: ny, mouseData: data, dwFlags: flags | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, time: 0, dwExtraInfo: 0 } } }
}

fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } } }
}

/// Every `WM_MOUSEWHEEL` the probe's UI thread takes from its queue: the window and the delta.
static WHEELS: Mutex<Vec<(usize, i16)>> = Mutex::new(Vec::new());

/// A `WH_GETMESSAGE` hook on the UI thread that records its wheel messages in `WHEELS`.
unsafe extern "system" fn wheel_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam == PM_REMOVE as WPARAM {
        // SAFETY: for WH_GETMESSAGE, lparam points to the message being taken.
        let m = unsafe { &*(lparam as *const MSG) };
        if m.message == WM_MOUSEWHEEL { WHEELS.lock().unwrap().push((m.hwnd as usize, (m.wParam >> 16) as u16 as i16)); }
    }
    // SAFETY: passes the message on to the next hook.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// The wheel messages since the last call, as `window delta`, the window named `popup`,
/// `owner` or by its handle.
fn take_wheels(o: HWND, p: HWND) -> String {
    let all: Vec<_> = WHEELS.lock().unwrap().drain(..).collect();
    if all.is_empty() { return "no WM_MOUSEWHEEL".into(); }
    all.iter().map(|&(w, d)| {
        let name = if w == p as usize { "popup".to_string() } else if w == o as usize { "owner".to_string() } else { format!("window {w:#x}") };
        format!("WM_MOUSEWHEEL to the {name}, delta {d}")
    }).collect::<Vec<_>>().join("; ")
}

/// Windows 11's "Reverse scrolling direction" mouse setting: it turns real wheel input round
/// before any window sees it, and leaves posted messages alone.
fn reverse_wheel_setting() -> String {
    std::process::Command::new("reg").args(["query", r"HKCU\Control Panel\Mouse", "/v", "ReverseMouseWheelDirection"]).output().ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().last().map(str::to_owned))
        .unwrap_or_else(|| "not set".into())
}

fn send(inputs: &[INPUT]) -> u32 { unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) } }

fn send_click(pt: POINT) -> u32 { send(&[mouse_input(pt, MOUSEEVENTF_MOVE, 0), mouse_input(pt, MOUSEEVENTF_LEFTDOWN, 0), mouse_input(pt, MOUSEEVENTF_LEFTUP, 0)]) }

/// Whether synthetic input may go to `pt` now: the probe's owner is the foreground window and
/// the window under `pt` is `target`, one of the probe's own windows.
fn safe_at(o: HWND, pt: POINT, target: HWND) -> bool {
    let fg = unsafe { GetForegroundWindow() };
    let under = unsafe { WindowFromPoint(pt) };
    if fg != o || under != target {
        println!("  skipped: the foreground window is the probe's: {}; the window under {:?} is the target: {}", fg == o, (pt.x, pt.y), under == target);
        return false;
    }
    true
}

/// Keys and presses with `SendInput`, on the probe's own windows only: a key with the popup
/// open and the focus in the window, then with the focus moved to the popup's item, Escape, and
/// a click in the owner outside the popup.
fn real_keys(h: &AppHandle<State>, o: HWND, _p: HWND) {
    println!("real input (SendInput), owner scale {:.2}:", scale_of(o));
    let open = |h: &AppHandle<State>| {
        let _ = close(h);
        clear_steps();
        on_main(h, |s| { s.dismissed.clear(); s.item_keys.clear(); s.window_keys.clear(); s.window_presses = 0; s.pressed.clear(); });
        set_mode(h, Mode::Placed([POPUP.0, POPUP.1]));
        wait_for(3000, shown("combo")) && { sleep_ms(150); true }
    };
    let fg_ok = || unsafe { GetForegroundWindow() } == o;
    // A key while the focus is in the window: the window gets it, the popup stays open.
    if open(h) {
        if !fg_ok() { println!("  key, focus in the window: skipped: the owner is not the foreground window"); } else {
            send(&[key_input(VK_DOWN, false), key_input(VK_DOWN, true)]);
            sleep_ms(250);
            let (wk, ik, dis) = on_main(h, |s| (s.window_keys.clone(), s.item_keys.clone(), s.dismissed.clone())).unwrap_or_default();
            println!("  Down, focus in the window: window keys {wk:?}, popup item keys {ik:?}, dismissed {dis:?}, popup shown {}", popups().iter().any(|p| p.2));
            // The focus moves to the popup's item (as a combo box's list does): keys reach it through the owner.
            h.update(|_, tx| { tx.focus("pitem9-0", false); });
            sleep_ms(150);
            on_main(h, |s| { s.window_keys.clear(); s.item_keys.clear(); });
            if fg_ok() {
                send(&[key_input(VK_DOWN, false), key_input(VK_DOWN, true)]);
                sleep_ms(250);
                let (wk, ik, dis) = on_main(h, |s| (s.window_keys.clone(), s.item_keys.clone(), s.dismissed.clone())).unwrap_or_default();
                println!("  Down, focus on the popup's item: window keys {wk:?}, popup item keys {ik:?}, dismissed {dis:?}, foreground still the owner {}", fg_ok());
            }
            // Escape.
            if fg_ok() {
                let t = Instant::now();
                send(&[key_input(VK_ESCAPE, false), key_input(VK_ESCAPE, true)]);
                let gone = wait_for(2000, || popups().is_empty());
                let (wk, dis) = on_main(h, |s| (s.window_keys.clone(), s.dismissed.clone())).unwrap_or_default();
                println!("  Escape: dismissed {dis:?}, popup window gone {gone} after {:.1} ms, window keys {wk:?}", t.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }
    // A click in the owner, outside the popup.
    if open(h) {
        let c = client_origin(o);
        let s = scale_of(o);
        let pt = POINT { x: c[0] + (20.0 * s) as i32, y: c[1] + (20.0 * s) as i32 };
        if safe_at(o, pt, o) {
            let t = Instant::now();
            send_click(pt);
            let gone = wait_for(2000, || popups().is_empty());
            let (dis, wp) = on_main(h, |s| (s.dismissed.clone(), s.window_presses)).unwrap_or_default();
            println!("  click in the owner outside the popup: dismissed {dis:?}, popup window gone {gone} after {:.1} ms, window presses {wp} (a popup without a grab lets the press through: want 1)",
                t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

fn dismissal(h: &AppHandle<State>, o: HWND) {
    println!("\n## 5. Dismissal");
    println!("how | reason(s) reported | popup window gone | ms");
    let s = scale_of(o);
    let open = |h: &AppHandle<State>| {
        let _ = close(h);
        clear_steps();
        on_main(h, |s| s.dismissed.clear());
        set_mode(h, Mode::Placed([POPUP.0, POPUP.1]));
        wait_for(3000, shown("combo"))
    };
    let report = |h: &AppHandle<State>, how: &str, t0: Instant| {
        let gone = wait_for(2000, || popups().is_empty());
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!("{how} | {:?} | {gone} | {ms:.1}", on_main(h, |s| s.dismissed.clone()).unwrap_or_default());
    };
    let inside = lparam((20.0 * s) as i32, (20.0 * s) as i32);
    if open(h) { let t = Instant::now(); post(o, WM_LBUTTONDOWN, 1, inside); post(o, WM_LBUTTONUP, 0, inside); report(h, "press in the parent (posted WM_LBUTTONDOWN)", t); }
    if open(h) {
        let r = rect(o);
        let t = Instant::now();
        // The middle button: a posted right or left press on the caption makes DefWindowProc
        // wait for the release in a modal loop (on the console it then opened the window menu).
        post(o, WM_NCMBUTTONDOWN, HTCAPTION as usize, lparam(r[0] + 60, r[1] + 10));
        post(o, WM_NCMBUTTONUP, HTCAPTION as usize, lparam(r[0] + 60, r[1] + 10));
        report(h, "press on the title bar (posted WM_NCMBUTTONDOWN, HTCAPTION)", t);
    }
    if open(h) {
        let t = Instant::now();
        post(o, WM_KEYDOWN, VK_ESCAPE_ as usize, 0x0001_0001);
        post(o, WM_KEYUP, VK_ESCAPE_ as usize, 0xC001_0001u32 as LPARAM);
        report(h, "Escape (posted WM_KEYDOWN VK_ESCAPE)", t);
    }
    if open(h) {
        let fg = unsafe { GetForegroundWindow() };
        if fg != o {
            println!("another app takes the foreground | not run: the owner is not the foreground window (foreground belongs to this process: {})", own_windows().contains(&(fg as usize)));
        } else {
            let exe = std::env::current_exe().unwrap();
            let t = Instant::now();
            let child = std::process::Command::new(exe).arg("--other-app").spawn();
            report(h, "another app takes the foreground (child process window, SetForegroundWindow)", t);
            if let Ok(mut c) = child { let _ = c.wait(); }
        }
    }
    let _ = close(h);
}

const VK_ESCAPE_: u16 = 0x1B;

fn cost(h: &AppHandle<State>) {
    println!("\n## 6. Memory");
    let _ = close(h);
    sleep_ms(1500);
    let base = memory();
    println!("no popup: working set {:.1} MB, private {:.1} MB", base.0, base.1);
    for n in 1..=3 {
        let _ = close(h);
        sleep_ms(1500);
        let before = memory();
        clear_steps();
        set_mode(h, Mode::Fixed(n));
        let names = ["p0", "p1", "p2"];
        let ok = wait_for(3000, || names[..n].iter().all(|m| step(&steps(), m, "shown").is_some()));
        let at = memory();
        sleep_ms(2000);
        let later = memory();
        println!("{n} popup(s) (shown {ok}): at show +{:.1} MB working set, +{:.1} MB private; 2 s later +{:.1} / +{:.1} MB",
            at.0 - before.0, at.1 - before.1, later.0 - before.0, later.1 - before.1);
    }
    let _ = close(h);
}

fn recreation(h: &AppHandle<State>) {
    println!("\n## 7. Owner recreation (hide, then show)");
    let _ = close(h);
    clear_steps();
    set_mode(h, Mode::Fixed(1));
    if !wait_for(3000, shown("p0")) { println!("not shown"); return; }
    let before = owner().map(|o| o as usize);
    h.hide();
    sleep_ms(800);
    let while_hidden = popups();
    h.show();
    let back = wait_for(5000, || owner().is_some() && popups().iter().any(|p| p.2 && Some(p.3) == owner().map(|o| o as usize)));
    let after = owner().map(|o| o as usize);
    println!("owner before {before:?}, after {after:?} (new window: {}); popup windows while hidden: {}; popup back on the new owner: {back}",
        before != after, while_hidden.len());
    let _ = close(h);
}

/// `--other-app`: a plain window that asks for the foreground, then goes after 1.5 s.
fn other_app() {
    unsafe {
        let class = wide("Static");
        let name = wide("Popup probe: other app");
        let w = CreateWindowExW(0, class.as_ptr(), name.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, 300, 120,
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        let ok = SetForegroundWindow(w);
        let t0 = Instant::now();
        let mut msg: MSG = std::mem::zeroed();
        while t0.elapsed() < Duration::from_millis(1500) {
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
            sleep_ms(10);
        }
        eprintln!("other app: SetForegroundWindow returned {ok}, foreground was it: {}", GetForegroundWindow() == w);
        DestroyWindow(w);
    }
}

// Two displays of different scales ----------------------------------------------------------

/// Opens the placed popup (`reactive` or not) with the current anchor and waits for it.
fn open_placed(h: &AppHandle<State>, reactive: bool) -> bool {
    let _ = close(h);
    clear_steps();
    on_main(h, |s| { s.placement = None; s.events.clear(); s.dismissed.clear(); });
    set_mode(h, if reactive { Mode::Reactive([POPUP.0, POPUP.1]) } else { Mode::Placed([POPUP.0, POPUP.1]) });
    wait_for(3000, shown("combo")) && { sleep_ms(150); true }
}

/// One row: what the probe's popup window shows now against what the rules give.
fn report_popup(h: &AppHandle<State>, o: HWND, name: &str, anchor: [f32; 4]) -> bool {
    let (want, rule, want_scale) = expected(o, anchor, [POPUP.0, POPUP.1]);
    let p = on_main(h, |s| s.placement).flatten();
    let shown = popups().into_iter().find(|p| p.2);
    let at = shown.map(|p| p.1).unwrap_or_default();
    let pdpi = shown.map_or(0.0, |p| popup_dpi(p.0));
    let disp = disps().into_iter().find(|d| (d.scale - want_scale).abs() < 0.01).map(|d| d.work).unwrap_or_default();
    let within = at[0] >= disp[0] && at[1] >= disp[1] && at[0] + at[2] <= disp[0] + disp[2] && at[1] + at[3] <= disp[1] + disp[3];
    let ok = at == want && p.is_some_and(|p| (p.scale - want_scale).abs() < 0.01) && (pdpi - want_scale).abs() < 0.01 && within;
    let cap = if shown.is_some() { layout_check(&name.replace(' ', "-"), at) } else { "no popup window".into() };
    println!("{name} | owner scale {:.2}, client {:?} | {want:?} | {rule} | {at:?} | {} | {} | {pdpi} | {within} | {} | {cap}", scale_of(o), client_origin(o),
        p.map_or("none".into(), |p| format!("{:?} flipped_y {}", p.rect, p.flipped_y)), p.map_or(0.0, |p| p.scale), if ok { "yes" } else { "NO" });
    ok
}

/// Section 8: anchors near the edge where a 2x and a 1x display meet.
fn mixed_edges(h: &AppHandle<State>, o: HWND) {
    println!("\n## 8. Mixed-scale edges (below({GAP}), {}x{} pt)", POPUP.0, POPUP.1);
    let (Some(d2), Some(d1)) = (disp_of_scale(2.0), disp_of_scale(1.0)) else { println!("needs a 2x and a 1x display"); return };
    let edge = d1.mon[0];
    if d2.mon[0] + d2.mon[2] != edge { println!("the 2x display does not end where the 1x display starts: {d2:?} {d1:?}"); return; }
    println!("2x display {d2:?}; 1x display {d1:?}; shared edge x = {edge}");
    println!("case | owner | expected (px) | rule | shown at (px) | Placed rect (pt) | Placed scale | popup window DPI scale | inside that display's work area | ok | capture");
    let low = |owner_px_h: i32| d1.work[1] + d1.work[3] - 10 - owner_px_h;
    let cases: Vec<(&str, f32, [f32; 4], [i32; 2])> = vec![
        ("owner 2x, anchor 10 px left of the edge: slides left on the 2x display", 2.0, ANCHOR, [edge - 10 - 840, 600]),
        ("owner 2x, anchor point on the 1x display: popup on the 1x display", 2.0, [640.0, 160.0, 60.0, 28.0], [edge + 20 - 1280, 400]),
        ("owner 2x, anchor point low on the 1x display: flips above there", 2.0, [640.0, 160.0, 60.0, 28.0], [edge + 20 - 1280, d1.work[1] + d1.work[3] - 92 - 376]),
        ("owner 1x, anchor point on the 2x display: popup on the 2x display, slides left", 1.0, [20.0, 160.0, 120.0, 28.0], [edge - 60 - 20, 400]),
        ("owner 1x low, anchor point on the 2x display: fits below there (the 1x display would flip it)", 1.0, [20.0, 160.0, 120.0, 28.0], [edge - 60 - 20, low(360)]),
    ];
    let mut passed = 0;
    for (name, owner_scale, anchor, at) in &cases {
        let _ = close(h);
        let anchor_v = *anchor;
        on_main(h, move |s| s.anchor = Some(anchor_v));
        if (scale_of(o) - owner_scale).abs() > 0.01 { put_on(o, *owner_scale); }
        move_client_to(o, *at);
        sleep_ms(300);
        if (scale_of(o) - owner_scale).abs() > 0.01 { println!("{name} | the owner is at {:.2}, not {owner_scale}: skipped", scale_of(o)); continue; }
        if !open_placed(h, false) { println!("{name} | not shown in 3 s; events {:?}", on_main(h, |s| s.events.clone())); continue; }
        if report_popup(h, o, name, *anchor) { passed += 1; }
    }
    println!("mixed-scale edges: {passed} of {} as the rules give", cases.len());
    let _ = close(h);
    on_main(h, |s| s.anchor = None);
}

fn steps_text(names: &[&str]) -> String {
    steps().iter().filter(|s| names.contains(&s.what)).map(|s| format!("{} {:?} n={}", s.what, s.rect, s.presents)).collect::<Vec<_>>().join("; ")
}

/// Section 9: the owner moves to a display of another scale with a popup open.
fn across(h: &AppHandle<State>, o: HWND) {
    println!("\n## 9. The owner moves between the 2x and the 1x display with a popup open");
    if disp_of_scale(2.0).is_none() || disp_of_scale(1.0).is_none() { println!("needs a 2x and a 1x display"); return; }
    let watched = ["rescaled", "placed", "owner-moved", "making", "closing"];
    let after = |h: &AppHandle<State>, label: &str| {
        let (events, dis) = on_main(h, |s| (s.events.clone(), s.dismissed.clone())).unwrap_or_default();
        println!("  {label}: owner scale {:.2}; popup windows {:?}; dismissed {dis:?}", scale_of(o), popups().iter().map(|p| (p.1, p.2)).collect::<Vec<_>>());
        println!("    app events: {events:?}");
        println!("    host steps: {}", steps_text(&watched));
    };
    // A. Reactive, the whole owner moves from 2x to 1x and back.
    on_main(h, |s| s.anchor = None);
    put_on(o, 2.0);
    if open_placed(h, true) {
        println!("A. reactive popup, owner moved from the 2x display to the 1x display and back (SetWindowPos on the owner):");
        report_popup(h, o, "A0 opened on 2x", ANCHOR);
        clear_steps();
        on_main(h, |s| s.events.clear());
        put_on(o, 1.0);
        sleep_ms(500);
        after(h, "A1 after the move to 1x");
        report_popup(h, o, "A1 on 1x", ANCHOR);
        clear_steps();
        on_main(h, |s| s.events.clear());
        put_on(o, 2.0);
        sleep_ms(500);
        after(h, "A2 after the move back to 2x");
        report_popup(h, o, "A2 back on 2x", ANCHOR);
    } else { println!("A. reactive popup not shown"); }
    // B. Reactive, the owner stays on 2x and moves 40 px, which takes the anchor point onto the 1x display.
    let edge = disp_of_scale(1.0).map_or(0, |d| d.mon[0]);
    let anchor = [640.0, 160.0, 60.0, 28.0];
    let _ = close(h);
    on_main(h, move |s| s.anchor = Some(anchor));
    move_client_to(o, [edge - 20 - 1280, 400]);
    sleep_ms(300);
    if open_placed(h, true) {
        println!("B. reactive popup, owner on 2x moved 40 px right: the anchor point goes from the 2x display to the 1x display:");
        report_popup(h, o, "B0 anchor point on 2x", anchor);
        clear_steps();
        on_main(h, |s| s.events.clear());
        move_client_to(o, [edge + 20 - 1280, 400]);
        sleep_ms(500);
        after(h, "B1 after the move");
        report_popup(h, o, "B1 anchor point on 1x", anchor);
        clear_steps();
        on_main(h, |s| s.events.clear());
        move_client_to(o, [edge - 20 - 1280, 400]);
        sleep_ms(500);
        after(h, "B2 after the move back");
        report_popup(h, o, "B2 anchor point on 2x again", anchor);
    } else { println!("B. reactive popup not shown"); }
    let _ = close(h);
    on_main(h, |s| s.anchor = None);
    // C. Not reactive: the move dismisses it.
    put_on(o, 2.0);
    if open_placed(h, false) {
        clear_steps();
        let t = Instant::now();
        put_on(o, 1.0);
        let gone = wait_for(2000, || popups().is_empty());
        println!("C. popup that is not reactive, owner moved from 2x to 1x: dismissed {:?}, popup window gone {gone} ({:.0} ms after the move started)",
            on_main(h, |s| s.dismissed.clone()).unwrap_or_default(), t.elapsed().as_secs_f64() * 1000.0);
    }
    // D. A popup with no `place` (never dismissed): the host moves it with the owner.
    let _ = close(h);
    put_on(o, 2.0);
    clear_steps();
    set_mode(h, Mode::Fixed(1));
    if wait_for(3000, shown("p0")) {
        sleep_ms(150);
        let r0 = popups().first().map(|p| p.1).unwrap_or_default();
        println!("D. fixed popup (no place) on 2x: {r0:?}, {}", layout_check("D0-fixed-2x", r0));
        clear_steps();
        put_on(o, 1.0);
        sleep_ms(500);
        let r1 = popups().first().map(|p| (p.1, p.2, popup_dpi(p.0))).unwrap_or_default();
        println!("D. after the owner moved to 1x: popup {:?} shown {} DPI scale {} (want {:?} at scale 1); {}", r1.0, r1.1, r1.2,
            { let c = client_origin(o); [c[0] + 20, c[1] + 190, 220, 200] }, layout_check("D1-fixed-1x", r1.0));
        println!("    host steps: {}", steps_text(&watched));
    }
    let _ = close(h);
    put_on(o, 1.0);
}

// Touch ---------------------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
struct PointerInfo {
    pointer_type: u32, pointer_id: u32, frame_id: u32, pointer_flags: u32, source_device: *mut core::ffi::c_void, hwnd_target: HWND,
    pt_pixel: POINT, pt_himetric: POINT, pt_pixel_raw: POINT, pt_himetric_raw: POINT, time: u32, history_count: u32, input_data: i32,
    key_states: u32, performance_count: u64, button_change_type: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PointerTouchInfo { info: PointerInfo, touch_flags: u32, touch_mask: u32, contact: RECT, contact_raw: RECT, orientation: u32, pressure: u32 }

#[repr(C)]
struct PointerTypeInfo { kind: u32, touch: PointerTouchInfo }

#[link(name = "user32")]
unsafe extern "system" {
    fn InitializeTouchInjection(max_count: u32, mode: u32) -> BOOL;
    fn InjectTouchInput(count: u32, contacts: *const PointerTouchInfo) -> BOOL;
    fn CreateSyntheticPointerDevice(kind: u32, max_count: u32, mode: u32) -> *mut core::ffi::c_void;
    fn InjectSyntheticPointerInput(device: *mut core::ffi::c_void, info: *const PointerTypeInfo, count: u32) -> BOOL;
    fn DestroySyntheticPointerDevice(device: *mut core::ffi::c_void);
}

const PT_TOUCH: u32 = 2;
const FLAG_DOWN: u32 = 0x2 | 0x4 | 0x10000;
const FLAG_UP: u32 = 0x40000;

fn touch_info(pt: POINT, flags: u32) -> PointerTouchInfo {
    let mut t: PointerTouchInfo = unsafe { std::mem::zeroed() };
    t.info.pointer_type = PT_TOUCH;
    t.info.pointer_flags = flags;
    t.info.pt_pixel = pt;
    t.touch_mask = 0x1 | 0x2 | 0x4;
    t.contact = RECT { left: pt.x - 2, top: pt.y - 2, right: pt.x + 2, bottom: pt.y + 2 };
    t.orientation = 90;
    t.pressure = 32000;
    t
}

fn last_error() -> u32 { unsafe { windows_sys::Win32::Foundation::GetLastError() } }

/// How the probe injects touches.
enum Toucher { Inject, Synthetic(*mut core::ffi::c_void) }

impl Toucher {
    fn tap(&self, pt: POINT) -> Result<(), String> {
        for (flags, what) in [(FLAG_DOWN, "down"), (FLAG_UP, "up")] {
            let t = touch_info(pt, flags);
            let ok = match self {
                Toucher::Inject => unsafe { InjectTouchInput(1, &t) },
                Toucher::Synthetic(dev) => { let i = PointerTypeInfo { kind: PT_TOUCH, touch: t }; unsafe { InjectSyntheticPointerInput(*dev, &i, 1) } }
            };
            if ok == 0 { return Err(format!("{what}: Win32 error {}", last_error())); }
            sleep_ms(60);
        }
        Ok(())
    }
}

/// Section 10: touches on the probe's own windows (the popup's item, then the owner outside the
/// popup), with `InjectTouchInput`, else a synthetic pointer device.
fn touch(h: &AppHandle<State>, o: HWND) {
    println!("\n## 10. Touch (owner scale {:.2})", scale_of(o));
    let toucher = if unsafe { InitializeTouchInjection(1, 3) } != 0 { Toucher::Inject } else {
        println!("InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) failed: Win32 error {}", last_error());
        let dev = unsafe { CreateSyntheticPointerDevice(PT_TOUCH, 1, 3) };
        if dev.is_null() { println!("CreateSyntheticPointerDevice(PT_TOUCH, 1, POINTER_FEEDBACK_NONE) failed: Win32 error {}; touch not tested", last_error()); return; }
        Toucher::Synthetic(dev)
    };
    println!("injecting with {}", match toucher { Toucher::Inject => "InjectTouchInput", Toucher::Synthetic(_) => "a synthetic pointer device" });
    let s = scale_of(o);
    let open = |h: &AppHandle<State>| {
        let _ = close(h);
        clear_steps();
        on_main(h, |s| { s.dismissed.clear(); s.pressed.clear(); s.window_presses = 0; s.events.clear(); });
        set_mode(h, Mode::Placed([POPUP.0, POPUP.1]));
        wait_for(3000, shown("combo")) && { sleep_ms(200); true }
    };
    let mut failed = false;
    // T1: a tap on item 1 of the popup.
    if open(h) && let Some(&(ph, r, _, _)) = popups().first() {
        let pt = POINT { x: r[0] + (40.0 * s) as i32, y: r[1] + ((8.0 + ITEM_H + 12.0) * s) as i32 };
        if safe_at(o, pt, ph as HWND) {
            match toucher.tap(pt) {
                Err(e) => { println!("T1 tap on popup item 1: injection failed: {e}"); failed = true; }
                Ok(()) => {
                    sleep_ms(400);
                    let (pr, dis, wp) = on_main(h, |s| (s.pressed.clone(), s.dismissed.clone(), s.window_presses)).unwrap_or_default();
                    println!("T1 tap on popup item 1: pressed {pr:?} (want [901]); dismissed {dis:?} (want none); window presses {wp}; popup shown {}; foreground still the owner {}",
                        popups().iter().any(|p| p.2), unsafe { GetForegroundWindow() } == o);
                }
            }
        }
    }
    // T2: a tap in the owner, outside the popup.
    if !failed && open(h) {
        let c = client_origin(o);
        let pt = POINT { x: c[0] + (20.0 * s) as i32, y: c[1] + (20.0 * s) as i32 };
        if safe_at(o, pt, o) {
            let t = Instant::now();
            match toucher.tap(pt) {
                Err(e) => println!("T2 tap in the owner outside the popup: injection failed: {e}"),
                Ok(()) => {
                    let gone = wait_for(1500, || popups().is_empty());
                    let (dis, wp) = on_main(h, |s| (s.dismissed.clone(), s.window_presses)).unwrap_or_default();
                    println!("T2 tap in the owner outside the popup: dismissed {dis:?} (want [OutsideClick]); popup window gone {gone} ({:.0} ms); window presses {wp} (want 1); foreground still the owner {}",
                        t.elapsed().as_secs_f64() * 1000.0, unsafe { GetForegroundWindow() } == o);
                }
            }
        }
    }
    if let Toucher::Synthetic(dev) = toucher { unsafe { DestroySyntheticPointerDevice(dev) }; }
    let _ = close(h);
}
