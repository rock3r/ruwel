//! A clocked fixture's runs draw a frame every 16 ms exactly, as Compose's test clock does, so a
//! clock step lands on a frame on both sides (#168). Runs the binary with Rune's `--trace` and reads
//! each frame's time from the trace; a fixture that isn't clocked keeps Rune's 60 Hz.

use std::path::PathBuf;
use std::process::Command;

/// The time of every frame, in ms, of a run of `fixture` through the script `events`.
fn frame_times(fixture: &str, events: &str) -> (f64, Vec<f64>) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("clock_frames_{fixture}"));
    std::fs::create_dir_all(&dir).unwrap();
    let (script, trace) = (dir.join("script.json"), dir.join("trace.jsonl"));
    std::fs::write(&script, events).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rune-intui"))
        .args(["--fixture", fixture, "--script", script.to_str().unwrap(), "--trace", trace.to_str().unwrap(), "--scale", "2"])
        .output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let lines: Vec<serde_json::Value> = std::fs::read_to_string(&trace).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let hz = lines.iter().find(|l| l["type"] == "header").and_then(|h| h["hz"].as_f64()).expect("a trace header with hz");
    (hz, lines.iter().filter_map(|l| l["t"].as_f64()).collect())
}

#[test]
fn a_clocked_fixture_draws_a_frame_every_16_ms() {
    let marks = r#"{"events": [{"t": 0.0, "type": "mark", "name": "a"}, {"t": 0.208, "type": "mark", "name": "b"}, {"t": 0.528, "type": "mark", "name": "c"}]}"#;
    let (hz, times) = frame_times("indeterminate_progress_bars", marks);
    eprintln!("frame times at {hz} Hz: {times:?}");
    assert_eq!(hz, 62.5);
    assert!(times.len() > 33, "the run reaches 528 ms: {times:?}");
    for (k, t) in times.iter().enumerate() {
        assert!((t - 16.0 * k as f64).abs() < 1e-9, "frame {k} is at {t} ms, not {} ms", 16 * k);
    }
    for at in [0.0, 208.0, 528.0] {
        assert!(times.iter().any(|t| (t - at).abs() < 1e-9), "a frame at the clock step's {at} ms: {times:?}");
    }
}

#[test]
fn a_fixture_that_is_not_clocked_keeps_60_hz() {
    let (hz, _) = frame_times("progress_bars", r#"{"events": [{"t": 0.1, "type": "mark", "name": "a"}]}"#);
    assert_eq!(hz, 60.0);
}
