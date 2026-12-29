//! What tracing costs. Run it in release: `cargo run --release -p ruwel-app-core --features trace --example trace_cost`.
use ruwel_app_core::trace;
use std::{hint::black_box, time::Instant};

const ROUNDS: u32 = 15;
const CALLS: u32 = 200_000;

/// The median time of one call, in nanoseconds.
fn time(mut call: impl FnMut(u32)) -> f64 {
    let mut rounds: Vec<f64> = (0..ROUNDS).map(|_| {
        let start = Instant::now();
        for i in 0..CALLS { call(black_box(i)); }
        start.elapsed().as_secs_f64() * 1e9 / f64::from(CALLS)
    }).collect();
    rounds.sort_by(f64::total_cmp);
    rounds[rounds.len() / 2]
}

fn main() {
    if cfg!(debug_assertions) { eprintln!("This is a debug build. Its numbers say nothing about an app: use --release."); }
    let measure = || [
        ("an empty loop", time(|i| { black_box(i); })),
        ("section", time(|i| { trace::section!("Section"); black_box(i); })),
        ("section with a text", time(|i| { trace::section!("Section", "item {i}"); black_box(i); })),
        ("async section", time(|i| { let _section = trace::async_section("Async"); black_box(i); })),
        ("counter", time(|i| trace::counter("Counter", f64::from(i)))),
        ("the clock, for comparison", time(|_| { black_box(Instant::now()); })),
    ];
    let off = measure();
    trace::start();
    let on = measure();
    let recording = trace::stop().expect("it records");
    println!("{:<28}{:>10}{:>10}", "nanoseconds per call", "off", "on");
    for ((name, off), (_, on)) in off.iter().zip(&on) { println!("{name:<28}{off:>10.2}{on:>10.2}"); }
    let start = Instant::now();
    let file = recording.to_perfetto("trace_cost");
    println!("{} events became {:.1} MB in {:.0} ms", recording.events(), file.len() as f64 / 1e6, start.elapsed().as_secs_f64() * 1e3);
}
