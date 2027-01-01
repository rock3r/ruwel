//! The frames of a real app, which is this program again. Rune draws it into a picture, without a window.
use ruwel_app_core::{profiler::{self, Part}, system::SystemInfo};
use rune::{App, AppSpec, Cx, El, text};
use std::{env, process::Command, thread::sleep, time::Duration};

const SLOW: Duration = Duration::from_millis(30);

fn view(_: &(), _: &mut Cx<()>) -> El {
    sleep(SLOW);
    text("Slow")
}

fn main() {
    if env::var_os("PROFILER_CHILD").is_some() {
        profiler::start();
        assert!(profiler::recording());
        // Not `run`: in a build with ruwel-test, which turns on hooks of Rune's own tests, Rune stops a headless `run`.
        profiler::frames(App::new(AppSpec::new("Child", (200.0, 100.0), || (), view))).try_run().unwrap();
        let recorded = profiler::stop().expect("it recorded");
        assert!(!profiler::recording() && profiler::stop().is_none());
        println!("frames {} gpu {}", recorded.frames.len(), SystemInfo::collect("Child", "1").gpu.is_some());
        for frame in &recorded.frames {
            assert!(recorded.start <= frame.start && frame.start < frame.end && frame.end <= recorded.end);
            let sum: Duration = frame.parts.iter().sum();
            assert_eq!(sum, frame.end - frame.start, "each moment is in one part: {frame:?}");
            assert_eq!(frame.work() + frame.part(Part::Display), sum);
        }
        let slow = recorded.frames.iter().max_by_key(|frame| frame.work()).expect("a frame");
        assert!(slow.part(Part::View) >= SLOW, "the app's view is slow: {slow:?}");
        assert!(slow.part(Part::Layout) > Duration::ZERO && slow.part(Part::Paint) > Duration::ZERO, "{slow:?}");
        return;
    }
    let picture = env::temp_dir().join(format!("profiler-{}.png", std::process::id()));
    let child = Command::new(env::current_exe().unwrap()).arg("--snap").arg(&picture).env("PROFILER_CHILD", "1").output().unwrap();
    let _ = std::fs::remove_file(picture);
    let (out, err) = (String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
    assert!(child.status.success(), "{out}{err}");
    print!("{out}");
    println!("test the_frames_of_an_app_are_recorded ... ok");
}
