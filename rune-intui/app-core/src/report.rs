//! Collects the logs, the system info and the app's own data for a bug report, shows the exact bytes, and saves them in
//! a zip on this computer. It sends nothing. See `docs/report-data.md`.
use std::{
    borrow::Cow,
    collections::HashSet,
    error::Error,
    fs::{self, File},
    io::{self, Cursor, Read, Seek, SeekFrom, Write},
    ops::Range,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    process,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};

use zip::{CompressionMethod, DateTime, System, ZipWriter, write::SimpleFileOptions};

use crate::redact::Redactor;

/// The most bytes of a file name before its extension, and of a reason why a source failed.
const NAME_BYTES: usize = 100;
const REASON_BYTES: usize = 500;

/// What a source gives: text, bytes, or a file.
pub struct Content(Data);

enum Data { Bytes(Vec<u8>), File(File, u64) }

impl Content {
    /// A file, as long as it is now. Only the part that fits in the report is read.
    pub fn file(path: impl AsRef<Path>) -> io::Result<Self> {
        // To open a pipe would wait for a program that writes to it.
        if !fs::metadata(&path)?.is_file() { return Err(io::Error::other("this is not a file")) }
        Self::open(File::open(path)?)
    }

    fn open(file: File) -> io::Result<Self> {
        let len = file.metadata()?.len();
        Ok(Self(Data::File(file, len)))
    }
}

impl From<Vec<u8>> for Content { fn from(bytes: Vec<u8>) -> Self { Self(Data::Bytes(bytes)) } }
impl From<String> for Content { fn from(text: String) -> Self { text.into_bytes().into() } }
impl From<&str> for Content { fn from(text: &str) -> Self { text.to_owned().into() } }

/// One thing to put in a report.
pub struct Source { name: String, max_bytes: usize, keep_end: bool, redact: bool, read: Box<Reading> }

/// The names of the files, and what is in them or why they can't be read.
type Reading = dyn FnOnce() -> Vec<(String, Result<Content, String>)> + Send;

impl Source {
    /// `name` is the name of the file in the report, such as `settings.toml`. `read` runs in [`Collector::collect`], on
    /// the thread that calls it. When it fails or panics, the report says so and goes on.
    pub fn new<C: Into<Content>>(name: impl Into<String>, read: impl FnOnce() -> Result<C, Box<dyn Error + Send + Sync>> + Send + 'static) -> Self {
        let name = name.into();
        let file = name.clone();
        Self::many(name, move || vec![(file, read().map(Into::into).map_err(|error| error.to_string()))])
    }

    fn many(name: String, read: impl FnOnce() -> Vec<(String, Result<Content, String>)> + Send + 'static) -> Self {
        Self { name, max_bytes: 10_000_000, keep_end: false, redact: true, read: Box::new(read) }
    }

    /// The records in memory, as `recent.log`, and then the log files, the newest first.
    #[cfg(feature = "logs")]
    pub fn logs(logs: &crate::logs::Logs) -> Self {
        let logs = logs.clone();
        Self::many("logs".to_owned(), move || {
            let recent: String = logs.records_from(0).iter().map(|record| format!("{record}\n")).collect();
            let mut files = Vec::new();
            if !recent.is_empty() { files.push(("recent.log".to_owned(), Ok(recent.into()))); }
            if let Some(error) = logs.file_error() { files.push(("log files".to_owned(), Err(format!("the last record is not in a file: {error}")))); }
            files.extend(logs.open_files().into_iter().map(|(name, file)| (name, file.and_then(Content::open).map_err(|error| error.to_string()))));
            files
        }).keep_end()
    }

    /// `system.txt`. [`SystemInfo::collect`](crate::system::SystemInfo::collect) must run on the UI thread, before this.
    #[cfg(feature = "system")]
    pub fn system(info: &crate::system::SystemInfo) -> Self {
        let text = format!("{info}\n");
        Self::new("system.txt", move || Ok(text))
    }

