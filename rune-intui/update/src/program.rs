use std::{env, error::Error, fs, io::Write, path::Path, process::ExitCode};
use ruwel_update::{Feed, Package, PrivateKey};

const USAGE: &str = "ruwel-update new-key <file>                       makes a private key, and prints the public one
ruwel-update public-key <file>                    prints the public key of a private one
ruwel-update sign <key file>... <feed.json> <out>  signs a feed
ruwel-update package <file>                       prints the size and the hash of a package, for the feed";

pub fn main() -> ExitCode {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    let done = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["new-key", file] => new_key(file),
        ["public-key", file] => key(file).map(|key| println!("{}", key.public())),
        ["sign", ref keys @ .., feed, out] if !keys.is_empty() => sign(keys, feed, out),
        ["package", file] => package(file),
        _ => { eprintln!("{USAGE}"); return ExitCode::from(2) }
    };
    match done { Ok(()) => ExitCode::SUCCESS, Err(error) => { eprintln!("{error}"); ExitCode::FAILURE } }
}

fn new_key(file: &str) -> Result<(), Box<dyn Error>> {
    let key = PrivateKey::random()?;
    let mut options = fs::OpenOptions::new();
    // It never writes over a key: users of the app could not get updates any more.
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut to = options.open(file).map_err(|error| format!("{file}: {error}"))?;
    writeln!(to, "{}", key.text())?;
    to.sync_all()?;
    println!("{}", key.public());
    Ok(())
}

fn package(file: &str) -> Result<(), Box<dyn Error>> {
    let (size, sha256) = fs::File::open(file).and_then(Package::measure).map_err(|error| format!("{file}: {error}"))?;
    println!(r#""size": {size}, "sha256": "{sha256}""#);
    Ok(())
}

fn key(file: &str) -> Result<PrivateKey, Box<dyn Error>> {
    let text = fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    Ok(PrivateKey::parse(&text).map_err(|error| format!("{file}: {error}"))?)
}

fn sign(keys: &[&str], from: &str, out: &str) -> Result<(), Box<dyn Error>> {
    let keys = keys.iter().map(|file| key(file)).collect::<Result<Vec<_>, _>>()?;
    let json = fs::read_to_string(from).map_err(|error| format!("{from}: {error}"))?;
    let signed = PrivateKey::sign(&keys, &json)?;
    let public = keys.iter().map(PrivateKey::public).collect::<Vec<_>>();
    let new = Feed::open(signed.as_bytes(), &public)?;
    // Apps that saw the old one refuse a smaller number, and with the same number they can't tell which one is newer.
    if Path::new(out).exists() && let Ok(old) = Feed::open(&fs::read(out)?, &public) && new.number <= old.number {
        return Err(format!("the number must be larger than {}, which is in {out}", old.number).into())
    }
    Ok(fs::write(out, signed)?)
}
