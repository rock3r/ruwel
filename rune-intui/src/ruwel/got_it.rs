//! The Got It tooltip's balloon: Jewel's `GotItTooltip` (J `gotit/GotItTooltip.kt` and
//! `GotItTooltipBalloonInternals.kt`, jewel-ui 0.42.0-263.7307.200), the outline with its arrow, its
//! shadow and border, and where it goes.
//!
//! - **Placement.** Jewel's `GotItTooltipBalloonPopupPositionProvider` ([`GotItBalloonProvider`]):
//!   the arrow points at `anchor`'s point of the anchor and sits 24 pt from the balloon's leading
//!   edge, or its top edge for `Start` and `End`, so the balloon goes 24 pt before that point, past
//!   its side by its own size (J `calculateBalloonPosition`, BI:32-53). `offset` pushes it further
//!   away. Nothing flips it: Compose keeps the popup inside the window (`clipPosition`), and the
//!   arrow stays 24 pt in, so near an edge it no longer points at the anchor, as in Jewel.
//! - **Outline.** A rounded rectangle with the theme's 8 pt corners, set in by the arrow's 8 pt on its
//!   side, and a triangle 16 pt wide and 8 pt tall on that side, centred 24 pt in, kept clear of the
//!   corners (J `createBalloonOutline`, BI:66-142). The rectangle is an element with Rune's rounded
//!   corners; the arrow is a filled triangle over it.
//! - **Shadow and border.** `popupShadowAndBorder` with a 1 pt shadow in the balloon's own colour and
//!   a 1 pt border in `balloon_border_color`, which Int UI makes the background's in both themes. Rune
//!   draws an element's shadow around its rounded rectangle only, so the arrow has none: the
//!   `got_it_balloon` fixture measures what that leaves.
//! - **Behaviour.** The popup isn't focusable, and neither a press outside it nor Escape closes it
//!   (J GT:279-281): the app hides it. [`got_it_tooltip`] puts the pieces together as Jewel's
//!   `GotItTooltip` does: Escape on the anchor dismisses it ([`got_it_anchor`]), `on_show` runs each
//!   time it appears, and a timeout hides its buttons and dismisses it ([`GotItState`]).
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version the oracle runs.
use super::button::styled_button;
use super::link::{external_link_with_style, link_with_style};
use super::popup::{PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties, popup_layer};
use super::theme::{GotItTooltipStyle, LinkStyle};
use super::wrapping::{wrapping, wrapping_text};
use super::{HasIx, Icons, Theme};
use rune::{Cx, El, Key, KeyEvent, Shape, col, el, row, text};
use std::rc::Rc;

/// Jewel's `GotItBalloonPosition`: the side of the anchor the balloon goes on. Its arrow is on the
/// opposite side of the balloon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GotItBalloonPosition {
    /// Below the anchor, the arrow on the balloon's top: Jewel's default.
    #[default]
    Below,
    /// Above the anchor, the arrow on the balloon's bottom.
    Above,
    /// Before the anchor (left in a left-to-right layout), the arrow on the balloon's right.
    Start,
    /// After the anchor, the arrow on the balloon's left.
    End,
}

/// The arrow: 16 pt wide, 8 pt tall, centred 24 pt from the balloon's leading or top edge (J GT:895-897).
const ARROW_WIDTH: f32 = 16.0;
const ARROW_HEIGHT: f32 = 8.0;
const ARROW_OFFSET: f32 = 24.0;

/// `(v + 0.5).floor()`: Compose's `roundToInt` for the positive values here.
fn round_px(v: f32) -> i32 { (v + 0.5).floor() as i32 }

/// Jewel's `GotItTooltipBalloonPopupPositionProvider`, as `rememberGotItTooltipBalloonPopupPositionProvider`
/// builds it with its default 24 dp arrow offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GotItBalloonProvider {
    /// The side of the anchor the balloon goes on.
    pub position: GotItBalloonPosition,
    /// The point of the anchor the arrow points at, as Compose's `BiasAlignment` biases: -1 at the
    /// start or top, 1 at the end or bottom.
    pub anchor: (f32, f32),
    /// Jewel's `offset` (`padding`): the extra gap between the arrow's tip and the anchor's point.
    pub offset: f32,
    /// The display scale: device pixels per point (Compose's density).
    pub scale: f32,
}

