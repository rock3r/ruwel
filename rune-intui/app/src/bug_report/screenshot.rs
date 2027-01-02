//! A screenshot of the app's own window in the report, with marks on it. The original stays in memory until the user adds or cancels.
use std::sync::Arc;

use rune::{CaptureError, Color, Cursor, Drag, El, FramePixels, LineCap, LiveRegion, Phase, Pixels, Shape, Tx, canvas_with, col, el, row, task::{Reply, spawn_reply}};
use ruwel::{ButtonKind, HasIx, HasScrolls, button::button_tx, interaction, popup, segmented_control, theme::{AppTexts, ScreenshotTexts, SharedAppTexts}};
use ruwel_app_core::markup::{Area, BLOCK, LINE, Mark, Markup, Picture, head};

use super::{BugReport, Data, Get, GetMut, Problem, SPACE, Step, Ui, with};

pub(super) const SCREENSHOT: &str = "bug_report.screenshot";
pub(super) const TOOLS: &str = "bug_report.tools";
const CANVAS: &str = "bug_report.canvas";
const UNDO: &str = "bug_report.undo";
pub(super) const ADD: &str = "bug_report.add";

/// The thickness of a line, in points of the window in the picture.
const LINE_WIDTH: f32 = 3.0;
/// A shorter drag is a click.
const LEAST: f32 = 3.0;

/// The keys of the tools.
const TOOL: [&str; 4] = ["bug_report.tool.box", "bug_report.tool.arrow", "bug_report.tool.crop", "bug_report.tool.hide"];

/// The label of each tool, and what to do with it.
fn tools(texts: &ScreenshotTexts) -> [(&str, &str); 4] {
    [(&texts.box_tool, &texts.box_hint), (&texts.arrow_tool, &texts.arrow_hint), (&texts.crop_tool, &texts.crop_hint), (&texts.hide_tool, &texts.hide_hint)]
}

/// The step in which the user draws on the screenshot.
pub(super) struct Shot {
    markup: Markup,
    /// The picture with its marks. The report gets exactly this.
    picture: Arc<Picture>,
    pixels: Pixels,
    /// The pixels of a point.
    scale: f32,
    tool: usize,
    /// The start and the end of the shape that the user draws now, in pixels of the original.
    drag: Option<[[f32; 2]; 2]>,
    adding: Option<Reply<Option<Vec<u8>>>>,
}

impl Shot {
    fn new(frame: &FramePixels) -> Option<Self> {
        let picture = Picture::new(frame.width, frame.height, frame.rgba.to_vec())?;
        let scale = if frame.scale > 0.0 { frame.scale } else { 1.0 };
        let mut shot = Self { markup: Markup::new(picture.clone(), LINE_WIDTH * scale), picture: Arc::new(picture), pixels: Pixels::new(), scale, tool: 0, drag: None, adding: None };
        shot.draw();
        Some(shot)
    }

    /// Nothing works on it, so the user can.
    pub(super) fn free(&self) -> bool { self.adding.is_none() }

    fn draw(&mut self) {
        let picture = self.markup.picture();
        self.pixels = Pixels::from_rgba(picture.width(), picture.height(), picture.rgba().to_vec());
        self.picture = Arc::new(picture);
    }

    fn mark(&self, [from, to]: [[f32; 2]; 2]) -> Mark {
        match self.tool { 0 => Mark::Box(Area::between(from, to)), 1 => Mark::Arrow(from, to), 2 => Mark::Crop(Area::between(from, to)), _ => Mark::Hide(Area::between(from, to)) }
    }

    /// The place in the original of a place in the view of it, which can be outside.
    fn place(&self, x: f32, y: f32, w: f32, h: f32) -> [f32; 2] {
        let seen = self.markup.seen();
        [seen.left as f32 + (x / w).clamp(0.0, 1.0) * seen.width() as f32, seen.top as f32 + (y / h).clamp(0.0, 1.0) * seen.height() as f32]
    }

    fn drag(&mut self, d: &Drag) -> Option<Mark> {
        if self.adding.is_some() || d.w <= 0.0 || d.h <= 0.0 { return None }
        let ends = [self.place(d.start_x, d.start_y, d.w, d.h), self.place(d.x, d.y, d.w, d.h)];
        let long = (d.x - d.start_x).hypot(d.y - d.start_y) >= LEAST;
        if d.phase != Phase::Up { self.drag = long.then_some(ends); return None }
        self.drag = None;
        if d.cancelled() || !long || !self.markup.add(self.mark(ends)) { return None }
        self.draw();
        Some(self.mark(ends))
    }
}

