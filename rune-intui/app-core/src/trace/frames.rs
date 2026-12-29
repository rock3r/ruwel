//! The parts of each frame, from Rune's own hooks.
use super::{Event, What, push, recording};
use rune::{App, FrameGate, FrameStage, FrameStageEvent, StageBoundary};
use std::sync::OnceLock;

static GATE: OnceLock<FrameGate> = OnceLock::new();

pub(super) fn set(on: bool) { gate().set_enabled(on); }

/// Records the parts of each frame of the app's window: input, view, layout, paint and so on. While nothing records, Rune doesn't
/// call it. It takes the place of the app's own `App::on_frame_stage`, because Rune keeps only one.
///
/// Another window needs `WindowSpec::on_frame_stage_when(trace::gate(), trace::frame_stage)`.
pub fn frames<S: 'static>(app: App<S>) -> App<S> { app.on_frame_stage_when(gate(), frame_stage) }

/// It is on while something records.
pub fn gate() -> FrameGate { GATE.get_or_init(|| FrameGate::new(false)).clone() }

/// Records one start or end of a part of a frame.
pub fn frame_stage(event: &FrameStageEvent) {
    let recording = recording();
    if recording == 0 { return }
    let begins = event.boundary() == StageBoundary::Begin;
    // The outermost part of a frame says which frame it is.
    let detail = (begins && event.stage() == FrameStage::Redraw).then(|| {
        let window = event.window().unwrap_or("main");
        event.seq().map_or_else(|| window.into(), |seq| format!("{window}, frame {seq}").into())
    });
    push(recording, Event { at: event.at(), what: if begins { What::Begin } else { What::End }, name: name(event.stage()), detail });
}

fn name(stage: FrameStage) -> &'static str {
    match stage {
        FrameStage::Redraw => "Frame",
        FrameStage::DisplayLink => "Display link",
        FrameStage::Acquire => "Acquire",
        FrameStage::Runtime => "Runtime",
        FrameStage::View => "View",
        FrameStage::Commit => "Commit",
        FrameStage::Layout => "Layout",
        FrameStage::Text => "Text",
        FrameStage::GlyphAtlas => "Glyph atlas",
        FrameStage::Paint => "Paint",
        FrameStage::Apply => "Apply",
        FrameStage::Upload => "Upload",
        FrameStage::Encode => "Encode",
        FrameStage::Submit => "Submit",
        FrameStage::Present => "Present",
        FrameStage::TextWarm => "Prepare text",
        FrameStage::SystemFontFallback => "System fonts",
        FrameStage::Input => "Input",
        FrameStage::Motion => "Motion",
        FrameStage::A11y => "Accessibility",
        FrameStage::Poll => "Poll",
        FrameStage::Damage => "Damage",
        FrameStage::Occlude => "Occlude",
        FrameStage::Layers => "Layers",
        _ => "Other",
    }
}
