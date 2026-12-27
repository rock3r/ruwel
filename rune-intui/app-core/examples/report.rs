//! Makes a report as an app does, prints what is in it, and saves it. Give it the path of a zip that is not there yet:
//!
//! ```sh
//! cargo run -p ruwel-app-core --features report,logs,system --example report -- report.zip
//! ```
use ruwel_app_core::{logs::{Config, Files, Logs}, report::{Collector, Content, Source}, system::SystemInfo};
use std::{env, error::Error, fs, thread, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args_os().nth(1).ok_or("give the path of the zip")?;
    let home = env::home_dir().ok_or("no home folder")?;
    let folder = env::temp_dir().join(format!("ruwel-report-example-{}", std::process::id()));
    let logs = Logs::install(Config::default().files(Files::new(&folder)))?;
    for n in 0..100_000 { log::info!("saved note {n} in {}", home.join("notes").display()); }
    let settings = format!("theme = \"dark\"\nfolder = {:?}\n", home.join("notes"));

    // An app does this on the UI thread, while a window is open.
    let info = SystemInfo::collect("Notes", "1.4");
    let collector = Collector::new()
        .source(Source::new("description.txt", || Ok("The list is empty after a restart.")))
        .source(Source::system(&info))
        .source(Source::new("settings.toml", move || Ok(settings)))
        .source(Source::new("icon.bin", || Ok(vec![0x89, 0xFF, 0, 1])))
        .source(Source::new("sync state", || Ok(Content::file("/no/such/file")?)))
        .source(Source::logs(&logs));
    let start = Instant::now();
    let report = thread::spawn(move || collector.collect()).join().map_err(|_| "the collector panicked")?;
    let collected = start.elapsed();
    for entry in report.entries() { println!("{:>9}  {}", entry.bytes().len(), entry.name()); }
    println!("\n{}", report.entries()[0].text().unwrap_or_default());
    report.save(&path)?;
    println!("collected in {collected:.1?}, all in {:.1?}, {} bytes of zip", start.elapsed(), fs::metadata(&path)?.len());
    fs::remove_dir_all(folder)?;
    Ok(())
}
