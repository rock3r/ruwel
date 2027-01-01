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
//! J is jewel-ui 0.42.0-263.7307.200, the version its line numbers are from.
use super::button::styled_button;
use super::link::{external_link_with_style, link_with_style};
use super::fonts::CODE_LIGATURES;
use super::popup::{PopupHandlers, PopupPlacement, PopupPositionProvider, PopupProperties, popup_view};
use super::theme::{GotItTooltipStyle, LinkStyle};
use super::icons::IconHints;
use super::wrapping::{boxed_shifts, wrapping, wrapping_boxed, wrapping_text};
use super::{HasIx, Icons, Theme, UiKey};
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
    consume_pointer_input_outside: false, dismissed_by_content: false, modal: false,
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
/// while it is open. `content` takes the state and the context of its own popup, as with [`popup_view`].
#[allow(clippy::too_many_arguments)]
pub fn got_it_balloon<S: HasIx>(s: &S, cx: &Cx<S>, style: &GotItTooltipStyle, key: impl Into<UiKey>, anchor: impl Into<UiKey>,
                                container_key: Option<UiKey>, position: GotItBalloonPosition, alignment: (f32, f32),
                                offset: f32, content: impl Fn(&S, &Cx<S>) -> El + 'static) -> El {
    let (key, anchor): (UiKey, UiKey) = (key.into(), anchor.into());
    let scale = cx.env().scale;
    let provider = GotItBalloonProvider { position, anchor: alignment, offset, scale };
    let (style, popup, back) = (style.clone(), key.clone(), anchor.clone());
    let (inside, to) = (key.clone(), anchor.clone());
    let handlers = PopupHandlers::dismiss(|_: &mut S, _| {});
    popup_view(s, cx, key, GOT_IT_POPUP, handlers, PopupPlacement::Provider { anchor, provider: Rc::new(provider) }, move |s, cx| {
        let size = cx.layout(&popup).map(|r| (r[2], r[3]));
        let mut panel = balloon_panel(&style, position, size, content(s, cx));
        if let Some(k) = &container_key { panel = panel.key(k.clone()) }
        // Tab gets to the tooltip's controls, which Jewel leaves out of the keyboard's reach (#982). When the
        // tooltip goes with the focus in it, the control that it points at gets the focus.
        panel.focus_return(back.as_str())
    // Rune's own host shows the popup in a tree that doesn't have the anchor.
    }).on_unmount(move |s: &mut S, tx| if s.ix().focus_scope.as_ref() == Some(&inside) { tx.focus(to.as_str(), tx.focus_visible()) })
}

/// The balloon around `content`, with its arrow once the popup has its `size`.
fn balloon_panel(style: &GotItTooltipStyle, position: GotItBalloonPosition, size: Option<(f32, f32)>, content: El) -> El {
    let (c, m) = (&style.colors, &style.metrics);
    let corner = m.corner_radius;
    // `popupShadowAndBorder`: the border, and no shadow in a native popup's content, whose window the
    // system draws the shadow of (#389).
    let pad = &m.content_padding;
    let body = col().fill(c.background).radius(corner).border(if super::popup::paints_border(super::popup::on_dark(c.background)) { 1.0 } else { 0.0 }, c.balloon_border_color)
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
    panel
}

/// Jewel's `GotItIconOrStep`: what goes before the header and the body.
#[derive(Clone)]
pub enum GotItIconOrStep {
    /// Whatever the app builds, as Jewel's `Icon(content)`.
    Icon(Rc<dyn Fn() -> El>),
    /// A step number from 1 to 99, shown with two digits ("01") in the editor font.
    Step(u8),
}

/// What a Got It button or link does: a closure, which may capture what it needs, such as the row
/// the tooltip belongs to (#442). Write it as `Rc::new(|s: &mut App| ...)`, as a menu's `on_dismiss`.
pub type GotItAction<S> = Rc<dyn Fn(&mut S)>;

/// Jewel's `GotItButton`: its label and what it does. The tooltip calls `on_dismiss` after it.
pub struct GotItButton<S> { pub key: UiKey, pub label: super::Label, pub action: GotItAction<S> }
impl<S> Clone for GotItButton<S> {
    fn clone(&self) -> Self { GotItButton { key: self.key.clone(), label: self.label.clone(), action: self.action.clone() } }
}

/// Jewel's `GotItLink`: a link below the body, which runs its action and leaves the tooltip open.
/// `Browser` has the external link icon after its text; its action opens the address.
pub enum GotItLink<S> {
    Regular { key: UiKey, label: super::Label, action: GotItAction<S> },
    Browser { key: UiKey, label: super::Label, action: GotItAction<S> },
}
impl<S> Clone for GotItLink<S> {
    fn clone(&self) -> Self {
        match self {
            GotItLink::Regular { key, label, action } => GotItLink::Regular { key: key.clone(), label: label.clone(), action: action.clone() },
            GotItLink::Browser { key, label, action } => GotItLink::Browser { key: key.clone(), label: label.clone(), action: action.clone() },
        }
    }
}

/// One part of a Got It tooltip's body (Jewel's `GotItBodySegment`).
pub enum GotItSegment<S> {
    /// Text as it is.
    Plain(super::Label),
    /// Text in bold.
    Bold(super::Label),
    /// Text that runs `action` when clicked, or pressed with Enter or Space while focused, in the
    /// tooltip's link colour, underlined while hovered or focused (Jewel's `InlineLink`).
    Link { key: UiKey, text: super::Label, action: GotItAction<S> },
    /// Text in the editor font, in the code colours, in a box sized from its length as Jewel's
    /// `code` sizes its placeholder. Its text names the body in the tree but draws only in the box.
    Code(super::Label),
    /// A [`GotItSegment::Link`], a space and the external link arrow (Jewel's `browserLink`).
    BrowserLink { key: UiKey, text: super::Label, action: GotItAction<S> },
    /// What `build` draws from the tooltip's icons, the hints of the balloon's theme and the display
    /// scale, centred in a box of 1 em (Jewel's `icon`). `description` names it in the body's text
    /// in the tree.
    Icon { description: Option<super::Label>, build: IconBuild },
}
impl<S> Clone for GotItSegment<S> {
    fn clone(&self) -> Self {
        match self {
            GotItSegment::Plain(t) => GotItSegment::Plain(t.clone()),
            GotItSegment::Bold(t) => GotItSegment::Bold(t.clone()),
            GotItSegment::Link { key, text, action } => GotItSegment::Link { key: key.clone(), text: text.clone(), action: action.clone() },
            GotItSegment::Code(t) => GotItSegment::Code(t.clone()),
            GotItSegment::BrowserLink { key, text, action } => GotItSegment::BrowserLink { key: key.clone(), text: text.clone(), action: action.clone() },
            GotItSegment::Icon { description, build } => GotItSegment::Icon { description: description.clone(), build: build.clone() },
        }
    }
}

