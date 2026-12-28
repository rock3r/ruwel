//! Where the inspector's own window is: it stays there for the next start of the app, and it can follow the window of the app.
use std::{collections::VecDeque, path::PathBuf, sync::{Arc, Mutex, MutexGuard, PoisonError}, time::{Duration, Instant}};

use rune::WindowPlacement;
use serde_json::{Value, json};

/// How the inspector's own window behaves, for [`attach_with`](super::attach_with).
#[derive(Clone, Debug, Default)]
pub struct InspectorWindow { file: Option<PathBuf>, follow: bool }

impl InspectorWindow {
    /// Keeps the place and the size of the window in this file, for the next start of the app. The file is only for this. It is
    /// written a moment after each change, on another thread. A file that can't be read or written changes nothing else.
    pub fn remember_in(mut self, file: impl Into<PathBuf>) -> Self { self.file = Some(file.into()); self }

    /// The window moves with the window of the app until the user turns it off in the menu. A choice in the file is stronger.
    pub fn follow(mut self, follow: bool) -> Self { self.follow = follow; self }
}

type Point = (f64, f64);
type Mover = Arc<dyn Fn(Point) + Send + Sync>;

/// Shared by the app's inspector and the one in the window.
#[derive(Clone, Default)]
pub(super) struct Place(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    follow: bool,
    /// The place to save, without the state of being minimized.
    saved: Option<WindowPlacement>,
    main: Option<Point>,
    /// Where the inspector's window is, or where it is going.
    own: Option<Point>,
    /// It has its normal size, so it can move.
    normal: bool,
    /// Where [`Place::main_at`] sent it, until the system tells that it got there or further. Then these places can be old.
    sent: VecDeque<Point>,
    /// The last place that the system told. It tells one again when only the size changes.
    told: Option<Point>,
    /// It opens now, and must come here.
    opens_at: Option<(WindowPlacement, Instant)>,
    mover: Option<Mover>,
    #[cfg(not(target_arch = "wasm32"))]
    saver: Option<std::sync::mpsc::Sender<Value>>,
}

impl Place {
    pub(super) fn new(options: InspectorWindow) -> Self {
        let mut inner = Inner { follow: options.follow, normal: true, ..Inner::default() };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(file) = options.file {
            if let Some((saved, follow)) = std::fs::read_to_string(&file).ok().and_then(|text| from_json(&serde_json::from_str(&text).ok()?)) {
                (inner.saved, inner.follow) = (saved, follow);
            }
            inner.saver = saver(file);
        }
        Self(Arc::new(Mutex::new(inner)))
    }

    fn inner(&self) -> MutexGuard<'_, Inner> { self.0.lock().unwrap_or_else(PoisonError::into_inner) }

    pub(super) fn set_mover(&self, mover: Mover) { self.inner().mover = Some(mover) }

    pub(super) fn saved(&self) -> Option<WindowPlacement> { self.inner().saved }

    /// The window opens. A window manager of X11 can put it where it wants, whatever place the app asks for.
    pub(super) fn opens(&self) {
        let mut inner = self.inner();
        inner.opens_at = inner.saved.filter(|saved| !saved.maximized).map(|saved| (saved, Instant::now()));
    }

    pub(super) fn follows(&self) -> bool { self.inner().follow }

    /// Wayland tells no window where it is, so there it can't follow.
    pub(super) fn can_follow(&self) -> bool { let inner = self.inner(); inner.main.is_some() && inner.own.is_some() }

    pub(super) fn set_follow(&self, follow: bool) {
        let mut inner = self.inner();
        inner.follow = follow;
        inner.save();
    }

    /// The window of the app is here now. `open`: the inspector's window shows.
    pub(super) fn main_at(&self, placement: &WindowPlacement, open: bool) {
        // These have places of their own, and the window comes back to the one before.
        if placement.minimized || placement.maximized || placement.full_screen { return }
        let mut inner = self.inner();
        let now = placement.logical_position();
        let Some(before) = inner.main.replace(now) else { return };
        if !inner.follow || !open || !inner.normal || now == before { return }
        let Some(own) = inner.own else { return };
        let to = (own.0 + now.0 - before.0, own.1 + now.1 - before.1);
        inner.own = Some(to);
        if inner.sent.len() == 32 { inner.sent.pop_front(); }
        inner.sent.push_back(to);
        let mover = inner.mover.clone();
        drop(inner);
        if let Some(mover) = mover { mover(to) }
    }

