//! The animations of the inspected app: a recording of each value that moves, slow motion, and the panel that shows both (#420).
//!
//! Rune tells what each element looks like in a frame, but not which curve moves it. So the recorder compares each frame with the one
//! before, and keeps what changes in several frames, one after the other. A value that jumps once is no animation.
use super::*;
use crate::ruwel::{ButtonKind, button::button_tx, divider, segmented_control, slider};
use rune::LiveRegion;
use std::collections::HashSet;
use serde_json::{Value as Json, json};

/// A value that rests for this long, in seconds, has ended its animation. The slowest steps of a spinner are shorter.
const REST: f64 = 0.25;
/// Before the first change the app may have drawn nothing for a while. The animation starts at most this long before that change.
const FRAME: f64 = 1.0 / 30.0;
/// The most values that a recording keeps. Then it stops.
const MOST_SAMPLES: usize = 200_000;
/// The most animations in the list of the panel.
const MOST_ROWS: usize = 200;
/// The speeds of the panel.
const SPEEDS: [(&str, &str, f32); 4] =
    [("__insp_speed_0", "Pause", 0.0), ("__insp_speed_10", "10%", 0.1), ("__insp_speed_25", "25%", 0.25), ("__insp_speed_100", "100%", 1.0)];
const CHART_COLUMNS: usize = 96;
const CHART_HEIGHT: f32 = 96.0;
pub(super) const RECORD_KEY: &str = "__insp_anim_record";
pub(super) const PLAY_KEY: &str = "__insp_anim_play";
pub(super) const TIME_KEY: &str = "__insp_anim_time";
pub(super) const GHOST_KEY: &str = "__insp_anim_ghost";
const SPEED_KEY: &str = "__insp_anim_speed";
/// From this width of the panel, the list and the animation are next to each other.
const WIDE: f32 = 560.0;
const LIST_KEY: &str = "__insp_anim_list";

/// What moves. The place is the one inside the parent, so the children of a moving element don't count as moving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimatedProperty { X, Y, Width, Height, Opacity, Scale, Radius, Fill, Border, Text }

impl AnimatedProperty {
    const ALL: [Self; 10] = [Self::X, Self::Y, Self::Width, Self::Height, Self::Opacity, Self::Scale, Self::Radius, Self::Fill, Self::Border, Self::Text];

    pub fn name(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Width => "Width",
            Self::Height => "Height",
            Self::Opacity => "Opacity",
            Self::Scale => "Scale",
            Self::Radius => "Corner radius",
            Self::Fill => "Fill color",
            Self::Border => "Border color",
            Self::Text => "Text color",
        }
    }

    /// The smallest change that counts.
    fn step(self) -> f32 { if matches!(self, Self::Opacity | Self::Scale) { 0.001 } else { 0.01 } }

    fn text(self, value: AnimatedValue) -> String {
        match value {
            AnimatedValue::Color(color) => format_color(color),
            AnimatedValue::Number(n) if matches!(self, Self::Opacity | Self::Scale) => format!("{}%", fmt_num(n * 100.0)),
            AnimatedValue::Number(n) => format!("{} pt", fmt_num(n)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimatedValue { Number(f32), Color(Color) }

impl AnimatedValue {
    fn differs(self, other: Self, step: f32) -> bool {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => (a - b).abs() > step,
            (Self::Color(a), Self::Color(b)) => format_color(a) != format_color(b),
            _ => true,
        }
    }

    fn between(self, other: Self, part: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => Self::Number(mix(a, b)),
            (Self::Color(a), Self::Color(b)) => Self::Color(Color { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: mix(a.a, b.a) }),
            _ => self,
        }
    }

    fn json(self) -> Json {
        match self {
            Self::Number(n) => json!((f64::from(n) * 1000.0).round() / 1000.0),
            Self::Color(color) => json!(format_color(color)),
        }
    }
}

/// The value in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimationSample {
    /// Seconds from the start of the recording, at the full speed of the animation.
    pub time: f64,
    pub value: AnimatedValue,
    /// Where the element was in the window: x, y, width and height.
    pub rect: [f32; 4],
}

/// One value of one element, from where it starts to move until it rests.
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub path: String,
    /// The component or role, and the key, as in the tree of the inspector. Without a key, the key of what it is in.
    pub element: String,
    pub property: AnimatedProperty,
    /// It repeats until it is taken away, such as a progress bar.
    pub repeats: bool,
    /// At least three, in the order of time.
    pub samples: Vec<AnimationSample>,
}

impl Animation {
    pub fn start(&self) -> f64 { self.samples[0].time }
    pub fn end(&self) -> f64 { self.samples[self.samples.len() - 1].time }
    /// In seconds.
    pub fn duration(&self) -> f64 { self.end() - self.start() }

    /// The value and the place at this time of the recording. Between two frames it is the mix of both.
    pub fn at(&self, time: f64) -> AnimationSample {
        let next = self.samples.partition_point(|sample| sample.time <= time);
        let Some(before) = next.checked_sub(1).map(|i| self.samples[i]) else { return self.samples[0] };
        let Some(after) = self.samples.get(next) else { return before };
        let part = ((time - before.time) / (after.time - before.time)) as f32;
        AnimationSample { time, value: before.value.between(after.value, part), rect: std::array::from_fn(|i| before.rect[i] + (after.rect[i] - before.rect[i]) * part) }
    }