impl GotItBalloonProvider {
    /// The balloon's top-left corner in device pixels, for the anchor `[x, y, w, h]` and the
    /// balloon's size in device pixels (J BI:32-53 and GT:963-984).
    pub fn position_px(&self, anchor: [i32; 4], rtl: bool, size: (i32, i32)) -> (i32, i32) {
        // `Alignment.align(IntSize.Zero, anchorSize, layoutDirection)`, a `BiasAlignment`.
        let h_bias = if rtl { -self.anchor.0 } else { self.anchor.0 };
        let ax = anchor[0] + round_px(anchor[2] as f32 / 2.0 * (1.0 + h_bias));
        let ay = anchor[1] + round_px(anchor[3] as f32 / 2.0 * (1.0 + self.anchor.1));
        let arrow = round_px(ARROW_OFFSET * self.scale);
        let pad = round_px(self.offset * self.scale);
        match self.position {
            GotItBalloonPosition::Below => (ax - arrow, ay + pad),
            GotItBalloonPosition::Above => (ax - arrow, ay - size.1 - pad),
            GotItBalloonPosition::Start => (ax - size.0 - pad, ay - arrow),
            GotItBalloonPosition::End => (ax + pad, ay - arrow),
        }
    }
}

impl PopupPositionProvider for GotItBalloonProvider {
    fn calculate_position(&self, anchor: [f32; 4], _window: (f32, f32), rtl: bool, content: (f32, f32)) -> (f32, f32) {
        let px = |v: f32| round_px(v * self.scale);
        let (x, y) = self.position_px([px(anchor[0]), px(anchor[1]), px(anchor[2]), px(anchor[3])], rtl, (px(content.0), px(content.1)));
        (x as f32 / self.scale, y as f32 / self.scale)
    }
}

/// What Jewel's `GotItTooltip` passes its `Popup`: not focusable, and neither Escape nor a press
/// outside dismisses it (J GT:279-281). Compose keeps it inside the window.
pub const GOT_IT_POPUP: PopupProperties = PopupProperties {
    focusable: false, dismiss_on_back_press: false, dismiss_on_click_outside: false, clipping_enabled: true,
    consume_pointer_input_outside: false,
};

/// The arrow's centre along its side of a balloon `len` long: 24 pt in, kept clear of the corners
/// (J BI:95-99 and 117-121). In a right-to-left layout an arrow on the top or bottom is 24 pt from
/// the right.
fn arrow_centre(len: f32, corner: f32, from_end: bool) -> f32 {
    let wanted = if from_end { len - ARROW_OFFSET } else { ARROW_OFFSET };
    let (lo, hi) = (corner + ARROW_WIDTH / 2.0, len - corner - ARROW_WIDTH / 2.0);
    if hi < lo { lo } else { wanted.clamp(lo, hi) }
}

/// The open balloon keyed `key`, anchored to the element keyed `anchor`, on `position`'s side of it,
/// its arrow at `alignment`'s point (biases, as [`GotItBalloonProvider::anchor`]), `offset` further
/// away; `content` is what it holds. `container_key` keys the balloon itself, arrow included, as a
/// test tag in the `modifier` Jewel's `GotItTooltip` takes marks it. Attach it at the window root
/// while it is open.
#[allow(clippy::too_many_arguments)]
pub fn got_it_balloon<S: HasIx>(cx: &Cx<S>, style: &GotItTooltipStyle, key: &'static str, anchor: &'static str,
                                container_key: Option<&'static str>, position: GotItBalloonPosition, alignment: (f32, f32),
                                offset: f32, content: impl FnOnce() -> El) -> El {
    let scale = cx.env().scale;
    let provider = GotItBalloonProvider { position, anchor: alignment, offset, scale };
    let (c, m) = (&style.colors, &style.metrics);
    let corner = m.corner_radius;
    let size = cx.layout(key).map(|r| (r[2], r[3]));
    // `popupShadowAndBorder` with a 1 pt shadow, as the tooltip's: offset half of it down, and blurred
    // with Compose's sigma of 0.57735 × radius + 0.5 device pixels, which Rune's blur doubles.
    let shadow = 1.0;
    let blur = (0.57735 * shadow * scale + 0.5) / scale * 2.0;
    let pad = &m.content_padding;
    // The content is built in the popup's scope, as `popup_layer` builds what it is given: a press on
    // one of its controls then takes the focus in the popup (`Ix::focused_in`).
    let content = super::interaction::in_popup_scope(key, content);
    let body = col().fill(c.background).radius(corner).border(1.0, c.balloon_border_color).shadow(shadow / 2.0, blur, c.background)
        .pl(pad.start).pt(pad.top).pr(pad.end).pb(pad.bottom).child(content);
    // The panel leaves the arrow's height on its side, as Jewel's container pads it.
    let mut panel = match position {
        GotItBalloonPosition::Below => col().pt(ARROW_HEIGHT),
        GotItBalloonPosition::Above => col().pb(ARROW_HEIGHT),
        GotItBalloonPosition::Start => col().pr(ARROW_HEIGHT),
        GotItBalloonPosition::End => col().pl(ARROW_HEIGHT),
    }.child(body);
    // The arrow, once the balloon is measured: a triangle whose base reaches 1 pt into the body, so
    // no seam shows where the two meet, as the union of Jewel's outline has none.
    if let Some((w, h)) = size {
        // Ruwel lays out left to right only, as `popup_layer` places every popup.
        let rtl = false;
        let (half, tip) = (ARROW_WIDTH / 2.0, ARROW_HEIGHT + 1.0);
        let fill = c.background;
        let arrow = match position {
            GotItBalloonPosition::Below | GotItBalloonPosition::Above => {
                let x = arrow_centre(w, corner, rtl) - half;
                let points = if position == GotItBalloonPosition::Below {
                    vec![[0.0, tip], [half, 0.0], [ARROW_WIDTH, tip]]
                } else {
                    vec![[0.0, 0.0], [half, tip], [ARROW_WIDTH, 0.0]]
                };
                let top = if position == GotItBalloonPosition::Below { 0.0 } else { h - tip };
                el().pin(Some(x), Some(top), None, None).size(ARROW_WIDTH, tip).shape(Shape::new().fill(points, fill))
            }
            GotItBalloonPosition::Start | GotItBalloonPosition::End => {
                let y = arrow_centre(h, corner, false) - half;
                let points = if position == GotItBalloonPosition::End {
                    vec![[tip, 0.0], [0.0, half], [tip, ARROW_WIDTH]]
                } else {
                    vec![[0.0, 0.0], [tip, half], [0.0, ARROW_WIDTH]]
                };
                let left = if position == GotItBalloonPosition::End { 0.0 } else { w - tip };
                el().pin(Some(left), Some(y), None, None).size(tip, ARROW_WIDTH).shape(Shape::new().fill(points, fill))
            }
        };
        panel = panel.child(arrow.a11y_hidden());
    }
    if let Some(k) = container_key { panel = panel.key(k) }
    let handlers = PopupHandlers::dismiss(|_: &mut S, _| {});
    popup_layer(cx, key, GOT_IT_POPUP, handlers, PopupPlacement::Provider { anchor, provider: Rc::new(provider) }, move || panel)
}

