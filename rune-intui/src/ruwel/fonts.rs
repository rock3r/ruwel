//! The fonts Ruwel draws with: the Inter faces that Jewel's Int UI standalone ships, so Ruwel's
//! text has Jewel's advances and kerning (#172), and the JetBrains Mono of its editor text style. Rune bundles a later Inter (4.001) whose advances
//! are the same but which lacks some of the kerning pairs of Jewel's (4.000): "Settings" at Inter 13
//! is 50.09 points in it and 49.78 in Jewel's, a device pixel wider at 2x. The faces
//! are in `embedded/fonts`, where `tools/embed_assets.py` puts them from the Jewel JAR.
//!
//! Give every Rune app and runtime these fonts: an app comes from [`app`], and a headless runtime
//! from [`runtime`]. Both also set what Compose does and
//! Rune doesn't by default: glyph pens on Skia's quarter pixels, where Rune's CoreText modes floor
//! them to half pixels at Inter 13 and 2x (#449); text widths in whole device pixels and Unicode's
//! line breaks ([`compose_text`]); gradients without dithering (`Runtime::set_dither`); and no focus after its
//! element leaves ([`app_view`](super::app_view)).
//!
//! Both families are under the SIL Open Font License 1.1: `rune-intui/fonts/Inter-LICENSE.txt` and
//! `rune-intui/fonts/JetBrainsMono-LICENSE.txt`, which go with any build that embeds them. Rune's text measuring follows the last text system made
//! in the process, so a runtime with the built-in fonts would move the others' measurements.
use rune::text::TextSystem;
use rune::{Cx, El, Env, Runtime};

include!("../../embedded/fonts.rs");

/// The version string of the Inter that Jewel 0.42.0-263.7307.200 ships (its `name` table, ID 5).
pub const JEWEL_INTER_VERSION: &str = "Version 4.000;git-a52131595";

/// A font's version string: its `name` table record 5 for the Windows platform (UTF-16BE), or None
/// when the file has none.
pub fn version(font: &[u8]) -> Option<String> {
    let u16_at = |i: usize| font.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let u32_at = |i: usize| font.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let tables = u16_at(4)? as usize;
    let name = (0..tables).map(|t| 12 + 16 * t).find(|&r| font.get(r..r + 4) == Some(b"name"))?;
    let base = u32_at(name + 8)? as usize;
    let (count, strings) = (u16_at(base + 2)? as usize, base + u16_at(base + 4)? as usize);
    (0..count).map(|i| base + 6 + 12 * i).find_map(|r| {
        (u16_at(r)? == 3 && u16_at(r + 6)? == 5).then_some(())?;
        let (len, off) = (u16_at(r + 8)? as usize, u16_at(r + 10)? as usize);
        let units: Vec<u16> = font.get(strings + off..strings + off + len)?.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16(&units).ok()
    })
}

/// Rune's sans and mono families: Jewel's Inter, and the JetBrains Mono of its editor text style.
pub const FAMILIES: (&str, &str) = ("Inter", "JetBrains Mono");

/// The ligatures of code, as Compose draws them: JetBrains Mono joins `->`, `!=` or `</` with its
/// contextual alternates. Rune turns ligatures off in its mono family, so a text in the editor's font
/// asks for them (#789): all of it with `El::font_features`, which lets lines out of view wait,
/// or part of it on a span.
pub(crate) const CODE_LIGATURES: [([u8; 4], u16); 3] = [(*b"liga", 1), (*b"clig", 1), (*b"calt", 1)];

/// A text system with Jewel's Inter and JetBrains Mono faces, its glyph pens on Skia's quarter
/// pixels as Compose draws them (#449). An app gets the same from `App::skia_pens(true)`. It
/// also sizes and wraps texts as Compose does ([`compose_text`]).
pub fn text_system() -> TextSystem {
    compose_text();
    let mut text = TextSystem::new(JEWEL_FONTS, FAMILIES);
    text.set_skia_pens(true);
    text
}

/// Sizes every text to whole device pixels, as Compose rounds a paragraph's width up
/// (`ceil(width)`), where Rune rounds up to a 64th of one as Chromium does. And breaks lines by
/// Unicode's rules, as Compose does, where Rune has Chromium's table for ASCII: a path wraps after
/// a `/`, and `UTF-8` stays whole (#792). It holds for the
/// whole process, so every Ruwel app and runtime calls it before it lays out text: [`app`],
/// [`text_system`] (and so [`runtime`]) and the fixtures' specs. A test that measures text on a
/// bare `rune::Runtime::new` gets whichever setting the process has: give it [`runtime`] instead.
pub fn compose_text() {
    rune::text::set_whole_pixel_widths(true);
    rune::text::set_unicode_line_breaks(true);
}

