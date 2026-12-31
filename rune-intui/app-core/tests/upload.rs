//! Uploads to a real server on this computer, which does what `docs/uploads.md` says or does it wrong.
use ruwel_app_core::upload::{Delay, Receipt, UploadError, UploadId, Uploader};
use std::{net::TcpListener, time::{Duration, Instant}};
use upload_server::{Does, PAUSE, start};

mod upload_server;

const ZIP: &str = "application/zip";

fn file(size: usize) -> Vec<u8> { (0..size).map(|i| (i % 251) as u8).collect() }
fn uploader(address: &str) -> Uploader { Uploader::new(address).unwrap().patience(Duration::from_secs(20)) }
fn send_to(does: Does) -> Result<Receipt, UploadError> { uploader(&start([does]).address).send(&UploadId::random().unwrap(), ZIP, file(10), |_| true) }

#[test]
fn the_server_gets_the_file_and_its_reference_comes_back() {
    let server = start([]);
    let (id, file) = (UploadId::random().unwrap(), file(3_000_000));
    let receipt = uploader(&server.address).header("X-Key", "abc").send(&id, ZIP, file.clone(), |_| true).unwrap();
    assert_eq!(receipt.reference, Some(format!("NOTES-{}", &id.as_str()[..4])));
    let seen = server.seen.lock().unwrap();
    assert!(seen.files[id.as_str()] == file);
    let head = seen.requests[0].to_lowercase();
    assert!(head.starts_with(&format!("put /reports/{} http/1.1\r\n", id.as_str())), "{head}");
    for line in ["content-type: application/zip\r\n", "content-length: 3000000\r\n", "x-key: abc\r\n"] { assert!(head.contains(line), "no {line:?} in {head}") }
}

#[test]
fn an_empty_file_and_an_address_with_a_slash_work() {
    let server = start([]);
    let id = UploadId::random().unwrap();
    uploader(&format!("{}/", server.address)).send(&id, ZIP, [], |_| true).unwrap();
    assert!(server.seen.lock().unwrap().files[id.as_str()].is_empty());
}

#[test]
fn a_try_after_a_lost_answer_makes_no_second_file() {
    let server = start([Does::KeepAndHangUp]);
    let (uploader, id) = (uploader(&server.address), UploadId::random().unwrap());
    let lost = uploader.send(&id, ZIP, file(100), |_| true);
    assert!(matches!(lost, Err(UploadError::TryLater { after: None, .. })), "{lost:?}");
    assert!(uploader.send(&id, ZIP, file(100), |_| true).is_ok());
    let seen = server.seen.lock().unwrap();
    assert_eq!((seen.requests.len(), seen.files.len()), (2, 1));
}

/// The server reads a part and stops, so the rest can't all go out.
#[test]
fn the_progress_stops_with_the_server_and_a_cancel_ends_it_at_once() {
    let server = start([Does::StallAfter(100_000)]);
    let size = 64 << 20;
    let (mut steps, mut cancelled) = (vec![], None);
    let result = uploader(&server.address).max_bytes(size).send(&UploadId::random().unwrap(), ZIP, file(size as usize), |sent| {
        steps.push(sent);
        // Ten calls with the same number: it stands.
        let stands = sent > 0 && steps.len() > 10 && steps[steps.len() - 10..].iter().all(|step| *step == sent);
        if stands { cancelled = Some(Instant::now()) }
        !stands
    });
    let took = cancelled.unwrap().elapsed();
    assert_eq!(result, Err(UploadError::Cancelled));
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert!(steps.is_sorted() && (100_000..size).contains(steps.last().unwrap()), "{steps:?}");
    server.closed.recv_timeout(Duration::from_secs(10)).expect("a cancel closes the connection");
}

