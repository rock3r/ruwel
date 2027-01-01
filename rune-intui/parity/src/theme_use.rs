//! Every value of a theme is one that something draws (#21).
//!
//! An app can set each value on its own, also where two defaults are equal. So each value must reach the screen. The test plays every
//! parity fixture, with its scenes and scenarios, in changed themes:
//!
//! 1. All colours change at once, each to a colour of its own. A colour that a frame then draws is used, and it is the colour of that
//!    value and of no other, although the defaults may be equal.
//! 2. The rest changes first together, then in ever smaller groups, to find each value that changes a frame on its own.
//!
//! A value that nothing draws is in `parity/theme_not_drawn.json`, with the reason. A name that ends with `*` stands for all values that
//! start so. An entry with a value that is drawn fails too.
use crate::fixtures::{self, Fixture, Spec};
use rune::{Color, Cx, El, Runtime, TextEdit, col, el, row};
use ruwel::{ComponentState, HasIx, HasScrolls, IconButton, Icons, Ix, ScrollKeys, Scrolls, button::styled_button, clickable_badge, text_field::TextArea, title_bar, vertically_scrollable_container};
use ruwel::IconButtonKind as Kind;
use ruwel::theme::{CornerSize, IconButtonStyle, ScrollbarPlatform, Theme, TokenMut, TrackClickBehavior, VisibilityKind};
#[cfg(debug_assertions)]
use ruwel::theme::with_changed_themes;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// A release build's themes can't change, so only a debug build can run the check.
#[cfg(not(debug_assertions))]
fn with_changed_themes<R>(_: impl Fn(&mut Theme) + 'static, _: impl FnOnce() -> R) -> R { panic!("this check needs a debug build") }

/// One settled frame of a fixture.
pub struct Drawn {
    /// A hash of everything that the frame draws and of where its elements are.
    pub hash: u64,
    /// The colours that it draws, as `#RRGGBB`.
    pub colors: BTreeSet<[u8; 3]>,
}

impl Drawn {
    fn of<S: 'static>(rt: &Runtime<S>) -> Drawn {
        let mut hash = DefaultHasher::new();
        let mut colors = BTreeSet::new();
        for i in &rt.instances {
            format!("{i:?}").hash(&mut hash);
            for c in [i.fill, i.border, i.uv] {
                if c[3] > 0.0 { colors.insert([0, 1, 2].map(|n| (c[n] / c[3] * 255.0).round().clamp(0.0, 255.0) as u8)); }
            }
        }
        for e in rt.elements() { format!("{:?}", (&e.path, e.rect)).hash(&mut hash); }
        Drawn { hash: hash.finish(), colors }
    }
}

/// A part of a fixture that is drawn on its own.
#[derive(Debug)]
pub enum Part {
    /// A scene, by its place in the list.
    Scene(usize),
    /// A scene with each of its controls in turn hovered, pressed and focused, first by its state and then by the pointer.
    Looks(usize),
    /// A scenario, after each step.
    Scenario(Value),
}

/// [`Fixture::drawn`] of `S`.
pub fn drawn<S: Spec>(part: &Part, next: &mut dyn FnMut(Drawn) -> bool) {
    match part {
        Part::Scene(n) => { next(Drawn::of(&crate::tests::settled_scene_runtime::<S>(2.0, S::SCENES[*n].1))); }
        Part::Looks(n) => {
            let mut rt = crate::tests::settled_scene_runtime::<S>(2.0, S::SCENES[*n].1);
            let mut keys: Vec<String> = rt.elements().into_iter().filter_map(|e| e.key).collect();
            keys.dedup();
            let look = |hovered, pressed, focused| ComponentState { hovered, pressed, focused, ..ComponentState::default() };
            for key in &keys {
                for look in [look(true, false, false), look(true, true, false), look(false, false, true)] {
                    rt.update(|s, tx| { tx.instant(); s.ix_mut().forced = Some((key.clone().into(), look)) });
                    rt.frame(1.0 / 60.0);
                    if !next(Drawn::of(&rt)) { return }
                }
            }
            rt.update(|s, tx| { tx.instant(); s.ix_mut().forced = None });
            let mut been = BTreeSet::new();
            for key in &keys {
                // A press may have taken it away, and an element in the middle of another one has the same point.
                let Some((x, y)) = rt.find(key).filter(|(x, y)| been.insert((x.round() as i32, y.round() as i32))) else { continue };
                rt.pointer_move(x, y);
                crate::tests::settle(&mut rt);
                if !next(Drawn::of(&rt)) { return }
                rt.pointer_down(x, y);
                rt.frame(1.0 / 60.0);
                if !next(Drawn::of(&rt)) { return }
                rt.pointer_up(x, y);
                crate::tests::settle(&mut rt);
                if !next(Drawn::of(&rt)) { return }
            }
        }
        Part::Scenario(sc) => {
            let mut more = true;
            crate::tests::play_with::<S>(sc, |_, _, rt| if more { more = next(Drawn::of(rt)) });
        }
    }
}

