//! How much memory and CPU the process uses. See `docs/usage.md`.
use ruwel_app_core::usage::{Meter, read};
use std::{hint::black_box, time::{Duration, Instant}};

/// The numbers move by what the test uses, so they are of the right thing and in the right unit. The limits are wide, because
/// other tests run in the same process.
#[test]
fn memory_and_cpu_time_grow_by_what_the_process_uses() {
    const SIZE: usize = 200 << 20;
    let start = Instant::now();
    let before = read().expect("this system says what a process uses");
    let filled = black_box(vec![1_u8; SIZE]);
    let mut turns = 0_u64;
    while read().unwrap().cpu - before.cpu < Duration::from_millis(300) {
        turns = black_box(turns + 1);
        assert!(start.elapsed() < Duration::from_secs(30), "busy for 30 s, and the CPU time grew by {:?}", read().unwrap().cpu - before.cpu);
    }
    // One thread can't use more CPU time than went by.
    assert!(start.elapsed() > Duration::from_millis(100), "300 ms of CPU time in {:?}", start.elapsed());
    let grown = read().unwrap().memory.saturating_sub(before.memory) as usize;
    assert!((SIZE * 9 / 10..SIZE * 3 / 2).contains(&grown), "{grown} bytes more after {SIZE}");
    drop(filled);
}

#[test]
fn the_load_is_the_cpu_time_between_two_readings() {
    let ms = Duration::from_millis;
    let mut meter = Meter::default();
    assert_eq!(meter.busy_cores(10.0, ms(500)), None, "one reading is no load");
    assert_eq!(meter.busy_cores(12.0, ms(1500)), Some(0.5));
    assert_eq!(meter.busy_cores(14.0, ms(7500)), Some(3.0), "three threads, and only since the last reading");
    assert_eq!(meter.busy_cores(14.0, ms(7600)), None, "no time went by");
    meter.restart();
    assert_eq!(meter.busy_cores(99.0, ms(9000)), None, "after a pause");
}
