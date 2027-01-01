//! An About dialog, which shows what a bug report needs and copies it. See `docs/about.md`.
use rune::{Cx, El, KeyEvent, Tx, col, row};
use ruwel::{
    ButtonKind, HasIx, HasScrolls, Icons, ScrollKeys, Theme,
    button::button_tx,
    dialog::{self, BUTTON_GAP, DialogSpec, dialog_view},
    link::external_link_with_style,
    scrollable_container::{scrollbar_content_safe_padding, vertically_scrollable_container},
    theme::TextStyle,
    wrapping::wrapping_text,
};
use ruwel_app_core::system::SystemInfo;

use crate::texts::fill;

/// The key of the dialog. The other parts have keys that start with it.
pub const ABOUT: &str = "about";
/// The width and the height of the app's icon, in points.
pub const ICON: f32 = 60.0;

const WIDTH: f32 = 480.0;
/// The most height of the text. A longer one scrolls, so that the buttons stay on a small screen.
const TEXT_HEIGHT: f32 = 320.0;

/// What an open About dialog shows. The app keeps it as an `Option`, which is `None` while the dialog is closed.
pub struct About {
    info: SystemInfo,
    links: Vec<(String, String)>,
}

impl About {
    pub fn new(info: SystemInfo) -> Self { Self { info, links: Vec::new() } }

    /// A link below the text. It opens `url` in the browser.
    pub fn link(mut self, label: impl Into<String>, url: impl Into<String>) -> Self { self.links.push((label.into(), url.into())); self }
}

/// [`SystemInfo::collect`], with the versions of Ruwel and Rune.
pub fn system_info(app: impl Into<String>, version: impl Into<String>) -> SystemInfo {
    SystemInfo::collect(app, version).library("Ruwel", ruwel::VERSION).library("Rune", env!("RUNE_REVISION"))
}

/// Opens the dialog, from the handler of a menu item or a button.
pub fn open<S: HasIx>(s: &mut S, about: About, get_mut: impl Fn(&mut S) -> &mut Option<About>) {
    *get_mut(s) = Some(about);
    dialog::opened(s, ABOUT);
}

/// The dialog, for the root of the window, or `None` while it is closed. `icon` is [`ICON`] points wide and high.
pub fn about_dialog<S: HasIx + HasScrolls + 'static>(
    s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, icon: Option<El>,
    get: impl Fn(&S) -> &Option<About> + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut Option<About> + Copy + 'static,
) -> Option<El> {
    let title = fill(&t.texts.app.about.title, &[("app", &get(s).as_ref()?.info.app)]);
    let close = move |s: &mut S, tx: &mut Tx| { *get_mut(s) = None; dialog::closed(s, tx) };
    let copy = move |s: &mut S, tx: &mut Tx| {
        if let Some(about) = get(s) { tx.copy(about.info.to_string()) }
        close(s, tx)
    };
    let on_key = move |s: &mut S, k: &KeyEvent, tx: &mut Tx| {
        if !k.is_command('c') { return false }
        // The dialog keeps the key from Rune, which would copy the selected text.
        match tx.text_selection().map(|selected| selected.text().to_owned()) {
            Some(selected) => tx.copy(selected),
            None => copy(s, tx),
        }
        true
    };
    let theme = t.clone();
    let (theme_of_buttons, icons) = (t.clone(), icons.clone());
    let body = move |s: &S, cx: &Cx<S>| {
        let (t, scale) = (&theme, cx.env().scale);
        // It can be closed already: Rune's own host builds this after the window's view.
        let Some(About { info, links }) = get(s) else { return row() };
        let name = TextStyle { font_weight: 700.0, ..t.typography.h3_text_style };
        let rows: Vec<String> = info.rows().iter().map(|(label, value)| format!("{label}: {value}")).collect();
        let links = links.iter().enumerate().map(|(i, (label, url))| {
            let url = url.clone();
            external_link_with_style(s, t, &t.link, &icons, scale, format!("{ABOUT}.link{i}"), label.clone(), true, move |_: &mut S, tx: &mut Tx| { let _ = tx.open_url(&url); })
        });
        let bar = t.scrollbar.system_style(cx);
        let keys = ScrollKeys { container: "about.scroll".into(), content: "about.scroll.content".into(), scrollbar: "about.scroll.bar".into() };
        let lines = col().w_full().pr(scrollbar_content_safe_padding(&bar))
            .child(wrapping_text(&t.default_text_style, scale, rows.join("\n")).key(format!("{ABOUT}.info")).color(t.content_color).selectable(true).trailing_space_on_double_click(false));
        let height = cx.layout_size(&keys.content).map_or(TEXT_HEIGHT, |size| size[1].min(TEXT_HEIGHT));
        let report = vertically_scrollable_container(s, cx, t, scale, keys, &bar, lines).w_full().h(height);
        let text = col().grow(1.0).min_w(0.0).gap(10.0).items_start()
            .child(wrapping_text(&name, scale, format!("{} {}", info.app, info.version)).key(format!("{ABOUT}.name")).color(t.content_color))
            .child(report)
            .children(links);
        row().w_full().gap(24.0).items_start().on_key(on_key)
            .children(icon.clone().map(|icon| icon.a11y_hidden()))
            .child(text)
    };
    let buttons = move |s: &S, _: &Cx<S>| { let t = &theme_of_buttons; vec![row().gap(BUTTON_GAP).on_key(on_key)
        .child(button_tx(s, t, format!("{ABOUT}.close"), t.texts.app.about.close.clone(), ButtonKind::Outlined, true, close))
        .child(button_tx(s, t, format!("{ABOUT}.copy"), t.texts.app.about.copy_and_close.clone(), ButtonKind::Default, true, copy).autofocus().default_button())] };
    Some(dialog_view(s, cx, t, DialogSpec::new(ABOUT, title, WIDTH), close, body, buttons))
}