    pub fn to_json(&self) -> Json {
        json!({
            "path": self.path, "element": self.element, "property": self.property.name(), "repeats": self.repeats,
            "start_ms": ms(self.start()), "duration_ms": ms(self.duration()),
            "samples": self.samples.iter().map(|sample| json!([ms(sample.time), sample.value.json()])).collect::<Vec<_>>(),
        })
    }
}

/// The animations of the app between the start and the stop of a recording, in the order in which they started.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnimationRecording {
    pub animations: Vec<Animation>,
    /// It has as many values as it can keep, so it stopped by itself.
    pub full: bool,
}

impl AnimationRecording {
    pub fn to_json(&self) -> Json { json!({ "full": self.full, "animations": self.animations.iter().map(Animation::to_json).collect::<Vec<_>>() }) }
}

fn ms(seconds: f64) -> f64 { (seconds * 10_000.0).round() / 10.0 }

/// The values of an element in the last frame, and its animations that still run.
struct Seen { values: Vec<Option<AnimatedValue>>, rect: [f32; 4], frame: u64, running: Vec<Running> }
struct Running { animation: Animation, changed: f64 }

#[derive(Default)]
struct Recorder { time: f64, clock: Option<f64>, frame: u64, count: usize, seen: HashMap<String, Seen>, done: Vec<Animation>, parents: HashMap<String, String> }

impl Recorder {
    fn frame(&mut self, snapshot: &InspectorSnapshot, clock: f64, speed: f32) {
        let passed = self.clock.map_or(0.0, |last| (clock - last).max(0.0)) * f64::from(speed);
        self.clock = Some(clock);
        self.time += passed;
        self.frame += 1;
        let (now, before, frame) = (self.time, self.time - passed.min(FRAME), self.frame);
        for node in &snapshot.nodes {
            let values = values(snapshot, node);
            let rect = node.info.rect;
            let Some(seen) = self.seen.get_mut(&node.info.path) else {
                self.seen.insert(node.info.path.clone(), Seen { values, rect, frame, running: Vec::new() });
                continue;
            };
            for (i, property) in AnimatedProperty::ALL.into_iter().enumerate() {
                let running = seen.running.iter().position(|running| running.animation.property == property);
                let (Some(old), Some(new)) = (seen.values[i], values[i]) else {
                    seen.values[i] = values[i];
                    if let Some(running) = running { finish(&mut self.done, seen.running.swap_remove(running)) }
                    continue;
                };
                if !new.differs(old, property.step()) {
                    if let Some(running) = running.filter(|&at| now - seen.running[at].changed > REST) { finish(&mut self.done, seen.running.swap_remove(running)) }
                    continue;
                }
                seen.values[i] = Some(new);
                // No frame came for a while, and now another change: it is not the same animation.
                let running = running.filter(|&at| {
                    let rested = before - seen.running[at].changed > REST;
                    if rested { finish(&mut self.done, seen.running.swap_remove(at)) }
                    !rested
                });
                let sample = AnimationSample { time: now, value: new, rect };
                self.count += 1;
                if let Some(running) = running {
                    let running = &mut seen.running[running];
                    // The value rested for some frames, and then went on.
                    if running.changed < before - 1e-9 {
                        let last = running.animation.samples[running.animation.samples.len() - 1];
                        running.animation.samples.push(AnimationSample { time: before, rect: seen.rect, ..last });
                    }
                    running.animation.samples.push(sample);
                    running.changed = now;
                } else {
                    let first = AnimationSample { time: before, value: old, rect: seen.rect };
                    let mut inner = node;
                    while let Some(outer) = inner.info.parent.map(|parent| &snapshot.nodes[parent]) {
                        self.parents.insert(inner.info.path.clone(), outer.info.path.clone());
                        inner = outer;
                    }
                    let animation = Animation {
                        path: node.info.path.clone(), element: name(snapshot, node), property, repeats: node.info.loop_phase.is_some(), samples: vec![first, sample],
                    };
                    seen.running.push(Running { animation, changed: now });
                }
            }
            (seen.rect, seen.frame) = (rect, frame);
        }
        let done = &mut self.done;
        self.seen.retain(|_, seen| {
            if seen.frame != frame { seen.running.drain(..).for_each(|running| finish(done, running)) }
            seen.frame == frame
        });
    }

    fn end(mut self, full: bool) -> AnimationRecording {
        for seen in self.seen.into_values() { seen.running.into_iter().for_each(|running| finish(&mut self.done, running)) }
        // A box without a key that only grows with an element inside it says nothing new.
        let grows = |a: &Animation| matches!(a.property, AnimatedProperty::Width | AnimatedProperty::Height);
        let same: HashSet<(String, u8)> = self.done.iter().filter(|a| grows(a)).flat_map(|inner| {
            let outer = std::iter::successors(self.parents.get(&inner.path), |path| self.parents.get(*path));
            outer.filter(|path| self.done.iter().any(|a| a.path == **path && a.property == inner.property && a.start() == inner.start() && a.end() == inner.end()))
                .map(|path| (path.clone(), inner.property as u8)).collect::<Vec<_>>()
        }).collect();
        // An element without a key has its number in the path.
        let has_key = |path: &str| !path.rsplit('/').next().unwrap_or_default().strip_prefix('#').is_some_and(|number| number.bytes().all(|b| b.is_ascii_digit()));
        self.done.retain(|a| has_key(&a.path) || !same.contains(&(a.path.clone(), a.property as u8)));
        self.done.sort_by(|a, b| a.start().total_cmp(&b.start()).then_with(|| a.path.cmp(&b.path)).then_with(|| (a.property as u8).cmp(&(b.property as u8))));
        AnimationRecording { animations: self.done, full }
    }
}

