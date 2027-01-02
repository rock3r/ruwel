//! Parity fixtures: the Ruwel side of each Jewel oracle fixture (`src/fixtures/`).
//!
//! `rune-intui --fixture <name> [rune args]` runs one fixture through Rune's tooling, for example
//! `cargo run --bin rune-intui -- --fixture buttons --snap out.png --scene normal --scale 2`. `--fixture` may be left
//! out while only one fixture exists. `--list-fixtures` prints the fixture names, and
//! `--fixture <name> --list-scenes` prints that fixture's forced-state scenes, one per line.
//! `--record <out> <scenarios>` writes the pictures and the trees of all fixtures, or of the `--fixture`, which the parity run
//! compares with Jewel (`record.rs`). With `--rune-host`, Rune's own popup host shows the popups (`ruwel::shared_popup`).
//! `--gpu-info` prints the GPU adapter of Rune's headless renderer as JSON (for tools/provenance.py).
//! `--perf-warn-canary` causes one Rune warning on purpose, on stderr. `--check-perf-warnings <log>`
//! sorts the Rune warnings in a log of stderr and fails when the canary is missing or a warning is
//! unexpected (see `ruwel::perf_warn`). run_parity.sh uses both. A caret doesn't blink here, as the
//! oracles hold theirs still (`ruwel::caret::set_blink`).

mod fixtures;
mod player;
mod record;

fn main() {
    // A caret holds still in the parity runs, as the oracles' does (`NoCaretBlink`, #239).
    ruwel::caret::set_blink(false);
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list-fixtures") {
        for f in fixtures::ALL { println!("{}", f.name); }
        return;
    }
    if args.iter().any(|a| a == "--perf-warn-canary") {
        let _ = ruwel::perf_warn::canary();
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--check-perf-warnings") {
        let path = args.get(i + 1).unwrap_or_else(|| fail("--check-perf-warnings needs a log file"));
        let log = std::fs::read_to_string(path).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
        let report = ruwel::perf_warn::Report::scan(&log);
        print!("{}", report.notes());
        match report.verdict() {
            Ok(()) => println!("Rune warnings: none unexpected ({} known, {} timing).", report.known.len(), report.timing.len()),
            Err(e) => fail(&e),
        }
        return;
    }
    if args.iter().any(|a| a == "--gpu-info") {
        // The adapter Rune's headless renderer picks, as JSON, for the run's provenance record.
        let i = rune::render::Gpu::headless().adapter.get_info();
        println!("{}", serde_json::json!({"name": i.name, "backend": format!("{:?}", i.backend),
            "device_type": format!("{:?}", i.device_type), "driver": i.driver, "driver_info": i.driver_info}));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--record") {
        let [out, scenarios] = [1, 2].map(|n| std::path::PathBuf::from(args.get(i + n).unwrap_or_else(|| fail("--record needs a folder to write to and the folder of the scenarios"))));
        let only = args.iter().position(|a| a == "--fixture").map(|i| args.get(i + 1).map_or("", String::as_str));
        let fixtures: Vec<_> = fixtures::ALL.iter().filter(|f| only.is_none_or(|o| o == f.name)).collect();
        if fixtures.is_empty() { fail("no such fixture; see --list-fixtures") }
        let host = if args.iter().any(|a| a == "--rune-host") { record::Host::Rune } else { record::Host::Patches };
        return record::record_all(&fixtures, host, &scenarios, &out);
    }
    let fixture = match args.iter().position(|a| a == "--fixture") {
        Some(i) => {
            let name = args.get(i + 1).cloned().unwrap_or_else(|| fail("--fixture needs a name"));
            args.drain(i..i + 2);
            fixtures::find(&name).unwrap_or_else(|| fail(&format!("no fixture {name:?}; see --list-fixtures")))
        }
        None if fixtures::ALL.len() == 1 => &fixtures::ALL[0],
        None => fail("several fixtures exist: pass --fixture <name> (see --list-fixtures)"),
    };
    if args.iter().any(|a| a == "--list-scenes") {
        for s in (fixture.scenes)() { println!("{s}"); }
        return;
    }
    (fixture.run)(args);
}

fn fail(msg: &str) -> ! {
    eprintln!("rune-intui: {msg}");
    std::process::exit(2);
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod theme_use;
