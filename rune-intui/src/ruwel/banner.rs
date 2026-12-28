//! Default banners (Jewel's `DefaultBanner.kt`, styled by `theme.default_banner`): a message strip
//! for information, success, warning or error, with optional link actions and icon actions. Inline
//! banners (Jewel's `InlineBanner.kt`, styled by `theme.inline_banner`) are the boxed form, with an
//! optional title; see [`inline_banner`].
//!
//! As Jewel's `DefaultBannerImpl`: a column with a divider in the kind's border colour above and
//! below a row. The row has the kind's background and padding, and centres its children vertically:
//! the kind's icon in a 16-point square, 8 points of space, the text filling the rest of the width,
//! then, when there are actions, 8 points of space and a row of the link actions and the icon
//! actions, 8 points apart. Link actions are Ruwel links and icon actions are icon action buttons,
//! as Jewel's are.
//!
//! Jewel shows up to three link actions. With more, it shows the first two and a "More" dropdown
//! link (`ruwel::link::dropdown_link`) whose menu holds the rest and runs their actions, as Ruwel
//! does (#486). The menu's state is the app's, as any dropdown link's: a banner with more than three
//! links takes a [`BannerMore`], and the app shows [`more_entries`] with `menu::popup_menu` at the
//! window root while the menu is open. See `docs/layout.md`.
use std::rc::Rc;
use super::divider::{DividerLook, Orientation, divider_with};
use super::icons::{AllIconsKeys, IconHints, IconKey};
use super::theme::BannerStyle;
use super::menu::{MenuEntry, MenuItem, MenuProps};
use super::link::link_with_style;
use super::{HasIx, Icons, Theme, UiKey};
use rune::{El, Tx, row, col};

/// The kind of message a banner shows, which picks its style and its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind { Information, Success, Warning, Error }

impl BannerKind {
    /// Jewel's default icon for the kind (`DefaultInformationBanner` and its siblings).
    pub fn icon(self) -> IconKey {
        match self {
            BannerKind::Information => AllIconsKeys::General::BalloonInformation,
            BannerKind::Success => AllIconsKeys::Debugger::ThreadStates::Idle,
            BannerKind::Warning => AllIconsKeys::General::BalloonWarning,
            BannerKind::Error => AllIconsKeys::General::BalloonError,
        }
    }
    /// What a screen reader says for the icon. Jewel's has no description, so there the kind is only to see. An app
    /// can't translate it yet (#984).
    fn name(self) -> &'static str {
        match self {
            BannerKind::Information => "Information",
            BannerKind::Success => "Success",
            BannerKind::Warning => "Warning",
            BannerKind::Error => "Error",
        }
    }
    fn style(self, styles: &super::theme::BannerStyles) -> &BannerStyle {
        match self {
            BannerKind::Information => &styles.information,
            BannerKind::Success => &styles.success,
            BannerKind::Warning => &styles.warning,
            BannerKind::Error => &styles.error,
        }
    }
}

/// A banner action's callback: the app's state and the transaction, for the clipboard, focus,
/// scrolling or the window.
pub type BannerAction<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// A link action: a link keyed `key` with the text `label`. Its callback may capture what it
/// needs, such as the row the banner is in (#442).
pub struct BannerLink<S> { pub key: UiKey, pub label: super::Label, pub on_click: BannerAction<S> }

impl<S: 'static> BannerLink<S> {
    pub fn new(key: impl Into<UiKey>, label: impl Into<super::Label>, on_click: impl Fn(&mut S) + 'static) -> Self {
        Self::new_tx(key, label, move |s: &mut S, _: &mut Tx| on_click(s))
    }
    /// [`BannerLink::new`] with a callback that also takes the transaction (#565).
    pub fn new_tx(key: impl Into<UiKey>, label: impl Into<super::Label>, on_click: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        BannerLink { key: key.into(), label: label.into(), on_click: Rc::new(on_click) }
    }
}