    /// The name that it got, such as `system.txt`, or `logs` for [`logs`](Self::logs).
    pub fn name(&self) -> &str { &self.name }

    /// The most bytes of this source in the report. The default is 10 MB.
    pub fn max_bytes(mut self, bytes: usize) -> Self { self.max_bytes = bytes; self }

    /// Keeps the end of what is too long, from the start of a line. The default keeps the start.
    pub fn keep_end(mut self) -> Self { self.keep_end = true; self }

    /// Leaves the text as it is. The report says so.
    pub fn not_redacted(mut self) -> Self { self.redact = false; self }
}

/// The sources of a report. It can go to another thread, because reading them can be slow.
pub struct Collector { sources: Vec<Source>, redactor: Redactor, max_bytes: usize }

impl Default for Collector {
    /// 25 MB at most, without the user's name and home folder.
    fn default() -> Self { Self { sources: Vec::new(), redactor: Redactor::for_this_user(), max_bytes: 25_000_000 } }
}

impl Collector {
    pub fn new() -> Self { Self::default() }

    /// The first ones get their place first, when the report is full.
    pub fn source(mut self, source: Source) -> Self { self.sources.push(source); self }

    /// What to take out of text and names.
    pub fn redactor(mut self, redactor: Redactor) -> Self { self.redactor = redactor; self }

    /// The most bytes of all sources together, before they are compressed. The list in `report.txt` is not in it.
    pub fn max_bytes(mut self, bytes: usize) -> Self { self.max_bytes = bytes; self }

    /// Reads all sources. Don't call it on the UI thread: it reads files, and it waits for the sources.
    pub fn collect(self) -> Report {
        let Self { sources, redactor, max_bytes: mut left } = self;
        let mut names = Names(HashSet::from([LIST.to_owned()]));
        let mut list = "The files in this report:\n".to_owned();
        let mut entries = Vec::new();
        for Source { name, max_bytes: mut room, keep_end, redact, read } in sources {
            let name = redactor.redact(&name).into_owned();
            let redact = redact && redactor != Redactor::none();
            let mut say = |name: &str, text: &str| {
                for text in [name, ": ", text] { list.push_str(&text.replace(char::is_control, " ")); }
                list.push('\n');
            };
            if left == 0 { say(&name, "left out, because the report is full."); continue }
            let files = catch_unwind(AssertUnwindSafe(read)).unwrap_or_else(|panic| {
                let why = panic.downcast_ref::<&str>().copied().or_else(|| panic.downcast_ref::<String>().map(|text| &**text));
                vec![(name.clone(), Err(format!("it panicked: {}", why.unwrap_or("it did not say why"))))]
            });
            if files.is_empty() { say(&name, EMPTY); }
            for (name, content) in files {
                let name = redactor.redact(&name);
                let limit = room.min(left);
                let piece = match content.and_then(|content| Piece::read(content, limit, keep_end, redact.then_some(&redactor)).map_err(|error| error.to_string())) {
                    Ok(piece) => piece,
                    Err(why) => {
                        let why = redactor.redact(&why);
                        say(&name, &format!("no data. It failed: {}", &why[..why.floor_char_boundary(REASON_BYTES)]));
                        continue;
                    }
                };
                let bytes = piece.data.len();
                if piece.of == 0 { say(&name, EMPTY); continue }
                if bytes == 0 { say(&name, &format!("left out, because there is no room for its {}.", bytes_text(piece.of))); continue }
                (room, left) = (room - bytes, left - bytes);
                let mut text = format!("{}.", bytes_text(bytes as u64));
                if piece.of > bytes as u64 { text += &format!(" Cut: this is the {} of {}.", if keep_end { "end" } else { "start" }, bytes_text(piece.of)); }
                if !redact {
                    text += " Not redacted, because the app asked for that.";
                } else if !piece.is_text {
                    text += " Not redacted, because it is not text. It can have private data in it.";
                }
                let name = names.free(&name);
                say(&name, &text);
                entries.push(Entry { name, data: piece.data, is_text: piece.is_text });
            }
        }
        entries.insert(0, Entry { name: LIST.to_owned(), data: list.into_bytes(), is_text: true });
        Report(entries)
    }
}

