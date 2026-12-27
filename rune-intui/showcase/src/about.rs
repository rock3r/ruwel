//! The showcase's About page (#394): the About dialog of the showcase itself. Jewel has none. The web build and hot
//! reload have `about_missing.rs` in its place.
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button};
use ruwel_app::about::{self, About, ICON, about_dialog, system_info};
use rune::{Cx, El, col, row, text};

#[derive(Default)]
pub struct AboutPage(Option<About>);

pub fn watch_gpu<S: 'static>(app: rune::App<S>) -> rune::App<S> { ruwel_app_core::system::watch_gpu(app) }

pub fn open<S: HasIx>(s: &mut S, get_mut: impl Fn(&mut S) -> &mut AboutPage) {
    let about = About::new(system_info("Ruwel showcase", env!("CARGO_PKG_VERSION")))
        .link("IntelliJ Platform UI Guidelines", "https://plugins.jetbrains.com/docs/intellij/ui-guidelines-welcome.html");
    about::open(s, about, |s| &mut get_mut(s).0);
}

pub fn page<S: HasIx>(s: &S, t: &Theme, get_mut: impl Fn(&mut S) -> &mut AboutPage + Copy + 'static) -> El {
    let caption = "What a bug report needs to know about this app and this computer. The dialog shows all that it copies.";
    col().w_full().gap(12.0)
        .child(text(caption).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info).wrap())
        .child(row().child(button(s, t, "ab_open", "About Ruwel showcase", ButtonKind::Outlined, true, move |s: &mut S| open(s, get_mut))))
}

pub fn popup<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &AboutPage + Copy + 'static,
                                 get_mut: impl Fn(&mut S) -> &mut AboutPage + Copy + 'static) -> Option<El> {
    let icon = icons.icon("app/ruwel.svg", t.is_dark, ICON, cx.env().scale);
    about_dialog(s, cx, t, icons, Some(icon), move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)
}
