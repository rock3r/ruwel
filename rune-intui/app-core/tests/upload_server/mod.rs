//! A small server that follows the protocol of `docs/uploads.md`, and one that can do each thing wrong.
use std::{
    collections::HashMap, io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex, mpsc},
    thread, time::Duration,
};

/// What the server does with one upload. Each upload takes the next one, and after the last one it is [`Does::Keep`].
#[derive(Clone, Copy, Debug)]
pub enum Does {
    /// It keeps the file and confirms it.
    Keep,
    /// It keeps the file and closes the connection without an answer.
    KeepAndHangUp,
    /// It reads this many bytes of the file, and then nothing for [`STALL`]. It never answers.
    StallAfter(usize),
    /// It keeps the file, but reads this many bytes at a time and then waits for [`PAUSE`].
    Slowly(usize),
    /// It reads the file and sends this in place of its answer.
    Say(&'static str),
    /// The same, but the connection stays open for [`STALL`].
    SayAndStall(&'static str),
    /// It keeps the file, but stops two times until [`Server::go`]: after this many bytes of the file, and before its answer.
    #[allow(dead_code)]
    Hold(usize),
    /// It reads the file, and sends this in place of its answer after [`Server::go`].
    #[allow(dead_code)]
    HoldAndSay(&'static str),
}

const STALL: Duration = Duration::from_secs(3);
pub const PAUSE: Duration = Duration::from_millis(150);

#[derive(Default)]
pub struct Seen { pub files: HashMap<String, Vec<u8>>, pub requests: Vec<String> }

pub struct Server { pub address: String, pub seen: Arc<Mutex<Seen>>, /// Something for each connection that the client closed: in the middle of an upload that stalled, or soon after an answer.
    pub closed: mpsc::Receiver<()>, go: mpsc::Sender<()> }

impl Server {
    /// Lets an upload go on that the server holds, or the next one. Without the server, no upload is held.
    #[allow(dead_code)]
    pub fn go(&self) { self.go.send(()).unwrap() }
}

pub fn start(does: impl IntoIterator<Item = Does>) -> Server {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = format!("http://{}/reports", listener.local_addr().unwrap());
    let seen = Arc::<Mutex<Seen>>::default();
    let (close, closed) = mpsc::channel();
    let mut does = does.into_iter().collect::<Vec<_>>().into_iter();
    let shared = seen.clone();
    let (go, wait) = mpsc::channel();
    let wait = Arc::new(Mutex::new(wait));
    thread::spawn(move || for stream in listener.incoming() {
        let (does, seen, close) = (does.next().unwrap_or(Does::Keep), shared.clone(), close.clone());
        let wait = wait.clone();
        thread::spawn(move || { let _ = answer(stream.unwrap(), does, &seen, &close, &|| { let _ = wait.lock().unwrap().recv(); }); });
    });
    Server { address, seen, closed, go }
}

fn answer(stream: TcpStream, does: Does, seen: &Mutex<Seen>, close: &mpsc::Sender<()>, hold: &dyn Fn()) -> std::io::Result<()> {
    let mut input = BufReader::new(stream.try_clone()?);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") { if input.read_line(&mut head)? == 0 { return Ok(()) } }
    seen.lock().unwrap().requests.push(head.clone());
    let header = |name: &str| head.lines().find_map(|line| line.split_once(": ").filter(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.to_owned()));
    let size: usize = header("content-length").unwrap().parse().unwrap();
    if let Does::StallAfter(bytes) = does {
        input.read_exact(&mut vec![0; bytes])?;
        thread::sleep(STALL);
        // The system still has a part of what the client sent. The end comes early if the client closed the connection.
        if std::io::copy(&mut input.take((size - bytes) as u64), &mut std::io::sink())? < (size - bytes) as u64 { let _ = close.send(()); }
        return Ok(())
    }
    let mut file = vec![0; size];
    if let Does::Hold(bytes) = does {
        let (first, rest) = file.split_at_mut(bytes.min(size));
        input.read_exact(first)?;
        hold();
        input.read_exact(rest)?;
        hold();
    } else {
        let step = if let Does::Slowly(bytes) = does { bytes } else { size.max(1) };
        for part in file.chunks_mut(step) {
            input.read_exact(part)?;
            if part.len() < size { thread::sleep(PAUSE) }
        }
    }
    // The path is /reports/<id>, and the header has the id too.
    let path = head.split(' ').nth(1).unwrap().rsplit('/').next().unwrap().to_owned();
    let id = header("upload-id").unwrap();
    let mut stream = stream;
    if path != id || !head.starts_with("PUT ") { return stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n") }
    if let Does::Say(text) | Does::SayAndStall(text) | Does::HoldAndSay(text) = does {
        if let Does::HoldAndSay(_) = does { hold() }
        stream.write_all(text.replace("<id>", &id).as_bytes())?;
        if let Does::SayAndStall(_) = does { thread::sleep(STALL) }
        return Ok(())
    }
    let status = {
        let mut seen = seen.lock().unwrap();
        match seen.files.get(&id) {
            None => { seen.files.insert(id.clone(), file); "201 Created" }
            Some(before) if *before == file => "200 OK",
            Some(_) => "409 Conflict",
        }
    };
    if let Does::KeepAndHangUp = does { return Ok(()) }
    let reference = format!("NOTES-{}", &id[..4]);
    write!(stream, "HTTP/1.1 {status}\r\nUpload-Id: {id}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{reference}", reference.len())?;
    stream.set_read_timeout(Some(STALL))?;
    if stream.read(&mut [0])? == 0 { let _ = close.send(()); }
    Ok(())
}
