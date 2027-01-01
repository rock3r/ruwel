//! The showcase's Background tasks page (#396): pretend long work on another thread, with its progress in a status bar. The web
//! build and hot reload have `background_tasks_missing.rs` in its place.
use ruwel::{ButtonKind, HasIx, Icons, Theme, button};
use ruwel_app::tasks::{self, TaskList, task_indicator, task_popup};
use ruwel_app_core::tasks::{Outcome, Task, Tasks};
use rune::{App, Cx, El, LiveRegion, Tx, col, row, text};
use std::{error::Error, thread::sleep, time::Duration};

/// How long the work needs for one of its 40 files.
const FILE: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 200 });
const FILES: usize = 40;
/// While a test has the lock, no work goes on.
#[cfg(test)]
pub static HOLD: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The tasks, and how the last one ended.
pub struct TasksPage<S: 'static> { list: TaskList<S>, last: String }
impl<S> Default for TasksPage<S> {
    fn default() -> Self { Self { list: TaskList::default(), last: "Nothing ended yet".to_owned() } }
}
impl<S> TasksPage<S> {
    pub fn tasks(&mut self) -> &mut Tasks<S> { &mut self.list.tasks }
}

type Work = fn(&Task) -> Result<usize, Box<dyn Error + Send + Sync>>;
/// The key and the label of each button, the title of its task, and the work.
const KINDS: [(&str, &str, &str, Work); 4] = [
    ("bt_finish", "Copy Files", "Copy files", |task| files(task, true, FILES)),
    ("bt_unknown", "Count Files", "Count files", |task| files(task, false, FILES)),
    ("bt_fail", "Upload Files", "Upload files", |task| { files(task, true, FILES / 2)?; Err("the server closed the connection".into()) }),
    ("bt_panic", "Sort Files", "Sort files", |task| { files(task, true, FILES / 4)?; panic!("The names of two files are the same") }),
];

/// Pretends to work on this many of the 40 files, and says how far it is if the work can know.
fn files(task: &Task, known: bool, count: usize) -> Result<usize, Box<dyn Error + Send + Sync>> {
    for n in 1..=count {
        #[cfg(test)]
        drop(HOLD.lock());
        task.check()?;
        if known { task.report(n as f32 / FILES as f32, format!("{n} of {FILES}")) } else { task.report(None, format!("{n} so far")) }
        sleep(FILE);
    }
    Ok(count)
}

pub fn connect<S>(app: &App<S>, get: fn(&mut S) -> &mut Tasks<S>) { ruwel_app_core::tasks::connect(app, get) }

pub fn poll<S: HasIx>(s: &mut S, tx: &mut Tx, get_mut: impl Fn(&mut S) -> &mut TasksPage<S>) -> bool { tasks::poll(s, tx, |s| &mut get_mut(s).list) }

pub fn page<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &TasksPage<S>, get_mut: impl Fn(&mut S) -> &mut TasksPage<S> + Copy + Send + 'static) -> El {
    let body = |content: String| text(content).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both);
    let info = t.global_colors.text.info;
    let caption = "Each button starts pretend work on another thread. Copy Files and Count Files finish, Upload Files fails, and Sort Files panics. \
                   The bar below shows the oldest task. Press its text to see them all.";
    let start = |(key, label, title, work): (&'static str, &'static str, &'static str, Work)| button(s, t, key, label, ButtonKind::Outlined, true, move |s: &mut S| {
        get_mut(s).list.tasks.start(title, work, move |s, outcome, tx| {
            let last = match outcome {
                Outcome::Finished(files) => format!("{title}: finished with {files} files"),
                Outcome::Failed(error) => format!("{title}: failed, because {error}"),
                Outcome::Cancelled => format!("{title}: cancelled"),
                Outcome::Panicked(message) => format!("{title}: panicked with \"{message}\""),
            };
            tx.announce(last.clone(), LiveRegion::Polite);
            get_mut(s).last = last;
        });
    });
    let indicator = task_indicator(s, cx, t, icons, |s| &get(s).list, move |s: &mut S| &mut get_mut(s).list);
    let status_bar = row().w_full().h(30.0).px(8.0).gap(12.0).center_y().border(1.0, t.global_colors.borders.normal)
        .child(body(get(s).last.clone()).single_line().truncate().color(info).grow(1.0).min_w(0.0))
        .children(indicator);
    col().w_full().gap(12.0)
        .child(body(caption.to_owned()).color(info).wrap())
        .child(row().gap(8.0).children(KINDS.map(start)))
        .child(status_bar)
}

pub fn popup<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &TasksPage<S> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut TasksPage<S> + Copy + 'static) -> Option<El> {
    task_popup(s, cx, t, icons, move |s| &get(s).list, move |s: &mut S| &mut get_mut(s).list)
}