    /// The inspector's window is here now. `displays`: the place and the size of each, in pixels.
    pub(super) fn own_at(&self, placement: &WindowPlacement, displays: impl FnOnce() -> Vec<((i32, i32), (u32, u32))>) {
        if placement.minimized { return }
        let mut inner = self.inner();
        inner.normal = !placement.maximized && !placement.full_screen;
        let now = placement.logical_position();
        let told = if inner.normal { inner.told.replace(now) } else { inner.told };
        if let Some((at, since)) = inner.opens_at && inner.normal && !near(at.logical_position(), now) {
            inner.opens_at = None;
            if since.elapsed() < Duration::from_secs(1) && displays().iter().any(|display| shows_title(&at, *display)) {
                let to = at.logical_position();
                inner.own = Some(to);
                inner.sent.push_back(to);
                let mover = inner.mover.clone();
                drop(inner);
                if let Some(mover) = mover { mover(to) }
                return;
            }
        }
        if inner.normal && told != Some(now) {
            match inner.sent.iter().position(|to| near(*to, now)) {
                Some(reached) => { inner.sent.drain(..=reached); }
                None => { inner.sent.clear(); inner.own = Some(now) }
            }
        }
        inner.saved = Some(match (inner.normal, inner.saved) {
            // The normal place, for when it isn't maximized any more.
            (false, Some(saved)) => WindowPlacement { maximized: true, ..saved },
            _ => WindowPlacement { full_screen: false, ..*placement },
        });
        inner.save();
    }
}

fn near(a: Point, b: Point) -> bool { (a.0 - b.0).abs() < 1.5 && (a.1 - b.1).abs() < 1.5 }

/// The user can take the window by its title there.
fn shows_title(window: &WindowPlacement, (at, size): ((i32, i32), (u32, u32))) -> bool {
    let (x, y, width) = (i64::from(window.position.0), i64::from(window.position.1), i64::from(window.content_size.0));
    let (left, top) = (i64::from(at.0), i64::from(at.1));
    let (right, bottom) = (left + i64::from(size.0), top + i64::from(size.1));
    y >= top && y + 24 <= bottom && (x + width).min(right) - x.max(left) >= 64
}

impl Inner {
    fn save(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(saver) = &self.saver { let _ = saver.send(to_json(self.saved, self.follow)); }
    }
}

/// Writes the last value when no other one came for a moment, because a drag gives very many.
#[cfg(not(target_arch = "wasm32"))]
fn saver(file: PathBuf) -> Option<std::sync::mpsc::Sender<Value>> {
    use std::{fs, sync::mpsc, thread, time::Duration};
    let (send, receive) = mpsc::channel::<Value>();
    let write = move || {
        while let Ok(mut last) = receive.recv() {
            while let Ok(next) = receive.recv_timeout(Duration::from_millis(300)) { last = next }
            if let Some(folder) = file.parent() { let _ = fs::create_dir_all(folder); }
            // Whole or not at all: the app can end at any moment.
            let part = file.with_extension("part");
            if fs::write(&part, last.to_string()).is_ok() { let _ = fs::rename(&part, &file); }
        }
    };
    thread::Builder::new().name("place of the inspector".to_owned()).spawn(write).ok().map(|_| send)
}

fn to_json(placement: Option<WindowPlacement>, follow: bool) -> Value {
    let place = placement.map(|p| json!({
        "position": [p.position.0, p.position.1], "size": [p.content_size.0, p.content_size.1], "scale": p.scale, "maximized": p.maximized,
    }));
    json!({ "follow": follow, "window": place })
}

