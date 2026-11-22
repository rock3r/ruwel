//! HorizontalProgressBar (Jewel's `LinearProgressBar.kt`, styled by `theme.horizontal_progress_bar`):
//! a track with a filled part that shows how far a task has gone.
//!
//! As Jewel's: a box at least `min_height` tall, clipped to a fully rounded shape, that draws the
//! track colour, then the progress colour from the start edge over `progress` of its width, as a
//! rounded rectangle with the same corner. Jewel gives the bar no semantics, so accessibility tools
//! do not see it, and neither do they see Ruwel's. The caller gives the bar its width, as Jewel's
//! takes it from its modifier: `.w(...)`, or `.w_full()` to fill the parent (`fillMaxWidth()`).
//!
//! IndeterminateHorizontalProgressBar draws the track, then a horizontal gradient from the base
//! colour to the highlight colour over `indeterminate_highlight_width`, mirrored to repeat
//! (Compose's `TileMode.Mirror`), starting at `x = width_of_highlight x progress`, where progress
//! runs from 0 to 2 once every `indeterminate_cycle_duration`, at a constant speed. Jewel reads the
//! progress from an infinite transition. Ruwel's bar moves by itself too, with no clock or poll from
//! the app: the gradient is drawn on a strip two highlight widths wider than the bar, that starts
//! two widths left of it and that a Rune loop (`El::looping`, `LoopSpec::slide` on a linear curve)
//! slides two widths to the right once a cycle. The pattern repeats every two widths, so the strip
//! shows the same colours as Jewel's bar at each moment. Rune steps the loop on its own animation
//! clock (the virtual clock headless, so a run is deterministic) and sleeps it while the bar is off
//! screen, while the window is hidden and while frozen by `El::time_scale(0.0)` or
//! `Cx::time_scale(0.0)`; under Reduce Motion it holds the middle of the sweep.
//! [`indeterminate_horizontal_progress_bar_at`] draws one given moment instead, for tests and the
//! parity fixture.
//!
//! The indeterminate bar takes a width, or fills its parent with
//! [`indeterminate_horizontal_progress_bar_filling`], which reads the width it was laid out at.
//!
//! Jewel takes the highlight width's dp value as pixels (`highlightWidth.value` in the draw scope),
//! so the highlight is 140 pixels wide on every display: 70 points at 2x. Ruwel does the same, with
//! the display scale (#168).
use super::Theme;
use rune::{Easing, El, LoopSpec, el, row};

/// A Jewel `HorizontalProgressBar` at `progress`, from 0 to 1 (values outside are clamped). Give it
/// a width with `.w(...)` or let its parent stretch it.
pub fn horizontal_progress_bar(t: &Theme, progress: f32) -> El {
    let style = &t.horizontal_progress_bar;
    let (m, c) = (&style.metrics, &style.colors);
    let p = progress.clamp(0.0, 1.0);
    let h = m.min_height;
    let radius = m.corner_size.resolve(h, h);
    // The filled part and the rest share the width in the ratio p : 1 - p, from a zero basis.
    let mut bar = row().h(h).radius(radius).clip_rounded(radius).fill(c.track);
    if p > 0.0 { bar = bar.child(el().w(0.0).grow(p).h(h).radius(radius).fill(c.progress)); }
    if p < 1.0 { bar = bar.child(el().w(0.0).grow(1.0 - p).h(h)); }
    bar
}

/// The gradient stops of Jewel's indeterminate highlight on a bar `width` points wide, `elapsed_ms`
/// after it appeared, at `scale` pixels a point: the colour at each point where the mirrored pattern
/// turns, and at both ends, as fractions of the width. The pattern runs from the base colour at `x`
/// to the highlight at `x + w` and back to the base at `x + 2w`, and repeats in both directions.
/// `w` is the highlight width in pixels, as Jewel draws it, so `w / scale` points.
pub fn indeterminate_stops(t: &Theme, width: f32, elapsed_ms: f64, scale: f32) -> Vec<(f32, rune::Color)> {
    let style = &t.horizontal_progress_bar;
    // In pixels, as Jewel draws it: a Jewel bug that Ruwel copies (docs/JEWEL_FINDINGS.md, "The
    // indeterminate progress bar's highlight is 140 pixels wide on every display").
    let (w, c) = (style.metrics.indeterminate_highlight_width / scale, &style.colors);
    let cycle = style.indeterminate_cycle_duration as f64;
    // Jewel's animated progress: 0 to 2 over one cycle, then it restarts.
    // A cycle of 0 or less stands still at the start.
    let progress = if cycle > 0.0 && elapsed_ms.is_finite() { (2.0 * (elapsed_ms.rem_euclid(cycle) / cycle)) as f32 } else { 0.0 };
    let x = w * progress;
    // The colour at position p: t is how far p is from the nearest base point, as a fraction of w.
    let at = |p: f32| -> rune::Color {
        let phase = ((p - x) / w).rem_euclid(2.0);
        let t = if phase <= 1.0 { phase } else { 2.0 - phase };
        mix_srgb(c.indeterminate_base, c.indeterminate_highlight, t)
    };
    let mut stops = vec![(0.0, at(0.0))];
    // Every turning point of the pattern inside the bar.
    let first = ((0.0 - x) / w).ceil() as i32;
    let last = ((width - x) / w).floor() as i32;
    for k in first..=last {
        let p = x + k as f32 * w;
        if p > 0.0 && p < width { stops.push((p / width, at(p))); }
    }
    stops.push((1.0, at(width)));
    stops
}

