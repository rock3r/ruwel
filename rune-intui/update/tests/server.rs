//! Checks against a real server on this computer.
use ruwel_update::{CheckError, Checker, FeedError, PrivateKey, Release};
use std::{fs, io::{Read, Write}, net::TcpListener, path::PathBuf, sync::{Arc, Mutex}, thread};

/// Its folder goes when the test ends.
struct Test { key: PrivateKey, folder: PathBuf }
impl Drop for Test { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.folder); } }
impl Test {
    fn new(name: &str) -> Self { Self { key: PrivateKey::random().unwrap(), folder: std::env::temp_dir().join(format!("ruwel-update-server-{}-{name}", std::process::id())) } }
    fn feed(&self) -> String {
        let json = r#"{"app":"dev.notes","number":1,"expires":"9999-12-31","releases":[{"version":"1.5.0","date":"2026-12-29","notes":"**More.**","page":"https://notes.example/get"}]}"#;
        PrivateKey::sign(&[PrivateKey::parse(&self.key.text()).unwrap()], json).unwrap()
    }
    fn check(&self, address: &str) -> Result<Vec<Release>, CheckError> {
        Checker::new("dev.notes", "1.4.0", address, &[&self.key.public().to_string()], self.folder.join("updates.json")).unwrap().check()
    }
}
/// Answers each connection with the next text. Gives the address and what came in.
fn start(answers: Vec<String>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let (address, seen) = (format!("http://{}", listener.local_addr().unwrap()), Arc::<Mutex<Vec<String>>>::default());
    let requests = seen.clone();
    thread::spawn(move || for answer in answers {
        let mut stream = listener.accept().unwrap().0;
        let (mut head, mut byte) = (vec![], [0]);
        while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 { head.push(byte[0]) }
        requests.lock().unwrap().push(String::from_utf8(head).unwrap());
        // The client hangs up on an answer that is too long.
        let _ = stream.write_all(answer.as_bytes());
    });
    (address, seen)
}
fn ok(body: &str) -> String { format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}") }
fn to(address: &str) -> String { format!("HTTP/1.1 302 Found\r\nLocation: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n") }
fn why(result: Result<Vec<Release>, CheckError>) -> String { match result { Err(CheckError::Unreachable(why)) => why, other => panic!("{other:?}") } }

#[test]
fn the_app_gets_the_newer_version_and_tells_the_server_nothing() {
    let test = Test::new("good");
    let (address, seen) = start(vec![to("/moved"), ok(&test.feed())]);
    let found = test.check(&format!("{address}/feed")).unwrap();
    assert_eq!((found.len(), found[0].version.to_string(), found[0].notes.as_str(), found[0].page.as_str()), (1, "1.5.0".to_owned(), "**More.**", "https://notes.example/get"));
    let seen = seen.lock().unwrap();
    assert!(seen[0].starts_with("GET /feed ") && seen[1].starts_with("GET /moved "), "{seen:?}");
    for request in seen.iter() {
        let mut names = request.lines().skip(1).filter_map(|line| Some(line.split_once(':')?.0.to_lowercase())).collect::<Vec<_>>();
        names.sort();
        assert_eq!(names, ["accept", "cache-control", "host"], "{request}");
    }
}

#[test]
fn a_server_that_fails_is_no_answer() {
    let test = Test::new("bad");
    let (address, _) = start(vec!["HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(), ok(&"x".repeat((1 << 20) + 1)), to("http://notes.example/feed"), to("file:///etc/passwd"), ok("<html>")]);
    assert_eq!(why(test.check(&address)), "status 404");
    assert_eq!(why(test.check(&address)), "its answer is too long");
    assert_eq!(why(test.check(&address)), "a redirect to an address without https");
    let other = test.check(&address);
    assert!(other.is_err(), "{other:?}");
    assert_eq!(test.check(&address), Err(CheckError::Feed(FeedError::NotAFeed)));
    let (address, seen) = start((0..9).map(|_| to("/again")).collect());
    assert_eq!(why(test.check(&address)), "too many redirects");
    assert_eq!(seen.lock().unwrap().len(), 6);
    let closed = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap();
    let error = why(test.check(&format!("http://{closed}/feed?key=secret")));
    assert!(!error.contains("secret"), "{error}");
}