#[test]
fn a_server_that_stalls_fails_after_the_patience_of_the_app() {
    let start_time = Instant::now();
    let uploader = uploader(&start([Does::StallAfter(10)]).address).patience(Duration::from_millis(500));
    let result = uploader.send(&UploadId::random().unwrap(), ZIP, file(10), |_| true);
    assert_eq!(result, Err(UploadError::TryLater { why: Delay::Other("nothing happened for 500ms".to_owned()), after: None }));
    assert!(start_time.elapsed() >= Duration::from_millis(500));
}

/// The confirmation counts, whatever happens with the reference after it.
#[test]
fn a_server_that_stalls_after_its_confirmation_has_the_file() {
    let half = Does::SayAndStall("HTTP/1.1 201 OK\r\nUpload-Id: <id>\r\nContent-Length: 500\r\n\r\nN-4");
    let kept = Ok(Receipt { reference: None });
    let uploader = uploader(&start([half; 2]).address).patience(Duration::from_millis(300));
    assert_eq!(uploader.send(&UploadId::random().unwrap(), ZIP, file(10), |_| true), kept);
    let start_time = Instant::now();
    let cancelled = uploader.send(&UploadId::random().unwrap(), ZIP, file(10), |_| start_time.elapsed() < Duration::from_millis(500));
    assert_eq!(cancelled, kept, "a cancel comes too late");
}

#[test]
fn a_cancel_before_the_start_sends_nothing() {
    let server = start([]);
    assert_eq!(uploader(&server.address).send(&UploadId::random().unwrap(), ZIP, file(10), |_| false), Err(UploadError::Cancelled));
    assert!(server.seen.lock().unwrap().requests.is_empty());
}

/// It takes longer than the patience in all, but something happens all the time.
#[test]
fn a_slow_upload_that_goes_on_has_no_limit() {
    let server = start([Does::Slowly(2 << 20)]);
    let (start_time, patience) = (Instant::now(), 7 * PAUSE);
    let result = uploader(&server.address).patience(patience).send(&UploadId::random().unwrap(), ZIP, file(32 << 20), |_| true);
    assert!(result.is_ok(), "{result:?}");
    assert!(start_time.elapsed() > 2 * patience);
}

/// The server could close a connection that waits for the next upload just when that one starts.
#[test]
fn no_connection_stays_open_after_an_upload() {
    let server = start([]);
    // It lives until the end of the test, because its end closes the connection in any case.
    let uploader = uploader(&server.address);
    uploader.send(&UploadId::random().unwrap(), ZIP, file(10), |_| true).unwrap();
    server.closed.recv_timeout(Duration::from_secs(2)).expect("the client closes the connection");
}

#[test]
fn no_server_means_later_and_the_reason_has_no_address() {
    let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let id = UploadId::random().unwrap();
    let Err(UploadError::TryLater { why: Delay::Other(why), after: None }) = uploader(&format!("http://127.0.0.1:{port}/private")).send(&id, ZIP, file(10), |_| true) else { panic!("no server") };
    assert!(!why.contains("private") && !why.contains(id.as_str()), "{why}");
}