/// Draws an icon segment from the tooltip's icons, with the hints of the balloon's theme, at a
/// display scale.
pub type IconBuild = Rc<dyn Fn(&Icons, &IconHints, f32) -> El>;

/// What a body sets in its lines, at a byte of its drawn text (J GTB `buildInlineContent`).
enum Inline<'a> {
    Code(&'a str),
    Icon(&'a IconBuild),
    Arrow,
}

/// A Got It tooltip's body: plain text, or Jewel's `GotItBody` built with `buildGotItBody`, a run of
/// plain, bold, link, code, browser link and icon segments. A `&'static str` is a body of plain
/// text.
pub struct GotItBody<S> { pub segments: Vec<GotItSegment<S>> }
impl<S> Clone for GotItBody<S> { fn clone(&self) -> Self { GotItBody { segments: self.segments.clone() } } }

impl<S> Default for GotItBody<S> { fn default() -> Self { GotItBody { segments: Vec::new() } } }

impl<S> GotItBody<S> {
    /// Jewel's `GotItBodyBuilder.append`.
    pub fn append(mut self, text: impl Into<super::Label>) -> Self { self.segments.push(GotItSegment::Plain(text.into())); self }
    /// Jewel's `GotItBodyBuilder.bold`.
    pub fn bold(mut self, text: impl Into<super::Label>) -> Self { self.segments.push(GotItSegment::Bold(text.into())); self }
    /// Jewel's `GotItBodyBuilder.link`: `key` names the link in the tree and to its action.
    pub fn link(mut self, key: impl Into<UiKey>, text: impl Into<super::Label>, action: impl Fn(&mut S) + 'static) -> Self {
        let text = text.into();
        self.segments.push(GotItSegment::Link { key: key.into(), text, action: Rc::new(action) });
        self
    }
    /// Jewel's `GotItBodyBuilder.code`; empty code adds nothing, as in Jewel.
    pub fn code(mut self, text: impl Into<super::Label>) -> Self {
        let text = text.into();
        if !text.is_empty() { self.segments.push(GotItSegment::Code(text)) }
        self
    }
    /// Jewel's `GotItBodyBuilder.browserLink`: `key` names the link in the tree and to its action,
    /// which opens the address.
    pub fn browser_link(mut self, key: impl Into<UiKey>, text: impl Into<super::Label>, action: impl Fn(&mut S) + 'static) -> Self {
        let text = text.into();
        self.segments.push(GotItSegment::BrowserLink { key: key.into(), text, action: Rc::new(action) });
        self
    }
    /// Jewel's `GotItBodyBuilder.icon`.
    pub fn icon(mut self, description: Option<&str>, build: impl Fn(&Icons, &IconHints, f32) -> El + 'static) -> Self {
        self.segments.push(GotItSegment::Icon { description: description.map(|d| super::Label::from(d.to_owned())), build: Rc::new(build) });
        self
    }
    /// The body's text as the tree names it: each segment's text, code's own, a browser link's
    /// followed by " ↗", and an icon's description (a zero-width space without one), as Jewel's
    /// `buildBodyAnnotatedString` gives its inline content alternate text.
    pub fn text(&self) -> String {
        self.segments.iter().map(|g| match g {
            GotItSegment::Plain(t) | GotItSegment::Bold(t) | GotItSegment::Code(t) => t.to_string(),
            GotItSegment::Link { text, .. } => text.to_string(),
            GotItSegment::BrowserLink { text, .. } => format!("{text} \u{2197}"),
            GotItSegment::Icon { description, .. } => description.as_deref().unwrap_or("\u{200B}").to_owned(),
        }).collect()
    }
    /// The text the body draws: each segment's but code's and an icon's, and a browser link's
    /// followed by a space. Code, icons and arrows draw in boxes set in it ([`Self::inline`]).
    fn drawn_text(&self) -> String {
        self.segments.iter().map(|g| match g {
            GotItSegment::Plain(t) | GotItSegment::Bold(t) => t.to_string(),
            GotItSegment::Link { text, .. } => text.to_string(),
            GotItSegment::BrowserLink { text, .. } => format!("{text} "),
            GotItSegment::Code(_) | GotItSegment::Icon { .. } => String::new(),
        }).collect()
    }
    /// Each segment's bytes in the drawn text.
    fn ranges(&self) -> impl Iterator<Item = (&GotItSegment<S>, std::ops::Range<usize>)> {
        let mut at = 0;
        self.segments.iter().map(move |g| {
            let len = match g {
                GotItSegment::Plain(t) | GotItSegment::Bold(t) | GotItSegment::Link { text: t, .. } => t.len(),
                GotItSegment::BrowserLink { text, .. } => text.len() + 1,
                GotItSegment::Code(_) | GotItSegment::Icon { .. } => 0,
            };
            at += len;
            (g, at - len..at)
        })
    }
    /// The drawn text's spans: bold and the links' colour.
    fn spans(&self, link: rune::Color) -> Vec<rune::text::Span> {
        self.ranges().filter_map(|(g, r)| match g {
            GotItSegment::Bold(_) => Some(rune::text::Span::new(r.start, r.end).bold()),
            GotItSegment::Link { .. } => Some(rune::text::Span::new(r.start, r.end).color(link)),
            GotItSegment::BrowserLink { .. } => Some(rune::text::Span::new(r.start, r.end - 1).color(link)),
            _ => None,
        }).collect()
    }
    /// The links: their bytes in the drawn text, their keys and their actions.
    fn links(&self) -> Vec<BodyLink<S>> {
        self.ranges().filter_map(|(g, r)| match g {
            GotItSegment::Link { key, action, .. } => Some((r, key.clone(), action.clone())),
            GotItSegment::BrowserLink { key, action, .. } => Some((r.start..r.end - 1, key.clone(), action.clone())),
            _ => None,
        }).collect()
    }
    /// What the body sets in its lines, and the byte of the drawn text it goes before: code and
    /// icons where they are, and a browser link's arrow after its space.
    fn inline(&self) -> Vec<(usize, Inline<'_>)> {
        self.ranges().filter_map(|(g, r)| match g {
            GotItSegment::Code(t) => Some((r.start, Inline::Code(t))),
            GotItSegment::Icon { build, .. } => Some((r.start, Inline::Icon(build))),
            GotItSegment::BrowserLink { .. } => Some((r.end, Inline::Arrow)),
            _ => None,
        }).collect()
    }
}

/// A link in a body: its bytes in the text, its key and its action.
type BodyLink<S> = (std::ops::Range<usize>, UiKey, GotItAction<S>);
/// A link's key and its action.
type LinkAction<S> = (UiKey, GotItAction<S>);

impl<S> From<&'static str> for GotItBody<S> {
    fn from(text: &'static str) -> Self { GotItBody::default().append(text) }
}

/// What a Got It tooltip holds, as Jewel's `GotItTooltip` takes it: the body and its optional
/// header, icon or step, link, primary button and secondary action, and a maximum width. Each text
/// carries a key, so the tree can name it.
pub struct GotItContent<S> {
    pub body_key: UiKey,
    pub body: GotItBody<S>,
    pub header: Option<(UiKey, super::Label)>,
    pub icon_or_step: Option<(UiKey, GotItIconOrStep)>,
    pub link: Option<GotItLink<S>>,
    /// Jewel shows the buttons only with a primary one.
    pub primary: Option<GotItButton<S>>,
    pub secondary: Option<GotItButton<S>>,
    /// Jewel's `maxWidth`: a fixed width for the text, which turns off the widening.
    pub max_width: Option<f32>,
    /// Jewel's `timeout`, in seconds: a tooltip with one shows no buttons, and is dismissed once it
    /// has shown that long ([`GotItState::poll`]). None is Jewel's `Duration.INFINITE`.
    pub timeout: Option<f64>,
    /// Jewel's `image`: shown above the rest, whose width it sets, which turns off `max_width` and
    /// the widening.
    pub image: Option<GotItImage>,
}
impl<S> Clone for GotItContent<S> {
    fn clone(&self) -> Self {
        GotItContent {
            body_key: self.body_key.clone(), body: self.body.clone(), header: self.header.clone(), icon_or_step: self.icon_or_step.clone(),
            link: self.link.clone(), primary: self.primary.clone(), secondary: self.secondary.clone(), max_width: self.max_width,
            timeout: self.timeout, image: self.image.clone(),
        }
    }
}

/// Jewel's `GotItImage`: a bitmap shown above a Got It tooltip's content at its size in pixels taken
/// as points, as Jewel draws it to match IntelliJ's Swing balloon (J GT:744-755), clipped to the
/// balloon's corner radius and, with `show_border`, outlined in `image_border_color`. `key` names it
/// in the tree, with `content_description` as its name.
#[derive(Clone)]
pub struct GotItImage {
    pub key: UiKey,
    pub pixels: rune::Pixels,
    pub content_description: Option<super::Label>,
    pub show_border: bool,
}

impl GotItImage {
    /// A PNG decoded into pixels, or None when it is not one. Decode it once and keep it, as the
    /// pixels are shared: the view builds the tooltip on every frame.
    pub fn png(key: impl Into<UiKey>, bytes: &[u8], content_description: Option<&'static str>, show_border: bool) -> Option<GotItImage> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let px = &buf[..info.buffer_size()];
        let rgba: Vec<u8> = match info.color_type {
            png::ColorType::Rgba => px.to_vec(),
            png::ColorType::Rgb => px.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            png::ColorType::GrayscaleAlpha => px.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::Indexed => return None,
        };
        let pixels = rune::Pixels::new();
        pixels.set(info.width, info.height, rgba);
        Some(GotItImage { key: key.into(), pixels, content_description: content_description.map(super::Label::Borrowed), show_border })
    }

    /// Its size in points: its size in pixels.
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = self.pixels.size();
        (w as f32, h as f32)
    }
}