/// An icon action: an icon action button keyed `key`, named `label` for accessibility tools. Its
/// callback may capture what it needs, as a [`BannerLink`]'s does.
pub struct BannerIcon<S> { pub key: UiKey, pub label: super::Label, pub icon: IconKey, pub on_click: BannerAction<S> }

impl<S: 'static> BannerIcon<S> {
    pub fn new(key: impl Into<UiKey>, label: impl Into<super::Label>, icon: IconKey, on_click: impl Fn(&mut S) + 'static) -> Self {
        Self::new_tx(key, label, icon, move |s: &mut S, _: &mut Tx| on_click(s))
    }
    /// [`BannerIcon::new`] with a callback that also takes the transaction (#565).
    pub fn new_tx(key: impl Into<UiKey>, label: impl Into<super::Label>, icon: IconKey, on_click: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        BannerIcon { key: key.into(), label: label.into(), icon, on_click: Rc::new(on_click) }
    }
}

/// A banner's "More" dropdown link, which it shows when it has more than [`MAX_LINK_ACTIONS`] link
/// actions: the link's key, whether its menu is open, what opening it does (set the app's flag and
/// call `popup::opened` with the menu's key), and the menu's props, anchored to `key`. Jewel labels
/// the link "More" (`action.text.more`).
pub struct BannerMore<S> {
    pub key: UiKey,
    pub open: Rc<dyn Fn(&S) -> bool>,
    pub on_open: Rc<dyn Fn(&mut S)>,
    pub menu: MenuProps<S>,
}

impl<S> BannerMore<S> {
    pub fn new(key: impl Into<UiKey>, open: impl Fn(&S) -> bool + 'static, on_open: impl Fn(&mut S) + 'static, menu: MenuProps<S>) -> Self {
        BannerMore { key: key.into(), open: Rc::new(open), on_open: Rc::new(on_open), menu }
    }
}

/// The label of Jewel's "More" dropdown link, IntelliJ's `action.text.more`.
pub const MORE_LABEL: &str = "More";

/// The items of a banner's "More" menu: the link actions it doesn't show, each keyed and labelled as
/// its link and running its action, as Jewel's `items(allActions.drop(visibleItems))`. Give them to
/// `menu::popup_menu` with the [`BannerMore`]'s props while its menu is open.
pub fn more_entries<S: 'static>(links: &[BannerLink<S>]) -> Vec<MenuEntry<S>> {
    links.iter().skip(visible_links(links.len())).map(|l| MenuEntry::Item(MenuItem::with_tx(l.key.clone(), l.label.clone(), action(&l.on_click)))).collect()
}

/// The banner's link actions: the ones it shows as links, then its "More" dropdown link when it has
/// more than [`MAX_LINK_ACTIONS`]. Without a [`BannerMore`] the rest could not be reached, so that
/// panics.
#[track_caller]
fn link_actions<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, links: &[BannerLink<S>], more: Option<&BannerMore<S>>) -> Vec<El> {
    let mut out: Vec<El> = links.iter().take(visible_links(links.len())).map(|l| link_with_style(s, t, &t.link, scale, l.key.clone(), l.label.clone(), true, action(&l.on_click))).collect();
    if links.len() > MAX_LINK_ACTIONS {
        let more = more.unwrap_or_else(|| panic!("a banner with {} link actions needs a BannerMore for the ones after the second", links.len()));
        let (open, on_open) = (more.open.clone(), more.on_open.clone());
        out.push(super::link::dropdown_link(s, t, icons, scale, more.key.clone(), MORE_LABEL, true, move |s: &S| open(s),
            move |s: &mut S| on_open(s), &more.menu, more_entries(links)));
    }
    out
}

/// The callback of an action, as the closure a link, a menu item or an icon action button takes.
fn action<S: 'static>(f: &BannerAction<S>) -> impl Fn(&mut S, &mut Tx) + Clone + 'static {
    let f = f.clone();
    move |s: &mut S, tx: &mut Tx| f(s, tx)
}

