//! The disk store (#632): bytes and metadata by key, which survive a restart. It knows nothing of
//! HTTP; #633 decides what the loader keeps here.
//!
//! Each write of a key is a new *generation*, in a file of its own that never changes once it is
//! published: the body, then the metadata. The directory also holds:
//!
//! - `journal`: a line for each generation that was published, and for each key that was removed.
//!   A generation exists from the moment its line is whole, so a reader sees the old generation or
//!   the new one, never a mix.
//! - `lock`: locked from the first time this process opens the store until the process exits, so
//!   a second process cannot use the directory. A child process that any thread starts holds a
//!   copy of the lock's descriptor until it runs its program, which would keep a lock that closes
//!   with the store held for a moment: the store could not open again at once.
//!
//! Nothing is flushed to the hardware, because a cache can lose its newest entries in a power cut.
//! Checksums find what a power cut left half-written.
//!
//! The store has a limit in bytes, and the least recently used entries go first (#715). The journal
//! has a line for each read too, so the order survives a restart. See "The disk store" in
//! `docs/image-loading.md`.
use super::memory::sha256_hex;
use crc32fast::Hasher;
use lru::LruCache;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// How many lines of the journal can be out of date before it is written again. Coil's
/// `DiskLruCache` allows as many.
pub(super) const MAX_OLD_LINES: usize = 2000;

/// The default limit: 2% of the disk's free space, within these bounds (Coil 3.2.0's
/// `DiskCache.Builder`).
pub(super) fn default_max_bytes(free: u64) -> u64 { (free / 50).clamp(10 << 20, 250 << 20) }

/// The store's default directory, in the app's folder in the OS's cache directory.
pub(super) fn app_dir(app_id: &str) -> Option<PathBuf> { Some(rune::dirs::AppDirs::new(app_id)?.cache().join("images")) }

/// A directory of entries. Clones share it.
#[derive(Clone, Debug)]
pub struct DiskStore(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    dir: Arc<Dir>,
    index: Mutex<Index>,
    next_number: AtomicU64,
}

/// The directory. It is open until the store and its snapshots and editors are gone.
#[derive(Debug)]
struct Dir {
    path: PathBuf,
    /// Its locked `lock` file, which goes back to [`LOCKS`] when the directory closes.
    lock: Option<File>,
}

/// The locks of the directories that this process opened and closed, by their canonical path.
static LOCKS: Mutex<Option<HashMap<PathBuf, File>>> = Mutex::new(None);

fn locks() -> MutexGuard<'static, Option<HashMap<PathBuf, File>>> { LOCKS.lock().unwrap_or_else(|e| e.into_inner()) }

/// Whether `file` is the file at `path`. A program can delete the directory while the lock is open,
/// also on Windows.
#[cfg(unix)]
fn is_file(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    matches!((file.metadata(), fs::metadata(path)), (Ok(a), Ok(b)) if (a.dev(), a.ino()) == (b.dev(), b.ino()))
}

#[cfg(windows)]
fn is_file(file: &File, path: &Path) -> bool {
    use same_file::Handle;
    matches!((file.try_clone().and_then(Handle::from_file), Handle::from_path(path)), (Ok(a), Ok(b)) if a == b)
}

#[cfg(not(any(unix, windows)))]
fn is_file(_: &File, _: &Path) -> bool { true }

impl Drop for Dir {
    fn drop(&mut self) {
        if let Some(lock) = self.lock.take() {
            locks().get_or_insert_default().insert(self.path.clone(), lock);
        }
    }
}

impl Dir {
    fn file(&self, number: u64) -> PathBuf { self.path.join(format!("{number:016x}")) }
}

#[derive(Debug)]
struct Index {
    /// The current generation of each key, by the key's hash.
    entries: LruCache<String, Arc<Generation>>,
    /// The bytes of `entries`, and their limit.
    bytes: u64,
    max_bytes: u64,
    /// The end of the journal. `None` after a write to it failed: the next change writes a new
    /// journal.
    journal: Option<File>,
    lines: usize,
}

/// A generation's file.
#[derive(Debug)]
struct Generation {
    dir: Arc<Dir>,
    number: u64,
    body: Part,
    metadata: Part,
    /// Whether the last handle deletes the file: it is not published yet, or not any more.
    delete: AtomicBool,
}

impl Generation {
    fn bytes(&self) -> u64 { self.body.len + self.metadata.len }
}

