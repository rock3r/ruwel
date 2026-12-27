//! Prints what `system` finds on this computer. It opens a small window for a moment, because the displays and the GPU
//! need one:
//!
//! ```sh
//! cargo run -p ruwel-app-core --features system --example system_info
//! ```
use ruwel_app_core::system::{SystemInfo, watch_gpu};
use rune::{App, AppSpec, Tx, el};
use std::time::{Duration, Instant};

fn main() {
    let start = Instant::now;
    watch_gpu(App::new(AppSpec { poll: Some(poll), ..AppSpec::new("System info", (200.0, 100.0), start, |_, _| el()) })).run();
}

fn poll(start: &mut Instant, _: f64, tx: &mut Tx) -> bool {
    let before = Instant::now();
    let info = SystemInfo::collect("System info", "1.0");
    let took = before.elapsed();
    if info.gpu.is_some() || start.elapsed() > Duration::from_secs(5) {
        println!("{info}\n\nread in {took:.1?}");
        tx.quit();
    }
    tx.wake_after(Duration::from_millis(50));
    // Only a frame says which GPU draws it.
    true
}