/// Gives the focus back to the control that had it before a press in a tooltip took it, as Jewel's
/// goes back to the button that opened the tooltip when the tooltip goes. `Ix` keeps that control
/// in `focused_behind` while a tooltip's control has the focus (`Ix::focused_in`), with its focus
/// look. Rune reports a press's focus change in its own steps, and a click that dismisses the
/// tooltip can run between them: after a tooltip's control lost the focus in this commit
/// (`Ix::focus_left`) and before the next one takes it, or before the control behind lost it,
/// which is still `Ix::focused`. When the keyboard brought the focus to the tooltip, Rune
/// gives it to the tooltip's anchor (`El::focus_return`): the control that had it before is only the one
/// that Tab left last.
fn give_focus_back<S: HasIx>(s: &mut S, tx: &mut rune::Tx) {
    let ix = s.ix_mut();
    if ix.popup.is_some() || tx.focus_visible() { return }
    let left_tooltip = ix.focus_left.as_ref().is_some_and(|l| l.popup.is_some() && l.at == rune::commit_generation());
    let in_tooltip = ix.focused_in.take().is_some() || left_tooltip;
    let back = if in_tooltip { ix.focused_behind.take() } else { ix.focused.clone() };
    if let Some(k) = back { tx.focus(k, false) }
}

/// The text's width without `max_width`: 280 pt, widened to 328 pt once the body takes five lines or
/// more at 280 (J GT:653-670 and 702-704).
const DEFAULT_WIDTH: f32 = 280.0;
const EXTENDED_WIDTH: f32 = 328.0;

/// How many lines `body` takes in the default text style at `width` pt, as Rune wraps it: measured
/// with a line of 100 pt, so the height is 100 pt a line whatever the style's line height is.
fn body_lines<S>(t: &Theme, body: &GotItBody<S>, width: f32) -> usize {
    let text = body.drawn_text();
    lines_of(t, &text, &body.spans(t.got_it_tooltip.colors.link), &inline_boxes(t, body), width)
}

/// The boxes `body` sets in its lines: each one's byte, width and height in points, centred.
fn inline_boxes<S>(t: &Theme, body: &GotItBody<S>) -> Vec<(usize, rune::InlineBox)> {
    body.inline().iter().map(|(at, item)| {
        let (w, h) = inline_size(item, t.default_text_style.font_size, &t.editor_text_style);
        (*at, rune::InlineBox::new(w, h).align(rune::InlineAlign::TextCenter))
    }).collect()
}

/// How many lines `text` with `spans` and `boxes` takes at `width` pt, measured with a line of
/// 100 pt, which no box is taller than.
fn lines_of(t: &Theme, text: &str, spans: &[rune::text::Span], boxes: &[(usize, rune::InlineBox)], width: f32) -> usize {
    let style = rune::TextStyle { line_height: 100.0, ..t.default_text_style.to_rune() };
    let (_, h) = rune::text::measure_inline_with(text, spans, boxes, style, Some(width.max(1.0)), rune::text::RichLayoutOptions::new().wrap_anywhere());
    ((h / 100.0).round() as usize).max(1)
}

