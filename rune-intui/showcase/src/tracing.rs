//! The showcase's Tracing page (#421): records what this program does, for Perfetto. The web build and hot reload have
//! `tracing_missing.rs` in its place.
use crate::ruwel::{ButtonKind, HasIx, Theme, button, button::button_tx};
use ruwel_app_core::{crash::crash_dir, trace::{self, Trace}};
use rune::{App, El, LiveRegion, Tx, col, row, text};
use std::{fs, io, path::PathBuf, sync::mpsc::{Receiver, TryRecvError, channel}, thread, time::Duration};

/// How long the pretend work needs for one of its files.
const FILE: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 12 });
const FILES: usize = 24;

#[derive(Default)]
pub struct TracingPage { last: Last }

#[derive(Default)]
enum Last { #[default] Nothing, Saving(Receiver<io::Result<Saved>>), Saved(Saved), Failed(String) }

struct Saved { events: usize, seconds: f64, bytes: usize, path: PathBuf }

impl TracingPage {
    /// A recording that is the same on each computer, for a picture.
    pub fn sample() -> Self {
        Self { last: Last::Saved(Saved { events: 18_204, seconds: 6.4, bytes: 652_000, path: PathBuf::from("dev.ruwel.showcase/showcase.pftrace") }) }
    }

    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let Last::Saving(saving) = &self.last else { return false };
        self.last = match saving.try_recv() {
            Ok(Ok(saved)) => Last::Saved(saved),
            Ok(Err(error)) => Last::Failed(error.to_string()),
            Err(TryRecvError::Disconnected) => Last::Failed("the thread that writes the file ended".to_owned()),
            Err(TryRecvError::Empty) => {
                tx.wake_at(clock + 0.05);
                return false;
            }
        };
        tx.announce(self.status(), LiveRegion::Polite);
        true
    }

    fn status(&self) -> String {
        if trace::enabled() { return "Recording. It goes on while you look at other pages.".to_owned() }
        match &self.last {
            Last::Nothing => "Nothing recorded yet.".to_owned(),
            Last::Saving(_) => "Saving\u{2026}".to_owned(),
            Last::Saved(s) => format!("Recorded {} events in {:.1} seconds. The file has {:.1} MB: {}", s.events, s.seconds, s.bytes as f64 / 1e6, s.path.display()),
            Last::Failed(error) => format!("That didn't work: {error}."),
        }
    }

    fn start_or_stop(&mut self) {
        let Some(recording) = trace::stop() else {
            trace::start();
            return;
        };
        let (send, receive) = channel();
        thread::spawn(move || send.send(save(&recording)));
        self.last = Last::Saving(receive);
    }
}

fn save(recording: &Trace) -> io::Result<Saved> {
    let folder = if cfg!(test) { std::env::temp_dir().join(format!("ruwel-tracing-page-{}", std::process::id())) } else {
        crash_dir("dev.ruwel.showcase").and_then(|crashes| Some(crashes.parent()?.to_owned())).ok_or(io::ErrorKind::NotFound)?
    };
    fs::create_dir_all(&folder)?;
    let (path, file) = (folder.join("showcase.pftrace"), recording.to_perfetto("Ruwel showcase"));
    fs::write(&path, &file)?;
    Ok(Saved { events: recording.events(), seconds: recording.duration().as_secs_f64(), bytes: file.len(), path })
}

/// The frames of the showcase's window are in the recording too.
pub fn frames<S: 'static>(app: App<S>) -> App<S> { trace::frames(app) }

/// Pretends to import files: one thread reads them, and two others parse them.
fn import() {
    let whole = trace::async_section_with("Import", || format!("{FILES} files"));
    let (send, receive) = channel();
    let receive = std::sync::Arc::new(std::sync::Mutex::new(receive));
    let named = |name: &str| thread::Builder::new().name(name.to_owned());
    let _ = named("reader").spawn(move || for file in 0..FILES {
        trace::section!("Read file", "file {file}");
        thread::sleep(FILE);
        trace::counter("Files left", (FILES - file - 1) as f64);
        if send.send(file).is_err() { return }
    });
    let whole = std::sync::Arc::new(whole);
    for name in ["parser 1", "parser 2"] {
        let (receive, whole) = (receive.clone(), whole.clone());
        let _ = named(name).spawn(move || {
            // The last thread that ends also ends the whole import.
            let _whole = whole;
            loop {
                let Ok(Ok(file)) = receive.lock().map(|r| r.recv()) else { return };
                trace::section!("Parse file", "file {file}");
                thread::sleep(FILE * 2);
            }
        });
    }
}

pub fn page<S: HasIx>(s: &S, t: &Theme, page: &TracingPage, get_mut: impl Fn(&mut S) -> &mut TracingPage + Copy + 'static) -> El {
    let body = |content: String| text(content).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).wrap().color(t.global_colors.text.info);
    let recording = trace::enabled();
    let shown = match &page.last { Last::Saved(saved) if !recording => Some(saved.path.clone()), _ => None };
    let start = button(s, t, "tr_record", if recording { "Stop Recording" } else { "Start Recording" }, ButtonKind::Default, true,
                       move |s: &mut S| get_mut(s).start_or_stop());
    let work = button(s, t, "tr_work", "Import Files", ButtonKind::Outlined, true, |_: &mut S| {
        trace::instant("Import Files pressed");
        import();
    });
    let show = button_tx(s, t, "tr_show", "Show File", ButtonKind::Outlined, shown.is_some(), move |s: &mut S, tx: &mut Tx| {
        let Some(path) = &shown else { return };
        if let Err(error) = tx.reveal_path(path) { get_mut(s).last = Last::Failed(format!("the file can't be shown: {error}")) }
    });
    col().w_full().gap(12.0)
        .child(body("Records what this program does and when: the parts of each frame, and the pretend work of Import Files on three threads. \
                     Open the file at ui.perfetto.dev, which reads it in the browser and sends it nowhere.".to_owned()))
        .child(row().gap(8.0).child(start).child(work).child(show))
        .child(body(page.status()).key("tr_status"))
}