/// `spec` with Jewel's fonts, when the app gave no font files, and with their families, when the app left Rune's.
fn with_fonts<S: 'static>(mut spec: rune::AppSpec<S>) -> rune::AppSpec<S> {
    const RUNES: (&str, &str) = ("Inter", "ui-monospace");
    if spec.fonts.is_empty() {
        spec.fonts = JEWEL_FONTS;
        if spec.families == RUNES { spec.families = FAMILIES }
    }
    spec
}

/// `rune::App::new(spec)` with everything Ruwel needs from Rune to draw and behave as Jewel:
/// Jewel's fonts, when `spec` has none of its own ([`JEWEL_FONTS`], [`FAMILIES`]),
/// glyph pens on Skia's quarter pixels (`App::skia_pens(true)`), whole-pixel text widths and
/// Unicode's line breaks ([`compose_text`]), gradients without dithering (`App::dither(false)`), and no
/// focus after its element leaves ([`app_view`](super::app_view)). While a program can drive the app, the title says so
/// ([`automation`](super::automation)). Rune's own popup host shows its popups ([`shared_popup::connect`](super::shared_popup::connect)).
/// Start every Ruwel app with it, or do the same on an `App` built another way.
pub fn app<S: 'static>(spec: rune::AppSpec<S>) -> rune::App<S> { super::shared_popup::connect(app_with_patches(spec)) }

/// [`app`] with the popups of Ruwel's patches to Rune. Only for what still compares them with Rune's own host, or with Jewel. It goes
/// with the patches (#1113).
#[doc(hidden)]
pub fn app_with_patches<S: 'static>(spec: rune::AppSpec<S>) -> rune::App<S> {
    compose_text();
    let spec = rune::AppSpec { title: super::automation::title(spec.title), ..spec };
    app_as_it_is(rune::AppSpec { view: super::app_view::with_setup(spec.view), ..spec })
}

/// [`app`], with the view as it is.
fn app_as_it_is<S: 'static>(spec: rune::AppSpec<S>) -> rune::App<S> {
    super::shared_popup::disconnect::<S>();
    super::release::listen(rune::App::new(with_fonts(spec)).skia_pens(true).dither(false))
}