#[test]
fn each_answer_has_its_result() {
    let later = |status, after: Option<u64>| Err(UploadError::TryLater { why: Delay::Status(status), after: after.map(Duration::from_secs) });
    let kept = |reference: Option<&str>| Ok(Receipt { reference: reference.map(str::to_owned) });
    for (say, result) in [
        ("HTTP/1.1 503 Busy\r\nRetry-After: 120\r\nContent-Length: 0\r\n\r\n", later(503, Some(120))),
        ("HTTP/1.1 429 Slow\r\nRetry-After: 99999999\r\nContent-Length: 0\r\n\r\n", later(429, Some(24 * 60 * 60))),
        ("HTTP/1.1 500 Oh\r\nRetry-After: Fri, 01 Jan 2027 00:00:00 GMT\r\nContent-Length: 0\r\n\r\n", later(500, None)),
        ("HTTP/1.1 408 Late\r\nContent-Length: 0\r\n\r\n", later(408, None)),
        ("HTTP/1.1 403 No\r\nUpload-Id: <id>\r\nContent-Length: 0\r\n\r\n", Err(UploadError::Refused(403))),
        ("HTTP/1.1 409 No\r\nUpload-Id: <id>\r\nContent-Length: 0\r\n\r\n", Err(UploadError::Refused(409))),
        ("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nHello", Err(UploadError::NotConfirmed(200))),
        ("HTTP/1.1 200 OK\r\nUpload-Id: 0123\r\nContent-Length: 0\r\n\r\n", Err(UploadError::NotConfirmed(200))),
        ("HTTP/1.1 204 OK\r\nUpload-Id: <id>\r\n\r\n", kept(None)),
        ("HTTP/1.1 201 OK\r\nUpload-Id: <id>\r\nContent-Length: 5\r\n\r\nN-42\n", kept(Some("N-42"))),
        ("HTTP/1.1 201 OK\r\nUpload-Id: <id>\r\nContent-Length: 13\r\n\r\n<b>\u{1b}[31m</b>\n", kept(None)),
        // The connection breaks in the middle of the reference. The server has confirmed the file before that.
        ("HTTP/1.1 201 OK\r\nUpload-Id: <id>\r\nContent-Length: 500\r\n\r\nN-4", kept(None)),
    ] { assert_eq!(send_to(Does::Say(say)), result, "{say}") }
}

#[test]
fn an_endless_answer_is_not_read_to_its_end() {
    let long = format!("HTTP/1.1 201 OK\r\nUpload-Id: <id>\r\nContent-Length: 9000000\r\n\r\n{}", "a".repeat(9_000_000));
    assert_eq!(send_to(Does::Say(long.leak())), Ok(Receipt { reference: None }));
}

/// A redirect would send the file to an address that the app didn't choose.
#[test]
fn a_redirect_is_not_followed() {
    let other = start([]);
    for status in [301, 302, 303, 307, 308] {
        let say = format!("HTTP/1.1 {status} Go\r\nUpload-Id: <id>\r\nLocation: {}/x\r\nContent-Length: 0\r\n\r\n", other.address);
        assert_eq!(send_to(Does::Say(say.leak())), Err(UploadError::Refused(status)));
    }
    assert!(other.seen.lock().unwrap().requests.is_empty());
}

#[test]
fn a_file_that_is_too_large_does_not_leave_the_app() {
    let server = start([]);
    let uploader = uploader(&server.address).max_bytes(9);
    assert_eq!(uploader.send(&UploadId::random().unwrap(), ZIP, file(10), |_| true), Err(UploadError::TooLarge { max: 9 }));
    assert!(server.seen.lock().unwrap().requests.is_empty());
    assert!(uploader.send(&UploadId::random().unwrap(), ZIP, file(9), |_| true).is_ok());
}

/// Not a test: the second process of the next one, which has a proxy in its environment.
#[test]
fn child() {
    let Ok(address) = std::env::var("CHILD_ADDRESS") else { return };
    uploader(&address).send(&UploadId::random().unwrap(), ZIP, file(10), |_| true).unwrap();
}

#[test]
fn a_file_for_this_computer_does_not_go_through_a_proxy() {
    let (server, proxy) = (start([]), start([]));
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child.args(["--exact", "child"]).env("CHILD_ADDRESS", &server.address).env_remove("NO_PROXY").env_remove("no_proxy");
    for name in ["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] { child.env(name, proxy.address.trim_end_matches("/reports")); }
    assert!(child.status().unwrap().success());
    assert_eq!((server.seen.lock().unwrap().files.len(), proxy.seen.lock().unwrap().requests.len()), (1, 0));
}

/// The log and an app without translations show these sentences.
#[test]
fn an_error_says_why_in_english() {
    let later = |why| UploadError::TryLater { why, after: None }.to_string();
    assert_eq!(later(Delay::Status(503)), "the upload failed: the server answered with status 503");
    assert_eq!(later(Delay::Other("nothing happened for 1s".to_owned())), "the upload failed: nothing happened for 1s");
}
