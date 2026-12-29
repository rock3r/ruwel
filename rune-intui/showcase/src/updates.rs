//! The showcase's Updates page (#414): the banner and the dialog that tell about a new version, from a feed that a small server on
//! this computer gives. Jewel has none. The web build and hot reload have `updates_missing.rs` in its place.
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button, button::button_tx, segmented_control};
use ruwel_app::updates::{self, Updates, updates_banner, updates_dialog};
use ruwel_update::{Checker, PrivateKey, Release, Version};
use rune::{Cx, El, Tx, Waker, col, row, text};
use std::{
    fs, io::{self, BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream},
    sync::{Arc, LazyLock, atomic::{AtomicUsize, Ordering::Relaxed}}, thread, time::Duration,
};

const APP: &str = "Ruwel showcase";
const ID: &str = "dev.ruwel.showcase";
/// What the page's server has, in the order of the segmented control.
const ANSWERS: [(&str, &str); 3] = [("up_new", "Has a new version"), ("up_none", "Has none"), ("up_forged", "Has a wrong signature")];
const NEW: [(&str, &str, &str); 2] = [
    ("0.2.0", "2026-12-29", "### New\n\n- The app says when a **new version** exists\n- Its notes are [Markdown](https://commonmark.org), with `code` too\n\n\
      ### Better\n\n1. The window opens faster\n2. The menus say more to a screen reader\n\n> This version is not a real one. It shows what the page can do."),
    ("0.1.0", "2026-12-01", "The first version, for all who missed it:\n\n```rust\nlet checker = Checker::new(ID, VERSION, FEED, KEYS, file)?;\n```"),
];
/// The key of this run. An app has a fixed public key in its code.
static KEY: LazyLock<PrivateKey> = LazyLock::new(|| PrivateKey::random().expect("the system gives random numbers"));

/// The state, the address of the page's server once there is one, and what the server has.
pub struct UpdatesPage { updates: Updates, server: Option<String>, answer: Arc<AtomicUsize>, waker: Option<Waker> }

impl Default for UpdatesPage {
    /// Without a server, as in a test or a picture of a scene.
    fn default() -> Self { Self { updates: updates("http://localhost/updates"), server: None, answer: Arc::default(), waker: None } }
}

fn updates(address: &str) -> Updates {
    let file = std::env::temp_dir().join(format!("ruwel-showcase-updates-{}.json", std::process::id()));
    // It forgets which version the user skipped, so that the page can show the banner again.
    let _ = fs::remove_file(&file);
    Updates::new(APP, Checker::new(ID, env!("CARGO_PKG_VERSION"), address, &[&KEY.public().to_string()], file).expect("the setup of the page is right"))
}

impl UpdatesPage {
    pub fn set_waker(&mut self, waker: Waker) { self.waker = Some(waker) }

    pub fn poll(&mut self, tx: &mut Tx) -> bool { self.updates.poll(tx) }

    /// Starts the server the first time.
    fn fresh(&mut self) {
        if self.server.is_none() { self.server = serve(self.answer.clone()).ok() }
        self.updates = updates(self.server.as_deref().unwrap_or("http://localhost/updates"));
        if let Some(waker) = self.waker.clone() { self.updates.set_waker(move || waker()) }
    }
}

/// What a server gives. An app has a file on its own server instead, which `ruwel-update sign` made.
fn feed(answer: usize) -> String {
    let releases = |new: &[(&str, &str, &str)]| new.iter().map(|(version, date, notes)| {
        format!(r#"{{"version":"{version}","date":"{date}","notes":"{}","page":"https://github.com/rock3r/ruwel/releases"}}"#, notes.replace('"', "\\\"").replace('\n', "\\n"))
    }).collect::<Vec<_>>().join(",");
    let json = format!(r#"{{"app":"{ID}","number":1,"expires":"9999-12-31","releases":[{}]}}"#, releases(if answer == 1 { &[] } else { &NEW }));
    let other;
    let key = if answer == 2 { other = PrivateKey::random().expect("the system gives random numbers"); &other } else { &*KEY };
    PrivateKey::sign(std::slice::from_ref(key), &json).expect("the feed of the page is right")
}

fn serve(answer: Arc<AtomicUsize>) -> io::Result<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let address = format!("http://{}/updates", listener.local_addr()?);
    thread::Builder::new().name("update server".to_owned()).spawn(move || for stream in listener.incoming().flatten() { let _ = give(stream, &feed(answer.load(Relaxed))); })?;
    Ok(address)
}
fn give(mut stream: TcpStream, feed: &str) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut input = BufReader::new(stream.try_clone()?).take(1 << 16);
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 && !line.trim_end().is_empty() { line.clear() }
    // As over a slow network, so that the dialog has something to show.
    thread::sleep(Duration::from_millis(1000));
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{feed}", feed.len())
}

/// Opens the dialog with the new versions, for a picture.
pub fn open<S: HasIx>(s: &mut S, get_mut: impl Fn(&mut S) -> &mut UpdatesPage) {
    let new = NEW.map(|(version, date, notes)| Release {
        version: Version::parse(version).expect("a version"), date: date.to_owned(), notes: notes.to_owned(), page: "https://github.com/rock3r/ruwel/releases".to_owned(), systems: vec![],
    });
    updates::open(s, Ok(new.into()), |s| &mut get_mut(s).updates);
}

pub fn page<S: HasIx>(s: &S, t: &Theme, icons: Option<&Icons>, scale: f32, get: impl Fn(&S) -> &UpdatesPage + Copy, get_mut: impl Fn(&mut S) -> &mut UpdatesPage + Copy + 'static) -> El {
    let caption = "A small server on this computer has the list of versions. The showcase believes it only with the right signature. \
        If the user asks, a dialog opens. If the app checks on its own, a banner tells about a new version, and nothing about an error.";
    col().w_full().gap(12.0)
        .children(icons.and_then(|icons| updates_banner(s, t, icons, scale, |s| &get(s).updates, move |s: &mut S| &mut get_mut(s).updates)))
        .child(text(caption).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info).wrap())
        .child(row().child(segmented_control(s, t, "up_server", &ANSWERS, get(s).answer.load(Relaxed), true, move |s: &mut S, answer| get_mut(s).answer.store(answer, Relaxed))))
        .child(row().gap(8.0)
            .child(button_tx(s, t, "up_check", "Check for Updates…", ButtonKind::Outlined, true, move |s: &mut S, tx: &mut Tx| {
                get_mut(s).fresh();
                updates::check(s, tx, |s| &mut get_mut(s).updates);
            }))
            .child(button(s, t, "up_quiet", "Check on Its Own", ButtonKind::Outlined, true, move |s: &mut S| {
                let page = get_mut(s);
                page.fresh();
                page.updates.check_quietly();
            })))
}

pub fn popup<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &UpdatesPage, get_mut: impl Fn(&mut S) -> &mut UpdatesPage + Copy + 'static) -> Option<El> {
    updates_dialog(s, cx, t, |s| &get(s).updates, move |s: &mut S| &mut get_mut(s).updates)
}
