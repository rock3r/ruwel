//! What a recording has, read back from Perfetto's format by a decoder of its own.
mod perfetto;
use perfetto::Read;
use ruwel_app_core::trace::{self, Trace};
use std::{sync::{Mutex, MutexGuard, PoisonError, mpsc}, thread, time::Duration};

/// There is one recording at a time in a process.
fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    trace::stop();
    alone
}

fn read(trace: &Trace) -> Read { perfetto::read(&trace.to_perfetto("Test app")) }

/// Runs it on a thread with a name.
fn on<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> T { thread::Builder::new().name(name.into()).spawn(work).unwrap().join().unwrap() }

#[test]
fn sections_nest_and_have_their_thread() {
    let _alone = alone();
    assert!(trace::start());
    on("worker", || {
        trace::section!("Load project");
        {
            trace::section!("Read file", "{}.txt", 1 + 1);
            thread::sleep(Duration::from_millis(5));
        }
        trace::instant("Found");
        trace::instant_with("Changed", || "settings".into());
    });
    on("other", || { trace::section!("Index"); });
    let trace = trace::stop().unwrap();
    assert_eq!((trace.events(), trace.lost()), (8, 0));
    assert!(trace.duration() >= Duration::from_millis(5));
    let read = read(&trace);
    assert_eq!(read.process, "Test app");
    assert_eq!(read.on("worker"), ["+Load project", "+Read file(2.txt)", "-", "!Found", "!Changed(settings)", "-"]);
    assert_eq!(read.on("other"), ["+Index", "-"]);
    let times: Vec<_> = read.events.iter().filter(|e| read.tracks[&e.track] == "worker").map(|e| e.at).collect();
    assert!(times.is_sorted(), "{times:?}");
    assert!(times[2] - times[1] >= 5_000_000, "in nanoseconds: {times:?}");
    assert!(u128::from(*times.last().unwrap()) <= trace.duration().as_nanos(), "from the start of the recording");
}

#[test]
fn nothing_is_made_while_nothing_records() {
    let _alone = alone();
    assert!(!trace::enabled());
    let text = || -> String { panic!("the text isn't needed") };
    trace::section!("Section", "{}", text());
    drop(trace::section_with("Section", text));
    drop(trace::async_section_with("Async", text));
    trace::instant_with("Instant", text);
    trace::counter("Counter", 1.0);
    assert!(trace::stop().is_none());
}

#[test]
fn async_sections_overlap_and_can_change_their_thread() {
    let _alone = alone();
    trace::start();
    let (send, receive) = mpsc::channel();
    on("asks", move || for i in 0..2 { send.send(trace::async_section_with("Request", || format!("page {i}"))).unwrap(); });
    on("answers", move || receive.iter().for_each(drop));
    let read = read(&trace::stop().unwrap());
    let tracks: Vec<_> = read.tracks.iter().filter(|(_, name)| *name == "Request").map(|(track, _)| *track).collect();
    assert_eq!(tracks.len(), 2, "each has its own track, so that one can end before the other");
    for track in tracks {
        let events: Vec<_> = read.events.iter().filter(|e| e.track == track).collect();
        assert_eq!(events.iter().map(|e| e.kind).collect::<Vec<_>>(), [1, 2]);
        assert!(events[0].detail.as_ref().unwrap().starts_with("page "));
        assert!(events[0].at <= events[1].at);
    }
}

/// Threads come in the order of their first event ever, so here the end comes first in the file.
#[test]
fn an_async_section_can_end_on_an_older_thread() {
    let _alone = alone();
    trace::start();
    let (send, receive) = mpsc::channel::<trace::AsyncSection>();
    let (ready, wait) = mpsc::channel();
    let old = thread::spawn(move || {
        trace::instant("First");
        ready.send(()).unwrap();
        receive.iter().for_each(drop);
    });
    wait.recv().unwrap();
    on("young", move || send.send(trace::async_section("Save")).unwrap());
    old.join().unwrap();
    let mut kinds: Vec<_> = read(&trace::stop().unwrap()).events.into_iter().filter(|e| e.kind < 3).map(|e| (e.at, e.kind, e.name)).collect();
    kinds.sort();
    assert_eq!(kinds.iter().map(|(_, kind, name)| (*kind, name.as_deref())).collect::<Vec<_>>(), [(1, Some("Save")), (2, None)]);
}

