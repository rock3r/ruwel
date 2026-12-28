//! The app that the agent drives, and the pipe to it.
use serde_json::{Value, json};
use std::ffi::OsString;
use std::hash::{BuildHasher, RandomState};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// How long an answer can take, more than what a call itself waits for.
const PATIENCE: Duration = Duration::from_secs(20);

pub struct App {
    to: Box<dyn Write>,
    answers: Receiver<Value>,
    /// The number of the last request. The first one is random, so that a line which the app prints is not taken for an answer.
    last: u64,
    child: Option<Child>,
}

impl App {
    /// Starts the app. Rune's server in it reads its stdin and writes to its stdout, so no other program can take part.
    pub fn start(command: &[OsString]) -> Result<Self, String> {
        let name = command[0].to_string_lossy().into_owned();
        // Another server would let other programs in. Rune takes its own flag also with this prefix.
        let server = |arg: &OsString| ["--inspect-socket", "--rune-inspect-socket"].contains(&arg.to_string_lossy().split('=').next().unwrap_or_default());
        if command[1..].iter().any(server) { return Err("ruwel-drive makes the connection itself: leave --inspect-socket out".to_owned()) }
        let mut child = Command::new(&command[0]).args(["--inspect-socket", "stdin"]).args(&command[1..])
            .env_remove("RUNE_INSPECT_SOCKET").env_remove("RUNE_INSPECT_BACKGROUND")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| format!("{name} did not start: {e}"))?;
        let (to, from) = (child.stdin.take().expect("it is piped"), child.stdout.take().expect("it is piped"));
        let mut app = Self::over(from, to);
        app.child = Some(child);
        let hello = app.call("hello", json!({}), Duration::from_secs(10))
            .map_err(|e| format!("{name} does not answer: {e}. Only a debug build of a Rune app can be driven"))?;
        if hello["protocol"] != "rune-inspect" { return Err(format!("{name} answers with another protocol: {}", hello["protocol"])) }
        Ok(app)
    }

    pub fn over(from: impl Read + Send + 'static, to: impl Write + 'static) -> Self {
        let (send, answers) = channel();
        std::thread::spawn(move || {
            // What is not JSON is what the app itself prints.
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                if let Ok(answer @ Value::Object(_)) = serde_json::from_str(&line) && send.send(answer).is_err() { return }
            }
        });
        Self { to: Box::new(to), answers, last: RandomState::new().hash_one(0) >> 12, child: None }
    }

    /// Calls a method of Rune's server. `wait` is how long the call itself can wait.
    pub fn call(&mut self, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        self.last += 1;
        writeln!(self.to, "{}", json!({ "jsonrpc": "2.0", "id": self.last, "method": method, "params": params }))
            .and_then(|()| self.to.flush()).map_err(|_| "the app has ended".to_owned())?;
        let end = Instant::now() + PATIENCE + wait;
        loop {
            // The first check is for an app that writes other lines all the time.
            let late = || "the app did not answer in time. What you asked for can still have happened: look before you try again".to_owned();
            if Instant::now() >= end { return Err(late()) }
            let mut answer = self.answers.recv_timeout(end.saturating_duration_since(Instant::now())).map_err(|e| match e {
                RecvTimeoutError::Timeout => late(),
                RecvTimeoutError::Disconnected => "the app has ended".to_owned(),
            })?;
            if answer["id"] != self.last { continue }
            if let Some(error) = answer.get("error") { return Err(error["message"].as_str().unwrap_or("the app refused it").to_owned()) }
            return answer.get_mut("result").map(Value::take).ok_or_else(|| "the app gave an answer without a result".to_owned());
        }
    }
}

impl Drop for App {
    /// The app ends with the session, because nobody watches it any more. It quits as it does for its user, so that its next start
    /// does not take this for a crash. An app that asks a question first, or that hangs, is stopped.
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = writeln!(self.to, "{}", json!({ "jsonrpc": "2.0", "id": 0, "method": "quit", "params": { "confirm": true } })).and_then(|()| self.to.flush());
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end && matches!(child.try_wait(), Ok(None)) { std::thread::sleep(Duration::from_millis(20)) }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