/// The first file of each report.
const LIST: &str = "report.txt";
const EMPTY: &str = "no data. It is empty.";

/// What was collected. It does not change, so what the user sees is what is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report(Vec<Entry>);

/// One file of a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry { name: String, data: Vec<u8>, is_text: bool }

impl Entry {
    /// It has no folder, and each OS accepts it.
    pub fn name(&self) -> &str { &self.name }

    /// The exact bytes of the file in the zip.
    pub fn bytes(&self) -> &[u8] { &self.data }

    /// The same bytes as text, if they are text.
    pub fn text(&self) -> Option<&str> { self.is_text.then(|| str::from_utf8(&self.data).ok()).flatten() }
}

impl Report {
    /// The files. The first one is `report.txt`, which lists the others and says what was cut, not redacted or not read.
    pub fn entries(&self) -> &[Entry] { &self.0 }

    /// The bytes of the zip. The same report always gives the same ones, so its files have no time.
    pub fn zip(&self) -> io::Result<Vec<u8>> {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).last_modified_time(DateTime::DEFAULT).system(System::Unix);
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for entry in &self.0 {
            zip.start_file(&entry.name, options)?;
            zip.write_all(&entry.data)?;
        }
        Ok(zip.finish()?.into_inner())
    }

    /// Writes the zip. If there is a file already, it fails with [`io::ErrorKind::AlreadyExists`]. After a crash or an
    /// error, there is no file at `path`.
    pub fn save(&self, path: impl AsRef<Path>) -> io::Result<()> { write_whole(path.as_ref(), &self.zip()?, new_name) }

    /// The same, but it takes the place of a file that is there, for a user who said yes to that. After a crash or an
    /// error, the old file is still there.
    pub fn save_over(&self, path: impl AsRef<Path>) -> io::Result<()> { write_whole(path.as_ref(), &self.zip()?, |from, to| fs::rename(from, to)) }
}

