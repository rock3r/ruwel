//! Gets the feed from the server and compares it with the app that runs.
use crate::feed::{Feed, FeedError, MOST, Package, PublicKey, Release, is_safe};
use reqwest::{Client, Url, header, redirect};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, env::consts::OS, error::Error, fmt, fs, io, path::PathBuf, sync::{Arc, Mutex, MutexGuard, PoisonError}, time::{Duration, SystemTime}};

/// How long a check can take in all.
const PATIENCE: Duration = Duration::from_secs(30);
/// The most times that the server can send the check to another address.
const MOST_REDIRECTS: usize = 5;

/// Why a [`Checker`] can't work. All of it comes from the developer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadSetup {
    /// The version of the app is not such as `1.4.0`.
    Version(String),
    /// The address is no URL that starts with `https`. `http` is for a server on this computer.
    Address,
    /// This text is no public key, or there is no key.
    Key(String),
}
impl fmt::Display for BadSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(text) => write!(f, "{text:?} is not a version such as 1.4.0"),
            Self::Address => f.write_str("the address of the feed must start with https"),
            Self::Key(text) => write!(f, "{text:?} is not a public key"),
        }
    }
}
impl Error for BadSetup {}

/// Why a check says nothing about new versions. It doesn't mean that the app is up to date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckError {
    /// The server did not give a feed: there is no network, or the server fails.
    Unreachable(String),
    Feed(FeedError),
    /// The feed is for the app with this id.
    OtherApp(String),
    /// An earlier check saw a newer feed. The server is wrong, or somebody hides a version.
    Older { seen: u64, got: u64 },
    /// An earlier check saw a feed with this number and other content. The developer gave two feeds the same number, or somebody has the key.
    Different(u64),
    /// The feed is too old, or the clock of this computer is wrong.
    Expired,
}
impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(why) => write!(f, "the server for updates did not answer: {why}"),
            Self::Feed(error) => error.fmt(f),
            Self::OtherApp(app) => write!(f, "the list of versions is for {app:?}"),
            Self::Older { seen, got } => write!(f, "the list of versions has number {got}, and an earlier one had {seen}"),
            Self::Different(number) => write!(f, "there are two lists of versions with the number {number}"),
            Self::Expired => f.write_str("the list of versions is too old"),
        }
    }
}
impl Error for CheckError {}

/// What stays on the disk between two starts.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct Memory { number: u64, content: String, checked: u64, skipped: Option<Version> }

/// The versions of the last good check, and the end of its feed.
#[derive(Debug)]
struct Last { until: SystemTime, releases: Arc<[Release]> }

/// Looks for new versions of one app.
#[derive(Debug)]
pub struct Checker { app: String, running: Version, address: Url, keys: Vec<PublicKey>, file: PathBuf, previews: bool, turn: Mutex<()>, last: Mutex<Option<Last>> }

impl Checker {
    /// `app` is the id in the feed, and `running` the version of this app, such as `env!("CARGO_PKG_VERSION")`. The keys are the
    /// public ones that can sign the feed: write them in the code. `file` is where the checker keeps what it saw, in the app's own
    /// folder.
    pub fn new(app: &str, running: &str, address: &str, keys: &[&str], file: impl Into<PathBuf>) -> Result<Self, BadSetup> {
        let running = Version::parse(running).map_err(|_| BadSetup::Version(running.to_owned()))?;
        let address = Url::parse(address).ok().filter(is_safe).ok_or(BadSetup::Address)?;
        if keys.is_empty() { return Err(BadSetup::Key(String::new())) }
        let keys = keys.iter().map(|key| PublicKey::parse(key).ok_or_else(|| BadSetup::Key((*key).to_owned()))).collect::<Result<_, _>>()?;
        Ok(Self { app: app.to_owned(), previews: !running.pre.is_empty(), running, address, keys, file: file.into(), turn: Mutex::default(), last: Mutex::default() })
    }

    /// Whether versions such as `1.5.0-beta.1` count. At first only if one runs now.
    pub fn previews(mut self, previews: bool) -> Self { self.previews = previews; self }

    /// The version that runs now.
    pub fn running(&self) -> &Version { &self.running }

    /// Whether the last day of the feed that the last good check read is not over. After it, a new check must say again which versions
    /// are good. Also true before the first check.
    pub fn is_current(&self) -> bool { self.is_current_at(SystemTime::now()) }
    fn is_current_at(&self, now: SystemTime) -> bool { self.last().as_ref().is_none_or(|last| now < last.until) }
    fn last(&self) -> MutexGuard<'_, Option<Last>> { self.last.lock().unwrap_or_else(PoisonError::into_inner) }