fn scenarios(f: &Fixture) -> Vec<Value> {
    let files = crate::tests::json_files(&Path::new(crate::tests::SCENARIOS).join(f.name));
    files.iter().map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()).collect()
}

/// Gives a value another one, far enough from it that a layout can't absorb it. Colours get the one of their number.
fn other(token: TokenMut<'_>) {
    match token {
        // Font weights: the fonts have 400 and 700, but not every one between.
        TokenMut::Number(n) => *n = if *n > 0.0 && *n <= 1.0 { 0.5 - *n * 0.3 } else if (400.0..=900.0).contains(n) { if *n < 550.0 { 700.0 } else { 400.0 } } else { *n * 3.0 + 40.0 },
        TokenMut::OptionalNumber(n) => *n = Some(n.map_or(90.0, |n| n * 3.0 + 40.0)),
        TokenMut::Integer(n) => *n = *n * 3 + 400,
        TokenMut::Flag(f) => *f = !*f,
        // Two icons take the same place in the atlas, so an icon gets a file that isn't there.
        TokenMut::Text(t) => *t = if t.ends_with(".svg") { "expui/none.svg" } else if *t == "Inter" { "JetBrains Mono" } else { "Inter" },
        TokenMut::OptionalText(t) => *t = Some("other"),
        TokenMut::Corner(c) => *c = match *c { CornerSize::Dp(d) => CornerSize::Dp(d + 3.0), CornerSize::Percent(p) => CornerSize::Percent(p / 2.0 + 1.0) },
        TokenMut::Choice(c) => {
            let (now, names) = (format!("{c:?}"), c.names());
            c.choose(names.iter().find(|n| **n != now).unwrap());
        }
        TokenMut::Color(c) => *c = rgb([1, 2, 3]),
        TokenMut::OptionalColor(c) => *c = Some(rgb([1, 2, 3])),
        _ => panic!("a new kind of token"),
    }
}

fn rgb([r, g, b]: [u8; 3]) -> Color { rune::color::hex(&format!("#{r:02X}{g:02X}{b:02X}")).unwrap() }

/// The own colour of each colour of a theme, by its key.
type Colors = Arc<BTreeMap<String, [u8; 3]>>;

/// The colour that the token with this number gets.
fn own_color(n: usize) -> [u8; 3] { [160 + (n >> 6) as u8, 40 + ((n & 7) * 20) as u8, 20 + ((n >> 3 & 7) * 28) as u8] }

/// The styles that no parity fixture draws: every badge clickable, icon buttons in a title bar and a text field that are plain, selected
/// and disabled, a Got It tooltip's button, a disabled text area, and the scrollbars of both platforms.
#[derive(Default)]
struct Styles { ix: Ix, scrolls: Scrolls }
impl HasIx for Styles {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for Styles {
    fn scrolls(&self) -> &Scrolls { &self.scrolls }
}
impl Spec for Styles {
    const NAME: &'static str = "styles";
    const SIZE: (f32, f32) = (700.0, 500.0);
    const SCENES: &'static [fixtures::Scene<Self>] = &[("normal", |_| {}), ("active", |s| s.ix = Ix::tracking_activation())];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El {
        let (t, scale) = (&Theme::light(), cx.env().scale);
        let b = &t.badge;
        let kinds = [&b.blue, &b.blue_secondary, &b.green, &b.green_secondary, &b.purple_secondary, &b.gray_secondary];
        let badges = kinds.into_iter().enumerate().flat_map(|(i, style)| [true, false].map(|on| clickable_badge(s, cx, t, format!("badge_{i}_{on}"), "New", style, on, |_| {})));
        let icons = Icons::with_sources(Arc::new(|| {}), vec![]);
        let icon_buttons = |name: &str, style: &IconButtonStyle| row().children([(Kind::Plain, true), (Kind::Selectable(true), true), (Kind::SelectableAction(true), true), (Kind::Plain, false)].map(|(kind, enabled)|
            IconButton::<Self>::new(format!("{name}_{kind:?}_{enabled}"), "Add").kind(kind).enabled(enabled).style(style)
                .content(|_| el().size(16.0, 16.0)).view(s, t, &icons, scale)));
        let bar = title_bar(t, "bar", true, None, |tb| icon_buttons("bar", tb.icon_button_style));
        let keys = |key: String| ScrollKeys { container: key.clone().into(), content: format!("{key}_content").into(), scrollbar: format!("{key}_scrollbar").into() };
        let got_it = styled_button(s, t, "got_it", "Got It", &t.got_it_button, true, |_, _| {});
        let area = TextArea::new(keys("area".into())).enabled(false).view(s, cx, t, &TextEdit::new("Off")).w(150.0).h(60.0);
        let mut bars = row().gap(8.0);
        // Long enough on one platform for the shortest thumb.
        for (platform, length) in [(ScrollbarPlatform::MacOs, 400.0), (ScrollbarPlatform::WindowsAndLinux, 9000.0)] {
            for kind in [VisibilityKind::AlwaysVisible, VisibilityKind::WhenScrolling] {
                for tabs in [false, true] {
                    let click = TrackClickBehavior::JumpToSpot;
                    let style = if tabs { t.scrollbar.tab_strip_style(platform, kind, click) } else { t.scrollbar.style(platform, kind, click) };
                    let key = format!("{platform:?}_{kind:?}_{tabs}");
                    bars = bars.child(vertically_scrollable_container(s, cx, t, scale, keys(key), &style, el().w_full().h(length)).w(70.0).h(200.0));
                }
            }
        }
        col().gap(8.0).child(bar).child(row().gap(8.0).children(badges)).child(icon_buttons("field", &t.text_field.icon_button_style)).child(got_it).child(area).child(bars)
    }
    fn observe(&self, _: &mut Map<String, Value>) {}
}

