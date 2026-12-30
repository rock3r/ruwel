//! Rune's performance warnings in Ruwel's test and parity runs.
//!
//! Debug builds of Rune print a line that starts with `rune:` on stderr when app code works but
//! runs slowly (`tooling/perf_warn` in Rune). Ruwel's runs read those lines and sort them:
//!
//! | Kind | Lines | What the run does |
//! | --- | --- | --- |
//! | Unexpected | every warning that does not depend on timing: hover rows, repeated commits, a re-keyed memo root, an idle window that draws | fails |
//! | Known | the hover-rows warning for `on_hover_change`, until Rune can paint hover without a commit; the warning that `on_key` or `on_key_up` re-ran the view and nothing changed (see [`classify`]) | reports |
//! | Timing | `RUNE_COMMIT_BUDGET_MS` overruns, stalls, a slow first frame | reports: they depend on machine load |
//! | Canary | the warning [`canary`] causes on purpose | proves that the check ran |
//!
//! Release builds print no warnings, so a run with no canary line fails: the check did not run.
use rune::El;

/// The id of the memo that [`canary`] builds.
pub const CANARY_ID: &str = "ruwel-perf-canary";

/// Causes one deterministic Rune warning on purpose (a memo whose root already had another key),
/// so a check can tell that warnings reach it.
pub fn canary() -> El {
    // Rune installs its warning hooks on first use, and the canary can run before any runtime exists.
    rune::ensure_el_hooks();
    super::memo_pure(CANARY_ID, (), |_| rune::el().key("ruwel-perf-canary-root"))
}

/// What one `rune:` line is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Canary, Known, Timing, Unexpected }

/// Lines that depend on how busy the machine is. They are reported, never failed on.
const TIMING: &[&str] = &[
    "over RUNE_COMMIT_BUDGET_MS",
    " on the main thread: move IO off it",
    "first frame took",
];

/// The end of every debug warning (Rune's `perf_warn::warn_once`). Other `rune:` lines, such as
/// the frame statistics of a headless run, are not warnings.
const WARNING: &str = "(debug builds only; RUNE_PERF_WARN=0 silences)";

/// The kind of `line`, or `None` when it is not a Rune warning.
pub fn classify(line: &str) -> Option<Kind> {
    let line = line.trim();
    if !line.starts_with("rune: ") { return None; }
    if line.contains(&format!("`memo({CANARY_ID:?}, ..)`")) { return Some(Kind::Canary); }
    // Budget lines are not debug warnings: they print in any build when the variable is set.
    if TIMING.iter().any(|t| line.contains(t)) { return Some(Kind::Timing); }
    if !line.contains(WARNING) { return None; }
    // Ruwel keeps hover in app state (see interaction.rs), so each hovered control commits.
    let hover = line.contains("`on_hover_change` set at ") && line.contains(" committed the view for ");
    // A held Space on a button changes nothing with each repeat, and a slider calls the app's `on_finished`
    // when a key comes up. Ruwel can't use `Tx::live_only` there: it would also hide what the app's own
    // `on_key_preview` changed for the same key before the control got it.
    let key = (line.starts_with("rune: `on_key`") || line.starts_with("rune: `on_key_up`")) && line.contains(" re-ran the view ") && line.contains(" nothing changed: ");
    Some(if hover || key { Kind::Known } else { Kind::Unexpected })
}

/// The Rune warnings of one run, sorted by kind.
#[derive(Default, Debug)]
pub struct Report {
    pub canary: bool,
    pub unexpected: Vec<String>,
    pub known: Vec<String>,
    pub timing: Vec<String>,
}

impl Report {
    /// Sorts the `rune:` lines of `stderr`.
    pub fn scan(stderr: &str) -> Report {
        let mut r = Report::default();
        for line in stderr.lines() {
            match classify(line) {
                None => {}
                Some(Kind::Canary) => r.canary = true,
                Some(Kind::Known) => r.known.push(line.trim().to_owned()),
                Some(Kind::Timing) => r.timing.push(line.trim().to_owned()),
                Some(Kind::Unexpected) => r.unexpected.push(line.trim().to_owned()),
            }
        }
        r
    }