/// For a screen reader.
fn drawn(texts: &ScreenshotTexts, mark: Mark) -> &str {
    match mark { Mark::Box(_) => &texts.box_drawn, Mark::Arrow(..) => &texts.arrow_drawn, Mark::Crop(_) => &texts.crop_drawn, Mark::Hide(_) => &texts.block_drawn }
}
fn removed(texts: &ScreenshotTexts, mark: Mark) -> &str {
    match mark { Mark::Box(_) => &texts.box_removed, Mark::Arrow(..) => &texts.arrow_removed, Mark::Crop(_) => &texts.crop_removed, Mark::Hide(_) => &texts.block_removed }
}

impl BugReport {
    /// Only the last capture counts, and only while the dialog waits for it.
    pub(super) fn captured(&mut self, id: u64, result: Result<FramePixels, CaptureError>, tx: &mut Tx, app: &AppTexts) {
        if self.capturing != Some(id) { return }
        self.capturing = None;
        if self.asking || !matches!(self.step, Step::Write) { return }
        let shot = result.map_err(|error| Some(error.to_string())).and_then(|frame| Shot::new(&frame).ok_or(None));
        match shot {
            Ok(shot) => {
                self.problem.clear();
                self.step = Step::Mark(shot);
                tx.announce(app.screenshot.taken.clone(), LiveRegion::Polite);
                tx.focus_when_shown(TOOLS, tx.by_keys());
            }
            Err(error) => {
                self.fail(Problem::NotTaken(error), tx, app);
                tx.focus_when_shown(SCREENSHOT, tx.by_keys());
            }
        }
    }

    fn shot(&mut self) -> Option<&mut Shot> { match &mut self.step { Step::Mark(shot) => Some(shot), _ => None } }

    /// Goes back to the first step. The original is gone then.
    pub(super) fn drop_shot(&mut self, tx: &mut Tx) {
        (self.step, self.problem) = (Step::Write, Vec::new());
        tx.focus_when_shown(SCREENSHOT, tx.by_keys());
    }

    pub(super) fn undo(&mut self, tx: &mut Tx, app: &AppTexts) {
        let Some(shot) = self.shot().filter(|shot| shot.free()) else { return };
        // The shape that the user draws now is not in the picture yet.
        if shot.drag.is_some() { return }
        let Some(mark) = shot.markup.undo() else { return };
        shot.draw();
        tx.announce(removed(&app.screenshot, mark).to_owned(), LiveRegion::Polite);
        // The button can't be used any more.
        if shot.markup.is_empty() && tx.focus_within(UNDO) { tx.focus_when_shown(TOOLS, tx.by_keys()) }
    }

    pub(super) fn add_shot(&mut self, tx: &mut Tx, app: &AppTexts) {
        let wake = self.setup.wake.clone();
        let Some(shot) = self.shot().filter(|shot| shot.free()) else { return };
        (shot.drag, self.problem) = (None, Vec::new());
        let Some(shot) = self.shot() else { return };
        let picture = shot.picture.clone();
        match spawn_reply("make the screenshot", Some(wake), move || picture.png()) {
            Ok(reply) => shot.adding = Some(reply),
            Err(error) => self.fail(Problem::NotAdded(error.to_string()), tx, app),
        }
    }

    /// Takes the PNG when it is ready.
    pub(super) fn poll_shot(&mut self, tx: &mut Tx, app: &AppTexts) -> bool {
        let Some(done) = self.shot().and_then(|shot| shot.adding.as_mut()).and_then(Reply::take) else { return false };
        if let Some(shot) = self.shot() { shot.adding = None }
        let before = self.attachments.len();
        let added = match done {
            Ok(Some(png)) => self.attach(self.shot_name(), png.len() as u64, Data::Png(png.into())).map_err(|error| Problem::CanCrop(Box::new(error))),
            Ok(None) => Err(Problem::NoPng),
            Err(error) => Err(Problem::NotAdded(error.to_string())),
        };
        match added {
            Ok(()) => { self.drop_shot(tx); self.attached(before, Vec::new(), tx, app) }
            Err(error) => { self.fail(error, tx, app); tx.focus_when_shown(TOOLS, tx.by_keys()) }
        }
        true
    }

    /// Each one has a name of its own, for the list and for a screen reader.
    fn shot_name(&self) -> String {
        let name = |n: usize| if n == 1 { "screenshot.png".to_owned() } else { format!("screenshot {n}.png") };
        (1..).map(name).find(|name| self.attachments.iter().all(|attachment| attachment.name != *name)).unwrap_or_default()
    }
}

/// Asks for a picture of the window. The dialog is a window of its own, so it is not in there. But where Rune draws without a GPU, it
/// is. So the dialog is transparent in that frame. It keeps its focus and its input.
fn capture<S: HasIx + 'static>(s: &mut S, tx: &mut Tx, app: SharedAppTexts, get_mut: impl GetMut<S>) {
    // A screen reader presses the button without the focus. If the description still has it, it takes it again after this step.
    tx.focus(SCREENSHOT, tx.by_keys());
    let report = get_mut(s);
    let id = report.new_id();
    report.capturing = Some(id);
    tx.instant();
    popup::in_window(s, move |_, tx| tx.capture_frame(move |s: &mut S, result, tx| with(s, get_mut, |report| report.captured(id, result, tx, &app))), tx);
}

