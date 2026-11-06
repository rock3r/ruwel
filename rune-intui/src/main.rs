//! Parity fixtures: the Ruwel side of each Jewel oracle fixture (`src/fixtures/`).
//!
//! `rune-intui --fixture <name> [rune args]` runs one fixture through Rune's tooling, for example
//! `cargo run -- --fixture buttons --snap out.png --scene normal --scale 2`. `--fixture` may be left
//! out while only one fixture exists. `--list-fixtures` prints the fixture names, and
//! `--fixture <name> --list-scenes` prints that fixture's forced-state scenes, one per line.
//! `--gpu-info` prints the GPU adapter of Rune's headless renderer as JSON (for tools/provenance.py).

mod fixtures;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list-fixtures") {
        for f in fixtures::ALL { println!("{}", f.name); }
        return;
    }
    if args.iter().any(|a| a == "--gpu-info") {
        // The adapter Rune's headless renderer picks, as JSON, for the run's provenance record.
        let i = rune::render::Gpu::headless().adapter.get_info();
        println!("{}", serde_json::json!({"name": i.name, "backend": format!("{:?}", i.backend),
            "device_type": format!("{:?}", i.device_type), "driver": i.driver, "driver_info": i.driver_info}));
        return;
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