/// Nothing, if the file isn't one of these. A part of a place is no place.
fn from_json(json: &Value) -> Option<(Option<WindowPlacement>, bool)> {
    let follow = json["follow"].as_bool()?;
    let place = |window: &Value| {
        let at = |i: usize| i32::try_from(window["position"][i].as_i64()?).ok();
        let size = |i: usize| u32::try_from(window["size"][i].as_u64()?).ok().filter(|&size| size > 0);
        let scale = window["scale"].as_f64().filter(|scale| *scale > 0.0)?;
        let position = (at(0)?, at(1)?);
        Some(WindowPlacement { position, content_position: position, content_size: (size(0)?, size(1)?), scale, maximized: window["maximized"].as_bool()?, ..WindowPlacement::default() })
    };
    Some((place(&json["window"]), follow))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> WindowPlacement { WindowPlacement { position: (x, y), content_size: (1040, 1280), scale: 2.0, ..WindowPlacement::default() } }

    fn moving(options: InspectorWindow) -> (Place, Arc<Mutex<Vec<Point>>>) {
        let (place, moves) = (Place::new(options), Arc::new(Mutex::new(Vec::new())));
        let all = moves.clone();
        place.set_mover(Arc::new(move |to| all.lock().unwrap().push(to)));
        (place, moves)
    }

    #[test]
    fn it_moves_with_the_app_only_when_it_follows() {
        let (place, moves) = moving(InspectorWindow::default());
        assert!(!place.can_follow());
        place.main_at(&at(200, 100), true);
        place.own_at(&at(1000, 100), Vec::new);
        assert!(place.can_follow());
        place.main_at(&at(220, 100), true);
        assert!(moves.lock().unwrap().is_empty(), "it stays apart");

        place.set_follow(true);
        place.main_at(&at(240, 140), true);
        assert_eq!(*moves.lock().unwrap(), [(510.0, 70.0)], "in points: 20 to the right and 40 down in pixels");
        place.main_at(&at(260, 140), true);
        // The system tells the first place only now. It must not count as a move by the user.
        place.own_at(&at(1020, 140), Vec::new);
        place.main_at(&at(280, 140), true);
        assert_eq!(moves.lock().unwrap()[1..], [(520.0, 70.0), (530.0, 70.0)]);

        // The user moves it: from now on it keeps the new distance.
        place.own_at(&at(400, 600), Vec::new);
        place.main_at(&at(300, 140), true);
        assert_eq!(moves.lock().unwrap().last(), Some(&(210.0, 300.0)));
    }

    /// The user can move it to a place where the app sent it before.
    #[test]
    fn a_place_that_it_reached_is_not_old_any_more() {
        let (place, moves) = moving(InspectorWindow::default().follow(true));
        place.main_at(&at(200, 100), true);
        place.own_at(&at(1000, 100), Vec::new);
        place.main_at(&at(220, 100), true);
        place.main_at(&at(240, 100), true);
        place.own_at(&at(1020, 100), Vec::new);
        // Again, because its size changed. That is no move by the user.
        place.own_at(&at(1020, 100), Vec::new);
        place.own_at(&at(1040, 100), Vec::new);
        place.own_at(&at(1020, 100), Vec::new);
        place.main_at(&at(260, 100), true);
        assert_eq!(*moves.lock().unwrap(), [(510.0, 50.0), (520.0, 50.0), (520.0, 50.0)], "from the place of the user");
    }

    #[test]
    fn a_window_that_opens_in_another_place_comes_back_once() {
        let (place, moves) = moving(InspectorWindow::default());
        let screen = || vec![((0, 0), (3200, 2000))];
        place.opens();
        place.own_at(&at(1000, 100), screen);
        assert!(moves.lock().unwrap().is_empty(), "there was no place before");
        place.opens();
        place.own_at(&at(1000, 100), screen);
        place.own_at(&at(0, 700), screen);
        assert_eq!((moves.lock().unwrap().as_slice(), place.saved().unwrap().position), ([(500.0, 50.0)].as_slice(), (1000, 100)));
        place.own_at(&at(1000, 100), screen);
        place.own_at(&at(0, 700), screen);
        assert_eq!((moves.lock().unwrap().len(), place.saved().unwrap().position), (1, (0, 700)), "now the user moves it");
        place.opens();
        place.own_at(&at(200, 200), || vec![((1040, 0), (3200, 2000))]);
        assert_eq!((moves.lock().unwrap().len(), place.saved().unwrap().position), (1, (200, 200)), "that screen is gone");
    }

    #[test]
    fn a_window_that_is_closed_maximized_or_minimized_does_not_make_it_jump() {
        let (place, moves) = moving(InspectorWindow::default().follow(true));
        place.main_at(&at(200, 100), true);
        place.own_at(&at(1000, 100), Vec::new);
        place.main_at(&WindowPlacement { minimized: true, ..at(-32000, -32000) }, true);
        place.main_at(&WindowPlacement { maximized: true, ..at(0, 0) }, true);
        place.main_at(&at(200, 100), true);
        place.main_at(&at(300, 100), false);
        place.own_at(&WindowPlacement { maximized: true, ..at(0, 0) }, Vec::new);
        place.main_at(&at(400, 100), true);
        assert!(moves.lock().unwrap().is_empty());
        place.own_at(&at(1000, 100), Vec::new);
        place.main_at(&at(402, 100), true);
        assert_eq!(*moves.lock().unwrap(), [(501.0, 50.0)]);
    }

    #[test]
    fn the_place_is_there_after_a_restart_also_from_a_maximized_window() {
        let folder = std::env::temp_dir().join(format!("ruwel-inspector-place-{}", std::process::id()));
        let file = folder.join("state/inspector.json");
        let _ = std::fs::remove_dir_all(&folder);
        let place = Place::new(InspectorWindow::default().remember_in(&file));
        assert_eq!((place.saved(), place.follows()), (None, false));
        for x in 0..200 { place.own_at(&at(x, -300), Vec::new) }
        place.own_at(&WindowPlacement { maximized: true, ..at(0, 0) }, Vec::new);
        place.own_at(&WindowPlacement { minimized: true, ..at(-32000, -32000) }, Vec::new);
        place.set_follow(true);
        let written = || from_json(&serde_json::from_str(&std::fs::read_to_string(&file).unwrap_or_default()).unwrap_or_default());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while written().is_none() && std::time::Instant::now() < until { std::thread::sleep(std::time::Duration::from_millis(20)) }

        let next = Place::new(InspectorWindow::default().remember_in(&file));
        let saved = next.saved().unwrap();
        assert_eq!((saved.position, saved.content_size, saved.scale, saved.maximized), ((199, -300), (1040, 1280), 2.0, true));
        assert!(next.follows());
        for broken in ["", "{}", "[1]", r#"{"follow":1}"#] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(Place::new(InspectorWindow::default().remember_in(&file)).saved(), None, "{broken}");
        }
        std::fs::write(&file, r#"{"follow":true,"window":{"position":[1,2],"size":[0,5],"scale":1,"maximized":false}}"#).unwrap();
        let next = Place::new(InspectorWindow::default().remember_in(&file));
        assert_eq!((next.saved(), next.follows()), (None, true));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