/// An icon action: Jewel's `IconActionButton`, as [`super::icon_action_button`], with the
/// transaction.
#[track_caller]
fn icon_action<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, i: &BannerIcon<S>) -> El {
    super::IconButton::new(i.key.clone(), i.label.clone()).icon(i.icon).enabled(true).on_click_tx(action(&i.on_click)).view(s, t, icons, scale)
}

/// The most link actions a banner shows, as Jewel's `BANNER_MAX_LINK_ACTIONS`.
pub const MAX_LINK_ACTIONS: usize = 3;

/// How many link actions a banner shows directly, as Jewel's `BannerActionLayoutMeasurePolicy`:
/// all of them up to [`MAX_LINK_ACTIONS`], else one fewer, to leave room for "More". Jewel also hides
/// actions that do not fit the width; Ruwel lets them overflow.
pub fn visible_links(count: usize) -> usize { if count > MAX_LINK_ACTIONS { MAX_LINK_ACTIONS - 1 } else { count } }

/// A Jewel default banner of `kind` showing `message`, with its link and icon actions. Give it a
/// width, as Jewel's caller does; the text takes what the icon and the actions leave.
///
/// It shows at most [`MAX_LINK_ACTIONS`] links. With more, it shows the first two and a "More"
/// dropdown link that lists the rest, which needs `more` (a [`BannerMore`]): a banner with more
/// than three links and no `more` panics (#565).
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn default_banner<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, kind: BannerKind, message: impl Into<super::Label>,
                                links: &[BannerLink<S>], more: Option<&BannerMore<S>>, icon_actions: &[BannerIcon<S>]) -> El {
    let style = kind.style(&t.default_banner);
    let (c, m) = (&style.colors, &style.metrics);
    let line = || divider_with(t, Orientation::Horizontal, DividerLook { color: Some(c.border), ..Default::default() }).w_full();
    let icon = icons.icon_themed(kind.icon().new_ui_path(), &IconHints::int_ui(t.is_dark), 16.0, scale).size(16.0, 16.0).role("image").label(kind.name());
    let mut body = row().w_full().fill(c.background)
        .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom).center_y()
        .child(row().size(16.0, 16.0).center().child(icon))
        .child(row().w(8.0))
        // Jewel's `maxLines = 1` and `TextOverflow.Ellipsis`.
        .child(row().grow(1.0).w(0.0).child(super::wrapping::wrapping_text(&t.default_text_style, scale, message.into()).single_line().truncate().shrink().min_w(0.0).color(t.content_color)));
    if !links.is_empty() || !icon_actions.is_empty() {
        let mut actions = row().gap(8.0).center_y();
        actions = actions.children(link_actions(s, t, icons, scale, links, more));
        for i in icon_actions { actions = actions.child(icon_action(s, t, icons, scale, i)); }
        body = body.child(row().w(8.0)).child(actions);
    }
    col().child(line()).child(body).child(line())
}

/// The height of Jewel's "More" dropdown link, which its banner action row always lays out.
const MORE_HEIGHT: f32 = 16.0;

/// Jewel's `BANNER_CONTENT_SPACING`: between the icon and the text, the title and the text, the text
/// and the link actions.
const SPACING: f32 = 8.0;