/// `Runtime::new` with Jewel's faces instead of Rune's built-in fonts. Focus whose element leaves
/// goes nowhere, as in Compose. Gradients have no dithering, as Compose draws them. It stands in for a native popup host, as the parity runs do
/// (`popup::headless_host`): Ruwel's popups are always native windows, placed on a virtual screen
/// around the window.
///
/// [`app`] uses Rune's own popup host, and this doesn't. Ruwel keeps which one it is for each type of state, and the last app or runtime
/// decides. So don't go on with an app of [`app`] after you made a runtime here with the same type of state.
pub fn runtime<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El, viewport: (f32, f32), env: Env) -> Runtime<S> {
    compose_text();
    let mut rt = super::app_view::runtime(state, view, viewport, env, app_as_it_is);
    super::popup::headless_host(&mut rt);
    rt
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::popup::{PopupHandlers, PopupPlacement, PopupProperties, popup_view};
    use crate::ruwel::{HasIx, Ix};
    use rune::{Align, AppSpec, Side, col, el};

    /// A test can open its app and also make a runtime of the same type of state. Each shows its popups.
    #[test]
    fn a_runtime_shows_its_popup_after_an_app_with_the_same_type_of_state() {
        #[derive(Default)]
        struct State { ix: Ix, closed: bool, picked: bool }
        impl HasIx for State {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &State, cx: &mut Cx<State>) -> El {
            let place = PopupPlacement::Anchored { anchor: "opener".into(), side: Side::Bottom, align: Align::Start, gap: 0.0 };
            let popup = (!s.closed).then(|| popup_view(s, cx, "popup", PopupProperties::FOCUSABLE, PopupHandlers::dismiss(|s: &mut State, _| s.closed = true), place,
                |_, _| el().key("item").size(50.0, 30.0).on_press(|s: &mut State| s.picked = true)));
            col().w_full().h_full().child(el().key("opener").size(40.0, 20.0)).children(popup)
        }
        let size = (200.0, 100.0);
        let mut app = app(AppSpec::new("app", size, State::default, view)).headless_runtime(size, Env::default());
        app.frame(1.0 / 60.0);
        let mut rt = runtime(State::default(), view, size, Env::default());
        let mut click = |x, y| { for _ in 0..4 { rt.frame(1.0 / 60.0); } rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); for _ in 0..4 { rt.frame(1.0 / 60.0); } (rt.state.picked, rt.state.closed) };
        assert_eq!(click(20.0, 35.0), (true, false), "a click in the popup");
        assert_eq!(click(150.0, 80.0), (true, true), "a click outside it");
    }

    #[test]
    fn an_app_without_fonts_gets_jewels() {
        let spec = || rune::AppSpec::new("App", (100.0, 100.0), || (), |_: &(), _: &mut Cx<()>| rune::el());
        let plain = with_fonts(spec());
        assert_eq!((plain.fonts.len(), plain.families), (JEWEL_FONTS.len(), FAMILIES));
        // The choice of the app stays.
        let own = with_fonts(rune::AppSpec { fonts: &JEWEL_FONTS[..1], families: ("Mine", "Mono"), ..spec() });
        assert_eq!((own.fonts.len(), own.families), (1, ("Mine", "Mono")));
        assert_eq!(with_fonts(rune::AppSpec { families: ("Mine", "Mono"), ..spec() }).families, ("Mine", "Mono"));
    }

    /// Jewel's Inter kerns "Settings" as Compose draws it: 100 device pixels at 2x for Inter 13,
    /// where Rune's built-in Inter gives 101.
    /// Every face is the Inter release Jewel ships.
    #[test]
    fn the_faces_are_jewels_inter() {
        for face in JEWEL_INTER { assert_eq!(version(face).as_deref(), Some(JEWEL_INTER_VERSION)); }
    }

    #[test]
    fn settings_is_as_wide_as_in_compose() {
        let _families = rune::text::with_families(FAMILIES.0, FAMILIES.1);
        let _text = text_system();
        let (w, _) = rune::text::measure("Settings", &[], rune::TextStyle::new(26.0, 400.0), None);
        assert_eq!(w, 100.0, "Inter 13 at 2x");
    }

    /// The lines of a text with a URL, as Compose wraps it in Jewel at Inter 13 in 296 points (#792).
    #[test]
    fn a_url_wraps_after_a_slash_as_in_compose() {
        let _families = rune::text::with_families(FAMILIES.0, FAMILIES.1);
        let _text = text_system();
        let source = "A long one wraps: https://example.com/guide/getting-started/with-the-renderer";
        let lines = rune::text::measure_lines_styled(source, &[], rune::TextStyle::new(13.0, 400.0), Some(296.0), Default::default());
        let lines: Vec<&str> = lines.into_iter().map(|(range, _)| &source[range]).collect();
        assert_eq!(lines, ["A long one wraps: https://example.com/guide/", "getting-started/with-the-renderer"]);
    }

    /// Each r of "rrrrrrrr" at Inter 13 and 2x draws where Skia puts it: the mask and pixel of a
    /// lone r whose pen is the run's pen on Skia's quarter pixels ((x + 1/8) * 4, floored). With
    /// Rune's CoreText pens, which floor to half pixels at 26 ppem, some r land a quarter or half
    /// a pixel left, as the glyph_offsets fixture measured (#449).
    #[test]
    fn glyph_pens_sit_on_skias_quarter_pixels() {
        let _families = rune::text::with_families(FAMILIES.0, FAMILIES.1);
        let mut text = text_system();
        let style = rune::TextStyle::new(13.0, 400.0);
        let run = text.run_layout(&rune::text::Run::new("rrrrrrrr"), style, 2.0);
        let lone = text.run_layout(&rune::text::Run::new("r"), style, 2.0);
        let quad = |text: &mut TextSystem, run: &rune::text::RunLayout, at: usize, x: f32| {
            let mut out = Vec::new();
            text.glyphs_in(run, at, 2.0, [x, 0.0], &mut out);
            assert_eq!(out.len(), 1);
            (out[0].rect, out[0].uv)
        };
        let mut off_quarter = 0;
        for at in 0..8 {
            let pen = run.x(at).unwrap();
            let skia = ((pen + 0.125) * 4.0).floor() / 4.0;
            if skia != (pen * 2.0).floor() / 2.0 { off_quarter += 1; }
            assert_eq!(quad(&mut text, &run, at, 0.0), quad(&mut text, &lone, 0, skia), "r {at} at pen {pen} px");
        }
        assert!(off_quarter >= 2, "the run has pens where Skia's quarters and CoreText's halves differ");
    }
}