/// Runs `work` for each item on the machine's cores, and returns what it gave.
fn on_all_cores<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(items.len().max(1));
    let mut all: Vec<(usize, R)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..cores).map(|_| std::thread::Builder::new().stack_size(16 << 20).spawn_scoped(s, || {
            let mut done = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(item) = items.get(i) else { return done };
                done.push((i, work(item)));
            }
        }).unwrap()).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, r)| r).collect()
}

/// Gives every colour its own one of `own`, and every border that has no width one, as it would show no colour.
fn colored(t: &mut Theme, own: &BTreeMap<String, [u8; 3]>) {
    t.change_tokens(|key, token| match token {
        TokenMut::Color(c) => *c = rgb(own[key]),
        TokenMut::OptionalColor(c) => *c = Some(rgb(own[key])),
        TokenMut::Number(n) if *n == 0.0 && key.ends_with("borderWidth") => *n = 1.0,
        _ => {}
    });
}

/// The hash of each frame of a part, in the theme of [`colored`] if there are colours.
fn frames(f: &Fixture, part: &Part, own: Option<&Colors>) -> Vec<u64> {
    let (mut all, own) = (Vec::new(), own.cloned());
    with_changed_themes(move |t| if let Some(own) = &own { colored(t, own) }, || (f.drawn)(part, &mut |d| { all.push(d.hash); true }));
    all
}

/// Whether a frame of a part changes with these values.
fn changes(f: &Fixture, part: &Part, own: Option<&Colors>, same: &[u64], keys: &[String]) -> bool {
    let (keys, own): (BTreeSet<String>, _) = (keys.iter().cloned().collect(), own.cloned());
    let (mut n, mut changed) = (0, false);
    // With another size, a scenario may click where nothing is. That is a change too.
    let run = std::panic::AssertUnwindSafe(|| {
        let change = move |t: &mut Theme| {
            if let Some(own) = &own { colored(t, own) }
            t.change_tokens(|key, token| if keys.contains(key) { other(token) });
        };
        with_changed_themes(change, || (f.drawn)(part, &mut |d| { changed = same.get(n) != Some(&d.hash); n += 1; !changed }));
    });
    std::panic::catch_unwind(run).is_err() || changed
}