/// `t` of the way from `a` to `b` in sRGB, as Compose interpolates a gradient (Rune's `Color::mix`
/// works in linear light). The ends are exactly `a` and `b`.
fn mix_srgb(a: rune::Color, b: rune::Color, t: f32) -> rune::Color {
    if t <= 0.0 { return a }
    if t >= 1.0 { return b }
    let ch = |c: rune::Color| {
        let h = c.hex();
        let h = h.trim_start_matches('#');
        let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(255) as f32;
        [v(0), v(2), v(4), if h.len() >= 8 { v(6) } else { 255.0 }]
    };
    let (x, y) = (ch(a), ch(b));
    let m = |i: usize| (x[i] + (y[i] - x[i]) * t).round() as u8;
    rune::color::hex(&format!("#{:02X}{:02X}{:02X}{:02X}", m(0), m(1), m(2), m(3))).unwrap_or(a)
}

/// A Jewel `IndeterminateHorizontalProgressBar` `width` points wide, on a display of `scale` pixels
/// a point (`cx.env().scale`), that moves by itself from the moment it appears.
pub fn indeterminate_horizontal_progress_bar(t: &Theme, width: f32, scale: f32) -> El {
    indeterminate_strip(t, row().w(width), width, scale)
}

/// [`indeterminate_horizontal_progress_bar`] as wide as its parent gives it, as Jewel's bar with
/// `Modifier.fillMaxWidth()` (#564). The highlight's pattern and its sweep depend on the width, so
/// the bar is keyed `key` and reads the width it was laid out at (`rune::memo::layout_size`): until
/// its first layout it draws the track alone, and it follows the parent as it resizes.
pub fn indeterminate_horizontal_progress_bar_filling(t: &Theme, key: impl Into<super::UiKey>, scale: f32) -> El {
    let key: super::UiKey = key.into();
    let bar = row().key(key.as_str()).w_full();
    match rune::memo::layout_size(&key).map(|[w, _]| w).filter(|w| *w > 0.0) {
        Some(width) => indeterminate_strip(t, bar, width, scale),
        None => {
            let style = &t.horizontal_progress_bar;
            let h = style.metrics.min_height;
            let radius = style.metrics.corner_size.resolve(h, h);
            bar.h(h).radius(radius).clip_rounded(radius).fill(style.colors.track)
        }
    }
}

/// The indeterminate bar on `bar`, which has its width: the track, and the sliding strip for a bar
/// `width` points wide.
fn indeterminate_strip(t: &Theme, bar: El, width: f32, scale: f32) -> El {
    let style = &t.horizontal_progress_bar;
    let h = style.metrics.min_height;
    let radius = style.metrics.corner_size.resolve(h, h);
    let bar = bar.h(h).radius(radius).clip_rounded(radius).fill(style.colors.track);
    let Some(spec) = indeterminate_loop(t, width, scale) else {
        return bar.linear_gradient(std::f32::consts::FRAC_PI_2, indeterminate_stops(t, width, 0.0, scale))
    };
    // Two highlight widths: one period of the mirrored pattern.
    let period = 2.0 * style.metrics.indeterminate_highlight_width / scale;
    let strip = el().w(width + period).h(h).absolute(-period, 0.0).pixel_snap(false)
        .linear_gradient(std::f32::consts::FRAC_PI_2, indeterminate_stops(t, width + period, 0.0, scale)).looping(spec);
    bar.child(strip)
}

/// The loop that moves the indeterminate bar's strip, `width + 2w` points wide: `2w` to the right,
/// at a constant speed, once every `indeterminate_cycle_duration`. None for a cycle of 0 or less,
/// which draws the first moment.
pub fn indeterminate_loop(t: &Theme, width: f32, scale: f32) -> Option<LoopSpec> {
    let style = &t.horizontal_progress_bar;
    let period = 2.0 * style.metrics.indeterminate_highlight_width / scale;
    (style.indeterminate_cycle_duration > 0 && period > 0.0 && width > 0.0).then(|| {
        LoopSpec::slide(style.indeterminate_cycle_duration as f64 / 1000.0, [0.0, 0.0], [period / (width + period), 0.0])
            .easing(Easing::LINEAR)
    })
}