/// Keeps it if the value changed more than once.
fn finish(done: &mut Vec<Animation>, running: Running) {
    if running.animation.samples.len() > 2 { done.push(running.animation) }
}

fn name(snapshot: &InspectorSnapshot, node: &NodeRecord) -> String {
    let parent = |node: &NodeRecord| node.info.parent.map(|parent| &snapshot.nodes[parent]);
    let title = node.display_title();
    match (&node.info.key, std::iter::successors(parent(node), |node| parent(node)).find_map(|parent| parent.info.key.as_deref())) {
        (Some(key), _) => format!("{title} #{key}"),
        (None, Some(parent)) => format!("{title} in #{parent}"),
        (None, None) => title,
    }
}

/// The element's own values, without what its parents add to them.
fn values(snapshot: &InspectorSnapshot, node: &NodeRecord) -> Vec<Option<AnimatedValue>> {
    let e = &node.info;
    let parent = e.parent.map(|parent| &snapshot.nodes[parent].info);
    let own = |all: f32, parent: f32| if parent > 0.001 { all / parent } else { all };
    let around = parent.map_or(1.0, |parent| parent.scale).max(0.001);
    let scale = own(e.scale, around);
    let size = |all: f32| all / e.scale.max(0.001);
    // Scale keeps the middle in its place, so the edge that it moves doesn't count.
    let edge = |at: usize| {
        let left = |e: &ElementInfo| e.rect[at] + e.scrolled[at];
        (left(e) - parent.map_or(0.0, left)) / around - (size(e.rect[at + 2]) * (1.0 - scale)) / 2.0
    };
    AnimatedProperty::ALL.into_iter().map(|property| Some(match property {
        AnimatedProperty::X => AnimatedValue::Number(edge(0)),
        AnimatedProperty::Y => AnimatedValue::Number(edge(1)),
        AnimatedProperty::Width => AnimatedValue::Number(size(e.rect[2])),
        AnimatedProperty::Height => AnimatedValue::Number(size(e.rect[3])),
        AnimatedProperty::Opacity => AnimatedValue::Number(own(e.opacity, parent.map_or(1.0, |parent| parent.opacity))),
        AnimatedProperty::Scale => AnimatedValue::Number(scale),
        AnimatedProperty::Radius => AnimatedValue::Number(e.radius),
        AnimatedProperty::Fill => AnimatedValue::Color(e.fill),
        AnimatedProperty::Border => AnimatedValue::Color(e.border_color?),
        AnimatedProperty::Text => AnimatedValue::Color(e.text_color?),
    })).collect()
}

/// What the app and the inspector's own window share about animations.
pub(super) struct Animations {
    recorder: Option<Recorder>,
    recording: Arc<AnimationRecording>,
    speed: f32,
    /// The speed that the app has now. It is not `speed` while the inspector is closed.
    applied: f32,
    selected: usize,
    /// The time that shows, in seconds of the recording.
    head: f64,
    playing: Option<Playing>,
}

#[derive(Clone, Copy)]
struct Playing { last: Option<i64> }

impl Default for Animations {
    fn default() -> Self { Self { recorder: None, recording: Arc::default(), speed: 1.0, applied: 1.0, selected: 0, head: 0.0, playing: None } }
}

impl Animations {
    pub(super) fn is_recording(&self) -> bool { self.recorder.is_some() }

    pub(super) fn frame(&mut self, snapshot: &InspectorSnapshot, clock: f64) {
        let Some(recorder) = &mut self.recorder else { return };
        recorder.frame(snapshot, clock, self.applied);
        if recorder.count >= MOST_SAMPLES { self.stop(true) }
    }

    fn start(&mut self) {
        self.recorder = Some(Recorder::default());
        self.recording = Arc::default();
        self.playing = None;
    }

    fn stop(&mut self, full: bool) {
        let Some(recorder) = self.recorder.take() else { return };
        self.recording = Arc::new(recorder.end(full));
        self.select(0);
    }

    fn select(&mut self, animation: usize) {
        self.selected = animation;
        self.playing = None;
        self.head = self.shown().map_or(0.0, Animation::start);
    }

    fn shown(&self) -> Option<&Animation> { self.recording.animations.get(self.selected) }

    fn play(&mut self) {
        let Some((start, end)) = self.shown().map(|shown| (shown.start(), shown.end())) else { return };
        if self.head >= end { self.head = start }
        self.playing = Some(Playing { last: None });
    }

    /// Moves the time while it plays. `now` is the time of the computer, in ms. It says if the next frame must move it again.
    fn step(&mut self, now: i64) -> bool {
        let (Some(playing), Some(end)) = (self.playing, self.shown().map(Animation::end)) else { return false };
        let passed = (now - playing.last.unwrap_or(now)).max(0) as f64 / 1000.0;
        let speed = if self.speed > 0.0 { self.speed } else { 1.0 };
        self.head = (self.head + passed * f64::from(speed)).min(end);
        self.playing = (self.head < end).then_some(Playing { last: Some(now) });
        self.playing.is_some()
    }
}

impl InspectorBridge {
    pub(super) fn animations<R>(&self, f: impl FnOnce(&mut Animations) -> R) -> R {
        let mut inner = self.inner.lock().expect("inspector bridge lock");
        let Some(next) = inner.moved.clone() else { return f(&mut inner.animations) };
        drop(inner);
        next.animations(f)
    }

