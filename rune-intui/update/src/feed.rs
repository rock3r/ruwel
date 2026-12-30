//! The feed: what is in it, and its signature.
use ring::{digest, rand::SystemRandom, signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey}};
use semver::Version;
use serde::Deserialize;
use std::{collections::BTreeMap, error::Error, fmt, io::{self, Read}, net::IpAddr, time::{Duration, SystemTime}};

/// The first line. The signature covers it too, so that nobody can use a signature that the key made for something else.
const FIRST: &str = "app-update-feed 1\n";
/// The largest file, in bytes.
pub(crate) const MOST: usize = 1 << 20;
/// The most signatures that are tried.
const MOST_SIGNATURES: usize = 8;
/// The names in `packages`: the system and the processor as in [`std::env::consts`]. On Linux also what kind of package it is.
pub(crate) const PACKAGES: [&str; 8] = [
    "macos-aarch64", "macos-x86_64", "windows-aarch64", "windows-x86_64",
    "linux-aarch64-appimage", "linux-aarch64-folder", "linux-x86_64-appimage", "linux-x86_64-folder",
];

/// The key that checks a feed. It is in the app, and it is not a secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicKey([u8; 32]);
impl PublicKey {
    /// From its 64 hexadecimal digits.
    pub fn parse(text: &str) -> Option<Self> { Some(Self(from_hex(text)?.try_into().ok()?)) }
}
impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&hex(&self.0)) }
}

/// The key that signs a feed. Who has it can tell each user of the app to open any page, so it stays away from the server.
pub struct PrivateKey { pair: Ed25519KeyPair, bytes: Vec<u8> }
impl PrivateKey {
    /// A new random one.
    pub fn random() -> Result<Self, FeedError> {
        let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| FeedError::BadKey)?;
        Self::from_bytes(made.as_ref().to_vec())
    }
    /// From the text that [`text`](Self::text) gave.
    pub fn parse(text: &str) -> Result<Self, FeedError> { Self::from_bytes(from_hex(text.trim()).ok_or(FeedError::BadKey)?) }
    fn from_bytes(bytes: Vec<u8>) -> Result<Self, FeedError> { Ok(Self { pair: Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| FeedError::BadKey)?, bytes }) }
    /// The key itself, to keep in a file or as a secret of the build server.
    pub fn text(&self) -> String { hex(&self.bytes) }
    pub fn public(&self) -> PublicKey { PublicKey(self.pair.public_key().as_ref().try_into().expect("a public key has 32 bytes")) }

    /// The file for the server: the JSON of a feed, with a signature of each key. It fails if an app could not read the feed.
    pub fn sign(keys: &[Self], json: &str) -> Result<String, FeedError> {
        if keys.is_empty() || keys.len() > MOST_SIGNATURES { return Err(FeedError::BadKey) }
        let feed = Feed::read(json)?;
        // Only here: an app must be able to read a feed with a name that a later version added.
        if let Some(name) = feed.releases.iter().flat_map(|release| release.packages.keys()).find(|name| !PACKAGES.contains(&name.as_str())) {
            return Err(FeedError::Wrong(format!("the package {name:?} is none of {}", PACKAGES.join(", "))))
        }
        let signed = format!("{FIRST}{json}");
        let signatures = keys.iter().map(|key| format!("signature {}\n", hex(key.pair.sign(signed.as_bytes()).as_ref()))).collect::<String>();
        let file = format!("{FIRST}{signatures}\n{json}");
        if file.len() > MOST { return Err(FeedError::Wrong("it is larger than 1 MB, so leave out some old versions".to_owned())) }
        Ok(file)
    }
}
/// The key itself must not get into a log.
impl fmt::Debug for PrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "PrivateKey(for {})", self.public()) }
}

/// Why something is no feed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeedError {
    /// It is another kind of file, such as the sign-in page of a network.
    NotAFeed,
    /// No key of the app made a signature in it, or somebody changed it.
    BadSignature,
    /// The signature is good, but this part of the content is wrong.
    Wrong(String),
    /// The text is no key.
    BadKey,
}
impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAFeed => f.write_str("the file is not a list of versions"),
            Self::BadSignature => f.write_str("the signature of the list of versions is wrong"),
            Self::Wrong(what) => write!(f, "the list of versions has an error: {what}"),
            Self::BadKey => f.write_str("the text is not a key"),
        }
    }
}
impl Error for FeedError {}

/// The versions of an app that its developer signed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feed {
    /// The id of the app.
    pub app: String,
    /// Each feed has a larger number than the one before it.
    pub number: u64,
    /// After this, nobody believes the feed.
    pub expires: SystemTime,
    pub releases: Vec<Release>,
}

/// One version of the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The day it came out, as `2026-12-29`.
    pub date: String,
    /// What is new, in Markdown.
    pub notes: String,
    /// The page to download it from. It starts with `https`.
    pub page: String,
    /// The systems it is for, as in [`std::env::consts::OS`]. Empty for all.
    pub systems: Vec<String>,
    /// What an app can install itself, by the name of the system. See `docs/updates.md`.
    pub packages: BTreeMap<String, Package>,
}