/// The line each of `body`'s boxes is on at `width` pt, from 0, and its height: the lines the
/// text up to the box takes, with the box at its end, less one, as lines break the same way
/// whatever follows them.
fn box_lines<S>(t: &Theme, body: &GotItBody<S>, width: f32) -> Vec<(usize, f32)> {
    let (text, spans) = (body.drawn_text(), body.spans(t.got_it_tooltip.colors.link));
    let boxes = inline_boxes(t, body);
    boxes.iter().enumerate().map(|(k, b)| {
        let cut: Vec<rune::text::Span> = spans.iter().filter(|s| (s.start as usize) < b.0)
            .map(|s| { let mut s = s.clone(); s.end = s.end.min(b.0 as u32); s }).collect();
        (lines_of(t, &text[..b.0], &cut, &boxes[..=k], width) - 1, b.1.height())
    }).collect()
}

/// The room an inline item takes in text whose em is `em` points (J GTB `buildInlineContent`):
/// code its length times 0.6 em and the editor font's letter spacing, plus 0.7 em, by 1.3 em; an
/// icon or the arrow 1 em square.
fn inline_size(item: &Inline, em: f32, editor: &super::theme::TextStyle) -> (f32, f32) {
    match item {
        Inline::Code(t) => {
            let spacing = editor.letter_spacing.filter(|_| editor.font_size > 0.0).map_or(0.0, |l| l / editor.font_size);
            ((t.chars().count() as f32 * (0.6 + spacing) + 0.7) * em, CODE_HEIGHT_EM * em)
        }
        Inline::Icon(_) | Inline::Arrow => (em, em),
    }
}

/// Code's box height in em of the body's text (J GTB:185).
const CODE_HEIGHT_EM: f32 = 1.3;

/// JetBrains Mono's height, its ascent and descent per em (1020 and 300 of 1000), the editor font's.
const MONO_LINE_EM: f32 = 1.32;

/// What an inline item draws in its box: code in the editor font and the code foreground, centred
/// on the code background with a 3 pt radius and a 0.5 pt border in the code foreground, padded
/// 2 pt at the sides, and kept out of the tree, whose body text names it; an icon centred; the
/// external link arrow filling its box, and nameless as Jewel's (J GTB:180-232).
fn inline_el(t: &Theme, icons: &Icons, scale: f32, item: &Inline) -> El {
    let c = &t.got_it_tooltip.colors;
    let hints = IconHints::int_ui(t.is_dark);
    match item {
        // Compose sizes the placeholder in whole pixels and centres in it a line of the editor font
        // as tall as the font, so the text starts at the box's top, its baseline the font's ascent
        // below. Rune puts a line's baseline in the middle of its leading, so the line is the font's
        // height (JetBrains Mono's ascent and descent, 1.32 em) rounded up to whole device pixels:
        // at 2x, 35 px puts the glyphs on Jewel's rows, where Rune's 16.5 pt editor line or a
        // centred one draws them a pixel higher. The text is as tall as the box, which its line
        // overruns by less than a pixel at 2x, as Compose's does.
        Inline::Code(code) => {
            let line = (t.editor_text_style.font_size * MONO_LINE_EM * scale).ceil() / scale;
            let box_h = (CODE_HEIGHT_EM * t.default_text_style.font_size * scale).floor() / scale;
            el().justify_center().items_start().radius(3.0).fill(c.code_background).border(0.5, c.code_foreground).px(2.0)
                .a11y_hidden()
                .child(text(*code).font(rune::TextStyle { line_height: line, ..t.editor_text_style.to_rune() }).span_features(0..code.len(), CODE_LIGATURES).color(c.code_foreground).h(box_h))
        }
        Inline::Icon(build) => el().center().child(build(icons, &hints, scale)),
        Inline::Arrow => {
            // Jewel asks for 16 dp, which its 1 em box caps (Compose's `size` keeps to the constraints).
            let side = 16.0f32.min(t.default_text_style.font_size);
            el().center().child(icons.icon_themed(t.link.icons.external_link.new_ui_path, &hints, side, scale).size(side, side))
        }
    }
}