    /// Starts to record each value that moves in the app, and forgets the last recording. The app must collect the data: the
    /// inspector is open, or [`Inspector::collect`] is on.
    pub fn start_recording_animations(&self) { self.animations(Animations::start) }

    /// Stops, and gives what was recorded.
    pub fn stop_recording_animations(&self) -> Arc<AnimationRecording> {
        self.animations(|animations| { animations.stop(false); animations.recording.clone() })
    }

    pub fn is_recording_animations(&self) -> bool { self.animations(|animations| animations.is_recording()) }

    /// The last recording. It is empty while a new one runs.
    pub fn recorded_animations(&self) -> Arc<AnimationRecording> { self.animations(|animations| animations.recording.clone()) }

    /// The speed of the app's animations while the inspector is open: 1 is normal, and 0 holds them where they are. Call it in a
    /// handler of the app, so that the app draws again.
    pub fn set_animation_speed(&self, speed: f32) {
        self.animations(|animations| animations.speed = if speed.is_finite() { speed.clamp(0.0, 1.0) } else { 1.0 });
    }

    pub fn animation_speed(&self) -> f32 { self.animations(|animations| animations.speed) }
}

/// The app at the speed that the user chose.
pub(super) fn at_speed(insp: &Inspector, app: El) -> El {
    let speed = insp.bridge.animations(|animations| {
        animations.applied = if insp.open { animations.speed } else { 1.0 };
        animations.applied
    });
    if speed == 1.0 { app } else { app.time_scale(speed) }
}

/// Tells the recorder that the app runs at normal speed: the inspector is closed.
pub(super) fn at_full_speed(insp: &Inspector) { insp.bridge.animations(|animations| animations.applied = 1.0) }

fn step<S>(cx: &Cx<S>, insp: &Inspector) {
    let now = cx.unix_ms();
    if insp.bridge.animations(|animations| animations.step(now)) { cx.wake_at_unix(now + 15) }
}

/// Where the element of the animation was, at the time that shows, drawn over the app.
pub(super) fn ghost<S>(cx: &Cx<S>, t: &Theme, insp: &Inspector) -> Option<El> {
    step(cx, insp);
    let (path, [x, y, w, h], playing) = insp.bridge.animations(|animations| {
        animations.shown().map(|shown| (shown.path.clone(), shown.at(animations.head).rect, animations.playing.is_some()))
    })?;
    // On another page of the app, the place means nothing.
    if !playing && insp.bridge.snapshot().find(&path).is_none() { return None }
    let line = t.global_colors.outlines.focused;
    Some(el().key(OVERLAY_KEY).raise().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().a11y_hidden().motion(rune::Spring::NONE).clip_rounded(0.0)
        .child(el().key(GHOST_KEY).absolute(x, y).size(w.max(1.0), h.max(1.0)).fill(line.alpha(0.10)).border(1.0, line).inert()))
}

fn line(t: &Theme, content: impl Into<String>) -> El { text(content.into()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().color(t.content_color) }

/// Lets the app draw again after a change in the inspector's own window.
fn changed<S: HasInspector>(s: &mut S, tx: &mut Tx) {
    tx.instant();
    s.inspector().emit_remote(RemoteCmd::DrawAnimations);
}

pub(super) fn row_key(index: usize) -> String { format!("__insp_anim_{index}") }

/// The buttons, the list and the selected animation. In a wide panel, such as at the bottom of a window, the animation is next to the list.
pub(super) fn panel<S: HasInspector>(s: &S, cx: &Cx<S>, t: &Theme, width: f32) -> El {
    let insp = s.inspector();
    step(cx, insp);
    let (recording, all, speed, selected, head, playing) = insp.bridge.animations(|animations| {
        (animations.is_recording(), animations.recording.clone(), animations.speed, animations.selected, animations.head, animations.playing.is_some())
    });
    let shown = all.animations.get(selected);
    let status = if recording {
        "Recording. Use the app, and then stop.".to_owned()
    } else {
        let count = all.animations.len();
        match (count, all.full) {
            (0, _) => "No animations recorded.".to_owned(),
            (_, true) => format!("{count} animations. The recording is full, so it stopped."),
            (1, _) => "1 animation".to_owned(),
            _ if count > MOST_ROWS => format!("{count} animations. The first {MOST_ROWS} show."),
            _ => format!("{count} animations"),
        }
    };
    let record = button_tx(s, t, RECORD_KEY, if recording { "Stop Recording" } else { "Record Animations" }, ButtonKind::Default, true, |s: &mut S, tx: &mut Tx| {
        let bridge = &s.inspector().bridge;
        if bridge.is_recording_animations() {
            let count = bridge.stop_recording_animations().animations.len();
            tx.announce(format!("Animations recorded: {count}"), LiveRegion::Polite);
        } else {
            bridge.start_recording_animations();
            tx.announce("Recording", LiveRegion::Polite);
        }
        changed(s, tx);
    });
    let play = button_tx(s, t, PLAY_KEY, if playing { "Stop" } else { "Play" }, ButtonKind::Outlined, shown.is_some(), |s: &mut S, tx: &mut Tx| {
        s.inspector().bridge.animations(|animations| if animations.playing.is_some() { animations.playing = None } else { animations.play() });
        changed(s, tx);
    });
    let buttons = SPEEDS.map(|(key, label, _)| (key, label));
    let at = SPEEDS.iter().position(|(_, _, of)| *of == speed).unwrap_or(SPEEDS.len());
    let speeds = segmented_control(s, t, SPEED_KEY, &buttons, at, true, |s: &mut S, i| {
        s.inspector().bridge.set_animation_speed(SPEEDS[i].2);
        s.inspector().emit_remote(RemoteCmd::DrawAnimations);
    });
    let gray = t.global_colors.text.info;
    let top = col().w_full().padding(12.0).gap(10.0)
        .child(row().gap(8.0).center_y().child(record).child(play))
        .child(row().gap(8.0).center_y().child(line(t, "Speed")).child(speeds))
        .child(text(status).key("__insp_anim_status").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).wrap().color(gray));
    // The time moves without a handler that could say `instant`.
    let panel = || col().w_full().grow(1.0).min_h(0.0).motion(rune::Spring::NONE);
    let Some(shown) = shown else { return panel().child(top) };

    let from = all.animations.iter().map(Animation::start).fold(f64::INFINITY, f64::min);
    let until = all.animations.iter().map(Animation::end).fold(0.0, f64::max);
    let rows = all.animations.iter().take(MOST_ROWS).enumerate().map(|(i, animation)| list_row(s, t, i, animation, i == selected, (from, until), head));
    let scrolls = |key: &str| col().key(key).w_full().min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).a11y_clip();
    let list = scrolls(LIST_KEY).grow(1.0).flex_basis(0.0).role("listbox").label("Animations").py(4.0).children(rows);
    let detail = scrolls("__insp_anim_detail").child(detail(s, t, shown, head));
    let separator = |key: &'static str| panel_separator(t, key);
    if width >= WIDE {
        let half = || col().grow(1.0).flex_basis(0.0).min_w(0.0).h_full();
        return panel().child(row().w_full().grow(1.0).min_h(0.0)
            .child(half().child(top).child(separator("__insp_anim_list_sep")).child(list))
            .child(divider(t, Orientation::Vertical).h_full())
            .child(half().child(detail.h_full())));
    }
    panel().child(top).child(separator("__insp_anim_list_sep")).child(list.min_h(48.0)).child(separator("__insp_anim_detail_sep")).child(detail.shrink())
}