    /// Fails when the canary is missing (the check did not run) or a warning is unexpected.
    pub fn verdict(&self) -> Result<(), String> {
        if !self.canary {
            return Err("no canary warning: Rune's performance warnings did not reach the check. They exist only in \
                        debug builds, and RUNE_PERF_WARN=0 turns them off.".into());
        }
        if !self.unexpected.is_empty() {
            return Err(format!("unexpected Rune warnings:\n{}", self.unexpected.join("\n")));
        }
        Ok(())
    }

    /// The known and timing lines, for the log. Empty when there are none.
    pub fn notes(&self) -> String {
        let mut out = String::new();
        for (what, lines) in [("known", &self.known), ("timing, not failed on", &self.timing)] {
            for l in lines { out += &format!("Rune warning ({what}): {l}\n"); }
        }
        out
    }
}

/// The variable that tells a child test process which test it runs.
#[cfg(not(target_arch = "wasm32"))]
const CHILD: &str = "RUWEL_PERF_WARN_CHILD";

/// Runs `body` in a child process of this test binary and checks the Rune warnings it prints.
///
/// Call it from the test named `test` (its path in the binary, such as `tests::my_test`). In the
/// child, it causes the [`canary`] and runs `body`. In the parent, it runs that one test in the
/// child, reads its stderr and fails on a failed child, a missing canary or an unexpected
/// warning. It returns the report so a test can check more.
///
/// A child process is needed because the test harness captures what a test prints, and Rune
/// warns once per process.
#[cfg(not(target_arch = "wasm32"))]
pub fn check_in_child(test: &str, body: impl FnOnce()) -> Option<Report> {
    if std::env::var(CHILD).as_deref() == Ok(test) {
        let _ = canary();
        body();
        return None;
    }
    let out = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, test)
        // The check needs the warnings on.
        .env_remove("RUNE_PERF_WARN")
        .output()
        .expect("run the test in a child process");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "the child test failed:\n{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the child ran no test named {test}:\n{stdout}");
    let report = Report::scan(&stderr);
    eprint!("{}", report.notes());
    if let Err(e) = report.verdict() { panic!("{e}"); }
    Some(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_sort_by_kind() {
        let w = |s: &str| format!("rune: {s}. {WARNING}");
        let hover = w("`on_hover_change` set at src/app.rs:3:4 committed the view for 8 elements (as \"#0/a\"): each one ...");
        assert_eq!(classify(&hover), Some(Kind::Known));
        assert_eq!(classify(&w("`on_hover` set at src/app.rs:3:4 committed the view for 8 elements")), Some(Kind::Unexpected));
        let same = "re-ran the view 8 times in a row and nothing changed: call `tx.live_only()` when the handler changes nothing the view reads";
        assert_eq!(classify(&w(&format!("`on_key_up` {same}"))), Some(Kind::Known));
        assert_eq!(classify(&w(&format!("`on_key` {same}"))), Some(Kind::Known));
        assert_eq!(classify(&w(&format!("`on_press` {same}"))), Some(Kind::Unexpected));
        assert_eq!(classify("rune: commit took 30.1 ms, over RUNE_COMMIT_BUDGET_MS=16: view 1"), Some(Kind::Timing));
        assert_eq!(classify(&w("`on_press` on \"#0/a\" blocked 20 ms (CPU 1 ms) on the main thread: move IO off it")), Some(Kind::Timing));
        assert_eq!(classify(&w("`poll` committed the view on 10 of 12 frames of a scroll: return true")), Some(Kind::Unexpected));
        assert_eq!(classify("rune: 1 frames at 60 fps, gpu init 18.8 ms, first frame 12.39 ms"), None, "headless statistics");
        assert_eq!(classify("rune-placed {}"), None);
        assert_eq!(classify("hello"), None);
    }

    #[test]
    fn a_report_without_the_canary_fails() {
        assert!(Report::scan("").verdict().is_err());
        let canary = format!("rune: `memo({CANARY_ID:?}, ..)` at src/x.rs:1:1 replaced its root's key");
        assert!(Report::scan(&canary).verdict().is_ok());
        let bad = format!("{canary}\nrune: idle window still drawing: check `wake_after` loops. {WARNING}");
        assert!(Report::scan(&bad).verdict().unwrap_err().contains("idle window"));
    }

    /// The canary reaches a child's stderr. This fails in a release build, where Rune has no
    /// warnings, and when the check stops reading the child.
    #[test]
    fn the_canary_reaches_the_check() {
        let r = check_in_child("ruwel::perf_warn::tests::the_canary_reaches_the_check", || {});
        if let Some(r) = r { assert!(r.canary); }
    }

    #[derive(Default)]
    struct Buttons { ix: crate::ruwel::Ix }
    impl crate::ruwel::HasIx for Buttons {
        fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
    }
    const KEYS: [&str; 10] = ["b0", "b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9"];
    fn buttons(s: &Buttons, _: &mut rune::Cx<Buttons>) -> El {
        let t = &crate::ruwel::Theme::light();
        rune::col().children(KEYS.map(|k| crate::ruwel::button(s, t, k, k, crate::ruwel::ButtonKind::Default, true, |_| {})))
    }

    #[derive(Default)]
    struct Counted { ix: crate::ruwel::Ix, seen: usize }
    impl crate::ruwel::HasIx for Counted {
        fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
    }
    /// A window that counts each key before its controls get it.
    fn counted(s: &Counted, _: &mut rune::Cx<Counted>) -> El {
        let t = &crate::ruwel::Theme::light();
        rune::col().key("window")
            .child(rune::text(format!("seen {}", s.seen)))
            .child(crate::ruwel::button(s, t, "ok", "OK", crate::ruwel::ButtonKind::Default, true, |_| {}))
            .child(crate::ruwel::segmented_control(s, t, "seg", &[("a", "A"), ("b", "B")], 0, true, |_, _| {}))
            .on_key_preview(|s: &mut Counted, _, _| { s.seen += 1; false })
    }

    /// A control that changes nothing for a key doesn't hide what the app changed for the same key before it.
    #[test]
    fn the_app_sees_its_own_change_for_a_key_that_changes_no_control() {
        let mut rt = crate::ruwel::fonts::runtime(Counted::default(), counted, (240.0, 200.0), rune::Env::new(false, 1.0));
        let shown = |rt: &rune::Runtime<Counted>| rt.elements().iter().find_map(|e| e.text.as_deref().filter(|t| t.starts_with("seen")).map(str::to_owned)).unwrap();
        let key = |key| rune::KeyEvent { key, mods: rune::Mods::default() };
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("ok", false)); rt.frame(1.0 / 60.0);
        rt.key(key(rune::Key::Text(" ".into()))); rt.frame(1.0 / 60.0);
        for _ in 0..3 { rt.repeat_key(key(rune::Key::Text(" ".into()))); rt.frame(1.0 / 60.0); }
        let held = shown(&rt);
        rt.key_up(key(rune::Key::Text(" ".into()))); rt.frame(1.0 / 60.0);
        rt.update(|_, tx| tx.focus("seg", false)); rt.frame(1.0 / 60.0);
        rt.key(key(rune::Key::Right)); rt.frame(1.0 / 60.0);
        assert_eq!([held, shown(&rt)], ["seen 4", "seen 5"]);
    }

    /// Rune names the site of a hover handler in its warning. With `#[track_caller]` on
    /// `interactive` and on `button`, that site is the code that built the buttons (this file).
    #[test]
    fn hover_warnings_name_the_code_that_built_the_control() {
        let r = check_in_child("ruwel::perf_warn::tests::hover_warnings_name_the_code_that_built_the_control", || {
            let mut rt = crate::ruwel::fonts::runtime(Buttons::default(), buttons, (120.0, 400.0), rune::Env::new(false, 1.0));
            rt.frame(0.0);
            for k in KEYS {
                let (x, y) = rt.find(k).expect("button");
                rt.pointer_move(x, y);
                rt.frame(1.0 / 60.0);
            }
        });
        if let Some(r) = r {
            assert!(r.known.iter().any(|l| l.contains(&format!("set at {}:", file!()))), "{:?}", r.known);
        }
    }
}