/// The body's drawn text in the default text style and the foreground, with its bold spans, its
/// links, which Jewel draws in the link colour and underlines while hovered or focused (J GTB
/// `buildBodyAnnotatedString`), and its code, icons and arrows set in its lines, wrapping with
/// Compose's line spacing.
/// `width` is the text's width in points, at which its boxes' lines are found.
fn body_text<S: HasIx>(t: &Theme, icons: &Icons, body: &GotItBody<S>, scale: f32, width: f32) -> El {
    use rune::text::{Link, LinkPaint};
    let (style, foreground, link) = (&t.default_text_style, t.got_it_tooltip.colors.foreground, t.got_it_tooltip.colors.link);
    let mut el = rune::rich(body.drawn_text(), body.spans(link)).color(foreground);
    let (boxes, lines) = (box_lines(t, body, width), body_lines(t, body, width));
    let shifts = boxed_shifts(style, scale, lines, &boxes);
    for ((at, item), dy) in body.inline().into_iter().zip(shifts) {
        let (w, h) = inline_size(&item, style.font_size, &t.editor_text_style);
        // The box keeps its room in the line; what it draws moves to where Compose puts it, at the
        // size Compose gives it: the placeholder's, cut down to whole pixels (33 px for the 33.8 of
        // 1.3 em at 2x, as the oracle measures Jewel's code box).
        let drawn = inline_el(t, icons, scale, &item).size((w * scale).floor() / scale, (h * scale).floor() / scale);
        let drawn = if dy == 0.0 { drawn } else { rune::el().child(drawn.mt(dy)) };
        el = el.inline(at, rune::InlineBox::new(w, h).align(rune::InlineAlign::TextCenter), drawn);
    }
    let wrap = |el: El| if boxes.is_empty() { wrapping(style, scale, el) } else { wrapping_boxed(style, scale, el, lines, &boxes) };
    let links = body.links();
    if links.is_empty() { return wrap(el) }
    let underlined = LinkPaint::new().color(link).underline(link);
    for (range, key, _) in &links {
        el = el.link(Link::new(range.clone(), key.as_str()).hover(underlined).focused(underlined).pressed(LinkPaint::new().color(link)));
    }
    let actions: Vec<LinkAction<S>> = links.iter().map(|(_, k, a)| (k.clone(), a.clone())).collect();
    el = el.on_link(move |s: &mut S, id: &str, tx| {
        tx.instant();
        if let Some((_, action)) = actions.iter().find(|(k, _)| *k == id) { action(s) }
    });
    wrap(el)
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
/// or 328 pt for a body of five lines or more, or `max_width`, or with an image above it, the image's
/// width. A click on the primary button or the
/// secondary action runs its action and then `on_dismiss`. Build it inside [`got_it_balloon`].
#[allow(clippy::too_many_arguments)]
pub fn got_it_content<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, content: &GotItContent<S>,
                                on_dismiss: impl Fn(&mut S) + Clone + 'static) -> El {
    // Jewel draws what the balloon holds as on a background as dark as the balloon's
    // (`OverrideDarkMode(isDark = style.colors.background.isDark())`, J GT:628): its icons take
    // their dark variants on the light theme's dark balloon.
    let dark = super::title_bar::is_dark(t.got_it_tooltip.colors.background);
    let themed;
    let t = if dark == t.is_dark { t } else { themed = Theme { is_dark: dark, ..t.clone() }; &themed };
    let style = &t.got_it_tooltip;
    let (c, m) = (&style.colors, &style.metrics);
    // The width: a set one, or 280 pt, and 328 once the body takes five lines at 280, as Jewel's
    // `currentWidth` widens. The icon or step and its padding go before the body, so the body has the
    // row's width less them. Its lines are measured, not worked out from a layout: the same
    // body always gives the same width, whatever the last layout was, and a new body text is measured
    // anew, as Jewel's `remember(maxWidth, body, image)` starts again.
    let lead = content.icon_or_step.as_ref().and_then(|(k, _)| cx.layout(k)).map_or(0.0, |r| r[2] + m.icon_padding);
    let lines_at = |w: f32| body_lines(t, &content.body, w - lead);
    // An image sets the width, as Jewel's `contentWidthModifier` takes the image's (J GT:665-670).
    let width = match &content.image {
        Some(image) => image.size().0,
        None => content.max_width.unwrap_or_else(|| if lines_at(DEFAULT_WIDTH) >= 5 { EXTENDED_WIDTH } else { DEFAULT_WIDTH }),
    };
    // A text of more than one line is as wide as its maximum, as Compose lays out a paragraph that
    // wraps: the row's width less the icon or step and its padding before it.
    let text_width = (lines_at(width) > 1).then_some(width - lead);
    let label = |key: &UiKey, text: String| col().key(key.as_str()).label(text);
    let mut column = col().items_start();
    if let Some((key, header)) = &content.header {
        let mut h = t.default_text_style.clone();
        h.font_weight = 700.0;
        column = column.child(label(key, header.to_string()).child(wrapping_text(&h, scale, header.clone()).color(c.header_foreground)))
            .child(el().h(m.text_padding));
    }
    let mut body_el = label(&content.body_key, content.body.text()).child(body_text(t, icons, &content.body, scale, width - lead));
    if let Some(w) = text_width { body_el = body_el.w(w) }
    column = column.child(body_el);
    if let Some(link) = content.link.clone() {
        let st = action_style(t, c.link);
        let l = match link {
            GotItLink::Regular { key, label, action } => link_with_style(s, t, &st, scale, key, label, true, move |s: &mut S, _: &mut rune::Tx| action(s)),
            GotItLink::Browser { key, label, action } =>
                external_link_with_style(s, t, &st, icons, scale, key, label, true, move |s: &mut S, _: &mut rune::Tx| action(s)),
        };
        column = column.child(el().h(m.text_padding)).child(row().child(l)).child(el().h(m.text_padding));
    }
    // Jewel shows no buttons when a timeout is set (J GT:299-300).
    if let Some(primary) = content.primary.clone().filter(|_| content.timeout.is_none()) {
        let p = &m.button_padding;
        let (action, dismiss) = (primary.action.clone(), on_dismiss.clone());
        let run = move |s: &mut S, tx: &mut rune::Tx| { action(s); dismiss(s); give_focus_back(s, tx) };
        let mut buttons = row().gap(16.0).center_y().pl(p.start).pt(p.top).pr(p.end).pb(p.bottom)
            .child(styled_button(s, t, primary.key, primary.label, &t.got_it_button, true, run));
        if let Some(secondary) = content.secondary.clone() {
            let st = action_style(t, c.secondary_action_foreground);
            let (action, dismiss) = (secondary.action.clone(), on_dismiss.clone());
            let run = move |s: &mut S, tx: &mut rune::Tx| { action(s); dismiss(s); give_focus_back(s, tx) };
            buttons = buttons.child(link_with_style(s, t, &st, scale, secondary.key, secondary.label, true, run));
        }
        column = column.child(buttons);
    }
    let mut top = row().items_start();
    if let Some((key, icon_or_step)) = &content.icon_or_step {
        let lead = match icon_or_step {
            GotItIconOrStep::Icon(build) => col().key(key.as_str()).child(build()),
            GotItIconOrStep::Step(n) => {
                let digits = format!("{n:02}");
                label(key, digits.clone()).child(text(digits).font(t.editor_text_style.to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(c.step_foreground))
            }
        };
        top = top.child(lead).child(el().w(m.icon_padding));
    }
    // The width limit is on the row, the icon or step included, as Jewel's `contentWidthModifier`:
    // with an image, the row is the image's width, below it and centred with it (J GT:672-683).
    let Some(image) = &content.image else { return top.child(column.shrink()).max_w(width) };
    let (w, h) = image.size();
    let p = &m.image_padding;
    let mut picture = el().key(image.key.as_str()).role("image").size(w, h).radius(m.corner_radius).pixels(&image.pixels);
    if let Some(d) = &image.content_description { picture = picture.label(d.clone()) }
    // Over the image, as Compose's `Modifier.border` draws after the content: Rune draws an
    // element's pixels over its own border.
    if image.show_border {
        picture = picture.child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(m.corner_radius)
            .border(1.0, c.image_border_color).inert().a11y_hidden());
    }
    col().items_center()
        .child(col().pl(p.start).pt(p.top).pr(p.end).pb(p.bottom).child(picture))
        .child(top.child(column.shrink()).w(width))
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
/// area's `TooltipState`. Rune polls again after a handler that shows the tooltip, in the same frame;
/// only one that calls `Tx::live_only` must ask for that poll, with `Tx::request_poll`.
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
/// #336): with a combo box's list open in the anchor, Escape dismisses the
/// tooltip and leaves the list open.
pub fn got_it_anchor<S: HasIx>(anchor: El, visible: bool, on_escape: Option<GotItAction<S>>, on_dismiss: impl Fn(&mut S) + 'static) -> El {
    // A box around the anchor, as Jewel's: the anchor's own key handlers, a button's activation
    // keys or a combo box's, stay its, and see every key the box's preview leaves.
    let anchor = row().child(anchor);
    if visible { closed_by_escape(anchor, on_escape, on_dismiss) } else { anchor }
}

/// `el`, in which Escape runs `on_escape`, if any, and then `on_dismiss`, and goes no further.
fn closed_by_escape<S: HasIx>(el: El, on_escape: Option<GotItAction<S>>, on_dismiss: impl Fn(&mut S) + 'static) -> El {
    el.on_key_preview(move |s: &mut S, k: &KeyEvent, tx| {
        if k.key != Key::Escape { return false }
        tx.instant();
        if let Some(f) = &on_escape { f(s) }
        on_dismiss(s);
        true
    })
}

/// A Got It tooltip, as Jewel's `GotItTooltip` takes it: what it holds, where its balloon goes
/// against the anchor, and what Escape does besides dismissing it.
pub struct GotItTooltip<S> {
    /// The balloon's popup key.
    pub key: UiKey,
    /// The element the balloon points at.
    pub anchor_key: UiKey,
    /// Keys the balloon itself, as a test tag in the `modifier` Jewel's `GotItTooltip` takes.
    pub container_key: Option<UiKey>,
    pub content: GotItContent<S>,
    pub position: GotItBalloonPosition,
    /// The point of the anchor the arrow points at, as a `BiasAlignment`'s biases.
    pub alignment: (f32, f32),
    pub offset: f32,
    /// Jewel's `onEscapePress`: runs before `on_dismiss` when Escape is pressed.
    pub on_escape: Option<GotItAction<S>>,
    /// Jewel's `onShow`: runs once each time the tooltip appears (J GT:308).
    pub on_show: Option<GotItAction<S>>,
}

/// Jewel's `GotItTooltip`: the `anchor` it wraps, which dismisses the tooltip on Escape while it is
/// `visible` ([`got_it_anchor`]), and, while it is, the balloon with its content, to attach at the
/// window root after everything it covers. `on_dismiss` runs when a button is clicked or Escape is
/// pressed, and the timeout comes from the app's poll ([`GotItState::poll`]). `on_show` runs when
/// the balloon mounts, in the frame of the commit that mounts it, as Jewel's `LaunchedEffect(Unit)`
/// in the popup's content does once each time the tooltip appears (`El::on_mount`,
/// #337). As in Jewel, the tooltip never hides itself: `on_dismiss` must make
/// `visible` false.
#[allow(clippy::too_many_arguments)]
pub fn got_it_tooltip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, visible: bool, tip: &GotItTooltip<S>,
                                on_dismiss: impl Fn(&mut S) + Clone + 'static, anchor: El) -> (El, Option<El>) {
    let anchor = got_it_anchor(anchor, visible, tip.on_escape.clone(), on_dismiss.clone());
    if !visible { return (anchor, None) }
    let (theme, icons, content, on_escape) = (t.clone(), icons.clone(), tip.content.clone(), tip.on_escape.clone());
    let content = move |s: &S, cx: &Cx<S>| {
        let content = got_it_content(s, cx, &theme, &icons, scale, &content, on_dismiss.clone());
        // Escape in the tooltip, where Tab gets to and Jewel's doesn't (#982).
        closed_by_escape(content, on_escape.clone(), on_dismiss.clone())
    };
    let mut balloon = got_it_balloon(s, cx, &t.got_it_tooltip, tip.key.clone(), tip.anchor_key.clone(), tip.container_key.clone(), tip.position, tip.alignment, tip.offset, content);
    if let Some(f) = tip.on_show.clone() { balloon = balloon.on_mount(move |s: &mut S, _| f(s)) }
    (anchor, Some(balloon))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Rows { ix: crate::ruwel::Ix, picked: [u32; 2], linked: [u32; 2], dismissed: [u32; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
    }
    /// Each row's body, primary button and link keys.
    const ROWS: [(&str, &str, &str); 2] = [("body_0", "ok_0", "more_0"), ("body_1", "ok_1", "more_1")];

    /// Got It contents built from rows, each with a button action, a link action and a dismissal
    /// that capture the row's index (#442): a click acts on its own row only.
    #[test]
    fn actions_capture_their_row() {
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
            let mut root = col().padding(8.0).gap(8.0);
            for (r, &(body_key, ok, more)) in ROWS.iter().enumerate() {
                let content = GotItContent {
                    body_key: body_key.into(), body: GotItBody::default().append("A tip"), header: None, icon_or_step: None,
                    link: Some(GotItLink::Regular { key: more.into(), label: "More".into(), action: Rc::new(move |s: &mut Rows| s.linked[r] += 1) }),
                    primary: Some(GotItButton { key: ok.into(), label: "Got It".into(), action: Rc::new(move |s: &mut Rows| s.picked[r] += 1) }),
                    secondary: None, max_width: None, timeout: None, image: None,
                };
                root = root.child(ICONS.with(|i| got_it_content(s, cx, &t, i, 2.0, &content, move |s: &mut Rows| s.dismissed[r] += 1)));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (360.0, 360.0), rune::Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        for (k, t0) in [("ok_1", 0.2), ("more_0", 0.5)] {
            let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no {k}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(t0); rt.pointer_up(x, y);
            for i in 0..6 { rt.frame(t0 + 0.1 + f64::from(i) / 60.0); }
        }
        assert_eq!((rt.state.picked, rt.state.linked, rt.state.dismissed), ([0, 1], [1, 0], [0, 1]));
    }

    /// Code draws the ligatures of JetBrains Mono, as Compose does: `->` is one wide glyph after an
    /// empty one, so it draws as many glyphs as a single character.
    #[test]
    fn code_draws_ligatures() {
        fn code_view<const PAIR: bool>(s: &Rows, cx: &mut Cx<Rows>) -> El {
            thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
            let content = GotItContent {
                body_key: "body".into(), body: GotItBody::default().code(if PAIR { "->" } else { "-" }), header: None, icon_or_step: None,
                link: None, primary: None, secondary: None, max_width: None, timeout: None, image: None,
            };
            ICONS.with(|i| got_it_content(s, cx, &Theme::light(), i, 2.0, &content, |_: &mut Rows| {}))
        }
        let glyphs = [code_view::<false>, code_view::<true>].map(|view: fn(&Rows, &mut Cx<Rows>) -> El| {
            let mut rt = crate::ruwel::fonts::runtime(Rows::default(), view, (360.0, 360.0), rune::Env::new(false, 2.0));
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
            rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).count()
        });
        assert_eq!(glyphs, [1, 1]);
    }

    /// Got It tooltips keyed at run time (#586): each row's balloon, anchor, box, body and button take
    /// keys built from the row's id. Both balloons show; a click on row 9's button dismisses its
    /// tooltip only.
    #[test]
    fn tooltips_keyed_at_run_time() {
        struct Ids { ix: crate::ruwel::Ix, ids: Vec<u32>, visible: Vec<bool> }
        impl HasIx for Ids {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn ids_view(s: &Ids, cx: &mut Cx<Ids>) -> El {
            let t = Theme::light();
            thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
            let mut root = col().padding(8.0).gap(80.0).items_start();
            let mut balloons = vec![];
            for (r, id) in s.ids.iter().enumerate() {
                let k = |p: &str| UiKey::from(format!("row{id}_{p}"));
                let tip = GotItTooltip {
                    key: k("tip"), anchor_key: k("anchor"), container_key: Some(k("box")),
                    content: GotItContent { body_key: k("body"), body: GotItBody::default().append("A tip"), header: None, icon_or_step: None, link: None,
                        primary: Some(GotItButton { key: k("ok"), label: "Got It".into(), action: Rc::new(|_: &mut Ids| {}) }),
                        secondary: None, max_width: None, timeout: None, image: None },
                    position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
                };
                let anchor = el().key(k("anchor").as_str()).size(60.0, 20.0);
                let (anchor, balloon) = ICONS.with(|i| got_it_tooltip(s, cx, &t, i, 2.0, s.visible[r], &tip, move |s: &mut Ids| s.visible[r] = false, anchor));
                root = root.child(anchor);
                balloons.extend(balloon);
            }
            root.children(balloons)
        }
        let mut rt = crate::ruwel::fonts::runtime(Ids { ix: crate::ruwel::Ix::default(), ids: vec![4, 9], visible: vec![true, true] }, ids_view, (360.0, 360.0), rune::Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert!(rt.find("row4_ok").is_some() && rt.find("row9_ok").is_some(), "both balloons show their buttons");
        let (x, y) = rt.find("row9_ok").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.3); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.4 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.visible, vec![true, false]);
    }

    /// A tooltip beside three buttons, on the first of them: Tab goes through the window's controls and then
    /// the tooltip's (#982). The tooltip doesn't take the focus when it opens.
    #[derive(Default)]
    struct Tip { ix: crate::ruwel::Ix, open: bool, more: u32, picked: u32 }
    impl HasIx for Tip {
        fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
    }
    fn tip_view(s: &Tip, cx: &mut Cx<Tip>) -> El {
        let t = Theme::light();
        thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
        let button = |k: &'static str| crate::ruwel::button(s, &t, k, k, crate::ruwel::ButtonKind::Outlined, true, move |s: &mut Tip| if k == "anchor" { s.open = true });
        let tip = GotItTooltip {
            key: "tip".into(), anchor_key: "anchor".into(), container_key: None,
            content: GotItContent { body_key: "body".into(), body: GotItBody::default().append("A tip"), header: None, icon_or_step: None,
                link: Some(GotItLink::Regular { key: "more".into(), label: "More".into(), action: Rc::new(|s: &mut Tip| s.more += 1) }),
                primary: Some(GotItButton { key: "ok".into(), label: "Got It".into(), action: Rc::new(|s: &mut Tip| s.picked += 1) }),
                secondary: Some(GotItButton { key: "skip".into(), label: "Skip".into(), action: Rc::new(|_: &mut Tip| {}) }),
                max_width: None, timeout: None, image: None },
            position: GotItBalloonPosition::Below, alignment: (0.0, 1.0), offset: 0.0, on_escape: None, on_show: None,
        };
        let (anchor, balloon) = ICONS.with(|i| got_it_tooltip(s, cx, &t, i, 2.0, s.open, &tip, |s: &mut Tip| s.open = false, button("anchor")));
        col().padding(8.0).gap(8.0).items_start().child(anchor).child(button("second")).child(button("third")).children(balloon)
    }
    fn tip_key(rt: &mut rune::Runtime<Tip>, key: Key, shift: bool) -> Option<String> {
        let ev = KeyEvent { key, mods: rune::Mods { shift, ..rune::Mods::NONE } };
        rt.key(ev.clone());
        rt.key_up(ev);
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }
    /// The window with the tooltip open from the keyboard, the focus still on its anchor.
    fn tip_open() -> rune::Runtime<Tip> {
        let mut rt = crate::ruwel::fonts::runtime(Tip::default(), tip_view, (360.0, 360.0), rune::Env::new(false, 2.0));
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        tip_key(&mut rt, Key::Tab, false);
        assert_eq!(tip_key(&mut rt, Key::Text(" ".into()), false).as_deref(), Some("anchor"));
        assert!(rt.state.open);
        rt
    }

    #[test]
    fn tab_goes_from_the_window_to_the_tooltip_and_back() {
        let mut rt = tip_open();
        let forward: Vec<_> = (0..6).filter_map(|_| tip_key(&mut rt, Key::Tab, false)).collect();
        assert_eq!(forward, ["second", "third", "more", "ok", "skip", "anchor"]);
        let back: Vec<_> = (0..3).filter_map(|_| tip_key(&mut rt, Key::Tab, true)).collect();
        assert_eq!(back, ["skip", "ok", "more"]);
    }

    /// The control that the tooltip points at gets the focus, not the one that Tab left last.
    #[test]
    fn the_anchor_gets_the_focus_when_a_tooltip_closes_with_the_focus_in_it() {
        let mut rt = tip_open();
        for _ in 0..4 { tip_key(&mut rt, Key::Tab, false); }
        assert_eq!(tip_key(&mut rt, Key::Text(" ".into()), false).as_deref(), Some("anchor"), "with its button");
        assert_eq!((rt.state.picked, rt.state.open), (1, false));
        let mut rt = tip_open();
        for _ in 0..4 { tip_key(&mut rt, Key::Tab, false); }
        rt.update(|s, _| s.open = false);
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).as_deref(), Some("anchor"), "when the app hides it");
        // A tooltip that closes without the focus leaves it where it is.
        let mut rt = tip_open();
        tip_key(&mut rt, Key::Tab, false);
        rt.update(|s, _| s.open = false);
        assert_eq!(tip_key(&mut rt, Key::Down, false).as_deref(), Some("second"));
    }

    /// The controls that look focused.
    fn tip_looks(rt: &rune::Runtime<Tip>) -> Vec<&'static str> {
        ["anchor", "second", "third", "more", "ok", "skip"].into_iter().filter(|k| rt.state.ix.state(k, true).focused).collect()
    }

    /// The control that Tab left keeps no focus look, as one that a press in the tooltip took the focus from does.
    #[test]
    fn one_control_looks_focused_after_tab() {
        let mut rt = tip_open();
        for _ in 0..3 { tip_key(&mut rt, Key::Tab, false); }
        assert_eq!(tip_looks(&rt), ["more"]);
        let (x, y) = rt.find("more").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        assert_eq!((rt.state.more, tip_looks(&rt)), (1, vec!["more"]), "a click after Tab");
        let mut rt = tip_open();
        let (x, y) = rt.find("more").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
        for _ in 0..4 { rt.frame(1.0 / 60.0); }
        assert_eq!(tip_looks(&rt), ["anchor", "more"], "a click alone, as in Jewel");
        tip_key(&mut rt, Key::Tab, false);
        assert_eq!(tip_looks(&rt), ["ok"], "Tab after a click");
    }

    #[test]
    fn escape_in_the_tooltip_closes_it() {
        let mut rt = tip_open();
        for _ in 0..4 { tip_key(&mut rt, Key::Tab, false); }
        assert_eq!(tip_key(&mut rt, Key::Escape, false).as_deref(), Some("anchor"));
        assert_eq!((rt.state.open, rt.state.picked), (false, 0));
    }

    /// A body with code, an icon and a browser link: the tree names it with their alternate text,
    /// as Jewel's `buildBodyAnnotatedString`; it draws the rest, with the link's colour and action
    /// on the link's own bytes, and sets the code and the icon where they are and the arrow after the
    /// link's space.
    #[test]
    fn inline_content_draws_in_boxes_and_names_the_body_with_its_text() {
        let body: GotItBody<()> = GotItBody::default().append("Run ").code("gradle build").append(" ").icon(Some("Run"), |_, _, _| el())
            .append(" or ").browser_link("guide", "read the guide", |_| {}).code("");
        assert_eq!(body.text(), "Run gradle build Run or read the guide \u{2197}");
        assert_eq!(body.drawn_text(), "Run   or read the guide ");
        let link = body.links();
        assert_eq!((link.len(), link[0].0.clone(), link[0].1.as_str()), (1, 9..23, "guide"));
        let at: Vec<(usize, &str)> = body.inline().iter().map(|(at, i)| (*at, match i { Inline::Code(_) => "code", Inline::Icon(_) => "icon", Inline::Arrow => "arrow" })).collect();
        assert_eq!(at, [(4, "code"), (5, "icon"), (24, "arrow")]);
        let em = 13.0;
        let editor = Theme::light().editor_text_style;
        assert_eq!(inline_size(&Inline::Code("gradle build"), em, &editor), ((12.0 * 0.6 + 0.7) * 13.0, 1.3 * 13.0));
        assert_eq!(inline_size(&Inline::Arrow, em, &editor), (13.0, 13.0));
    }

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

    /// A PNG decodes to its size in pixels, taken as points; the content takes that width, over a
    /// `max_width` and over the widening a long body would get, and the image sits 4 pt below the
    /// content's top, as the oracle measures Jewel's (#353).
    #[test]
    fn an_image_sets_the_width() {
        use crate::ruwel::{Icons, Ix, Theme};
        struct St { ix: Ix, icons: Icons, image: GotItImage, max_width: Option<f32>, words: &'static str }
        impl HasIx for St {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn v(s: &St, cx: &mut rune::Cx<St>) -> El {
            let t = Theme::light();
            let tip = GotItContent::<St> { body_key: "body".into(), body: s.words.into(), header: None, icon_or_step: None, link: None, primary: None,
                secondary: None, max_width: s.max_width, timeout: None, image: Some(s.image.clone()) };
            col().w_full().h_full().child(row().child(el().key("content").child(got_it_content(s, cx, &t, &s.icons, 2.0, &tip, |_| {}))))
        }
        let image = GotItImage::png("image", include_bytes!("../../../assets/got_it_image.png"), Some("A sample image"), true).unwrap();
        assert_eq!(image.size(), (300.0, 140.0));
        assert!(GotItImage::png("image", b"not a png", None, false).is_none());
        let long = "Without its image, this tip would take five lines at 280 dp and widen to 328 dp. With the image, its text is as \
            wide as the image, whatever its length, and it wraps there instead.";
        for (max_width, words, body_w) in [(Some(200.0), "An image goes above the text.", None), (None, long, Some(300.0))] {
            let st = St { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), image: image.clone(), max_width, words };
            let mut rt = crate::ruwel::fonts::runtime(st, v, (600.0, 500.0), rune::Env::new(false, 2.0));
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
            let rect = |k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).expect(k).rect;
            let (content, picture, body) = (rect("content"), rect("image"), rect("body"));
            assert_eq!((picture[2], picture[3], picture[1] - content[1]), (300.0, 140.0, 4.0));
            assert_eq!(content[2], 300.0);
            assert_eq!(body[1] - (picture[1] + picture[3]), 12.0);
            if let Some(w) = body_w { assert_eq!(body[2], w) }
        }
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
            let icon = s.icon.then(|| ("icon".into(), GotItIconOrStep::Icon(Rc::new(|| el().size(60.0, 16.0)))));
            let tip = GotItContent::<St> { body_key: "body".into(), body: body.into(), header: None, icon_or_step: icon, link: None, primary: None, secondary: None, max_width: None, timeout: None, image: None };
            let theme = t.clone();
            let content = move |s: &St, cx: &rune::Cx<St>| got_it_content(s, cx, &theme, &s.icons, 2.0, &tip, |_| {});
            col().w_full().h_full().child(el().key("anchor").size(20.0, 20.0))
                .child(got_it_balloon(s, cx, &t.got_it_tooltip, "tip", "anchor", None, GotItBalloonPosition::Below, (0.0, 1.0), 0.0, content))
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
        // A word that is wider than the line breaks inside (#851), so 100 letters take more than one line.
        let word: &'static str = Box::leak("m".repeat(100).into_boxed_str());
        assert!(body_lines(&t, &GotItBody::<St>::from(word), 280.0) > 3);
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
