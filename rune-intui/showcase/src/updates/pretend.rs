//! An installation that only looks like one, as the showcase has no newer version of itself. An app has `SelfUpdate` instead.
use rune::{Tx, Waker};
use ruwel_app::updates::{Failure, Install, Step};
use ruwel_update::Release;
use std::{sync::{Arc, atomic::{AtomicUsize, Ordering::Relaxed}}, time::{Duration, Instant}};

const TOTAL: u64 = 48_300_000;
// Long enough to look at it, but not in a test.
const DOWNLOAD: Duration = Duration::from_millis(if cfg!(test) { 400 } else { 4000 });
const PREPARE: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 1500 });
const TICK: Duration = Duration::from_millis(50);

/// `end` is an index of [`super::ENDS`].
pub struct Pretend { pub end: Arc<AtomicUsize>, pub step: Step, version: String, since: Instant }

impl Pretend {
    pub fn new(end: Arc<AtomicUsize>) -> Self { Self { end, step: Step::Idle, version: String::new(), since: Instant::now() } }
    fn next(&self) -> Step {
        let spent = self.since.elapsed();
        match &self.step {
            Step::Downloading { .. } if self.end.load(Relaxed) == 1 && spent > DOWNLOAD / 2 => Step::Failed(Failure::Other("the server gave no answer".to_owned())),
            Step::Downloading { .. } if spent < DOWNLOAD => Step::Downloading { done: (TOTAL as f64 * spent.as_secs_f64() / DOWNLOAD.as_secs_f64()) as u64, total: TOTAL },
            Step::Downloading { .. } => Step::Preparing,
            Step::Preparing if spent > DOWNLOAD + PREPARE => Step::Ready,
            // A real app starts again here, and has nothing to tell if all is good.
            Step::Restarting if spent > PREPARE => if self.end.load(Relaxed) == 2 { Step::Reverted(self.version.clone()) } else { Step::Idle },
            step => step.clone(),
        }
    }
}

impl Install for Pretend {
    fn can_install(&self, _: &Release) -> bool { true }
    fn start(&mut self, release: &Release) { (self.step, self.version, self.since) = (Step::Downloading { done: 0, total: TOTAL }, release.version.to_string(), Instant::now()) }
    fn cancel(&mut self) { self.step = Step::Idle }
    fn restart(&mut self, _: &mut Tx) { (self.step, self.since) = (Step::Restarting, Instant::now()) }
    fn poll(&mut self, tx: &mut Tx) -> bool {
        let step = self.next();
        if matches!(step, Step::Downloading { .. } | Step::Preparing | Step::Restarting) { tx.wake_after(TICK) }
        let changed = step != self.step;
        self.step = step;
        changed
    }
    fn step(&self) -> Step { self.step.clone() }
    fn set_waker(&mut self, _: Waker) {}
}