/// A Jewel inline banner of `kind` showing `message` under an optional bold `title`, with its link
/// and icon actions. Give it a width; the text wraps in what the icon and the icon actions leave.
///
/// As Jewel's `InlineBannerImpl`: a box with the kind's border, background and 8-point corners,
/// padded 12 points on every side, except the end when there are icon actions. Inside, the kind's
/// icon in a 16-point square, then 8 points of space and a column: the title and 8 points of space,
/// the message, and, under it, 8 points of space and the link actions, 16 points apart, wrapping.
/// The text keeps clear of the icon actions, the width of the icons plus 6 and 8 points, but the
/// link actions may run under them. The icon actions, 2 points apart, sit 6 points from the
/// banner's top and end edges.
///
/// As [`default_banner`], it shows at most [`MAX_LINK_ACTIONS`] links, and a banner with more needs
/// `more` for the "More" dropdown link, or it panics (#565).
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn inline_banner<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, kind: BannerKind, title: Option<&str>,
                               message: impl Into<super::Label>, links: &[BannerLink<S>], more: Option<&BannerMore<S>>, icon_actions: &[BannerIcon<S>]) -> El {
    let style = kind.style(&t.inline_banner);
    let (c, m) = (&style.colors, &style.metrics);
    let icon = icons.icon_themed(kind.icon().new_ui_path(), &IconHints::int_ui(t.is_dark), 16.0, scale).size(16.0, 16.0).role("image").label(kind.name());
    // Icon action buttons are 24 points square, 2 apart.
    let n = icon_actions.len() as f32;
    let icons_width = if icon_actions.is_empty() { 0.0 } else { n * 24.0 + (n - 1.0) * 2.0 };
    let half_end = m.padding.end / 2.0;
    let reserved = if icon_actions.is_empty() { 0.0 } else { icons_width + half_end + SPACING };
    // Jewel's `Column` places its texts at the start, each as wide as its words.
    let mut words = col().pr(reserved).items_start();
    if let Some(title) = title {
        let bold = super::theme::TextStyle { font_weight: 700.0, ..t.default_text_style.clone() };
        words = words.child(super::wrapping::wrapping_text(&bold, scale, title).color(t.content_color)).child(row().h(SPACING));
    }
    words = words.child(super::wrapping::wrapping_text(&t.default_text_style, scale, message.into()).color(t.content_color));
    let mut column = col().grow(1.0).w(0.0).child(words);
    if !links.is_empty() {
        // Jewel's action row always lays out its "More" dropdown link, 16 points tall, even when it
        // hides it, so the row is at least 16 points tall and the links are centred in it.
        let mut row_of_links = row().flex_wrap().gap(16.0).min_h(MORE_HEIGHT).center_y();
        row_of_links = row_of_links.children(link_actions(s, t, icons, scale, links, more));
        column = column.child(row().h(SPACING)).child(row_of_links);
    }
    let body = row().w_full().items_start()
        .child(row().size(16.0, 16.0).center().child(icon))
        .child(row().w(SPACING))
        .child(column);
    let end = if icon_actions.is_empty() { m.padding.end } else { 0.0 };
    let mut b = col().radius(m.corner_size).border(m.border_width, c.border).fill(c.background).clip_rounded(m.corner_size)
        .pl(m.padding.start).pr(end).pt(m.padding.top).pb(m.padding.bottom).child(body);
    if !icon_actions.is_empty() {
        let mut icon_row = row().gap(2.0);
        for i in icon_actions { icon_row = icon_row.child(icon_action(s, t, icons, scale, i)); }
        // Jewel places them half the top padding from the top and half the end padding from the end
        // of the banner; Rune pins inside the padding box, which starts at the banner's edge.
        b = b.child(icon_row.pin(None, Some(m.padding.top / 2.0), Some(half_end), None));
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;

    #[test]
    fn each_kind_takes_its_own_colours_and_icon() {
        let t = Theme::light();
        assert_eq!(BannerKind::Warning.style(&t.default_banner).colors.border, t.palette.yellow(6));
        assert_eq!(BannerKind::Information.icon(), AllIconsKeys::General::BalloonInformation);
        assert_eq!(BannerKind::Success.icon(), AllIconsKeys::Debugger::ThreadStates::Idle);
    }

    /// Three link actions show; a fourth makes Jewel keep two and put the rest behind "More".
    #[test]
    fn more_than_three_links_show_two() {
        assert_eq!((visible_links(2), visible_links(3), visible_links(4), visible_links(6)), (2, 3, 2, 2));
    }

    struct Rows { ix: crate::ruwel::Ix, icons: Icons, resumed: [u32; 2], closed: [u32; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
    }

    /// Banners built from rows, each action capturing its row's index (#442): a click on a link or
    /// an icon action acts on its own row only, in a default banner and in an inline one.
    #[test]
    fn actions_capture_their_row() {
        fn rows_view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = rune::col().padding(8.0).gap(8.0);
            for (r, (link_key, close_key)) in [("resume_0", "close_0"), ("resume_1", "close_1")].into_iter().enumerate() {
                let links = [BannerLink::new(link_key, "Resume", move |s: &mut Rows| s.resumed[r] += 1)];
                let close = [BannerIcon::new(close_key, "Close", AllIconsKeys::General::Close, move |s: &mut Rows| s.closed[r] += 1)];
                let b = if r == 0 { default_banner(s, &t, &s.icons, 2.0, BannerKind::Information, "Paused.", &links, None, &close) }
                    else { inline_banner(s, &t, &s.icons, 2.0, BannerKind::Information, None, "Paused.", &links, None, &close) };
                c = c.child(b.w(360.0));
            }
            c
        }
        let s = Rows { ix: crate::ruwel::Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), resumed: [0; 2], closed: [0; 2] };
        let mut rt = crate::ruwel::fonts::runtime(s, rows_view, (400.0, 200.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        for (k, t0) in [("resume_1", 0.1), ("close_0", 0.3)] {
            let (x, y) = rt.find(k).unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(t0);
            rt.pointer_up(x, y);
            rt.frame(t0 + 0.1);
        }
        assert_eq!((rt.state.resumed, rt.state.closed), ([0, 1], [1, 0]));
    }

    /// The icon alone says what kind of message it is, so a screen reader gets its name (#410).
    #[test]
    fn the_icon_says_the_kind_to_a_screen_reader() {
        fn view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            let t = Theme::light();
            let kinds = [BannerKind::Information, BannerKind::Success, BannerKind::Warning, BannerKind::Error];
            rune::col().w_full()
                .children(kinds.map(|kind| default_banner(s, &t, &s.icons, 2.0, kind, "Paused.", &[], None, &[]).w_full()))
                .children(kinds.map(|kind| inline_banner(s, &t, &s.icons, 2.0, kind, None, "Paused.", &[], None, &[]).w_full()))
        }
        let s = Rows { ix: crate::ruwel::Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), resumed: [0; 2], closed: [0; 2] };
        let mut rt = crate::ruwel::fonts::runtime(s, view, (400.0, 500.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        fn images(node: &serde_json::Value) -> Vec<String> {
            let own = (node["role"] == "image").then(|| node["name"].as_str().unwrap_or("").to_owned());
            own.into_iter().chain(node["children"].as_array().into_iter().flatten().flat_map(images)).collect()
        }
        assert_eq!(images(&rt.accessibility_value()), ["Information", "Success", "Warning", "Error", "Information", "Success", "Warning", "Error"]);
    }

    /// Jewel's default banner cuts a long message on its one line (#965), so it stays clear of the links.
    #[test]
    fn a_long_message_ends_before_the_links() {
        fn view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            let links = [BannerLink::new("resume", "Resume", |_: &mut Rows| {})];
            let banner = |key: &str, message: &str| default_banner(s, &Theme::light(), &s.icons, 2.0, BannerKind::Warning, message.to_owned(), &links, None, &[]).key(key.to_owned()).w_full();
            rune::col().w_full().child(banner("long", &"The download stopped. ".repeat(9))).child(rune::el().h(8.0))
        }
        fn short(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            rune::col().w_full().child(default_banner(s, &Theme::light(), &s.icons, 2.0, BannerKind::Warning, "The download stopped.", &[], None, &[]).key("long").w_full())
        }
        let open = |view: fn(&Rows, &mut rune::Cx<Rows>) -> El| {
            let s = Rows { ix: crate::ruwel::Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), resumed: [0; 2], closed: [0; 2] };
            let mut rt = crate::ruwel::fonts::runtime(s, view, (400.0, 200.0), rune::Env::new(false, 2.0));
            rt.frame(0.0);
            let elements = rt.elements();
            let message = elements.iter().find(|e| e.text.as_deref().is_some_and(|text| text.starts_with("The download"))).unwrap().rect;
            (message, elements.iter().find(|e| e.key.as_deref() == Some("resume")).map(|e| e.rect), elements.iter().find(|e| e.key.as_deref() == Some("long")).unwrap().rect)
        };
        let ((message, link, banner), (_, _, one_line)) = (open(view), open(short));
        let link = link.unwrap();
        assert!(message[0] + message[2] <= link[0], "{message:?} {link:?}");
        assert!(link[0] + link[2] <= 400.0, "{link:?}");
        assert_eq!(banner[3], one_line[3]);
    }

    /// An icon action's label built at run time names the action (#523), in a default banner and
    /// in an inline one.
    #[test]
    fn an_icon_action_takes_a_label_built_at_run_time() {
        fn view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            let t = Theme::light();
            let file = "notes.md";
            let close = |key| [BannerIcon::new(key, format!("Close {file}"), AllIconsKeys::General::Close, |_: &mut Rows| {})];
            rune::col().padding(8.0).gap(8.0)
                .child(default_banner(s, &t, &s.icons, 2.0, BannerKind::Information, "Paused.", &[], None, &close("close_default")).w(360.0))
                .child(inline_banner(s, &t, &s.icons, 2.0, BannerKind::Information, None, "Paused.", &[], None, &close("close_inline")).w(360.0))
        }
        let s = Rows { ix: crate::ruwel::Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), resumed: [0; 2], closed: [0; 2] };
        let mut rt = crate::ruwel::fonts::runtime(s, view, (400.0, 200.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let name = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.label.clone()).expect(k);
        assert_eq!((name("close_default"), name("close_inline")), ("Close notes.md".to_string(), "Close notes.md".to_string()));
    }

    /// A link and an icon action built with `new_tx` get the transaction (#565): each moves the
    /// focus to a button, which Ruwel records in `Ix`, in a default banner and in an inline one.
    #[test]
    fn tx_actions_get_the_transaction() {
        fn view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            let t = Theme::light();
            let links = |key| [BannerLink::new_tx(key, "Next", |s: &mut Rows, tx: &mut Tx| { s.resumed[0] += 1; tx.focus("target", true) })];
            let icons = |key| [BannerIcon::new_tx(key, "Close", AllIconsKeys::General::Close, |s: &mut Rows, tx: &mut Tx| { s.closed[0] += 1; tx.focus("target", true) })];
            rune::col().padding(8.0).gap(8.0)
                .child(default_banner(s, &t, &s.icons, 2.0, BannerKind::Information, "Paused.", &links("next_default"), None, &icons("close_default")).w(360.0))
                .child(inline_banner(s, &t, &s.icons, 2.0, BannerKind::Information, None, "Paused.", &links("next_inline"), None, &icons("close_inline")).w(360.0))
                .child(crate::ruwel::button(s, &t, "target", "Target", crate::ruwel::ButtonKind::Outlined, true, |_: &mut Rows| {}))
        }
        let s = Rows { ix: crate::ruwel::Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), resumed: [0; 2], closed: [0; 2] };
        let mut rt = crate::ruwel::fonts::runtime(s, view, (400.0, 260.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let mut at = 0.1;
        for (n, k) in ["next_default", "close_default", "next_inline", "close_inline"].into_iter().enumerate() {
            let (x, y) = rt.find(k).expect(k);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(at);
            rt.pointer_up(x, y);
            rt.frame(at + 0.1);
            rt.frame(at + 0.2);
            at += 0.3;
            assert_eq!(rt.state.ix.focused.as_deref(), Some("target"), "after {k}");
            assert_eq!(rt.state.resumed[0] + rt.state.closed[0], n as u32 + 1, "after {k}");
        }
    }

    /// A banner built from the app's data (#587): its links, its icon action and its More link and
    /// menu keyed from a document's id at run time, with more links than the banner shows. The More
    /// menu opens, and its item for a hidden link runs that link's action.
    #[test]
    fn a_banner_keyed_at_run_time() {
        use crate::ruwel::menu::{MenuProps, MenuState, popup_menu};
        use crate::ruwel::menu_position::HorizontalAlignment;
        struct Doc { ix: crate::ruwel::Ix, icons: Icons, id: u32, actions: Vec<String>, open: bool, menu: MenuState, ran: Vec<String> }
        impl HasIx for Doc {
            fn ix(&self) -> &crate::ruwel::Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut crate::ruwel::Ix { &mut self.ix }
        }
        fn links(s: &Doc) -> Vec<BannerLink<Doc>> {
            s.actions.iter().map(|a| { let a2 = a.clone(); BannerLink::new(format!("doc{}_{a}", s.id), a.clone(), move |s: &mut Doc| s.ran.push(a2.clone())) }).collect()
        }
        fn props(s: &Doc) -> MenuProps<Doc> {
            MenuProps { key: format!("doc{}_more_menu", s.id).into(), anchor: format!("doc{}_more", s.id).into(), alignment: HorizontalAlignment::START,
                        focus_anchor_on_close: true, container_key: None, state: |s| &s.menu, state_mut: |s| &mut s.menu,
                        on_dismiss: Rc::new(|s: &mut Doc, _, tx| { s.open = false; crate::ruwel::popup::closed(s, tx) }) }
        }
        fn view(s: &Doc, cx: &mut rune::Cx<Doc>) -> El {
            let t = Theme::light();
            let menu_key = format!("doc{}_more_menu", s.id);
            let more = BannerMore::new(format!("doc{}_more", s.id), |s: &Doc| s.open,
                move |s: &mut Doc| { s.open = true; crate::ruwel::popup::opened(s, menu_key.clone()) }, props(s));
            let close = [BannerIcon::new(format!("doc{}_close", s.id), "Close", AllIconsKeys::General::Close, |s: &mut Doc| s.ran.push("close".into()))];
            let mut root = rune::col().padding(8.0).child(default_banner(s, &t, &s.icons, 2.0, BannerKind::Information, "Paused.", &links(s), Some(&more), &close).w(400.0));
            if s.open { root = root.child(popup_menu(cx, s, &t, &s.icons, props(s), more_entries(&links(s)))) }
            root
        }
        let s = Doc { ix: crate::ruwel::Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), id: 5,
                      actions: ["retry", "logs", "report", "settings"].map(String::from).to_vec(), open: false, menu: MenuState::default(), ran: vec![] };
        let mut rt = crate::ruwel::fonts::runtime(s, view, (480.0, 300.0), rune::Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        assert!(rt.find("doc5_retry").is_some() && rt.find("doc5_logs").is_some(), "the first two links show");
        assert!(rt.find("doc5_report").is_none(), "the third goes in the More menu");
        let mut at = 0.2;
        for k in ["doc5_more", "doc5_settings"] {
            let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no {k}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(at); rt.pointer_up(x, y);
            for i in 0..10 { rt.frame(at + 0.05 + f64::from(i) / 60.0); }
            at += 0.4;
        }
        assert_eq!(rt.state.ran, vec!["settings".to_string()]);
        let (x, y) = rt.find("doc5_close").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(at); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(at + 0.05 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.ran, vec!["settings".to_string(), "close".to_string()]);
    }
}
