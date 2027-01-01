//! How long the parts of a view take to build, for the profiler (`docs/profiler.md`).
//!
//! [`memo_pure`](super::memo::memo_pure) measures each subtree that it builds. An app measures another part of its view with [`timed`].
//! Nothing is measured until [`start`], and everything here is for the UI thread, which builds the views.
use rune::time::{Instant, now};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::panic::Location;
use std::time::Duration;

/// The builds that a recording keeps. The oldest go first.
pub const MOST_BUILDS: usize = 200_000;

/// A place in the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place { pub file: &'static str, pub line: u32, pub column: u32 }

impl From<&'static Location<'static>> for Place {
    fn from(at: &'static Location<'static>) -> Self { Self { file: at.file(), line: at.line(), column: at.column() } }
}

/// One part of a view that was built.
#[derive(Clone, Debug)]
pub struct Build {
    pub name: Box<str>,
    /// Where the code asks for it. The rows of a list each have their own name, but the same place.
    pub place: Place,
    pub at: Instant,
    /// Without the measured parts inside.
    pub own: Duration,
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static BUILDS: RefCell<VecDeque<Build>> = const { RefCell::new(VecDeque::new()) };
    /// How long the measured parts took in each part that is being built, innermost last.
    static INSIDE: RefCell<Vec<Duration>> = const { RefCell::new(Vec::new()) };
}

/// Measures from now on, without the builds before.
pub fn start() {
    BUILDS.with_borrow_mut(VecDeque::clear);
    ON.set(true);
}

/// Stops, and gives the builds in the order in which they ended.
pub fn stop() -> Vec<Build> {
    ON.set(false);
    BUILDS.take().into()
}

pub(super) fn measures() -> bool { ON.get() }

/// Builds a part of a view with `build`, and measures it under `name` while the profiler records.
#[track_caller]
pub fn timed<R>(name: &str, build: impl FnOnce() -> R) -> R {
    if !measures() { return build() }
    timed_at(name, Location::caller(), build)
}

pub(super) fn timed_at<R>(name: &str, place: &'static Location<'static>, build: impl FnOnce() -> R) -> R {
    /// Also when `build` panics, or the parts around it would count wrongly from then on.
    struct Ends<'a> { name: &'a str, place: &'static Location<'static>, at: Instant }
    impl Drop for Ends<'_> {
        fn drop(&mut self) {
            let took = now().duration_since(self.at);
            let inside = INSIDE.with_borrow_mut(|open| {
                let inside = open.pop().unwrap_or_default();
                if let Some(around) = open.last_mut() { *around += took }
                inside
            });
            if !measures() || std::thread::panicking() { return }
            BUILDS.with_borrow_mut(|builds| {
                if builds.len() == MOST_BUILDS { builds.pop_front(); }
                builds.push_back(Build { name: self.name.into(), place: self.place.into(), at: self.at, own: took.saturating_sub(inside) });
            });
        }
    }
    INSIDE.with_borrow_mut(|open| open.push(Duration::ZERO));
    let _ends = Ends { name, place, at: now() };
    build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::memo::memo_pure;
    use rune::{Cx, El, Env, Runtime, col, text};
    use std::thread::sleep;

    const STEP: Duration = Duration::from_millis(20);

    /// Much longer than [`STEP`]: a busy machine ends a sleep late.
    const ROW: Duration = Duration::from_millis(300);

    fn row(n: &u32) -> El { sleep(ROW); text(format!("Row {n}")) }

    fn view(n: &u32, _: &mut Cx<u32>) -> El {
        timed("list", || {
            sleep(STEP);
            col().children((0..2).map(|i| memo_pure(format!("row {i}"), if i == 0 { 0 } else { *n }, row)))
        })
    }

    #[test]
    fn a_part_has_its_own_time_and_a_reused_one_has_none() {
        let mut rt = Runtime::new(0, view, (100.0, 100.0), Env::new(false, 1.0));
        rt.frame(0.0);
        start();
        rt.update(|n, _| *n = 1);
        rt.frame(0.0);
        let builds = stop();
        let names: Vec<&str> = builds.iter().map(|b| &*b.name).collect();
        assert_eq!(names, ["row 1", "list"], "row 0 is the same, so nothing built it");
        assert!(builds[0].own >= ROW && (STEP..ROW).contains(&builds[1].own), "the list's time is without its row: {builds:?}");
        assert!(builds.iter().all(|b| b.place.file.ends_with("view_times.rs")), "the app's place, not one in memo.rs: {builds:?}");
        assert!(builds[1].at < builds[0].at);
        rt.update(|n, _| *n = 2);
        rt.frame(0.0);
        assert!(stop().is_empty(), "nothing is measured after the stop");
    }

    #[test]
    fn a_panic_in_a_part_leaves_no_trace() {
        start();
        let caught = std::panic::catch_unwind(|| timed("around", || timed("broken", || { sleep(STEP); panic!("on purpose") })));
        assert!(caught.is_err());
        timed("after", || {});
        let builds = stop();
        assert_eq!(builds.len(), 1, "{builds:?}");
        assert!(INSIDE.with_borrow(Vec::is_empty));
    }

    #[test]
    fn the_oldest_builds_go_first() {
        start();
        for i in 0..MOST_BUILDS + 3 { timed(if i < 3 { "old" } else { "new" }, || {}) }
        let builds = stop();
        assert!(builds.len() == MOST_BUILDS && builds.iter().all(|b| &*b.name == "new"));
    }
}