/// A file that has the whole app of one version for one system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// It starts with `https`, or it is on this computer.
    pub url: String,
    /// In bytes.
    pub size: u64,
    pub sha256: [u8; 32],
}
impl Package {
    /// The size and the hash of a file, as they are in the feed.
    pub fn measure(mut file: impl Read) -> io::Result<(u64, String)> {
        let (mut context, mut size, mut part) = (digest::Context::new(&digest::SHA256), 0, vec![0; 1 << 16]);
        loop {
            let read = file.read(&mut part)?;
            if read == 0 { return Ok((size, hex(context.finish().as_ref()))) }
            context.update(&part[..read]);
            size += read as u64;
        }
    }
}

#[derive(Deserialize)]
struct PackageJson { url: String, size: u64, sha256: String }
#[derive(Deserialize)]
struct FeedJson { app: String, number: u64, expires: String, releases: Vec<ReleaseJson> }
#[derive(Deserialize)]
struct ReleaseJson { version: String, date: String, #[serde(default)] notes: String, page: String, systems: Option<Vec<String>>, #[serde(default)] packages: BTreeMap<String, PackageJson> }

impl Feed {
    /// Reads a file from the server. Nothing in it is read as a feed before one of the keys agrees.
    pub fn open(file: &[u8], keys: &[PublicKey]) -> Result<Self, FeedError> {
        let mut rest = file.strip_prefix(FIRST.as_bytes()).ok_or(FeedError::NotAFeed)?;
        let mut signatures = vec![];
        loop {
            let end = rest.iter().position(|&byte| byte == b'\n').ok_or(FeedError::NotAFeed)?;
            let line = &rest[..end];
            rest = &rest[end + 1..];
            if line.is_empty() { break }
            if signatures.len() == MOST_SIGNATURES { return Err(FeedError::NotAFeed) }
            let signature = line.strip_prefix(b"signature ").and_then(|hex| from_hex(std::str::from_utf8(hex).ok()?));
            signatures.push(signature.ok_or(FeedError::NotAFeed)?);
        }
        let signed = [FIRST.as_bytes(), rest].concat();
        let good = keys.iter().any(|key| signatures.iter().any(|signature| UnparsedPublicKey::new(&ED25519, key.0).verify(&signed, signature).is_ok()));
        if !good { return Err(FeedError::BadSignature) }
        Self::read(std::str::from_utf8(rest).map_err(|_| FeedError::Wrong("it is not UTF-8".to_owned()))?)
    }

