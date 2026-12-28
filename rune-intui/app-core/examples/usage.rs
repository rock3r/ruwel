//! Prints each second what this process uses, for ten seconds. It keeps one core busy, and takes 100 MB after five seconds.
//!
//! ```sh
//! cargo run -p ruwel-app-core --features usage --example usage
//! ```
//!
//! It needs only `src/usage.rs`, so it also runs without the rest of the repository: put the two files in a new Cargo
//! project, and use `mod usage;` in place of the first line.
use ruwel_app_core::usage;
use std::{hint::black_box, time::{Duration, Instant}};

fn main() {
    let (start, mut meter, mut memory) = (Instant::now(), usage::Meter::default(), Vec::new());
    for second in 0..=10 {
        while start.elapsed() < Duration::from_secs(second) { black_box(()); }
        if second == 5 { memory = black_box(vec![1_u8; 100 << 20]); }
        let before = Instant::now();
        let Some(now) = usage::read() else { return println!("this system doesn't say") };
        let took = before.elapsed();
        let load = meter.busy_cores(start.elapsed().as_secs_f64(), now.cpu);
        println!("{:5.1} MB, {} of {} cores, read in {took:.1?}", now.memory as f64 / f64::from(1 << 20), load.map_or("?".to_owned(), |load| format!("{load:.2}")), usage::cores());
    }
    drop(memory);
}