/// Writes a file next to `path`, and gives it its name when all of it is on the disk.
fn write_whole(path: &Path, bytes: &[u8], rename: impl Fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let (unfinished, mut file) = loop {
        let name = folder.join(format!(".report-{}-{}.tmp", process::id(), NEXT.fetch_add(1, Relaxed)));
        match File::create_new(&name) {
            Ok(file) => break (name, file),
            // A crash of a process with the same number left it.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    };
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    // Windows doesn't rename or remove every open file.
    drop(file);
    let result = written.and_then(|()| rename(&unfinished, path));
    let _ = fs::remove_file(&unfinished);
    result
}

/// `fs::rename` replaces a file that is there. A second link to the file does not.
fn new_name(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => without_links(from, to),
        done => done,
    }
}

/// Some disks have no links, such as a USB stick with exFAT. There, a file that another program makes between these two
/// steps is lost.
fn without_links(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() { return Err(io::ErrorKind::AlreadyExists.into()) }
    fs::rename(from, to)
}

fn bytes_text(n: u64) -> String { if n == 1 { "1 byte".to_owned() } else { format!("{n} bytes") } }

/// The part of a content that fits in `limit` bytes.
struct Piece { data: Vec<u8>, is_text: bool, /** The bytes of all of it. */ of: u64 }

impl Piece {
    fn read(content: Content, limit: usize, keep_end: bool, redactor: Option<&Redactor>) -> io::Result<Self> {
        // `len` is the length of a file that is too long. Then `bytes` has more than the `part` to keep, to find a hidden
        // word that the cut goes through.
        let (bytes, part, len) = match content.0 {
            Data::Bytes(bytes) => { let all = 0..bytes.len(); (bytes, all, None) }
            Data::File(file, len) if len <= limit as u64 => { let bytes = read_part(file, 0..len)?; let all = 0..bytes.len(); (bytes, all, None) }
            Data::File(file, len) => {
                let span = len.min((limit + redactor.map_or(0, Redactor::longest) + 4) as u64);
                let bytes = read_part(file, if keep_end { len - span..len } else { 0..span })?;
                let part = if keep_end { bytes.len().saturating_sub(limit)..bytes.len() } else { 0..limit.min(bytes.len()) };
                (bytes, part, Some(len))
            }
        };
        let Some((skipped, text)) = text_of(&bytes, len.is_some() && keep_end, len.is_some() && !keep_end) else {
            let bytes = &bytes[part];
            let kept = if keep_end { &bytes[bytes.len().saturating_sub(limit)..] } else { &bytes[..limit.min(bytes.len())] };
            return Ok(Self { data: kept.to_vec(), is_text: false, of: len.unwrap_or(bytes.len() as u64) });
        };
        let [start, end] = [part.start, part.end].map(|at| text.ceil_char_boundary(at.saturating_sub(skipped)));
        let clean = redactor.map_or(Cow::Borrowed(&text[start..end]), |redactor| redactor.redact_part(text, start..end));
        let of = len.unwrap_or(clean.len() as u64);
        let kept = if of <= limit as u64 {
            &*clean
        } else if keep_end {
            let at = clean.ceil_char_boundary(clean.len().saturating_sub(limit));
            let before = if at > 0 { clean[..at].bytes().last() } else { text[..start].bytes().last() };
            if before == Some(b'\n') { &clean[at..] } else { from_next_line(&clean[at..]) }
        } else {
            &clean[..clean.floor_char_boundary(limit)]
        };
        Ok(Self { data: kept.as_bytes().to_vec(), is_text: true, of })
    }
}

fn read_part(mut file: File, part: Range<u64>) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(part.start))?;
    // The app can write to it now, so its end is not the end of the part.
    file.take(part.end - part.start).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The text in `bytes`, and how many bytes are before it. A cut can leave a part of a character there, or after it.
fn text_of(bytes: &[u8], cut_before: bool, cut_after: bool) -> Option<(usize, &str)> {
    let skipped = if cut_before { bytes.iter().take(3).take_while(|&&byte| byte & 0xC0 == 0x80).count() } else { 0 };
    let bytes = &bytes[skipped..];
    let text = match str::from_utf8(bytes) {
        Err(error) if cut_after && error.error_len().is_none() => str::from_utf8(&bytes[..error.valid_up_to()]).ok()?,
        text => text.ok()?,
    };
    // UTF-16 can be valid UTF-8 with a zero after each letter. The redactor finds nothing in that.
    (!text.contains('\0')).then_some((skipped, text))
}

/// Without the rest of a line that is cut, unless it is the only one.
fn from_next_line(text: &str) -> &str {
    match text.split_once('\n') { Some((_, rest)) if !rest.is_empty() => rest, _ => text }
}

/// The names that are taken, in lower case, because `A.txt` and `a.txt` are one file on macOS and Windows.
struct Names(HashSet<String>);

