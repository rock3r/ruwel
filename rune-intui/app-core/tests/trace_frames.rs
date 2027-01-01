//! The parts of a frame of a real app, next to the app's own sections. The app is this program again, and Rune draws it into a
//! picture, without a window.
mod perfetto;
use ruwel_app_core::trace;
use rune::{App, AppSpec, Cx, El, text};
use std::{env, fs, process::Command};

fn view(_: &(), _: &mut Cx<()>) -> El {
    trace::section!("Make rows");
    text("Row")
}

fn main() {
    if let Some(file) = env::var_os("TRACE_CHILD") {
        trace::start();
        // Not `run`: in a build with ruwel-test, which turns on hooks of Rune's own tests, Rune stops a headless `run`.
        trace::frames(App::new(AppSpec::new("Child", (200.0, 100.0), || (), view))).try_run().unwrap();
        trace::stop().expect("it recorded").save("Child", file).unwrap();
        return;
    }
    let folder = env::temp_dir().join(format!("trace-frames-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let (file, picture) = (folder.join("child.pftrace"), folder.join("child.png"));
    let child = Command::new(env::current_exe().unwrap()).arg("--snap").arg(&picture).env("TRACE_CHILD", &file).output().unwrap();
    assert!(child.status.success(), "{}", String::from_utf8_lossy(&child.stderr));
    let read = perfetto::read(&fs::read(&file).unwrap());
    let events = read.on("main");
    assert!(read.events.is_sorted_by_key(|e| e.at), "Rune's times and the app's are of one clock: {events:#?}");
    let place = |event: &str| events.iter().position(|e| e.starts_with(event)).unwrap_or_else(|| panic!("no {event}"));
    let view = place("+View");
    assert!(place("+Frame(main, frame ") < view, "a frame says which one it is, and has its parts inside");
    assert_eq!(events[view..view + 4], ["+View", "+Make rows", "-", "-"], "the app's section is inside the part of the frame that ran it");
    place("+Layout");
    place("+Paint");
    let (begun, ended) = (events.iter().filter(|e| e.starts_with('+')).count(), events.iter().filter(|e| *e == "-").count());
    assert_eq!(begun, ended);
    fs::remove_dir_all(folder).unwrap();
    println!("test the_parts_of_a_frame_are_recorded ... ok");
}
