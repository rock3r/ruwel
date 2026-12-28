//! Measures the command palette with up to 10,000 actions. The window's root binds some of them, and the palette lists the
//! others too, with its checkbox on:
//!
//! ```sh
//! cargo run --release -p ruwel-app --example command_palette_bench
//! ```
//!
//! A frame ends with its list of what to draw. The GPU isn't in it. Each number is the median and the 99th percentile.
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, el};
use ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme, icons::Embedded};
use ruwel_app::command_palette::{self, CommandPalette, HasCommandPalette};
use ruwel_app_core::{actions::{Action, Actions, Os}, keymap::{Keymap, UserKeymap}, palette::RecentActions, scope::{BindAction, Binding}};
use std::{sync::Arc, time::Instant};

struct App { ix: Ix, scrolls: Scrolls, icons: Icons, palette: CommandPalette, actions: Actions, keymap: Keymap, bound: usize }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasCommandPalette for App {
    fn command_palette(&self) -> &CommandPalette { &self.palette }
    fn command_palette_mut(&mut self) -> &mut CommandPalette { &mut self.palette }
    fn actions(&self) -> &Actions { &self.actions }
    fn keymap(&self) -> &Keymap { &self.keymap }
}

const VERBS: [&str; 10] = ["Open", "Close", "Rename", "Move", "Copy", "Show", "Hide", "Run", "Stop", "Compare"];
const THINGS: [&str; 10] = ["File", "Project", "Terminal", "Branch", "Commit", "Editor Tab", "Tool Window", "Bookmark", "Test", "Diagram"];

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let root = s.actions.iter().skip(1).take(s.bound).fold(col().w_full().h_full(), |root, a| root.bind_action(a.id(), Binding::Enabled, |_: &mut App, _| {}));
    root.bind_action("find", Binding::Enabled, command_palette::open::<App>).child(el().key("pane").size(50.0, 20.0).focusable(true))
        .children(command_palette::view(s, cx, &Theme::light(), &s.icons))
}

fn open(count: usize, bound: usize) -> Runtime<App> {
    let mut actions = Actions::new();
    actions.register(Action::new("find", "Find Action…")).unwrap();
    for n in 0..count {
        actions.register(Action::new(format!("a{n}"), format!("{} {} {n}", VERBS[n % 10], THINGS[n / 10 % 10])).in_group(THINGS[n / 10 % 10])).unwrap();
    }
    let keymap = Keymap::new(&actions, &UserKeymap::new(), Os::MacOs);
    let icons = Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
    let app = App { ix: Ix::default(), scrolls: Scrolls::default(), icons, palette: CommandPalette::new("find", RecentActions::default()), actions, keymap, bound };
    let mut rt = ruwel::fonts::runtime(app, view, (1000.0, 700.0), Env::new(false, 2.0));
    for _ in 0..8 { rt.frame(1.0 / 60.0); }
    rt.update(|_, tx| tx.focus("pane", false));
    for _ in 0..8 { rt.frame(1.0 / 60.0); }
    rt
}

fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::NONE });
    rt.frame(1.0 / 60.0);
}

fn report(name: &str, rounds: usize, mut run: impl FnMut(usize)) {
    let mut times: Vec<f64> = (0..rounds).map(|n| { let start = Instant::now(); run(n); start.elapsed().as_secs_f64() * 1e3 }).collect();
    times.sort_by(f64::total_cmp);
    println!("{name:<48} {:>9.2} ms {:>9.2} ms", times[rounds / 2], times[rounds * 99 / 100]);
}

fn main() {
    for (count, bound) in [(100, 100), (1_000, 100), (10_000, 100), (1_000, 1_000)] {
        println!("{count} actions, {bound} of them bound");
        let mut rt = open(count, bound);
        report("  a new view, palette closed", 50, |_| { rt.update(|_, _| {}); rt.frame(1.0 / 60.0); });
        report("  open and close it, 6 frames", 20, |_| {
            press(&mut rt, Key::Escape);
            for _ in 0..4 { rt.frame(1.0 / 60.0); }
            rt.update(|_, tx| tx.dispatch_action("find"));
            rt.frame(1.0 / 60.0);
        });
        for _ in 0..8 { rt.frame(1.0 / 60.0); }
        let at = rt.find("command_palette.disabled").unwrap();
        rt.pointer_down(at.0, at.1);
        rt.pointer_up(at.0, at.1);
        rt.update(|_, tx| tx.focus("command_palette.search", false));
        for _ in 0..8 { rt.frame(1.0 / 60.0); }
        report("  a frame with nothing new", 200, |_| { rt.frame(1.0 / 60.0); });
        report("  an arrow", 100, |_| press(&mut rt, Key::Down));
        report("  type or delete a character", 100, |n| press(&mut rt, if n % 8 < 4 { Key::Text(["r", "e", "n", "a"][n % 4].into()) } else { Key::Backspace }));
    }
}
