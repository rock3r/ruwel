//! Writes a file so that a crash or an error never leaves half of it.
use std::{fs::{self, File}, io::{self, Write}, path::Path, process, sync::atomic::{AtomicU32, Ordering::Relaxed}};

/// Writes a file next to `path`, and gives it its name when all of it is on the disk.
pub(crate) fn write_whole(path: &Path, bytes: &[u8], rename: impl Fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let (unfinished, mut file) = loop {
        let name = folder.join(format!(".unfinished-{}-{}.tmp", process::id(), NEXT.fetch_add(1, Relaxed)));
        match File::create_new(&name) {
            Ok(file) => break (name, file),
            // A crash of a process with the same number left it.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    };
    // The user may have kept the old file from others.
    #[cfg(unix)]
    if let Ok(old) = fs::metadata(path) { let _ = file.set_permissions(old.permissions()); }
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    // Windows doesn't rename or remove every open file.
    drop(file);
    let result = written.and_then(|()| rename(&unfinished, path));
    let _ = fs::remove_file(&unfinished);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that goes when the test ends.
    struct Folder(std::path::PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("ruwel-file-unit-{}-{name}", process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn count(&self) -> usize { fs::read_dir(&self.0).unwrap().count() }
    }
    impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn a_file_of_an_older_crash_is_not_in_the_way() {
        let folder = Folder::new("crash");
        for n in 0..100 { fs::write(folder.0.join(format!(".unfinished-{}-{n}.tmp", process::id())), "old").unwrap(); }
        write_whole(&folder.0.join("a.txt"), b"new", |from, to| fs::rename(from, to)).unwrap();
        assert_eq!((fs::read(folder.0.join("a.txt")).unwrap(), folder.count()), (b"new".to_vec(), 101));
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_can_be_read_by_the_same_people_as_the_old_one() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("mode");
        let path = folder.0.join("a.txt");
        for mode in [0o600, 0o664] {
            fs::write(&path, "old").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            write_whole(&path, b"new", |from, to| { assert_eq!(fs::metadata(from).unwrap().permissions().mode() & 0o777, mode); fs::rename(from, to) }).unwrap();
            assert_eq!((fs::read(&path).unwrap(), fs::metadata(&path).unwrap().permissions().mode() & 0o777), (b"new".to_vec(), mode));
        }
    }

    /// The name comes last, when all bytes are in the file.
    #[test]
    fn a_file_gets_its_name_when_it_is_whole() {
        let folder = Folder::new("whole");
        let path = folder.0.join("a.txt");
        let error = write_whole(&path, b"all of it", |from, to| {
            assert_eq!(fs::read(from).unwrap(), b"all of it");
            assert_eq!(from.parent(), to.parent(), "a rename to another disk is a copy, which can stop in the middle");
            assert!(!to.exists());
            Err(io::Error::other("stop"))
        });
        assert_eq!((error.unwrap_err().to_string(), folder.count()), ("stop".to_owned(), 0));
    }
}