impl Drop for Generation {
    fn drop(&mut self) {
        if *self.delete.get_mut() {
            // If this fails, the next `open` deletes the file.
            let _ = fs::remove_file(self.dir.file(self.number));
        }
    }
}

/// The length and checksum of a part of a file.
#[derive(Clone, Copy, Debug, Default)]
struct Part {
    len: u64,
    crc: u32,
}

impl Part {
    fn add(&mut self, bytes: &[u8]) {
        let mut crc = Hasher::new_with_initial(self.crc);
        crc.update(bytes);
        *self = Part { len: self.len + bytes.len() as u64, crc: crc.finalize() };
    }

    /// Reads the part that starts at `start`.
    fn read(self, file: &mut File, start: u64) -> io::Result<Vec<u8>> {
        file.seek(SeekFrom::Start(start))?;
        let (mut bytes, mut found) = (Vec::new(), Part::default());
        file.take(self.len).read_to_end(&mut bytes)?;
        found.add(&bytes);
        if (found.len, found.crc) == (self.len, self.crc) { Ok(bytes) } else { Err(io::Error::new(io::ErrorKind::InvalidData, "a damaged file in the disk store")) }
    }
}

impl DiskStore {
    /// Opens the store in the app's folder in the OS's cache directory, such as
    /// `~/Library/Caches/com.example.notes/images` on macOS. The limit is 2% of the disk's free
    /// space, but at least 10 MiB and at most 250 MiB.
    pub fn in_app_cache_dir(app_id: &str) -> io::Result<DiskStore> {
        let dir = app_dir(app_id).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
        fs::create_dir_all(&dir)?;
        let free = fs4::available_space(&dir).unwrap_or(0);
        DiskStore::open(dir, default_max_bytes(free))
    }

    /// Opens the store in the directory `path`, and makes the directory if there is none. Its
    /// entries take up to `max_bytes`.
    ///
    /// Fails with [`io::ErrorKind::WouldBlock`] while the store is open in this process, or while
    /// another process that opened it runs: a process keeps the directory's lock until it exits.
    pub fn open(path: impl Into<PathBuf>, max_bytes: u64) -> io::Result<DiskStore> {
        let path = path.into();
        fs::create_dir_all(&path)?;
        let path = fs::canonicalize(path)?;
        // Not the lock of a directory that was deleted since and made again.
        let held = locks().as_mut().and_then(|l| l.remove(&path)).filter(|lock| is_file(lock, &path.join("lock")));
        let lock = match held {
            Some(lock) => lock,
            None => {
                let lock = OpenOptions::new().create(true).truncate(false).write(true).open(path.join("lock"))?;
                lock.try_lock().map_err(|e| match e {
                    TryLockError::WouldBlock => io::Error::new(io::ErrorKind::WouldBlock, "the disk store is already open"),
                    TryLockError::Error(e) => e,
                })?;
                lock
            }
        };
        let dir = Arc::new(Dir { path, lock: Some(lock) });
        let (mut index, next_number) = recover(&dir, max_bytes)?;
        index.rewrite(&dir.path)?;
        index.trim(&dir.path);
        Ok(DiskStore(Arc::new(Shared { dir, index: Mutex::new(index), next_number: next_number.into() })))
    }

