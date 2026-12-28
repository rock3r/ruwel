//! Sends a file to a server that follows the protocol of `docs/uploads.md`.
//!
//! ```sh
//! cargo run -p ruwel-app-core --features upload --example upload -- http://localhost:8080/reports report.zip
//! ```
use ruwel_app_core::upload::{UploadId, Uploader};
use std::{env, error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [address, path] = &args[..] else { return Err("give an address and a file".into()) };
    let (file, id) = (fs::read(path)?, UploadId::random()?);
    let (all, mut last) = (file.len() as u64, None);
    let receipt = Uploader::new(address)?.send(&id, "application/zip", file, |sent| {
        if last.replace(sent) != Some(sent) { println!("{sent} of {all} bytes are out") }
        true
    })?;
    println!("The server has it. Reference: {}", receipt.reference.as_deref().unwrap_or("none"));
    Ok(())
}