/// Jewel's `GotItIconOrStep`: what goes before the header and the body.
#[derive(Clone)]
pub enum GotItIconOrStep {
    /// Whatever the app builds, as Jewel's `Icon(content)`.
    Icon(Rc<dyn Fn() -> El>),
    /// A step number from 1 to 99, shown with two digits ("01") in the editor font.
    Step(u8),
}

/// Jewel's `GotItButton`: its label and what it does. The tooltip calls `on_dismiss` after it.
pub struct GotItButton<S> { pub key: &'static str, pub label: &'static str, pub action: fn(&mut S) }
impl<S> Clone for GotItButton<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for GotItButton<S> {}

/// Jewel's `GotItLink`: a link below the body, which runs its action and leaves the tooltip open.
/// `Browser` has the external link icon after its text; its action opens the address.
pub enum GotItLink<S> {
    Regular { key: &'static str, label: &'static str, action: fn(&mut S) },
    Browser { key: &'static str, label: &'static str, action: fn(&mut S) },
}
impl<S> Clone for GotItLink<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for GotItLink<S> {}

/// One part of a Got It tooltip's body (Jewel's `GotItBodySegment`).
pub enum GotItSegment<S> {
    /// Text as it is.
    Plain(&'static str),
    /// Text in bold.
    Bold(&'static str),
    /// Text that runs `action` when clicked, or pressed with Enter or Space while focused, in the
    /// tooltip's link colour, underlined while hovered or focused (Jewel's `InlineLink`).
    Link { key: &'static str, text: &'static str, action: fn(&mut S) },
}
impl<S> Clone for GotItSegment<S> {
    fn clone(&self) -> Self {
        match *self {
            GotItSegment::Plain(t) => GotItSegment::Plain(t),
            GotItSegment::Bold(t) => GotItSegment::Bold(t),
            GotItSegment::Link { key, text, action } => GotItSegment::Link { key, text, action },
        }
    }
}

/// A Got It tooltip's body: plain text, or Jewel's `GotItBody` built with `buildGotItBody`, a run of
/// plain, bold and link segments. A `&'static str` is a body of plain text.
#[derive(Clone)]
pub struct GotItBody<S> { pub segments: Vec<GotItSegment<S>> }

impl<S> Default for GotItBody<S> { fn default() -> Self { GotItBody { segments: Vec::new() } } }

impl<S> GotItBody<S> {
    /// Jewel's `GotItBodyBuilder.append`.
    pub fn append(mut self, text: &'static str) -> Self { self.segments.push(GotItSegment::Plain(text)); self }
    /// Jewel's `GotItBodyBuilder.bold`.
    pub fn bold(mut self, text: &'static str) -> Self { self.segments.push(GotItSegment::Bold(text)); self }
    /// Jewel's `GotItBodyBuilder.link`: `key` names the link in the tree and to its action.
    pub fn link(mut self, key: &'static str, text: &'static str, action: fn(&mut S)) -> Self {
        self.segments.push(GotItSegment::Link { key, text, action });
        self
    }
    /// The body's text, all segments in a row.
    pub fn text(&self) -> String {
        self.segments.iter().map(|g| match g { GotItSegment::Plain(t) | GotItSegment::Bold(t) => *t, GotItSegment::Link { text, .. } => *text }).collect()
    }
    /// The text's spans: bold and the links' colour.
    fn spans(&self, link: rune::Color) -> Vec<rune::text::Span> {
        let mut at = 0;
        let mut spans = Vec::new();
        for g in &self.segments {
            let (len, span) = match g {
                GotItSegment::Plain(t) => (t.len(), None),
                GotItSegment::Bold(t) => (t.len(), Some(rune::text::Span::new(at, at + t.len()).bold())),
                GotItSegment::Link { text, .. } => (text.len(), Some(rune::text::Span::new(at, at + text.len()).color(link))),
            };
            spans.extend(span);
            at += len;
        }
        spans
    }
    /// The links: their bytes in the text, their keys and their actions.
    fn links(&self) -> Vec<BodyLink<S>> {
        let mut at = 0;
        let mut out = Vec::new();
        for g in &self.segments {
            match g {
                GotItSegment::Plain(t) | GotItSegment::Bold(t) => at += t.len(),
                GotItSegment::Link { key, text, action } => { out.push((at..at + text.len(), *key, *action)); at += text.len() }
            }
        }
        out
    }
}

/// A link in a body: its bytes in the text, its key and its action.
type BodyLink<S> = (std::ops::Range<usize>, &'static str, fn(&mut S));
/// A link's key and its action.
type LinkAction<S> = (&'static str, fn(&mut S));

impl<S> From<&'static str> for GotItBody<S> {
    fn from(text: &'static str) -> Self { GotItBody::default().append(text) }
}

/// What a Got It tooltip holds, as Jewel's `GotItTooltip` takes it: the body and its optional
/// header, icon or step, link, primary button and secondary action, and a maximum width. Each text
/// carries a key, so the tree can name it.
pub struct GotItContent<S> {
    pub body_key: &'static str,
    pub body: GotItBody<S>,
    pub header: Option<(&'static str, &'static str)>,
    pub icon_or_step: Option<(&'static str, GotItIconOrStep)>,
    pub link: Option<GotItLink<S>>,
    /// Jewel shows the buttons only with a primary one.
    pub primary: Option<GotItButton<S>>,
    pub secondary: Option<GotItButton<S>>,
    /// Jewel's `maxWidth`: a fixed width for the text, which turns off the widening.
    pub max_width: Option<f32>,
    /// Jewel's `timeout`, in seconds: a tooltip with one shows no buttons, and is dismissed once it
    /// has shown that long ([`GotItState::poll`]). None is Jewel's `Duration.INFINITE`.
    pub timeout: Option<f64>,
}

/// Gives the focus back to the control that had it before a press in a tooltip took it, as Jewel's
/// goes back to the button that opened the tooltip when the tooltip goes. `Ix` keeps that control
/// in `focused_behind` while a tooltip's control has the focus (`Ix::focused_in`), with its focus
/// look. Rune reports a press's focus change in its own steps, and a click that dismisses the
/// tooltip can run between them: after a tooltip's control lost the focus in this commit
/// (`Ix::focus_left`) and before the next one takes it, or before the control behind lost it,
/// which is still `Ix::focused`.
fn give_focus_back<S: HasIx>(s: &mut S, tx: &mut rune::Tx) {
    let ix = s.ix_mut();
    if ix.popup.is_some() { return }
    let left_tooltip = ix.focus_left.is_some_and(|l| l.popup.is_some() && l.at == rune::commit_generation());
    let in_tooltip = ix.focused_in.take().is_some() || left_tooltip;
    let back = if in_tooltip { ix.focused_behind.take() } else { ix.focused };
    if let Some(k) = back { tx.focus(k, false) }
}

/// The text's width without `max_width`: 280 pt, widened to 328 pt once the body takes five lines or
/// more at 280 (J GT:653-670 and 702-704).
const DEFAULT_WIDTH: f32 = 280.0;
const EXTENDED_WIDTH: f32 = 328.0;

/// How many lines `body` takes in the default text style at `width` pt, as Rune wraps it: measured
/// with a line of 100 pt, so the height is 100 pt a line whatever the style's line height is.
fn body_lines<S>(t: &Theme, body: &GotItBody<S>, width: f32) -> usize {
    let style = rune::TextStyle { line_height: 100.0, ..t.default_text_style.to_rune() };
    let spans = body.spans(t.got_it_tooltip.colors.link);
    let (_, h) = rune::text::measure(&body.text(), &spans, style, Some(width.max(1.0)));
    ((h / 100.0).round() as usize).max(1)
}

/// The body's text in `style` and `foreground`, with its bold spans and its links, which Jewel draws
/// in `link` and underlines while hovered or focused (J GT `buildBodyAnnotatedString`), wrapping
/// with Compose's line spacing.
fn body_text<S: HasIx>(body: &GotItBody<S>, style: &super::theme::TextStyle, scale: f32, foreground: rune::Color, link: rune::Color) -> El {
    use rune::text::{Link, LinkPaint};
    let mut el = rune::rich(body.text(), body.spans(link)).color(foreground);
    let links = body.links();
    if links.is_empty() { return wrapping(style, scale, el) }
    let underlined = LinkPaint::new().color(link).underline(link);
    for (range, key, _) in &links {
        el = el.link(Link::new(range.clone(), *key).hover(underlined).focused(underlined).pressed(LinkPaint::new().color(link)));
    }
    let actions: Vec<LinkAction<S>> = links.iter().map(|(_, k, a)| (*k, *a)).collect();
    el = el.on_link(move |s: &mut S, id: &str, tx| {
        tx.instant();
        if let Some((_, action)) = actions.iter().find(|(k, _)| *k == id) { action(s) }
    });
    wrapping(style, scale, el)
}

/// The link style of an action in the tooltip: the theme's, in `color` in every state but disabled,
/// as Jewel's `LinkContent` and `ButtonsContent` override it (J GT:776-835).
fn action_style(t: &Theme, color: rune::Color) -> LinkStyle {
    let mut st = t.link.clone();
    let c = &mut st.colors;
    (c.content, c.content_focused, c.content_pressed, c.content_hovered, c.content_visited) = (color, color, color, color, color);
    st
}

/// The content of a Got It tooltip, as Jewel's `GotItTooltipContent` lays it out (J GT:635-721): the
/// icon or step, `icon_padding` before a column of the bold header, `text_padding`, the body, the
/// link with `text_padding` above and below it, and the buttons; the column is at most 280 pt wide,
/// or 328 pt for a body of five lines or more, or `max_width`. A click on the primary button or the
/// secondary action runs its action and then `on_dismiss`. Build it inside [`got_it_balloon`].
#[allow(clippy::too_many_arguments)]
pub fn got_it_content<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, content: &GotItContent<S>,
                                on_dismiss: fn(&mut S)) -> El {
    let style = &t.got_it_tooltip;
    let (c, m) = (&style.colors, &style.metrics);
    // The width: a set one, or 280 pt, and 328 once the body takes five lines at 280, as Jewel's
    // `currentWidth` widens. The icon or step and its padding go before the body, so the body has the
    // row's width less them. Its lines are measured, not worked out from a layout: the same
    // body always gives the same width, whatever the last layout was, and a new body text is measured
    // anew, as Jewel's `remember(maxWidth, body, image)` starts again.
    let lead = content.icon_or_step.as_ref().and_then(|(k, _)| cx.layout(k)).map_or(0.0, |r| r[2] + m.icon_padding);
    let lines_at = |w: f32| body_lines(t, &content.body, w - lead);
    let width = content.max_width.unwrap_or_else(|| if lines_at(DEFAULT_WIDTH) >= 5 { EXTENDED_WIDTH } else { DEFAULT_WIDTH });
    // A text of more than one line is as wide as its maximum, as Compose lays out a paragraph that
    // wraps: the row's width less the icon or step and its padding before it.
    let text_width = (lines_at(width) > 1).then_some(width - lead);
    let label = |key: &'static str, text: String| col().key(key).label(text);
    let mut column = col().items_start();
    if let Some((key, header)) = content.header {
        let mut h = t.default_text_style.clone();
        h.font_weight = 700.0;
        column = column.child(label(key, header.into()).child(wrapping_text(&h, scale, header).color(c.header_foreground)))
            .child(el().h(m.text_padding));
    }
    let mut body_el = label(content.body_key, content.body.text()).child(body_text(&content.body, &t.default_text_style, scale, c.foreground, c.link));
    if let Some(w) = text_width { body_el = body_el.w(w) }
    column = column.child(body_el);
    if let Some(link) = content.link {
        let st = action_style(t, c.link);
        let l = match link {
            GotItLink::Regular { key, label, action } => link_with_style(s, t, &st, scale, key, label, true, move |s: &mut S, _: &mut rune::Tx| action(s)),
            GotItLink::Browser { key, label, action } =>
                external_link_with_style(s, t, &st, icons, scale, key, label, true, move |s: &mut S, _: &mut rune::Tx| action(s)),
        };
        column = column.child(el().h(m.text_padding)).child(row().child(l)).child(el().h(m.text_padding));
    }
    // Jewel shows no buttons when a timeout is set (J GT:299-300).
    if let Some(primary) = content.primary.filter(|_| content.timeout.is_none()) {
        let p = &m.button_padding;
        let run = move |s: &mut S, tx: &mut rune::Tx| { (primary.action)(s); on_dismiss(s); give_focus_back(s, tx) };
        let mut buttons = row().gap(16.0).center_y().pl(p.start).pt(p.top).pr(p.end).pb(p.bottom)
            .child(styled_button(s, t, primary.key, primary.label, &t.got_it_button, true, run));
        if let Some(secondary) = content.secondary {
            let st = action_style(t, c.secondary_action_foreground);
            let run = move |s: &mut S, tx: &mut rune::Tx| { (secondary.action)(s); on_dismiss(s); give_focus_back(s, tx) };
            buttons = buttons.child(link_with_style(s, t, &st, scale, secondary.key, secondary.label, true, run));
        }
        column = column.child(buttons);
    }
    let mut top = row().items_start();
    if let Some((key, icon_or_step)) = &content.icon_or_step {
        let lead = match icon_or_step {
            GotItIconOrStep::Icon(build) => col().key(*key).child(build()),
            GotItIconOrStep::Step(n) => {
                let digits = format!("{n:02}");
                label(key, digits.clone()).child(text(digits).font(t.editor_text_style.to_rune()).color(c.step_foreground))
            }
        };
        top = top.child(lead).child(el().w(m.icon_padding));
    }
    // The width limit is on the row, the icon or step included, as Jewel's `contentWidthModifier`.
    top.child(column.shrink()).max_w(width)
}

/// What a Got It tooltip's state saw on one poll ([`GotItState::poll`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GotItPoll {
    /// The tooltip has shown for its timeout: run its `on_dismiss`.
    pub timed_out: bool,
    /// When to poll again, on the clock in seconds, for `Tx::wake_at`.
    pub wake_at: Option<f64>,
}

/// A Got It tooltip's timeout, which dismisses it once it has shown that long (J GT:310-315). Keep
/// one per tooltip with a timeout in the app's state, and poll it from the app's poll, as a tooltip
/// area's `TooltipState`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GotItState {
    /// Since when, on the clock in seconds, the tooltip shows.
    shown_at: Option<f64>,
    /// The timeout has run out for this showing: Jewel's effect dismisses once.
    timed_out: bool,
}

impl GotItState {
    /// Steps the state to `clock` (seconds, `Tx::clock`) for a tooltip that is `visible` now, with
    /// `timeout` (seconds, or none). The timeout counts from the first poll that sees the tooltip
    /// visible; one that isn't visible starts again the next time it is.
    pub fn poll(&mut self, visible: bool, timeout: Option<f64>, clock: f64) -> GotItPoll {
        if !visible {
            *self = GotItState::default();
            return GotItPoll::default();
        }
        let at = *self.shown_at.get_or_insert(clock);
        let due = timeout.map(|t| at + t).filter(|_| !self.timed_out);
        let timed_out = due.is_some_and(|d| d <= clock + 1e-9);
        if timed_out { self.timed_out = true }
        GotItPoll { timed_out, wake_at: due.filter(|_| !timed_out) }
    }
}

/// The anchor of a Got It tooltip: `anchor`, which takes Escape while the tooltip is `visible`, as
/// Jewel's `GotItTooltip` does on the box around its content (J GT:259-269). Escape runs
/// `on_escape`, if any, and then `on_dismiss`, and goes no further. The box sees the key before the
/// anchor's controls do, as Jewel's `onPreviewKeyEvent` (`El::on_key_preview`,
/// rune-ruwel-input.patch, #336): with a combo box's list open in the anchor, Escape dismisses the
/// tooltip and leaves the list open.
pub fn got_it_anchor<S: HasIx>(anchor: El, visible: bool, on_escape: Option<fn(&mut S)>, on_dismiss: fn(&mut S)) -> El {
    // A box around the anchor, as Jewel's: the anchor's own key handlers, a button's activation
    // keys or a combo box's, stay its, and see every key the box's preview leaves.
    let anchor = row().child(anchor);
    if !visible { return anchor }
    anchor.on_key_preview(move |s: &mut S, k: &KeyEvent, tx| {
        if k.key != Key::Escape { return false }
        tx.instant();
        if let Some(f) = on_escape { f(s) }
        on_dismiss(s);
        true
    })
}

/// A Got It tooltip, as Jewel's `GotItTooltip` takes it: what it holds, where its balloon goes
/// against the anchor, and what Escape does besides dismissing it.
pub struct GotItTooltip<S> {
    /// The balloon's popup key.
    pub key: &'static str,
    /// The element the balloon points at.
    pub anchor_key: &'static str,
    /// Keys the balloon itself, as a test tag in the `modifier` Jewel's `GotItTooltip` takes.
    pub container_key: Option<&'static str>,
    pub content: GotItContent<S>,
    pub position: GotItBalloonPosition,
    /// The point of the anchor the arrow points at, as a `BiasAlignment`'s biases.
    pub alignment: (f32, f32),
    pub offset: f32,
    /// Jewel's `onEscapePress`: runs before `on_dismiss` when Escape is pressed.
    pub on_escape: Option<fn(&mut S)>,
    /// Jewel's `onShow`: runs once each time the tooltip appears (J GT:308).
    pub on_show: Option<fn(&mut S)>,
}

/// Jewel's `GotItTooltip`: the `anchor` it wraps, which dismisses the tooltip on Escape while it is
/// `visible` ([`got_it_anchor`]), and, while it is, the balloon with its content, to attach at the
/// window root after everything it covers. `on_dismiss` runs when a button is clicked or Escape is
/// pressed, and the timeout comes from the app's poll ([`GotItState::poll`]). `on_show` runs when
/// the balloon mounts, in the frame of the commit that mounts it, as Jewel's `LaunchedEffect(Unit)`
/// in the popup's content does once each time the tooltip appears (`El::on_mount`,
/// rune-ruwel-input.patch, #337). As in Jewel, the tooltip never hides itself: `on_dismiss` must make
/// `visible` false.
#[allow(clippy::too_many_arguments)]
pub fn got_it_tooltip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, visible: bool, tip: &GotItTooltip<S>,
                                on_dismiss: fn(&mut S), anchor: El) -> (El, Option<El>) {
    let anchor = got_it_anchor(anchor, visible, tip.on_escape, on_dismiss);
    if !visible { return (anchor, None) }
    let content = || got_it_content(s, cx, t, icons, scale, &tip.content, on_dismiss);
    let mut balloon = got_it_balloon(cx, &t.got_it_tooltip, tip.key, tip.anchor_key, tip.container_key, tip.position, tip.alignment, tip.offset, content);
    if let Some(f) = tip.on_show { balloon = balloon.on_mount(move |s: &mut S, _| f(s)) }
    (anchor, Some(balloon))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The balloon's corner for each side, at 2x, for a 72 by 28 button at (40, 24) and a balloon
    /// 165 by 47.5, as the headless oracle places Jewel's: below at (52, 52), 24 pt left of the
    /// button's bottom centre; above, 47.5 pt higher than the top centre; at the start and the end,
    /// 24 pt above the side's centre.
    #[test]
    fn the_balloon_goes_where_jewels_does() {
        let at = |position, anchor: (f32, f32), button: [f32; 4], size: (f32, f32)| {
            GotItBalloonProvider { position, anchor, offset: 0.0, scale: 2.0 }.calculate_position(button, (520.0, 360.0), false, size)
        };
        assert_eq!(at(GotItBalloonPosition::Below, (0.0, 1.0), [40.0, 24.0, 72.0, 28.0], (165.0, 47.5)), (52.0, 52.0));
        assert_eq!(at(GotItBalloonPosition::Above, (0.0, -1.0), [40.0, 300.0, 72.0, 28.0], (165.0, 47.5)), (52.0, 252.5));
        assert_eq!(at(GotItBalloonPosition::Start, (-1.0, 0.0), [360.0, 150.0, 72.0, 28.0], (173.0, 39.5)), (187.0, 140.0));
        assert_eq!(at(GotItBalloonPosition::End, (1.0, 0.0), [40.0, 150.0, 72.0, 28.0], (173.0, 39.5)), (112.0, 140.0));
        // The offset pushes it further from the anchor.
        let pushed = GotItBalloonProvider { position: GotItBalloonPosition::Below, anchor: (0.0, 1.0), offset: 6.0, scale: 2.0 };
        assert_eq!(pushed.calculate_position([40.0, 24.0, 72.0, 28.0], (520.0, 360.0), false, (165.0, 47.5)), (52.0, 58.0));
    }

    /// The width follows the body's lines at 280 pt, measured, as Jewel's `currentWidth` widens: the
    /// same on every run of the view, beside a wide icon whose body takes four lines at 328, and with
    /// a theme whose line height is far taller than the font, where a body of three lines stays at 280.
    #[test]
    fn the_width_follows_the_bodys_lines_at_280() {
        use crate::ruwel::{Icons, Ix, Theme};
        struct St { ix: Ix, icons: Icons, words: usize, icon: bool, line_height: f32, runs: u32 }
        impl HasIx for St {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        const WORDS: &str = "Press Tab to move to the next field and Shift Tab to go back while fields that are disabled \
            are skipped and a field with an error keeps the focus until the error is fixed or the change is undone and Escape \
            leaves the form at once without saving anything that was typed into it so far today";
        fn v(s: &St, cx: &mut rune::Cx<St>) -> El {
            let mut t = Theme::light();
            t.default_text_style.line_height = s.line_height;
            let body: &'static str = Box::leak(WORDS.split(' ').take(s.words).collect::<Vec<_>>().join(" ").into_boxed_str());
            let icon = s.icon.then(|| ("icon", GotItIconOrStep::Icon(Rc::new(|| el().size(60.0, 16.0)))));
            let tip = GotItContent::<St> { body_key: "body", body: body.into(), header: None, icon_or_step: icon, link: None, primary: None, secondary: None, max_width: None, timeout: None };
            let content = || got_it_content(s, cx, &t, &s.icons, 2.0, &tip, |_| {});
            col().w_full().h_full().child(el().key("anchor").size(20.0, 20.0))
                .child(got_it_balloon(cx, &t.got_it_tooltip, "tip", "anchor", None, GotItBalloonPosition::Below, (0.0, 1.0), 0.0, content))
        }
        let words_text = |n: usize| WORDS.split(' ').take(n).collect::<Vec<_>>().join(" ");
        let plain = |n: usize| GotItBody::<St>::from(&*Box::leak(words_text(n).into_boxed_str()));
        // The body's width on six runs of the view in a row.
        let widths = |words: usize, icon: bool, line_height: f32| {
            let st = St { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), words, icon, line_height, runs: 0 };
            let mut rt = crate::ruwel::fonts::runtime(st, v, (600.0, 500.0), rune::Env::new(false, 2.0));
            (0..6).map(|_| {
                rt.update(|s: &mut St, _| s.runs += 1);
                for _ in 0..120 { rt.frame(1.0 / 60.0); }
                rt.elements().into_iter().find(|e| e.key.as_deref() == Some("body")).expect("the body").rect[2]
            }).collect::<Vec<f32>>()
        };
        let t = Theme::light();
        // 32 words beside the icon: five lines at 214 pt (280 less the icon), four at 262 (328 less it).
        assert_eq!((body_lines(&t, &plain(32), 214.0), body_lines(&t, &plain(32), 262.0)), (5, 4));
        assert_eq!(widths(32, true, 17.0), [262.0; 6]);
        // Inter 13 on a 30 pt line: 22 words take three lines at 280, so the tooltip stays at 280.
        assert_eq!(body_lines(&t, &plain(22), 280.0), 3);
        assert_eq!(widths(22, false, 30.0), [280.0; 6]);
    }

    /// The timeout dismisses the tooltip once, that long after it appeared; hidden, the tooltip
    /// starts again (J GT:310-315).
    #[test]
    fn the_timeout_dismisses_once_per_showing() {
        let mut st = GotItState::default();
        assert_eq!(st.poll(false, Some(2.0), 0.0), GotItPoll::default());
        assert_eq!(st.poll(true, Some(2.0), 1.0), GotItPoll { timed_out: false, wake_at: Some(3.0) });
        assert_eq!(st.poll(true, Some(2.0), 2.5), GotItPoll { timed_out: false, wake_at: Some(3.0) });
        assert_eq!(st.poll(true, Some(2.0), 3.0), GotItPoll { timed_out: true, wake_at: None });
        assert_eq!(st.poll(true, Some(2.0), 4.0), GotItPoll::default(), "once, while the app hasn't hidden it yet");
        assert_eq!(st.poll(false, Some(2.0), 4.5), GotItPoll::default());
        assert_eq!(st.poll(true, Some(2.0), 5.0), GotItPoll { timed_out: false, wake_at: Some(7.0) }, "counted again");
        let mut forever = GotItState::default();
        assert_eq!(forever.poll(true, None, 0.0), GotItPoll::default());
    }

    /// The arrow 24 pt in, or as far in as the corners let it.
    #[test]
    fn the_arrow_keeps_clear_of_the_corners() {
        assert_eq!(arrow_centre(165.0, 8.0, false), 24.0);
        assert_eq!(arrow_centre(165.0, 8.0, true), 141.0);
        assert_eq!(arrow_centre(30.0, 8.0, false), 16.0);
    }
}