    /// What the last good check gave, also if nobody took its result. `None` before the first one.
    pub fn latest(&self) -> Option<Arc<[Release]>> { self.last().as_ref().map(|last| last.releases.clone()) }

    /// As if the last day of the feed was over. For tests, which can't wait for it.
    #[doc(hidden)]
    pub fn end_feed(&self) { if let Some(last) = self.last().as_mut() { last.until = SystemTime::UNIX_EPOCH } }

    /// Whether the last good check is this long ago, for a check that the user did not ask for.
    pub fn due(&self, every: Duration) -> bool {
        // Also when the clock went back.
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH + Duration::from_secs(self.memory().checked)).map_or(true, |ago| ago >= every)
    }

    /// Asks the server, and gives the versions that are newer than this app and are for this system, the newest first. **Call it on
    /// a thread of its own.** It can take 30 seconds.
    pub fn check(&self) -> Result<Vec<Release>, CheckError> {
        let file = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|error| error.to_string())
            .and_then(|runtime| runtime.block_on(get(&self.address))).map_err(CheckError::Unreachable)?;
        self.read(&file, SystemTime::now(), OS)
    }

    fn read(&self, file: &[u8], now: SystemTime, system: &str) -> Result<Vec<Release>, CheckError> {
        let feed = Feed::open(file, &self.keys).map_err(CheckError::Feed)?;
        if feed.app != self.app { return Err(CheckError::OtherApp(feed.app)) }
        let Feed { number, expires, mut releases, .. } = feed;
        releases.retain(|release| {
            let newer = release.version.cmp_precedence(&self.running).is_gt();
            newer && (self.previews || release.version.pre.is_empty()) && (release.systems.is_empty() || release.systems.iter().any(|one| one == system))
        });
        releases.sort_by_key(|release| Reverse(release.version.clone()));
        {
            let _turn = self.turn();
            let memory = self.memory();
            if number < memory.number { return Err(CheckError::Older { seen: memory.number, got: number }) }
            // Without the signatures, as the same feed can get one more.
            let content = Package::measure(file.split_at(file.windows(2).position(|two| two == b"\n\n").unwrap_or(0)).1).unwrap_or_default().1;
            if number == memory.number && !memory.content.is_empty() && content != memory.content { return Err(CheckError::Different(number)) }
            if now >= expires { return Err(CheckError::Expired) }
            let checked = now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
            // Without the file, the next check can't see that a feed is older than this one. This feed is good all the same.
            let _ = self.keep(&Memory { number, content, checked, ..memory });
            *self.last() = Some(Last { until: expires, releases: releases.as_slice().into() });
        }
        Ok(releases)
    }

    /// The user doesn't want to hear about this version again, nor about an older one.
    pub fn skip(&self, version: &Version) -> io::Result<()> {
        let _turn = self.turn();
        if self.is_skipped(version) { return Ok(()) }
        self.keep(&Memory { skipped: Some(version.clone()), ..self.memory() })
    }
    /// Whether the user skipped this version, for a check that the user did not ask for.
    pub fn is_skipped(&self, version: &Version) -> bool { self.memory().skipped.is_some_and(|skipped| version.cmp_precedence(&skipped).is_le()) }

    /// While this lives, no other thread and no other copy of the app changes the file. If the system can't lock a file there, only
    /// this copy is sure.
    fn turn(&self) -> (MutexGuard<'_, ()>, Option<fs::File>) {
        let turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(folder) = self.file.parent() { let _ = fs::create_dir_all(folder); }
        let mut name = self.file.clone().into_os_string();
        name.push(".lock");
        let lock = fs::File::options().create(true).truncate(false).write(true).open(name).ok().filter(|file| file.lock().is_ok());
        (turn, lock)
    }
    /// A file that is not there or that nobody can read is as no file.
    fn memory(&self) -> Memory { fs::read(&self.file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default() }
    fn keep(&self, memory: &Memory) -> io::Result<()> {
        if let Some(folder) = self.file.parent() { fs::create_dir_all(folder)?; }
        // Two apps at the same time write two files.
        let mut new = self.file.clone().into_os_string();
        new.push(format!(".{}.new", std::process::id()));
        fs::write(&new, serde_json::to_vec(memory)?)?;
        fs::rename(&new, &self.file).inspect_err(|_| { let _ = fs::remove_file(&new); })
    }
}