impl<S: HasIx + HasScrolls + 'static, G: Get<S>, M: GetMut<S>> Ui<'_, S, G, M> {
    pub(super) fn screenshot_button(&self) -> El {
        let (get_mut, app) = (self.get_mut, self.app.clone());
        button_tx(self.s, self.t, SCREENSHOT, self.app.screenshot.open.to_string(), ButtonKind::Outlined, true, move |s: &mut S, tx: &mut Tx| {
            capture(s, tx, app.clone(), get_mut)
        })
    }

    pub(super) fn mark(&self, shot: &Shot, window: f32, width: f32) -> El {
        let &Ui { s, t, scale, get_mut, report, .. } = self;
        let (texts, undoes, draws) = (&self.app.screenshot, self.app.clone(), self.app.clone());
        let labels = tools(texts);
        let tools: Vec<_> = TOOL.into_iter().zip(labels).map(|(key, (label, _))| (key, label)).collect();
        let free = shot.free();
        let choice = segmented_control(s, t, TOOLS, &tools, shot.tool, free, move |s: &mut S, tool| with(s, get_mut, |report| if let Some(shot) = report.shot() { shot.tool = tool }));
        let undo = button_tx(s, t, UNDO, texts.undo.to_string(), ButtonKind::Outlined, free && !shot.markup.is_empty(), move |s: &mut S, tx: &mut Tx| with(s, get_mut, |report| report.undo(tx, &undoes)));
        // In a low window, a message takes the room of the picture.
        let most = [width - 2.0, (window - if report.problem.is_empty() { 210.0 } else { 290.0 }).clamp(80.0, 480.0)];
        let size = [shot.picture.width() as f32 / shot.scale, shot.picture.height() as f32 / shot.scale];
        let fit = (most[0] / size[0]).min(most[1] / size[1]).min(1.0);
        let size = size.map(|side| (side * fit * scale).round().max(1.0) / scale);
        let picture = el().key(CANVAS).role("image").label(texts.picture.to_string()).size(size[0], size[1]).clip_x().clip_y().pixels(&shot.pixels).cursor(Cursor::Crosshair)
            .preserve_focus_on_press(true)
            .on_drag(move |s: &mut S, d, tx| {
                interaction::note_press(s, d.phase);
                tx.instant();
                with(s, get_mut, |report| if let Some(mark) = report.shot().and_then(|shot| shot.drag(d)) { tx.announce(drawn(&draws.screenshot, mark).to_owned(), LiveRegion::Polite) });
            })
            .children(shot.drag.map(|drag| self.shape(shot, drag, size)));
        col().key("bug_report.mark").w_full().gap(12.0).children(self.problem(1))
            .child(row().w_full().gap(SPACE).center_y().child(choice).child(undo))
            .child(row().w_full().justify_center().child(el().border(1.0, t.global_colors.borders.normal).padding(1.0).child(picture)))
            .child(self.info(labels[shot.tool].1).key("bug_report.hint"))
    }

    /// The shape under the pointer. When the user lets go, `Markup` draws it in the picture.
    fn shape(&self, shot: &Shot, drag: [[f32; 2]; 2], size: [f32; 2]) -> El {
        let seen = shot.markup.seen();
        let zoom = size[0] / seen.width() as f32;
        let [from, to] = drag.map(|[x, y]| [(x - seen.left as f32) * zoom, (y - seen.top as f32) * zoom]);
        let line = shot.markup.line() * zoom;
        let color = |[r, g, b]: [u8; 3]| Color::srgb_u8(r, g, b);
        let rect = [from[0].min(to[0]), from[1].min(to[1]), (from[0] - to[0]).abs(), (from[1] - to[1]).abs()];
        let area = el().absolute(rect[0], rect[1]).size(rect[2], rect[3]).a11y_hidden();
        match shot.tool {
            0 => area.border(line, color(LINE)),
            1 => canvas_with(move |_, _| match head(from, to, line) {
                Some([left, right, base]) => Shape::new().line(from, base, line, LineCap::Round, color(LINE)).fill(vec![to, left, right], color(LINE)),
                None => Shape::new(),
            }).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden(),
            2 => area.border(1.0, self.t.global_colors.outlines.focused).outline(1.0, 0.0, self.t.global_colors.outlines.focused),
            _ => area.fill(color(BLOCK)),
        }
    }
}

#[cfg(test)]
#[path = "screenshot_tests.rs"]
mod tests;