/// [`indeterminate_horizontal_progress_bar`] as it looks `elapsed_ms` after it appeared, standing
/// still.
pub fn indeterminate_horizontal_progress_bar_at(t: &Theme, width: f32, elapsed_ms: f64, scale: f32) -> El {
    let m = &t.horizontal_progress_bar.metrics;
    let h = m.min_height;
    let radius = m.corner_size.resolve(h, h);
    let stops = indeterminate_stops(t, width, elapsed_ms, scale);
    row().w(width).h(h).radius(radius).clip_rounded(radius).fill(t.horizontal_progress_bar.colors.track)
        .linear_gradient(std::f32::consts::FRAC_PI_2, stops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_takes_the_themes_colours_and_a_4_point_pill() {
        let (l, d) = (Theme::light(), Theme::dark());
        let s = &l.horizontal_progress_bar;
        assert_eq!((s.colors.track, s.colors.progress), (l.palette.gray(11), l.palette.blue(4)));
        assert_eq!((d.horizontal_progress_bar.colors.track, d.horizontal_progress_bar.colors.progress), (d.palette.gray(4), d.palette.blue(7)));
        assert_eq!(s.metrics.min_height, 4.0);
    }

    /// At the start the pattern begins with the base colour at the left edge and reaches the
    /// highlight 140 points in; half a cycle later it has moved one highlight width to the right.
    #[test]
    fn the_indeterminate_highlight_moves_one_width_per_half_cycle() {
        let t = Theme::light();
        let c = &t.horizontal_progress_bar.colors;
        let start = indeterminate_stops(&t, 280.0, 0.0, 1.0);
        assert_eq!(start[0], (0.0, c.indeterminate_base));
        assert!(start.iter().any(|&(f, col)| (f - 0.5).abs() < 1e-6 && col == c.indeterminate_highlight), "{start:?}");
        let half = indeterminate_stops(&t, 280.0, 400.0, 1.0);
        assert_eq!(half[0], (0.0, c.indeterminate_highlight), "{half:?}");
        assert!(half.iter().any(|&(f, col)| (f - 0.5).abs() < 1e-6 && col == c.indeterminate_base), "{half:?}");
        // A full cycle (800 ms) moves it two widths, back to the same colours.
        assert_eq!(indeterminate_stops(&t, 280.0, 800.0, 1.0), start);
    }

    /// Jewel draws the highlight 140 pixels wide on every display, so at 2x it is 70 points wide
    /// and half a cycle moves it 70 points.
    #[test]
    fn the_indeterminate_highlight_is_140_pixels_wide_at_any_scale() {
        let t = Theme::light();
        let c = &t.horizontal_progress_bar.colors;
        let start = indeterminate_stops(&t, 280.0, 0.0, 2.0);
        for f in [0.25, 0.75] { assert!(start.iter().any(|&(p, col)| (p - f).abs() < 1e-6 && col == c.indeterminate_highlight), "{f}: {start:?}"); }
        assert!(start.iter().any(|&(p, col)| (p - 0.5).abs() < 1e-6 && col == c.indeterminate_base), "{start:?}");
        let half = indeterminate_stops(&t, 280.0, 400.0, 2.0);
        assert_eq!(half[0], (0.0, c.indeterminate_highlight), "{half:?}");
        assert!(half.iter().any(|&(p, col)| (p - 0.25).abs() < 1e-6 && col == c.indeterminate_base), "{half:?}");
    }

    /// The filling bar is as wide as its parent, and its strip is sized for that width, also after the
    /// parent resizes (#564).
    #[test]
    fn the_filling_bar_takes_its_parents_width() {
        struct S { w: f32 }
        fn view(s: &S, cx: &mut rune::Cx<S>) -> El {
            let t = Theme::light();
            rune::col().w_full().h_full().items_start()
                .child(rune::col().w(s.w).child(indeterminate_horizontal_progress_bar_filling(&t, "bar", cx.env().scale)))
        }
        let mut rt = crate::ruwel::fonts::runtime(S { w: 300.0 }, view, (400.0, 100.0), rune::Env::new(false, 2.0));
        let period = 2.0 * Theme::light().horizontal_progress_bar.metrics.indeterminate_highlight_width / 2.0;
        for w in [300.0, 180.0] {
            rt.update(|s, tx| { tx.instant(); s.w = w });
            rt.frame(0.0);
            rt.frame(0.0);
            let els = rt.elements();
            let bar = els.iter().find(|e| e.key.as_deref() == Some("bar")).expect("bar");
            assert_eq!(bar.rect[2], w);
            let strip = els.iter().find(|e| e.loop_phase.is_some()).expect("the sliding strip");
            assert!((strip.rect[2] - (w + period)).abs() < 0.01, "{w}: strip {:?}", strip.rect);
        }
    }
}