#[test]
fn a_counter_has_one_track_for_all_threads() {
    let _alone = alone();
    trace::start();
    on("a", || { trace::counter("Queue", 3.0); trace::counter("Queue", 2.5); });
    on("b", || trace::counter("Queue", -1.0));
    let read = read(&trace::stop().unwrap());
    assert_eq!(read.on("Queue"), ["=3", "=2.5", "=-1"]);
    assert_eq!(read.tracks.values().filter(|n| *n == "Queue").count(), 1);
}

#[test]
fn a_section_that_began_before_the_recording_does_not_end_another() {
    let _alone = alone();
    on("ui", || {
        let before = trace::section("Before");
        trace::start();
        let first = trace::section("First");
        let trace = trace::stop().unwrap();
        assert_eq!(read(&trace).on("ui"), ["+First"], "it still ran when the recording stopped");
        assert!(trace::start());
        let second = trace::section("Second");
        drop(before);
        drop(first);
        trace::instant("Still inside");
        drop(second);
        assert_eq!(read(&trace::stop().unwrap()).on("ui"), ["+Second", "!Still inside", "-"]);
    });
}

#[test]
fn a_second_start_leaves_the_first_recording() {
    let _alone = alone();
    assert!(trace::start());
    trace::instant("Kept");
    assert!(!trace::start());
    assert_eq!(trace::stop().unwrap().events(), 1);
    assert!(trace::stop().is_none());
}

#[test]
fn the_oldest_events_go_but_not_those_of_a_quiet_thread() {
    let _alone = alone();
    trace::start_with(4096);
    let (go, wait) = mpsc::channel::<()>();
    let (ready, started) = mpsc::channel();
    let quiet = thread::Builder::new().name("quiet".into()).spawn(move || {
        let _section = trace::section("Waits");
        ready.send(()).unwrap();
        wait.recv().unwrap();
    }).unwrap();
    started.recv().unwrap();
    on("busy", || {
        let _outer = trace::section("Outer");
        for i in 0..10_000 { trace::counter("i", f64::from(i)); }
    });
    go.send(()).unwrap();
    quiet.join().unwrap();
    let trace = trace::stop().unwrap();
    let read = read(&trace);
    assert_eq!(read.on("quiet"), ["+Waits", "-"]);
    let values = read.on("i");
    assert_eq!(values.last().unwrap(), "=9999");
    assert!((2_000..=4_096).contains(&values.len()), "{}", values.len());
    assert_eq!(trace.lost() + trace.events() as u64, 10_004);
    assert!(read.on("busy").is_empty(), "the start of Outer went, so its end has nothing to end");
}

/// Each thread makes less than fills its first piece, and ends.
#[test]
fn short_threads_do_not_take_more_than_the_limit() {
    let _alone = alone();
    trace::start_with(1024);
    for i in 0..2048 { on("short", move || trace::counter("i", f64::from(i))); }
    let trace = trace::stop().unwrap();
    assert!(trace.events() <= 16, "1024 slots are 16 first pieces, and there are {} events", trace.events());
    assert_eq!(trace.lost() + trace.events() as u64, 2048);
    assert_eq!(read(&trace).on("i").last().unwrap(), "=2047");
}

/// The thread asked whether to record before the stop, and has its event only after it.
#[test]
fn a_stopped_recording_does_not_change() {
    let _alone = alone();
    trace::start();
    let (go, wait) = mpsc::channel::<()>();
    let (ready, started) = mpsc::channel();
    let slow = thread::spawn(move || {
        trace::instant("Before");
        trace::instant_with("Slow", || {
            ready.send(()).unwrap();
            wait.recv().unwrap();
            String::new()
        });
    });
    started.recv().unwrap();
    let trace = trace::stop().unwrap();
    let file = trace.to_perfetto("Test app");
    go.send(()).unwrap();
    slow.join().unwrap();
    assert_eq!(trace.events(), 1);
    assert!(trace.to_perfetto("Test app") == file);
}

#[test]
fn many_threads_record_everything() {
    let _alone = alone();
    trace::start();
    thread::scope(|s| for _ in 0..8 { s.spawn(|| for _ in 0..5_000 { trace::section!("Work"); }); });
    let trace = trace::stop().unwrap();
    assert_eq!((trace.events(), trace.lost()), (80_000, 0));
}

#[test]
fn it_saves_a_file() {
    let _alone = alone();
    trace::start();
    trace::instant("Here");
    let trace = trace::stop().unwrap();
    let path = std::env::temp_dir().join(format!("trace-{}.pftrace", std::process::id()));
    trace.save("Test app", &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), trace.to_perfetto("Test app"));
    std::fs::remove_file(path).unwrap();
}