/// The certificates and the proxy are those of the system. The request says nothing about the user, the computer or the version.
async fn get(address: &Url) -> Result<Vec<u8>, String> {
    let here = address.scheme() == "http";
    let policy = redirect::Policy::custom(move |to| {
        if to.previous().len() > MOST_REDIRECTS { return to.error("too many redirects") }
        // A server on the internet must not send the check to this computer.
        if to.url().scheme() == "https" || here && is_safe(to.url()) { to.follow() } else { to.error("a redirect to an address without https") }
    });
    let builder = Client::builder().redirect(policy).referer(false).no_gzip().timeout(PATIENCE);
    let client = if here { builder.no_proxy() } else { builder }.build().map_err(reason)?;
    let mut response = client.get(address.clone()).header(header::CACHE_CONTROL, "no-cache").send().await.map_err(reason)?;
    if !response.status().is_success() { return Err(format!("status {}", response.status().as_u16())) }
    let mut file = vec![];
    while let Some(part) = response.chunk().await.map_err(reason)? {
        if file.len() + part.len() > MOST { return Err("its answer is too long".to_owned()) }
        file.extend_from_slice(&part);
    }
    Ok(file)
}

/// The last cause says what happened. The address can have a key in it, so it stays out.
fn reason(error: reqwest::Error) -> String {
    let error = error.without_url();
    if error.is_timeout() { return "it took too long".to_owned() }
    let mut cause: &dyn Error = &error;
    while let Some(next) = cause.source() { cause = next }
    cause.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PrivateKey;

    /// Its folder goes when the test ends.
    struct Test { key: PrivateKey, folder: PathBuf }
    impl Drop for Test { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.folder); } }
    impl Test {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("ruwel-update-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            Self { key: PrivateKey::random().unwrap(), folder }
        }
        fn checker(&self, running: &str) -> Checker {
            Checker::new("dev.notes", running, "https://notes.example/feed", &[&self.key.public().to_string()], self.folder.join("data/updates.json")).unwrap()
        }
        fn feed(&self, number: u64, releases: &[&str]) -> Vec<u8> { signed(&[&self.key], "dev.notes", number, releases) }
    }
    fn signed(keys: &[&PrivateKey], app: &str, number: u64, releases: &[&str]) -> Vec<u8> {
        let keys = keys.iter().map(|key| PrivateKey::parse(&key.text()).unwrap()).collect::<Vec<_>>();
        PrivateKey::sign(&keys, &format!(r#"{{"app":"{app}","number":{number},"expires":"2027-01-31","releases":[{}],"later":1}}"#, releases.join(","))).unwrap().into_bytes()
    }
    fn release(version: &str) -> String { format!(r#"{{"version":"{version}","date":"2026-12-29","notes":"More.","page":"https://notes.example/get"}}"#) }
    fn at(day: u64) -> SystemTime { SystemTime::UNIX_EPOCH + Duration::from_secs(day * 86_400) }
    /// 2026-12-29, and the last day of the feed.
    const TODAY: u64 = 20_816;
    const LAST: u64 = 20_849;
    fn versions(found: Result<Vec<Release>, CheckError>) -> Vec<String> { found.unwrap().iter().map(|release| release.version.to_string()).collect() }

    #[test]
    fn it_gives_only_newer_versions_and_the_newest_first() {
        let test = Test::new("newer");
        let feed = test.feed(1, &["1.9.0", "1.4.0", "1.10.0", "1.4.1", "1.3.9", "1.11.0-beta.1", "1.4.0+build.7"].map(release).each_ref().map(String::as_str));
        let look = |checker: Checker| versions(checker.read(&feed, at(TODAY), "linux"));
        assert_eq!(look(test.checker("1.4.0")), ["1.10.0", "1.9.0", "1.4.1"]);
        assert_eq!(look(test.checker("1.4.0").previews(true)), ["1.11.0-beta.1", "1.10.0", "1.9.0", "1.4.1"]);
        assert_eq!(look(test.checker("1.10.0-beta.2")), ["1.11.0-beta.1", "1.10.0"]);
        assert!(look(test.checker("1.10.0")).is_empty());
        assert!(look(test.checker("2.0.0")).is_empty(), "never an older one");
    }

    #[test]
    fn a_version_can_be_for_some_systems() {
        let test = Test::new("systems");
        let some = release("1.5.0").replace("}", r#","systems":["macos","windows"]}"#);
        let feed = test.feed(1, &[&some, &release("1.4.1")]);
        let look = |system| versions(test.checker("1.4.0").read(&feed, at(TODAY), system));
        assert_eq!((look("macos"), look("linux")), (vec!["1.5.0".to_owned(), "1.4.1".to_owned()], vec!["1.4.1".to_owned()]));
    }

    #[test]
    fn a_feed_that_somebody_changed_is_refused() {
        let test = Test::new("changed");
        let (checker, feed) = (test.checker("1.4.0"), test.feed(1, &[&release("1.5.0")]));
        let no = |feed: &[u8]| checker.read(feed, at(TODAY), "linux").unwrap_err();
        // Each byte counts, also the first line and the signature.
        for i in 0..feed.len() {
            let mut changed = feed.clone();
            changed[i] ^= 1;
            assert!(matches!(no(&changed), CheckError::Feed(FeedError::BadSignature | FeedError::NotAFeed)), "byte {i}");
        }
        for end in 0..feed.len() { assert!(matches!(no(&feed[..end]), CheckError::Feed(FeedError::BadSignature | FeedError::NotAFeed)), "cut at {end}") }
        let other = signed(&[&PrivateKey::random().unwrap()], "dev.notes", 1, &[&release("1.5.0")]);
        assert_eq!(no(&other), CheckError::Feed(FeedError::BadSignature));
        let text = String::from_utf8(feed.clone()).unwrap();
        let unsigned = text.lines().filter(|line| !line.starts_with("signature")).collect::<Vec<_>>().join("\n");
        assert_eq!(no(unsigned.as_bytes()), CheckError::Feed(FeedError::BadSignature));
        assert_eq!(no(text.replace('\n', "\r\n").as_bytes()), CheckError::Feed(FeedError::NotAFeed));
        assert_eq!(no(b"<html>Sign in to the network</html>"), CheckError::Feed(FeedError::NotAFeed));
        let many = text.replacen("\n\n", &format!("\n{}\n", format!("signature {}\n", "00".repeat(64)).repeat(8)), 1);
        assert_eq!(no(many.as_bytes()), CheckError::Feed(FeedError::NotAFeed));
        assert!(!checker.file.exists(), "a bad feed leaves nothing");
        assert_eq!(versions(checker.read(&feed, at(TODAY), "linux")), ["1.5.0"]);
    }

    #[test]
    fn a_new_key_can_take_the_place_of_the_old_one() {
        let test = Test::new("keys");
        let next = PrivateKey::random().unwrap();
        let both = signed(&[&next, &test.key], "dev.notes", 1, &[&release("1.5.0")]);
        assert_eq!(versions(test.checker("1.4.0").read(&both, at(TODAY), "linux")), ["1.5.0"], "an app with the old key");
        let app = Checker::new("dev.notes", "1.5.0", "https://notes.example/feed", &[&test.key.public().to_string(), &next.public().to_string()], test.folder.join("two.json")).unwrap();
        let only = signed(&[&next], "dev.notes", 2, &[&release("1.6.0")]);
        assert_eq!(versions(app.read(&only, at(TODAY), "linux")), ["1.6.0"], "an app with both");
        assert_eq!(test.checker("1.4.0").read(&only, at(TODAY), "linux"), Err(CheckError::Feed(FeedError::BadSignature)));
    }

    #[test]
    fn an_older_feed_or_one_of_another_app_is_refused() {
        let test = Test::new("older");
        let (one, two) = (test.feed(1, &[]), test.feed(2, &[&release("1.5.0")]));
        let read = |feed: &[u8]| test.checker("1.4.0").read(feed, at(TODAY), "linux");
        read(&one).unwrap();
        for _ in 0..2 { assert_eq!(versions(read(&two)), ["1.5.0"]) }
        assert_eq!(read(&one), Err(CheckError::Older { seen: 2, got: 1 }), "also after a new start of the app");
        assert_eq!(read(&signed(&[&test.key], "dev.other", 9, &[])), Err(CheckError::OtherApp("dev.other".to_owned())));
        assert_eq!(versions(read(&two)), ["1.5.0"], "the other app's number does not count");
        assert_eq!(read(&test.feed(2, &[])), Err(CheckError::Different(2)), "nobody can take a version away without a new number");
        assert_eq!(versions(read(&two)), ["1.5.0"], "the same feed again");
    }

    #[test]
    fn a_feed_ends_after_its_last_day() {
        let test = Test::new("expires");
        let feed = test.feed(1, &[]);
        let read = |time| test.checker("1.4.0").read(&feed, time, "linux");
        let end = at(LAST) + Duration::from_secs(86_399);
        read(end).unwrap();
        // Also for an app that runs longer.
        let checker = test.checker("1.4.0");
        assert!(checker.is_current_at(at(LAST + 1)), "it has read no feed");
        checker.read(&feed, end, "linux").unwrap();
        assert_eq!((checker.is_current_at(end), checker.is_current_at(at(LAST + 1))), (true, false));
        assert_eq!(read(at(LAST + 1)), Err(CheckError::Expired));
    }

    #[test]
    fn it_remembers_the_last_check_and_what_the_user_skipped() {
        let test = Test::new("memory");
        let (day, checker) = (Duration::from_secs(86_400), test.checker("1.4.0"));
        assert!(checker.due(day));
        checker.skip(&Version::new(1, 5, 0)).unwrap();
        assert!(checker.due(day), "nobody checked yet");
        checker.read(&test.feed(3, &[]), SystemTime::now(), "linux").unwrap();
        let again = test.checker("1.4.0");
        assert!(!again.due(day) && again.due(Duration::ZERO));
        assert_eq!(["1.4.9", "1.5.0", "1.5.1"].map(|version| again.is_skipped(&Version::parse(version).unwrap())), [true, true, false]);
        assert_eq!(fs::read_dir(test.folder.join("data")).unwrap().count(), 2, "only the lock is with it");
        // A clock that was a year ahead for the last check.
        checker.keep(&Memory { checked: checker.memory().checked + 365 * 86_400, ..checker.memory() }).unwrap();
        assert!(checker.due(day));
        fs::write(&checker.file, "not JSON").unwrap();
        assert!(checker.due(day) && !checker.is_skipped(&Version::new(1, 5, 0)));
    }

    #[test]
    fn a_skipped_version_stays_skipped_after_an_older_one() {
        let test = Test::new("skips");
        let checker = test.checker("1.4.0");
        for version in ["1.6.0", "1.5.0"] { checker.skip(&Version::parse(version).unwrap()).unwrap() }
        assert!(checker.is_skipped(&Version::new(1, 6, 0)));
    }

    #[test]
    fn two_copies_of_the_app_keep_what_the_other_one_writes() {
        let test = Test::new("copies");
        let (one, other) = (test.checker("1.4.0"), test.checker("1.4.0"));
        one.skip(&Version::new(1, 4, 1)).unwrap();
        let memory = one.memory();
        std::thread::scope(|scope| {
            let turn = one.turn();
            let skip = scope.spawn(|| other.skip(&Version::new(1, 5, 0)).unwrap());
            // Long enough for the other copy to write, if it did not wait.
            let end = std::time::Instant::now() + Duration::from_millis(200);
            while !skip.is_finished() && std::time::Instant::now() < end { std::thread::yield_now() }
            one.keep(&Memory { number: 7, ..memory }).unwrap();
            drop(turn);
        });
        let memory = one.memory();
        assert_eq!((memory.number, memory.skipped), (7, Some(Version::new(1, 5, 0))));
    }

    #[test]
    fn a_wrong_feed_is_not_signed() {
        let key = [PrivateKey::random().unwrap()];
        let good = format!(r#"{{"app":"dev.notes","number":1,"expires":"2027-01-31","releases":[{}]}}"#, release("1.5.0"));
        PrivateKey::sign(&key, &good).unwrap();
        for (from, to) in [("2027-01-31", "2027-02-29"), ("1.5.0", "1.5"), ("https://notes", "http://notes"), ("https://notes.example/get", "javascript:alert(1)"),
            ("https://notes", "https://notes.example@evil"), ("2026-12-29", "today"), (r#""number":1,"#, ""), (r#""More.""#, r#""More.","systems":["darwin"]"#)] {
            let wrong = good.replace(from, to);
            assert_ne!(wrong, good);
            assert!(matches!(PrivateKey::sign(&key, &wrong), Err(FeedError::Wrong(_))), "{wrong}");
        }
        assert_eq!(PrivateKey::sign(&[], &good), Err(FeedError::BadKey));
    }

    #[test]
    fn a_wrong_setup_is_an_error() {
        let key = PrivateKey::random().unwrap().public().to_string();
        let new = |version: &str, address: &str, keys: &[&str]| Checker::new("dev.notes", version, address, keys, "unused").map(|_| ());
        let https = "https://notes.example/feed";
        assert_eq!(new("1.4", https, &[&key]), Err(BadSetup::Version("1.4".to_owned())));
        for address in ["http://notes.example/feed", "http://localhost.evil/feed", "file:///feed", "feed"] { assert_eq!(new("1.4.0", address, &[&key]), Err(BadSetup::Address), "{address}") }
        for address in ["http://localhost:1/feed", "http://127.0.0.1/feed", "http://[::1]/feed", https] { assert_eq!(new("1.4.0", address, &[&key]), Ok(()), "{address}") }
        assert_eq!(new("1.4.0", https, &[]), Err(BadSetup::Key(String::new())));
        assert_eq!(new("1.4.0", https, &[&key, &key[1..]]), Err(BadSetup::Key(key[1..].to_owned())));
    }
}