/// `part` of the width, then `what`, and then the rest.
fn along(from: f64, what: El, rest: f64) -> El {
    let space = |part: f64| el().grow((part as f32).max(0.0001)).flex_basis(0.0).min_w(0.0);
    row().child(space(from)).child(what).child(space(rest))
}

fn list_row<S: HasInspector>(s: &S, t: &Theme, i: usize, animation: &Animation, selected: bool, (from, until): (f64, f64), head: f64) -> El {
    let key = row_key(i);
    let state = s.ix().state(&key, true);
    let all = (until - from).max(1e-6);
    let (start, length) = ((animation.start() - from) / all, animation.duration() / all);
    let fill = if selected { t.global_colors.outlines.focused } else { t.slider.colors.track_filled };
    let bar = along(start, el().grow((length as f32).max(0.0001)).flex_basis(0.0).min_w(2.0).h(6.0).radius(1.0).fill(fill), 1.0 - start - length).w_full().h(6.0);
    let at = ((head - from) / all).clamp(0.0, 1.0);
    let lane = el().w_full().h(6.0).a11y_hidden().child(bar)
        .child(along(at, el().w(1.0).h(6.0).fill(t.content_color), 1.0 - at).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    let length = if animation.repeats { "repeats".to_owned() } else { format!("{:.0} ms", animation.duration() * 1000.0) };
    let title = format!("{}, {}", animation.element, animation.property.name());
    let mut item = col().key(key.clone()).role("option").label(format!("{title}, {length}")).w_full().px(12.0).py(6.0).gap(6.0).cursor(Cursor::Pointer)
        .child(row().w_full().gap(8.0)
            .child(line(t, title).truncate().shrink().min_w(0.0).grow(1.0))
            .child(line(t, length).color(t.global_colors.text.info)))
        .child(lane);
    let background = if selected { t.lazy_tree.colors.background_selected } else if state.hovered { t.icon_button.colors.background_hovered } else { None };
    if let Some(background) = background { item = item.fill(background) }
    if selected { item = item.focus_selected(true) }
    crate::ruwel::interactive::<S>(item, key, true).on_press(move |s: &mut S, tx: &mut Tx| {
        let path = s.inspector().bridge.animations(|animations| { animations.select(i); animations.shown().map(|shown| shown.path.clone()) });
        if let Some(path) = path { s.inspector_mut().select(&path) }
        changed(s, tx);
    })
}

/// The curve of the animation, its numbers, and the slider that moves the time.
fn detail<S: HasInspector>(s: &S, t: &Theme, animation: &Animation, head: f64) -> El {
    let (start, duration) = (animation.start(), animation.duration());
    let property = animation.property;
    let value = |sample: AnimationSample| property.text(sample.value);
    let last = animation.samples[animation.samples.len() - 1];
    let time = ((head - start) * 1000.0).clamp(0.0, duration * 1000.0);
    let fact = |name: &str, value: String| row().w_full().gap(8.0).child(label_cell(t, name)).child(line(t, value).truncate().shrink().min_w(0.0));
    let slider = slider(s, t, TIME_KEY, "Time of the animation", time as f32, (0.0, (duration * 1000.0) as f32), 0, true, |s: &mut S, time| {
        s.inspector().bridge.animations(|animations| {
            animations.playing = None;
            if let Some(start) = animations.shown().map(Animation::start) { animations.head = start + f64::from(time) / 1000.0 }
        });
        s.inspector().emit_remote(RemoteCmd::DrawAnimations);
    }, |_| {});
    col().w_full().padding(12.0).gap(8.0)
        .child(line(t, format!("{}, {}", animation.element, property.name())).font(t.typography.h4_text_style.to_rune()).truncate())
        .child(chart(t, animation, head))
        .child(slider.w_full())
        .child(fact("Change", format!("{} → {}", value(animation.samples[0]), value(last))))
        .child(fact(if animation.repeats { "Recorded" } else { "Duration" }, format!("{:.0} ms", duration * 1000.0)))
        .child(fact(&format!("At {time:.0} ms"), value(animation.at(head))).key("__insp_anim_value"))
}

/// The value from left to right: a line for a number, and the colours themselves for a colour.
fn chart(t: &Theme, animation: &Animation, head: f64) -> El {
    let (start, duration) = (animation.start(), animation.duration());
    let at = |column: usize| animation.at(start + duration * column as f64 / (CHART_COLUMNS - 1) as f64).value;
    let number = |value| match value { AnimatedValue::Number(n) => n, AnimatedValue::Color(_) => 0.0 };
    let (low, high) = animation.samples.iter().map(|sample| number(sample.value)).fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), n| (low.min(n), high.max(n)));
    let y = |value| (1.0 - (number(value) - low) / (high - low).max(1e-6)) * (CHART_HEIGHT - 2.0);
    let columns = (0..CHART_COLUMNS).map(|i| {
        let column = col().grow(1.0).flex_basis(0.0).min_w(0.0).h_full();
        if let AnimatedValue::Color(color) = at(i) { return column.fill(color) }
        // Each column goes on from the one before, so a steep curve has no holes.
        let (a, b) = (y(at(i.saturating_sub(1))), y(at(i)));
        column.child(el().h(a.min(b))).child(el().w_full().h((a - b).abs() + 2.0).fill(t.slider.colors.track_filled))
    });
    let head = ((head - start) / duration.max(1e-6)).clamp(0.0, 1.0);
    el().key("__insp_anim_chart").w_full().h(CHART_HEIGHT).role("image").label(format!("The curve of {}", animation.property.name()))
        .outline(1.0, 0.0, t.global_colors.borders.normal)
        .child(row().w_full().h_full().children(columns))
        .child(along(head, el().w(1.0).h_full().fill(t.content_color), 1.0 - head).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{AnimatedSectionState, animated_section, indeterminate_horizontal_progress_bar};
    use rune::{Env, Easing, Curve};

    #[derive(Default)]
    struct App { ix: Ix, inspector: Inspector, moved: bool, jumped: bool, loading: bool, section: AnimatedSectionState }
    impl HasIx for App {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasInspector for App {
        fn inspector(&self) -> &Inspector { &self.inspector }
        fn inspector_mut(&mut self) -> &mut Inspector { &mut self.inspector }
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let t = Theme::light();
        wrap(s, cx, &t, |s, cx| {
            let (t, scale, slow) = (Theme::light(), cx.env().scale, Curve::tween(0.4, Easing::LINEAR));
            let color = if s.moved { Color::WHITE } else { Color::BLACK };
            col().w_full().h_full().items_start()
                .child(col().key("shrinks").size(20.0, 20.0).scale(if s.moved { 0.5 } else { 1.0 }).scale_motion(slow).child(el().key("child").size(10.0, 10.0)))
                .child(text("Text").key("colors").color(color).text_color_motion(slow))
                .child(el().key("jumps").size(if s.jumped { 60.0 } else { 20.0 }, 20.0))
                .children(animated_section(&s.section, "section", scale, 40.0, el().key("inside").size(50.0, 40.0)))
                .children(s.loading.then(|| row().key("loads").child(indeterminate_horizontal_progress_bar(&t, 100.0, scale))))
        })
    }

    fn app(open: bool) -> Box<Runtime<App>> {
        let mut inspector = Inspector::enabled();
        (inspector.open, inspector.collect, inspector.animations) = (open, true, true);
        let mut rt = Box::new(crate::ruwel::fonts::runtime(App { inspector, ..App::default() }, view, (1000.0, 700.0), Env::new(false, 2.0)));
        run(&mut rt, 20);
        rt
    }

    fn run(rt: &mut Runtime<App>, frames: usize) {
        for _ in 0..frames {
            let clock = rt.clock();
            rt.update(|s, tx| if s.section.poll(clock).0 { tx.instant() });
            rt.frame(1.0 / 60.0);
            rt.state.inspector.bridge.capture_if_changed(rt, false);
        }
    }

    fn record(rt: &mut Runtime<App>, frames: usize, change: impl FnOnce(&mut App, &mut Tx)) -> Arc<AnimationRecording> {
        rt.state.inspector.bridge.start_recording_animations();
        run(rt, 2);
        rt.update(change);
        run(rt, frames);
        rt.state.inspector.bridge.stop_recording_animations()
    }

    fn find<'a>(recording: &'a AnimationRecording, key: &str, property: AnimatedProperty) -> &'a Animation {
        let found = recording.animations.iter().find(|a| a.path.ends_with(key) && a.property == property);
        found.unwrap_or_else(|| panic!("no {property:?} of {key}: {:?}", recording.animations.iter().map(|a| (&a.path, a.property, a.samples.len())).collect::<Vec<_>>()))
    }

    fn number(value: AnimatedValue) -> f32 { let AnimatedValue::Number(n) = value else { panic!("{value:?}") }; n }

    fn near(value: f32, expected: f32) { assert!((value - expected).abs() < 0.03, "{value}, not {expected}") }

    #[test]
    fn a_time_of_the_recording_gives_the_value_of_that_time() {
        let mut rt = app(false);
        let recording = record(&mut rt, 60, |s, _| s.moved = true);
        let scale = find(&recording, "shrinks", AnimatedProperty::Scale);
        assert!((scale.duration() - 0.4).abs() < 0.04, "{}", scale.duration());
        for part in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let sample = scale.at(scale.start() + scale.duration() * part);
            near(number(sample.value), 1.0 - 0.5 * part as f32);
            near(sample.rect[2] / 20.0, 1.0 - 0.5 * part as f32);
        }
        assert_eq!((scale.at(-1.0), scale.at(100.0)), (scale.samples[0], scale.samples[scale.samples.len() - 1]));
        let color = find(&recording, "colors", AnimatedProperty::Text);
        let ends = [color.at(0.0), color.at(100.0)].map(|sample| AnimatedProperty::Text.text(sample.value));
        assert_eq!(ends, ["#000000", "#FFFFFF"]);
        // The scale keeps the middle, and the child only follows its parent.
        let others: Vec<_> = recording.animations.iter().map(|a| (a.path.rsplit('/').next().unwrap(), a.property)).collect();
        assert_eq!(others.len(), 2, "{others:?}");
    }

    #[test]
    fn what_the_app_moves_itself_is_recorded_and_a_jump_is_not() {
        let mut rt = app(false);
        let recording = record(&mut rt, 60, |s, tx| { tx.instant(); (s.jumped, s.loading) = (true, true); s.section.set(true) });
        let section = find(&recording, "section", AnimatedProperty::Height);
        assert!((section.duration() - 0.3).abs() < 0.05, "{}", section.duration());
        assert_eq!(number(section.at(100.0).value), 40.0);
        assert!(!recording.animations.iter().any(|a| a.path.ends_with("jumps")));
        assert!(recording.animations.iter().any(|a| a.repeats && a.path.contains("loads")), "the progress bar repeats");
    }

    /// An app without anything to draw has no frames, so the time jumps.
    #[test]
    fn two_jumps_with_a_long_time_between_them_are_no_animation() {
        let mut rt = app(false);
        rt.state.inspector.bridge.start_recording_animations();
        run(&mut rt, 2);
        for jumped in [true, false, true] {
            rt.update(|s, tx| { tx.instant(); s.jumped = jumped });
            rt.frame(1.0);
            rt.state.inspector.bridge.capture_if_changed(&rt, false);
        }
        let recording = rt.state.inspector.bridge.stop_recording_animations();
        assert_eq!(recording.animations, [], "{:?}", recording.animations.iter().map(|a| (&a.path, a.duration())).collect::<Vec<_>>());
    }

    /// The time goes on from where it is, at the new speed.
    #[test]
    fn a_new_speed_does_not_move_the_time_that_plays() {
        let sample = |time: f64| AnimationSample { time, value: AnimatedValue::Number(time as f32), rect: [0.0; 4] };
        let animation = Animation { path: "a".into(), element: "a".into(), property: AnimatedProperty::X, repeats: false, samples: vec![sample(0.0), sample(10.0)] };
        let mut animations = Animations { recording: Arc::new(AnimationRecording { animations: vec![animation], full: false }), ..Default::default() };
        animations.play();
        animations.step(5_000);
        animations.step(6_000);
        assert_eq!(animations.head, 1.0);
        animations.speed = 0.1;
        animations.step(6_000);
        assert_eq!(animations.head, 1.0);
        animations.step(7_000);
        assert!((animations.head - 1.1).abs() < 1e-6, "{}", animations.head);
        animations.speed = 1.0;
        animations.step(8_000);
        assert!((animations.head - 2.1).abs() < 1e-6, "{}", animations.head);
    }

    #[test]
    fn slow_motion_and_pause_hold_the_app_and_the_recording_keeps_the_real_times() {
        let mut rt = app(true);
        let bridge = rt.state.inspector.bridge.clone();
        let scale = |rt: &Runtime<App>| rt.elements().iter().find(|e| e.key.as_deref() == Some("shrinks")).unwrap().scale;
        rt.update(|s, tx| { tx.instant(); s.inspector.bridge.set_animation_speed(0.25) });
        bridge.start_recording_animations();
        run(&mut rt, 2);
        rt.update(|s, _| s.moved = true);
        run(&mut rt, 48);
        near(scale(&rt), 0.75);
        rt.update(|s, tx| { tx.instant(); s.inspector.bridge.set_animation_speed(0.0) });
        run(&mut rt, 2);
        let held = scale(&rt);
        run(&mut rt, 60);
        assert_eq!(scale(&rt), held);
        rt.update(|s, tx| { tx.instant(); s.inspector.bridge.set_animation_speed(1.0) });
        run(&mut rt, 60);
        near(scale(&rt), 0.5);
        let recording = bridge.stop_recording_animations();
        let scale = find(&recording, "shrinks", AnimatedProperty::Scale);
        assert!((scale.duration() - 0.4).abs() < 0.04, "{}", scale.duration());

        // A closed inspector holds nothing.
        rt.update(|s, tx| { tx.instant(); s.inspector.bridge.set_animation_speed(0.0); s.inspector.open = false; s.moved = false });
        run(&mut rt, 2);
        rt.update(|s, _| s.moved = true);
        run(&mut rt, 60);
        near(rt.elements().iter().find(|e| e.key.as_deref() == Some("shrinks")).unwrap().scale, 0.5);
    }

    #[test]
    fn the_outline_of_an_element_that_is_gone_shows_only_while_it_plays() {
        let mut rt = app(true);
        rt.update(|s, tx| { tx.instant(); s.loading = true });
        let recording = record(&mut rt, 60, |_, _| ());
        rt.click(&row_key(recording.animations.iter().position(|a| a.repeats).unwrap()));
        run(&mut rt, 2);
        let ghost = |rt: &Runtime<App>| rt.elements().iter().any(|e| e.key.as_deref() == Some(GHOST_KEY));
        assert!(ghost(&rt));
        rt.update(|s, tx| { tx.instant(); s.loading = false });
        run(&mut rt, 60);
        assert!(!ghost(&rt));
        rt.click(PLAY_KEY);
        run(&mut rt, 2);
        assert!(ghost(&rt));
    }

    #[test]
    fn the_panel_has_a_clean_layout_on_each_side() {
        for (dock, size) in [(DockMode::Right, (1000.0, 700.0)), (DockMode::Right, (720.0, 420.0)), (DockMode::Bottom, (1000.0, 700.0)), (DockMode::Bottom, (720.0, 420.0))] {
            let mut rt = app(true);
            rt.state.inspector.dock = dock;
            rt.set_viewport(size, 2.0);
            let recording = record(&mut rt, 60, |s, _| { (s.moved, s.loading) = (true, true); s.section.set(true) });
            assert!(recording.animations.len() > 5, "{}", recording.animations.len());
            rt.click(&row_key(1));
            run(&mut rt, 10);
            let problems = crate::ruwel::layout_lint::lint_runtime(&rt, size);
            let problems: Vec<_> = problems.iter().filter(|v| v.path.contains("__insp_anim") && !v.path.ends_with("_fill") /* Jewel's slider, at its start */).collect();
            assert!(problems.is_empty(), "{dock:?} {size:?}: {problems:#?}");
            // What the user needs is in the window.
            for key in [RECORD_KEY, PLAY_KEY, TIME_KEY] {
                let rect = rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key}")).rect;
                assert!(rect[0] >= 0.0 && rect[1] >= 0.0 && rect[0] + rect[2] <= size.0 && rect[1] + rect[3] <= size.1, "{dock:?} {size:?} {key} {rect:?}");
            }
        }
    }

    /// `RUWEL_SHOT=<folder>` writes pictures of the panel.
    #[test]
    #[ignore = "writes pictures"]
    fn pictures() {
        let Some(folder) = std::env::var_os("RUWEL_SHOT").map(std::path::PathBuf::from) else { return };
        let mut rt = app(true);
        let recording = record(&mut rt, 90, |s, _| { (s.moved, s.loading) = (true, true); s.section.set(true) });
        for (i, animation) in recording.animations.iter().enumerate().take(6) {
            rt.click(&row_key(i));
            run(&mut rt, 2);
            rt.state.inspector.bridge.animations(|a| a.head = animation.start() + animation.duration() * 0.4);
            rt.update(|_, tx| tx.instant());
            run(&mut rt, 2);
            let (w, h, rgba) = rt.capture_subtree_pixels(WORKSPACE_KEY).unwrap().to_rgba().unwrap();
            image::RgbaImage::from_raw(w, h, rgba).unwrap().save(folder.join(format!("anim{i}.png"))).unwrap();
        }
    }

    #[test]
    fn the_panel_records_scrubs_and_plays() {
        let mut rt = app(true);
        rt.click(RECORD_KEY);
        run(&mut rt, 2);
        rt.update(|s, _| s.moved = true);
        run(&mut rt, 60);
        rt.click(RECORD_KEY);
        run(&mut rt, 2);
        let recording = rt.state.inspector.bridge.recorded_animations();
        let index = recording.animations.iter().position(|a| a.property == AnimatedProperty::Scale).unwrap();
        rt.click(&row_key(index));
        run(&mut rt, 2);
        assert!(rt.state.inspector.selected_path.as_deref().unwrap().ends_with("shrinks"));
        let ghost = |rt: &Runtime<App>| rt.elements().iter().find(|e| e.key.as_deref() == Some(GHOST_KEY)).unwrap().rect;
        assert_eq!(ghost(&rt)[2], 20.0);

        let track = rt.elements().iter().find(|e| e.key.as_deref() == Some(TIME_KEY)).unwrap().rect;
        let (x, y) = (track[0] + track[2] / 2.0, track[1] + track[3] / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        run(&mut rt, 1);
        rt.pointer_up(x, y);
        run(&mut rt, 2);
        near(ghost(&rt)[2] / 20.0, 0.75);

        rt.set_wall_time(std::time::UNIX_EPOCH + Duration::from_secs(1_000));
        rt.click(PLAY_KEY);
        // The time of the computer goes on with the frames: about 100 of the 200 ms that are left.
        run(&mut rt, 7);
        let playing = ghost(&rt)[2];
        assert!(playing < 14.9 && playing > 10.5, "{playing}");
        rt.advance_wall_time(Duration::from_secs(1));
        run(&mut rt, 2);
        near(ghost(&rt)[2] / 20.0, 0.5);
        assert!(!rt.state.inspector.bridge.animations(|animations| animations.playing.is_some()));

        let json = recording.to_json();
        assert_eq!((json["animations"][index]["property"].as_str(), json["animations"][index]["samples"][0][1].as_f64()), (Some("Scale"), Some(1.0)));
    }
}