    fn read(json: &str) -> Result<Self, FeedError> {
        let feed = serde_json::from_str::<FeedJson>(json).map_err(|error| FeedError::Wrong(error.to_string()))?;
        let day = |text: &str| day(text).ok_or_else(|| FeedError::Wrong(format!("{text:?} is not a day such as 2026-12-29")));
        let releases = feed.releases.into_iter().map(|release| {
            let version = Version::parse(&release.version).map_err(|error| FeedError::Wrong(format!("version {:?}: {error}", release.version)))?;
            day(&release.date)?;
            let page = reqwest::Url::parse(&release.page).ok().filter(|page| page.scheme() == "https" && page.username().is_empty() && page.password().is_none());
            let page = page.ok_or_else(|| FeedError::Wrong(format!("the page of {version} must be an https address")))?.to_string();
            let systems = release.systems.unwrap_or_default();
            if let Some(other) = systems.iter().find(|system| !["linux", "macos", "windows"].contains(&system.as_str())) {
                return Err(FeedError::Wrong(format!("the system {other:?} of {version} is not linux, macos or windows")))
            }
            let packages = release.packages.into_iter().map(|(name, package)| {
                let wrong = |what: &str| FeedError::Wrong(format!("the package {name:?} of {version} {what}"));
                let url = reqwest::Url::parse(&package.url).ok().filter(|url| is_safe(url) && url.username().is_empty() && url.password().is_none());
                let url = url.ok_or_else(|| wrong("must have an https address"))?.to_string();
                if package.size == 0 { return Err(wrong("has no size")) }
                let sha256 = from_hex(&package.sha256).and_then(|hash| hash.try_into().ok()).ok_or_else(|| wrong("has no SHA-256 with 64 digits"))?;
                Ok((name, Package { url, size: package.size, sha256 }))
            }).collect::<Result<_, _>>()?;
            Ok(Release { version, date: release.date, notes: release.notes, page, systems, packages })
        }).collect::<Result<_, _>>()?;
        // To the end of the day.
        let expires = SystemTime::UNIX_EPOCH + Duration::from_secs((day(&feed.expires)? + 1) * 24 * 60 * 60);
        Ok(Self { app: feed.app, number: feed.number, expires, releases })
    }
}

/// The network can't change what such an address gives.
pub(crate) fn is_safe(address: &reqwest::Url) -> bool { address.scheme() == "https" || address.scheme() == "http" && is_this_computer(address) }
fn is_this_computer(address: &reqwest::Url) -> bool {
    let host = address.host_str().unwrap_or_default();
    host == "localhost" || host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The days from 1970-01-01 to a day in UTC.
fn day(text: &str) -> Option<u64> {
    let (bytes, digits) = (text.as_bytes(), |range| text.get(range).filter(|part: &&str| part.bytes().all(|b| b.is_ascii_digit()))?.parse::<u64>().ok());
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' { return None }
    let (year, month, date) = (digits(0..4)?, digits(5..7)?, digits(8..10)?);
    let leap = |year: u64| year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    let months = [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let length = *months.get(month.checked_sub(1)? as usize)?;
    if year < 1970 || date == 0 || date > length { return None }
    let years = (1970..year).map(|year| if leap(year) { 366 } else { 365 }).sum::<u64>();
    Some(years + months[..month as usize - 1].iter().sum::<u64>() + date - 1)
}

fn hex(bytes: &[u8]) -> String { bytes.iter().map(|byte| format!("{byte:02x}")).collect() }
fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| (byte as char).to_digit(16).map(|digit| digit as u8);
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if !rest.is_empty() { return None }
    pairs.iter().map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days() {
        for (text, expected) in [("1970-01-01", Some(0)), ("2000-02-29", Some(11_016)), ("2026-12-29", Some(20_816)), ("2100-03-01", Some(47_541)),
            ("2026-02-29", None), ("2100-02-29", None), ("2026-13-01", None), ("2026-00-01", None), ("2026-01-00", None), ("2026-04-31", None),
            ("1969-12-31", None), ("2026-1-01", None), ("+026-01-01", None), ("2026-12-2é", None), ("", None)] {
            assert_eq!(day(text), expected, "{text:?}");
        }
    }

    /// With one byte more than that, no app would read it.
    #[test]
    fn a_feed_has_a_most_size() {
        let keys = [PrivateKey::random().unwrap()];
        let json = |spaces: usize| format!(r#"{{"app":"dev.notes","number":1,"expires":"2027-12-31","releases":[]{}}}"#, " ".repeat(spaces));
        let small = PrivateKey::sign(&keys, &json(0)).unwrap().len();
        assert_eq!(PrivateKey::sign(&keys, &json(MOST - small)).unwrap().len(), MOST);
        assert!(PrivateKey::sign(&keys, &json(MOST - small + 1)).unwrap_err().to_string().ends_with("it is larger than 1 MB, so leave out some old versions"));
    }

    #[test]
    fn a_release_can_have_packages() {
        let key = [PrivateKey::random().unwrap()];
        let (size, sha256) = Package::measure(&b"abc"[..]).unwrap();
        assert_eq!((size, sha256.as_str()), (3, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        let good = format!(r#"{{"app":"dev.notes","number":1,"expires":"2027-12-31","releases":[{{"version":"1.5.0","date":"2026-12-30","page":"https://notes.example",
            "packages":{{"macos-aarch64":{{"url":"https://notes.example/a.tar.zst","size":{size},"sha256":"{sha256}"}}}}}}]}}"#);
        let open = |feed: String| Feed::open(feed.as_bytes(), &[key[0].public()]).unwrap().releases.remove(0).packages;
        let packages = open(PrivateKey::sign(&key, &good).unwrap());
        let package = &packages["macos-aarch64"];
        assert_eq!((package.url.as_str(), package.size, hex(&package.sha256)), ("https://notes.example/a.tar.zst", 3, sha256.clone()));
        PrivateKey::sign(&key, &good.replace("https://notes.example/a", "http://127.0.0.1:80/a")).unwrap();
        for (from, to) in [("https://notes.example/a", "http://notes.example/a"), ("https://notes.example/a", "file:///a"), ("https://notes.example/a", "https://me@notes.example/a"),
            (r#""size":3"#, r#""size":0"#), (r#""size":3"#, r#""size":-3"#), ("ba7816", "a7816"), ("ba7816", "xa7816"), ("macos-aarch64", "darwin-aarch64")] {
            let wrong = good.replace(from, to);
            assert_ne!(wrong, good);
            assert!(matches!(PrivateKey::sign(&key, &wrong), Err(FeedError::Wrong(_))), "{wrong}");
        }
        // An app of today still reads a feed with a name that only a later version knows.
        let signed = format!("{FIRST}{}", good.replace("macos-aarch64", "plan9-mips"));
        let signature = hex(key[0].pair.sign(signed.as_bytes()).as_ref());
        assert_eq!(open(signed.replacen(FIRST, &format!("{FIRST}signature {signature}\n\n"), 1)).len(), 1);
    }

    #[test]
    fn a_key_is_in_no_log() {
        let key = PrivateKey::random().unwrap();
        assert!(!format!("{key:?}").contains(&key.text()));
        assert_eq!(PrivateKey::parse(&format!("{}\n", key.text())).unwrap().public(), key.public());
    }
}