/// It takes minutes, so the nightly run has it: `cargo test -p ruwel-parity --bin rune-intui -- --ignored every_value_of_a_theme`.
#[test]
#[ignore = "takes minutes: the nightly run has it"]
fn every_value_of_a_theme_is_drawn() {
    let start = std::time::Instant::now();
    let styles = Fixture::of::<Styles>();
    let mut parts: Vec<(&Fixture, Part)> = vec![(&styles, Part::Scene(0)), (&styles, Part::Scene(1)), (&styles, Part::Looks(0))];
    for f in fixtures::ALL { parts.extend((0..(f.scenes)().len()).map(|n| (f, Part::Scene(n)))) }
    for f in fixtures::ALL { parts.extend(scenarios(f).into_iter().map(|sc| (f, Part::Scenario(sc)))) }
    // Only the first scene: the others force a look themselves. These have hundreds of elements, of components that `Styles` or another
    // fixture has too, and the buttons of `markdown_loading` wait for requests that come only in the order of its scenarios.
    let long = |f: &Fixture| f.name.starts_with("markdown") || ["icons", "scroll_containers", "scroll_indicators", "overlay_indicators", "two_way_scrolling"].contains(&f.name);
    parts.extend(fixtures::ALL.iter().filter(|f| !long(f)).map(|f| (f, Part::Looks(0))));

    let mut keys = Vec::new();
    let mut colors = BTreeMap::new();
    Theme::light().change_tokens(|key, token| {
        if matches!(token, TokenMut::Color(_) | TokenMut::OptionalColor(_)) { colors.insert(key.to_owned(), own_color(colors.len())); }
        if !key.starts_with("theme.") { keys.push(key.to_owned()); }
    });
    assert_eq!(colors.values().collect::<BTreeSet<_>>().len(), colors.len(), "each colour is of one value");

    // 1. Every colour at once.
    let all = keys.clone();
    let colors: Colors = Arc::new(colors);
    let seen = on_all_cores(&parts, |(f, part)| {
        let (own, mut seen) = (colors.clone(), BTreeSet::new());
        with_changed_themes(move |t| colored(t, &own), || (f.drawn)(part, &mut |d| { seen.extend(d.colors); true }));
        seen
    });
    let seen: BTreeSet<[u8; 3]> = seen.into_iter().flatten().collect();
    keys.retain(|k| colors.get(k).is_none_or(|c| !seen.contains(c)));
    println!("{} parts, {} of {} colours are drawn, {} values are left, {:?}", parts.len(), colors.values().filter(|c| seen.contains(*c)).count(), colors.len(), keys.len(), start.elapsed());

    // 2. The rest: all at once, then in halves where that changes a frame. What one part draws, the next ones leave out.
    let left = Mutex::new(keys.into_iter().collect::<BTreeSet<String>>());
    // What has no colour in the built-in themes shows nothing of its size, and what has the colour of the border shows no border. So the
    // styles are drawn both ways.
    let ways: Vec<_> = parts.iter().filter(|(f, _)| f.name == styles.name).map(|part| (part, Some(&colors))).chain(parts.iter().map(|part| (part, None))).collect();
    on_all_cores(&ways, |((f, part), own)| {
        let (own, since, mut runs) = (*own, std::time::Instant::now(), 0);
        let same = frames(f, part, own);
        let mut sure = false;
        let mut groups = vec![left.lock().unwrap().iter().cloned().collect::<Vec<_>>()];
        while let Some(mut group) = groups.pop() {
            group.retain(|key| left.lock().unwrap().contains(key));
            if group.is_empty() { continue }
            runs += 1;
            if !changes(f, part, own, &same, &group) { continue }
            // A part that never draws the same twice would find every value.
            if !sure { assert_eq!(same, frames(f, part, own), "{} draws the same twice", f.name); sure = true; }
            if let [key] = &group[..] { left.lock().unwrap().remove(key); continue }
            let half = group.split_off(group.len() / 2);
            groups.extend([group, half]);
        }
        if since.elapsed().as_secs() >= 10 {
            let part: String = format!("{part:?}").chars().take(90).collect();
            println!("slow: {} {part}, {} frames, {runs} runs, {:?}", f.name, same.len(), since.elapsed());
        }
    });
    let unused: Vec<String> = left.into_inner().unwrap().into_iter().collect();
    println!("{} values are not drawn, {:?}", unused.len(), start.elapsed());

    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/theme_not_drawn.json");
    let known: BTreeMap<String, String> = std::fs::read_to_string(path).map_or_else(|_| BTreeMap::new(), |s| serde_json::from_str(&s).unwrap());
    let covers = |entry: &str, key: &str| entry.strip_suffix('*').map_or(entry == key, |start| key.starts_with(start));
    let new: Vec<&String> = unused.iter().filter(|k| !known.keys().any(|entry| covers(entry, k))).collect();
    let stale: Vec<&String> = known.keys().filter(|entry| {
        let of_entry: Vec<&String> = all.iter().filter(|k| covers(entry, k)).collect();
        of_entry.is_empty() || of_entry.iter().any(|k| !unused.contains(k))
    }).collect();
    assert!(new.is_empty() && stale.is_empty(), "nothing draws these {} values:\n{new:#?}\nparity/theme_not_drawn.json has these, but they are drawn:\n{stale:#?}", new.len());
}