    /// The current generation of `key`. It stays readable when a newer one is published.
    pub fn get(&self, key: &str) -> io::Result<Option<DiskSnapshot>> {
        let key = sha256_hex(key.as_bytes());
        let Some(generation) = self.index().read(&self.0.dir.path, &key) else { return Ok(None) };
        let path = generation.dir.file(generation.number);
        let read = File::open(path).and_then(|mut file| Ok((generation.metadata.read(&mut file, generation.body.len)?, file)));
        match read {
            Ok((metadata, file)) => Ok(Some(DiskSnapshot { file, metadata, generation, key, store: self.clone() })),
            Err(e) if matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::NotFound) => {
                self.discard(&key, &generation);
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    /// Starts a new generation of `key`. Nothing changes until [`DiskEditor::commit`], and
    /// dropping the editor discards what it wrote. With two editors for one key, the last commit
    /// wins.
    pub fn edit(&self, key: &str) -> io::Result<DiskEditor> {
        let number = self.0.next_number.fetch_add(1, Ordering::Relaxed);
        let generation = Generation { dir: self.0.dir.clone(), number, body: Part::default(), metadata: Part::default(), delete: true.into() };
        let file = OpenOptions::new().write(true).create_new(true).open(self.0.dir.file(number))?;
        Ok(DiskEditor { file, generation, key: sha256_hex(key.as_bytes()), store: self.clone() })
    }

    /// Removes `key`. Its open snapshots stay readable.
    pub fn remove(&self, key: &str) -> io::Result<()> { self.index().remove(&self.0.dir.path, &sha256_hex(key.as_bytes())) }

    /// How many entries it holds.
    pub fn len(&self) -> usize { self.index().entries.len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }

    /// The bytes of its entries: bodies and metadata.
    pub fn size(&self) -> u64 { self.index().bytes }

    /// Removes every entry. Open snapshots stay readable. Coil's `DiskCache.clear`.
    pub fn clear(&self) -> io::Result<()> {
        let mut index = self.index();
        let keys: Vec<String> = index.entries.iter().map(|(k, _)| k.clone()).collect();
        keys.iter().try_for_each(|key| index.remove(&self.0.dir.path, key))
    }

    /// Removes `generation`, whose file is damaged or gone, if it is still the current one.
    fn discard(&self, key: &str, generation: &Arc<Generation>) {
        let mut index = self.index();
        if index.entries.peek(key).is_some_and(|g| Arc::ptr_eq(g, generation)) {
            // If this fails, the next read finds the damage again.
            let _ = index.remove(&self.0.dir.path, key);
        }
    }

    fn index(&self) -> MutexGuard<'_, Index> { self.0.index.lock().unwrap_or_else(|e| e.into_inner()) }
}

/// One generation of an entry, which [`DiskStore::get`] opened.
#[derive(Debug)]
pub struct DiskSnapshot {
    // The file closes before `generation` can delete it.
    file: File,
    metadata: Vec<u8>,
    generation: Arc<Generation>,
    key: String,
    store: DiskStore,
}

impl DiskSnapshot {
    /// What [`DiskEditor::commit`] got.
    pub fn metadata(&self) -> &[u8] { &self.metadata }

    /// Reads the body. Fails with [`io::ErrorKind::InvalidData`] when the file is damaged, and
    /// removes it from the store.
    pub fn body(&mut self) -> io::Result<Vec<u8>> {
        let body = self.generation.body.read(&mut self.file, 0);
        if body.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::InvalidData) {
            self.store.discard(&self.key, &self.generation);
        }
        body
    }
}

/// Writes the body of a new generation, which [`DiskStore::edit`] started.
#[derive(Debug)]
pub struct DiskEditor {
    // The file closes before `generation` can delete it.
    file: File,
    generation: Generation,
    key: String,
    store: DiskStore,
}

impl Write for DiskEditor {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.file.write(bytes)?;
        self.generation.body.add(&bytes[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> { self.file.flush() }
}

impl DiskEditor {
    /// Publishes the body and `metadata` in one step. An entry larger than the store's limit is
    /// not kept, and neither is the key's old one.
    pub fn commit(self, metadata: &[u8]) -> io::Result<()> {
        let DiskEditor { mut file, mut generation, key, store } = self;
        file.write_all(metadata)?;
        drop(file);
        generation.metadata.add(metadata);
        let generation = Arc::new(generation);
        let path = &store.0.dir.path;
        let mut index = store.index();
        if generation.bytes() > index.max_bytes {
            return index.remove(path, &key);
        }
        index.append(path, put(&key, &generation))?;
        generation.delete.store(false, Ordering::Relaxed);
        index.insert(key, generation);
        index.trim(path);
        Ok(())
    }
}

/// The journal's line for a generation that was published.
fn put(key: &str, g: &Generation) -> String { format!("put {key} {:x} {:x} {:x} {:x} {:x}", g.number, g.body.len, g.body.crc, g.metadata.len, g.metadata.crc) }

/// A whole line of the journal: its checksum, then `line`.
fn journal_line(line: &str) -> String { format!("{:08x} {line}\n", crc32fast::hash(line.as_bytes())) }

impl Index {
    /// The entry of `key`, which becomes the most recently used.
    fn read(&mut self, dir: &Path, key: &str) -> Option<Arc<Generation>> {
        let generation = self.entries.get(key)?.clone();
        // If this fails, a restart forgets this use.
        let _ = self.append(dir, format!("read {key}"));
        self.trim(dir);
        Some(generation)
    }

    fn insert(&mut self, key: String, generation: Arc<Generation>) {
        self.bytes += generation.bytes();
        if let Some(old) = self.entries.put(key, generation) {
            self.drop_file(&old);
        }
    }

    fn remove(&mut self, dir: &Path, key: &str) -> io::Result<()> {
        if self.entries.contains(key) {
            self.append(dir, format!("remove {key}"))?;
            let old = self.entries.pop(key).unwrap();
            self.drop_file(&old);
            self.trim(dir);
        }
        Ok(())
    }

    /// Deletes the file of a generation that left `entries`, once nothing reads it.
    fn drop_file(&mut self, old: &Generation) {
        self.bytes -= old.bytes();
        old.delete.store(true, Ordering::Relaxed);
    }

    /// Adds `line` to the journal.
    fn append(&mut self, dir: &Path, line: String) -> io::Result<()> {
        if self.journal.is_none() {
            self.rewrite(dir)?;
        }
        let written = self.journal.as_mut().unwrap().write_all(journal_line(&line).as_bytes());
        self.lines += 1;
        if written.is_err() {
            // The journal can end in half a line now.
            self.journal = None;
        }
        written
    }

    /// Removes the least recently used entries over the limit, and writes the journal again when
    /// too much of it is out of date.
    fn trim(&mut self, dir: &Path) {
        while self.bytes > self.max_bytes
            && let Some((key, old)) = self.entries.pop_lru()
        {
            // If this fails, the next `open` finds no file for the entry.
            let _ = self.append(dir, format!("remove {key}"));
            self.drop_file(&old);
        }
        if self.lines > self.entries.len() + MAX_OLD_LINES {
            // If this fails, the next change tries again.
            let _ = self.rewrite(dir);
        }
    }

    /// Replaces the journal with one that has only the current generations.
    fn rewrite(&mut self, dir: &Path) -> io::Result<()> {
        // Windows does not replace an open file.
        self.journal = None;
        let (new, journal) = (dir.join("journal.new"), dir.join("journal"));
        fs::write(&new, self.entries.iter().rev().map(|(key, g)| journal_line(&put(key, g))).collect::<String>())?;
        fs::rename(new, &journal)?;
        self.journal = Some(OpenOptions::new().append(true).open(journal)?);
        self.lines = self.entries.len();
        Ok(())
    }
}

/// Reads the journal from the least recently used entry to the most, and deletes the files of generations that were not published. Returns the
/// entries, and the number of the next file.
fn recover(dir: &Arc<Dir>, max_bytes: u64) -> io::Result<(Index, u64)> {
    let journal = match fs::read(dir.path.join("journal")) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let (mut index, mut next) = (Index { entries: LruCache::unbounded(), bytes: 0, max_bytes, journal: None, lines: 0 }, 0);
    for line in journal.split_inclusive('\n') {
        // A crash can leave half a line at the end.
        let Some(line) = line.get(9..).map(|l| l.trim_end_matches('\n')).filter(|l| journal_line(l) == line) else { continue };
        let fields: Vec<&str> = line.split(' ').collect();
        let hex = |i: usize| u64::from_str_radix(fields[i], 16).unwrap_or(0);
        match fields[..] {
            ["put", key, _, _, _, _, _] => {
                let part = |i| Part { len: hex(i), crc: hex(i + 1) as u32 };
                let generation = Generation { dir: dir.clone(), number: hex(2), body: part(3), metadata: part(5), delete: false.into() };
                next = next.max(generation.number + 1);
                index.entries.put(key.to_owned(), Arc::new(generation));
            }
            ["read", key] => {
                index.entries.promote(key);
            }
            ["remove", key] => drop(index.entries.pop(key)),
            _ => {}
        }
    }
    let mut lens = HashMap::new();
    for file in fs::read_dir(&dir.path)? {
        let file = file?;
        // Never a file that the store did not make.
        let name = file.file_name();
        let Some(number) = name.to_str().filter(|n| n.len() == 16).and_then(|n| u64::from_str_radix(n, 16).ok()) else { continue };
        next = next.max(number + 1);
        lens.insert(number, file.metadata()?.len());
    }
    let lost: Vec<String> = index.entries.iter().filter(|(_, g)| lens.get(&g.number) != Some(&g.bytes())).map(|(key, _)| key.clone()).collect();
    for key in lost {
        index.entries.pop(&key);
    }
    for (_, g) in &index.entries {
        index.bytes += g.bytes();
        lens.remove(&g.number);
    }
    for number in lens.into_keys() {
        fs::remove_file(dir.file(number))?;
    }
    Ok((index, next))
}