impl Names {
    /// A file name that is safe on each OS and still free.
    fn free(&mut self, name: &str) -> String {
        let name = name.replace(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c), "_");
        let name = name.trim_matches(|c: char| c == '.' || c.is_whitespace());
        let (stem, extension) = match name.rfind('.') { Some(dot) if name.len() - dot <= 20 => name.split_at(dot), _ => (name, "") };
        let stem = stem[..stem.floor_char_boundary(NAME_BYTES)].trim_end();
        let stem = if stem.is_empty() { "unnamed" } else { stem };
        // Windows looks only at what is before the first dot.
        let device = stem.split('.').next().unwrap_or(stem).trim_end().to_uppercase();
        let numbered = |port| device.strip_prefix(port).is_some_and(|n| n.chars().count() == 1 && n.contains(|c| "0123456789¹²³".contains(c)));
        let mark = if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&&*device) || numbered("COM") || numbered("LPT") { "_" } else { "" };
        let mut free = format!("{mark}{stem}{extension}");
        let mut n = 2;
        while !self.0.insert(free.to_lowercase()) {
            free = format!("{mark}{stem}-{n}{extension}");
            n += 1;
        }
        free
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that goes when the test ends.
    struct Folder(std::path::PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("ruwel-report-unit-{}-{name}", process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn count(&self) -> usize { fs::read_dir(&self.0).unwrap().count() }
    }
    impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn a_name_is_safe_on_each_os() {
        for (name, safe) in [
            ("settings.toml", "settings.toml"),
            ("../../etc/passwd", "_.._etc_passwd"),
            ("..", "unnamed"),
            ("", "unnamed"),
            (r"C:\Windows\a.dll", "C__Windows_a.dll"),
            ("/etc/hosts", "_etc_hosts"),
            ("a<b>c:d\"e|f?g*h\n.txt", "a_b_c_d_e_f_g_h_.txt"),
            ("con", "_con"),
            ("NUL.tar.gz", "_NUL.tar.gz"),
            ("com1.txt", "_com1.txt"),
            ("LPT².txt", "_LPT².txt"),
            ("CON .txt", "_CON.txt"),
            ("Conin$", "_Conin$"),
            ("console.txt", "console.txt"),
            ("COM10", "COM10"),
            ("name. . ", "name"),
            ("Übersicht 日本.txt", "Übersicht 日本.txt"),
        ] {
            assert_eq!(Names(HashSet::new()).free(name), safe, "{name:?}");
        }
        let long = Names(HashSet::new()).free(&format!("x{}.txt", "é".repeat(500)));
        assert!(long.len() <= NAME_BYTES + 4 && long.ends_with("é.txt"), "{long}");
    }

    #[test]
    fn a_name_that_is_taken_gets_a_number() {
        let mut names = Names(HashSet::from([LIST.to_owned()]));
        let free = ["a.png", "A.PNG", "a-2.png", "a.png", "Report.txt", "É", "é"].map(|name| names.free(name));
        assert_eq!(free, ["a.png", "A-2.PNG", "a-2-2.png", "a-3.png", "Report-2.txt", "É", "é-2"]);
    }

    #[test]
    fn a_disk_without_links_keeps_the_file_that_is_there() {
        let folder = Folder::new("links");
        let path = folder.0.join("a.zip");
        write_whole(&path, b"first", without_links).unwrap();
        assert_eq!(write_whole(&path, b"second", without_links).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!((fs::read(&path).unwrap(), folder.count()), (b"first".to_vec(), 1));
    }

    #[test]
    fn a_file_of_an_older_crash_is_not_in_the_way() {
        let folder = Folder::new("crash");
        for n in 0..100 { fs::write(folder.0.join(format!(".report-{}-{n}.tmp", process::id())), "old").unwrap(); }
        write_whole(&folder.0.join("a.zip"), b"new", new_name).unwrap();
        assert_eq!((fs::read(folder.0.join("a.zip")).unwrap(), folder.count()), (b"new".to_vec(), 101));
    }

    /// The name comes last, when all bytes are in the file.
    #[test]
    fn a_file_gets_its_name_when_it_is_whole() {
        let folder = Folder::new("whole");
        let path = folder.0.join("a.zip");
        let error = write_whole(&path, b"all of it", |from, to| {
            assert_eq!(fs::read(from).unwrap(), b"all of it");
            assert_eq!(from.parent(), to.parent(), "a rename to another disk is a copy, which can stop in the middle");
            assert!(!to.exists());
            Err(io::Error::other("stop"))
        });
        assert_eq!((error.unwrap_err().to_string(), folder.count()), ("stop".to_owned(), 0));
    }
}
