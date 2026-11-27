//! Lenient anti-aliasing on edges whose geometry matches Jewel's (#671).
//!
//! Ruwel draws through Rune, so its anti-aliasing is never exactly Skia's: the same edge splits
//! its coverage over its pixels a little differently. This rule lets an edge pixel differ from
//! Jewel's by up to [`EDGE_CAP`] levels, but only when the edges as a whole are in the same place.
//!
//! An **edge pixel** is one within a pixel of a change of colour in Jewel's frame (more than
//! [`EDGE_CONTRAST`] levels across its 3 by 3 neighbourhood). Each edge pixel's **coverage** is its
//! position between the two colours its edge lies between in Jewel's frame (`Frame::pair`: across
//! the edge, along the brightness gradient),
//! from 0 (the darker) to 1 (the brighter), on both sides.
//!
//! Where an edge moves by `d` towards its brighter side, the coverage of its pixels drops by about
//! `d` times the coverage gradient: `cov_rune - cov_jewel = -d |∇cov_jewel|`. Summed across the
//! edge, the coverage drops by `d` per pixel of edge length. So at each edge point the rule
//! estimates `d` as `-Σ (cov_rune - cov_jewel) / Σ |∇cov_jewel|` over the edge pixels within [`NEIGHBOURHOOD_PX`]
//! whose edge faces the same way (normals less than about 45 degrees apart). That keeps the two
//! sides of a ring or a stroke apart, which move in opposite ways when its radius changes. The
//! largest local move must be at most [`MAX_MOVE_PX`]. A shape moved, a stroke thickened or a
//! radius changed by a quarter pixel moves its edges by more than that, and fails; two rasterizers
//! of the same shape spread their differences over each edge, and pass.
//!
//! A centred stroke a quarter pixel wider moves each side by only an eighth. So the rule also pairs
//! each edge point with the nearest edge point that faces it on each side, across the stroke or
//! the shape and across the gap, at any distance along its normal, adds
//! their two moves (a shift moves them by opposite amounts, a wider stroke the same way), averages
//! that change of width over [`WIDTH_ALONG_PX`] walked along the contour (edge points that touch and
//! face the same way), and accepts at most [`MAX_WIDTH_PX`].
//!
//! Only a pixel whose two sides both lie on the blend of the two colours whose coverage the rule
//! measured there is let through ([`same_colours`]): every change it lets through is a change of
//! that coverage. A pixel of another colour, or where three colours meet, keeps the strict
//! comparison.
//!
//! An edge pixel with no gradient, the middle of a line one pixel wide, carries no edge position,
//! but its coverage is the line's width: it may change by at most [`MAX_RIDGE_CHANGE`].
//!
//! A pixel that is solid in one frame and less than half covered in the other is a **flip**. A
//! flip means the shape is somewhere else, so the rule does not apply when there is one.
//!
//! Pixels away from edges keep the strict tolerance of their rule: a shape moved by a whole pixel
//! fails there, whatever this rule says.

/// Levels (0-255, largest channel) by which an edge pixel may differ from Jewel's when the rule
/// applies. Skia's and resvg's coverage of the same curve differ by up to about 40.
pub const EDGE_CAP: u8 = 48;
/// The contrast (largest channel) across a pixel's 3 by 3 neighbourhood that makes it an edge pixel.
pub const EDGE_CONTRAST: u8 = 24;
/// The largest local move of an edge, along its normal, in device pixels, that the rule accepts.
/// Two rasterizers of the same shapes (resvg and Skia's analytic anti-aliasing, at 2x) disagree
/// locally by up to 0.10; a stroke a quarter pixel thicker reads 0.23, shapes moved by a quarter
/// pixel 0.28 and a radius half a pixel larger 0.68 (the tests below).
pub const MAX_MOVE_PX: f64 = 0.175;
/// The largest change of a stroke's or a shape's width, in device pixels: the moves of two edges
/// that face each other across it, added. A centred stroke a quarter pixel wider moves each side by
/// only an eighth, under [`MAX_MOVE_PX`], but widens by a quarter.
pub const MAX_WIDTH_PX: f64 = 0.175;
/// How far along an edge, in device pixels, the width check averages the change of width. A
/// stroke that is too wide is too wide all along it; two rasterizers of the same stroke disagree
/// by turns along it (the tab strip's close icons: 0.198 averaged over the neighbourhood of the
/// move check, 0.066 over 10 px). This is the check's resolution: a quarter pixel of width over
/// 14 px of edge or more fails, over 12 px or less passes. Over 3.5 px, real rasterizer
/// differences (up to 0.25) and a local quarter pixel (0.27) cannot be told apart.
pub const WIDTH_ALONG_PX: f64 = 10.0;
/// How far beyond the two colours of its edge (`Frame::pair`), as a fraction of the coverage
/// between them, a pixel may lie before its coverage counts as clipped. A stroke too thin to have
/// a solid pixel has no colour of its own beside its edge pixels, and coverage that clamps hides a
/// change of width (#672's review). A clamp of this much hides at most 0.008 px per side, under
/// 0.02 px of width, at any contrast: it is measured in coverage, not in colour levels, because two
/// levels between white and gray 207 are 0.04 of coverage. Beyond it the rule does not apply.
pub const CLIP_TOL: f64 = 2.0 / 255.0;
/// How far from the blend of the two colours whose coverage the rule measures (largest channel)
/// Jewel's and Ruwel's pixels may each be, to count as anti-aliasing. A blend of two colours lies on
/// that line; a pixel of another colour does not, and is never let through.
pub const COLOUR_TOL: f64 = 16.0;
/// How far, in device pixels, the local estimate of an edge's move reaches along the edge.
pub const NEIGHBOURHOOD_PX: f64 = 3.5;
/// The largest change of coverage at an edge pixel with no gradient: the middle of a line one pixel
/// wide, whose neighbours on both sides are the other colour. Its coverage is the line's width
/// there, so a change of it is a change of width (#672's review).
pub const MAX_RIDGE_CHANGE: f64 = 0.1;
/// Below this coverage gradient (per pixel), a pixel carries no edge position: it is left out of
/// the fit.
const MIN_GRADIENT: f64 = 0.05;

/// One frame: `w` by `h` RGBA8 pixels.
#[derive(Clone, Copy)]
pub struct Frame<'a> { pub w: usize, pub h: usize, pub px: &'a [[u8; 4]] }

fn delta(a: [u8; 4], b: [u8; 4]) -> u8 { (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap() }

impl Frame<'_> {
    fn window(&self, i: usize, r: i64) -> impl Iterator<Item = [u8; 4]> + '_ {
        let (x, y) = ((i % self.w) as i64, (i / self.w) as i64);
        (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (x + dx, y + dy)))
            .filter(|&(x, y)| x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h)
            .map(|(x, y)| self.px[y as usize * self.w + x as usize])
    }

    /// Whether pixel `i` lies within a pixel of a change of colour.
    pub fn is_edge(&self, i: usize) -> bool {
        let (mut lo, mut hi) = ([255u8; 3], [0u8; 3]);
        for p in self.window(i, 1) {
            for c in 0..3 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); }
        }
        (0..3).any(|c| hi[c] - lo[c] > EDGE_CONTRAST)
    }

    /// The two colours the edge at pixel `i` lies between, darker first: across the edge, along
    /// the brightness gradient, the darkest of the pixels one and two steps to the darker side and
    /// the brightest of those one and two steps to the brighter side. The colours of the edge
    /// itself, so that a stroke nearby, of another colour, does not set the coverage scale (#672's
    /// review). Without a gradient, or on the border, the two most different colours of the 5 by 5
    /// neighbourhood.
    fn pair(&self, i: usize) -> ([f64; 3], [f64; 3]) {
        let lum = |p: [u8; 4]| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0;
        let (x, y) = ((i % self.w) as i64, (i / self.w) as i64);
        let at = |x: i64, y: i64| -> Option<[u8; 4]> {
            (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h).then(|| self.px[y as usize * self.w + x as usize])
        };
        let (Some(l), Some(r), Some(u), Some(d)) = (at(x - 1, y), at(x + 1, y), at(x, y - 1), at(x, y + 1)) else { return self.pair_within(i, 2) };
        let (gx, gy) = (lum(r) - lum(l), lum(d) - lum(u));
        let g = gx.hypot(gy);
        if g < 1.0 { return self.pair_within(i, 2) }
        let step = |k: f64| at(x + (k * gx / g).round() as i64, y + (k * gy / g).round() as i64);
        let side = |ks: [f64; 2], darkest: bool| ks.iter().filter_map(|&k| step(k))
            .fold(None, |best: Option<[u8; 4]>, p| match best { Some(b) if (lum(p) < lum(b)) != darkest => Some(b), _ => Some(p) });
        let (Some(dark), Some(bright)) = (side([-1.0, -2.0], true), side([1.0, 2.0], false)) else { return self.pair_within(i, 2) };
        if lum(bright) - lum(dark) < 1.0 { return self.pair_within(i, 2) }
        let f = |p: [u8; 4]| [p[0] as f64, p[1] as f64, p[2] as f64];
        (f(dark), f(bright))
    }

    /// The two most different colours within `r` pixels of pixel `i`, darker first.
    fn pair_within(&self, i: usize, r: i64) -> ([f64; 3], [f64; 3]) {
        let w: Vec<[u8; 4]> = self.window(i, r).collect();
        let (mut best, mut pair) = (0, (w[0], w[0]));
        for (k, &p) in w.iter().enumerate() {
            for &q in &w[k + 1..] {
                let d = delta(p, q);
                if d > best { best = d; pair = (p, q); }
            }
        }
        let f = |p: [u8; 4]| [p[0] as f64, p[1] as f64, p[2] as f64];
        let sum = |p: [u8; 4]| p[0] as u32 + p[1] as u32 + p[2] as u32;
        if sum(pair.0) <= sum(pair.1) { (f(pair.0), f(pair.1)) } else { (f(pair.1), f(pair.0)) }
    }
}

/// A pixel's position between `dark` (0) and `bright` (1).
fn coverage(p: [u8; 4], (dark, bright): ([f64; 3], [f64; 3])) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    for c in 0..3 {
        let span = bright[c] - dark[c];
        num += (p[c] as f64 - dark[c]) * span;
        den += span * span;
    }
    if den == 0.0 { 0.0 } else { (num / den).clamp(0.0, 1.0) }
}

/// How far `p` lies beyond `dark` or `bright` along the line between them, as a fraction of the
/// coverage between them: 0 for a pixel between them.
fn beyond(p: [u8; 4], (dark, bright): ([f64; 3], [f64; 3])) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    for c in 0..3 {
        let span = bright[c] - dark[c];
        num += (p[c] as f64 - dark[c]) * span;
        den += span * span;
    }
    if den == 0.0 { return 0.0 }
    let t = num / den;
    if t < 0.0 { -t } else if t > 1.0 { t - 1.0 } else { 0.0 }
}

/// How far `p` is from the blend of `pair` at its own coverage (largest channel).
fn off_blend(p: [u8; 4], pair: ([f64; 3], [f64; 3])) -> f64 {
    let t = coverage(p, pair);
    (0..3).map(|c| (p[c] as f64 - (pair.0[c] + t * (pair.1[c] - pair.0[c]))).abs()).fold(0.0, f64::max)
}

/// Whether pixel `i` is a blend of the two colours whose coverage the geometry check measures
/// there, on both sides: Jewel's and Ruwel's pixels each lie within [`COLOUR_TOL`] of the blend of
/// the two colours its edge lies between in Jewel's frame (`Frame::pair`). Then every change of the pixel
/// is a change of that coverage, which the geometry check has judged. A pixel of any other colour,
/// or a pixel where three colours meet, keeps the strict comparison.
pub fn same_colours(a: Frame, b: Frame, i: usize) -> bool {
    let pair = a.pair(i);
    off_blend(a.px[i], pair) <= COLOUR_TOL && off_blend(b.px[i], pair) <= COLOUR_TOL
}

/// What the rule found for one control.
#[derive(Clone, Debug)]
pub struct Fit {
    /// Edge pixels in the fit.
    pub edge_px: usize,
    /// The mean move of the edges towards their brighter side, in device pixels.
    pub mean_move: f64,
    /// The largest local move of an edge along its normal, in device pixels.
    pub max_move: f64,
    /// The largest change of width between two edges that face each other, in device pixels.
    pub max_width: f64,
    /// Pixels solid in one frame and less than half covered in the other.
    pub flips: usize,
    /// Edge pixels with no gradient (the middle of a line one pixel wide) whose coverage changed by
    /// more than [`MAX_RIDGE_CHANGE`].
    pub ridge_changes: usize,
    /// Edge pixels that lie beyond the two colours of their edge, on either side, by more than
    /// [`CLIP_TOL`]: their coverage would clamp.
    pub clipped: usize,
    /// Whether the geometry is the same: the rule applies.
    pub same: bool,
    /// Why it does not apply, when it does not.
    pub why: Option<&'static str>,
    /// The pixels the fit measured: those with a gradient, and those without one whose coverage
    /// it checked. Only these may be let through; a pixel it could not measure, such as one on the
    /// frame's border, keeps the strict comparison.
    pub measured: std::collections::HashSet<usize>,
}

impl Fit {
    pub fn json(&self) -> serde_json::Value {
        let r = |v: f64| (v * 1000.0).round() / 1000.0;
        serde_json::json!({"edge_px": self.edge_px, "mean_move_px": r(self.mean_move),
            "max_move_px": r(self.max_move), "max_width_px": r(self.max_width), "flips": self.flips, "ridge_changes": self.ridge_changes, "clipped": self.clipped, "same_geometry": self.same, "why": self.why})
    }
}

/// Estimates how far the edges of Ruwel's frame `b` moved from those of Jewel's frame `a`, over
/// the edge pixels `pixels` (indices into both frames, which have the same size).
pub fn fit(a: Frame, b: Frame, pixels: &[usize]) -> Fit {
    // Each pixel with a gradient: position, unit normal (towards the brighter side), |∇|, and the
    // change of coverage.
    let mut pts: Vec<([f64; 2], [f64; 2], f64, f64)> = vec![];
    let (mut flips, mut ridge_changes, mut clipped) = (0usize, 0usize, 0usize);
    let mut measured = std::collections::HashSet::new();
    for &i in pixels {
        let pair = a.pair(i);
        let (ca, cb) = (coverage(a.px[i], pair), coverage(b.px[i], pair));
        if (ca >= 0.99 && cb < 0.5) || (ca <= 0.01 && cb > 0.5) || (cb >= 0.99 && ca < 0.5) || (cb <= 0.01 && ca > 0.5) { flips += 1; }
        let (x, y) = (i % a.w, i / a.w);
        if x == 0 || y == 0 || x + 1 >= a.w || y + 1 >= a.h { continue }
        if beyond(a.px[i], pair).max(beyond(b.px[i], pair)) > CLIP_TOL { clipped += 1 }
        let c = |j: usize| coverage(a.px[j], pair);
        let (gx, gy) = ((c(i + 1) - c(i - 1)) / 2.0, (c(i + a.w) - c(i - a.w)) / 2.0);
        let g = gx.hypot(gy);
        measured.insert(i);
        if g < MIN_GRADIENT {
            // The middle of a line one pixel wide: its coverage between its own colours, those of
            // its 3 by 3 neighbourhood, so that a darker shape nearby does not shrink the scale
            // (#672's review).
            let own = a.pair_within(i, 1);
            let (oa, ob) = (coverage(a.px[i], own), coverage(b.px[i], own));
            if (cb - ca).abs().max((ob - oa).abs()) > MAX_RIDGE_CHANGE { ridge_changes += 1 }
            continue;
        }
        pts.push(([x as f64, y as f64], [gx / g, gy / g], g, cb - ca));
    }
    let n = pts.len();
    if n == 0 {
        return Fit { edge_px: 0, mean_move: 0.0, max_move: 0.0, max_width: 0.0, flips, ridge_changes, clipped, same: false, why: Some("no edge pixels"), measured };
    }
    let (lo, hi) = pts.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| {
        ([lo[0].min(p.0[0]), lo[1].min(p.0[1])], [hi[0].max(p.0[0]), hi[1].max(p.0[1])])
    });
    // The edge points by pixel, in a dense grid over their bounds: the march below looks up 25
    // pixels at each step.
    let (gx0, gy0) = (lo[0] as i64, lo[1] as i64);
    let (gw, gh) = (hi[0] as i64 - gx0 + 1, hi[1] as i64 - gy0 + 1);
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); (gw * gh) as usize];
    for (k, p) in pts.iter().enumerate() { at[((p.0[1] as i64 - gy0) * gw + (p.0[0] as i64 - gx0)) as usize].push(k) }
    let at_px = |x: i64, y: i64| -> &[usize] {
        if x < gx0 || y < gy0 || x >= gx0 + gw || y >= gy0 + gh { return &[] }
        &at[((y - gy0) * gw + (x - gx0)) as usize]
    };
    // The edges: edge points that touch (8-neighbours) and face the same way, joined. Two parallel
    // strokes are two edges, however near; a curve is one.
    let mut parent: Vec<usize> = (0..pts.len()).collect();
    fn root(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k { parent[k] = parent[parent[k]]; k = parent[k] }
        k
    }
    for (k, p) in pts.iter().enumerate() {
        let (x, y) = (p.0[0] as i64, p.0[1] as i64);
        for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
            for &j in at_px(x + dx, y + dy) {
                if p.1[0] * pts[j].1[0] + p.1[1] * pts[j].1[1] < 0.7 { continue }
                let (a, b) = (root(&mut parent, k), root(&mut parent, j));
                if a != b { parent[a] = b }
            }
        }
    }
    let edge: Vec<usize> = (0..pts.len()).map(|k| root(&mut parent, k)).collect();
    // The area between the two edges over their length: d = -Σ diff / Σ |∇|. Across an edge, the
    // coverage changes by 1 and so do the central differences, summed, per pixel of edge length.
    let cell = |x: f64| (x / NEIGHBOURHOOD_PX).floor() as i64;
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
    for (k, p) in pts.iter().enumerate() { grid.entry((cell(p.0[0]), cell(p.0[1]))).or_default().push(k) }
    // Over the same edge only: two parallel strokes, however near, do not mix their moves.
    let local = |k: usize| {
        let p = &pts[k];
        let (mut num, mut den) = (0.0, 0.0);
        let (cx, cy) = (cell(p.0[0]), cell(p.0[1]));
        let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (cx + dx, cy + dy))).filter_map(|c| grid.get(&c)).flatten();
        for &j in near {
            let q = &pts[j];
            let (dx, dy) = (q.0[0] - p.0[0], q.0[1] - p.0[1]);
            if edge[j] != edge[k] || dx * dx + dy * dy > NEIGHBOURHOOD_PX * NEIGHBOURHOOD_PX || p.1[0] * q.1[0] + p.1[1] * q.1[1] < 0.7 { continue }
            num += q.3;
            den += q.2;
        }
        -num / den
    };
    let moves: Vec<f64> = (0..pts.len()).map(local).collect();
    let max_move = moves.iter().fold(0.0f64, |m, d| m.max(d.abs()));
    // The width check: each edge point and the nearest edge point that faces it across the stroke
    // or the shape, on the line of its normal. Their moves, added, are the change of width: a shift
    // moves them by opposite amounts, a wider stroke by the same.
    let span = (hi[0] - lo[0]).hypot(hi[1] - lo[1]) + 1.0;
    let mut max_width = 0.0f64;
    let mut widths: Vec<(usize, u8, f64)> = vec![];
    for (k, p) in pts.iter().enumerate() {
        // March both ways along the normal, a pixel at a time, to the first edge point that faces
        // this one within a pixel of the line, at any distance inside the part.
        // Both ways: across the darker side (the width of the shape or the stroke) and across the
        // brighter side (the width of the gap). Each is checked on its own.
        for (side, dir) in [(0u8, -1.0), (1u8, 1.0)] {
            let mut best: Option<(f64, usize)> = None;
            let mut t = 1.0;
            while t <= span {
                let (x, y) = ((p.0[0] + dir * t * p.1[0]).round() as i64, (p.0[1] + dir * t * p.1[1]).round() as i64);
                // Two pixels around the rounded sample: an edge point up to a pixel off the line, on a
                // diagonal, is up to 1.9 pixels from it.
                for (gx, gy) in (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (x + dx, y + dy))) {
                    for &j in at_px(gx, gy) {
                        let q = &pts[j];
                        if p.1[0] * q.1[0] + p.1[1] * q.1[1] > -0.7 { continue }
                        let (dx, dy) = (q.0[0] - p.0[0], q.0[1] - p.0[1]);
                        let along = (dx * p.1[0] + dy * p.1[1]) * dir;
                        let across = (dx * p.1[1] - dy * p.1[0]).abs();
                        if across > 1.0 || along < 0.5 { continue }
                        if best.is_none_or(|(d, _)| along < d) { best = Some((along, j)) }
                    }
                }
                if best.is_some_and(|(d, _)| d <= t) { break }
                t += 1.0;
            }
            if let Some((_, j)) = best { widths.push((k, side, moves[k] + moves[j])) }
        }
    }
    // A wider stroke is wider all along it; two rasterizers disagree by turns along it. So the width
    // change is averaged over the pairs within WIDTH_ALONG_PX along the contour: edge points that
    // touch and face the same way, walked from this one. Not over the whole edge: two bars joined
    // far away are one edge, and one wider and one narrower would cancel out (#672's review).
    let along = WIDTH_ALONG_PX;
    let mut by_point: Vec<[Vec<usize>; 2]> = vec![[Vec::new(), Vec::new()]; pts.len()];
    for (m, &(k, side, _)) in widths.iter().enumerate() { by_point[k][side as usize].push(m) }
    let mut dist: Vec<f64> = vec![f64::INFINITY; pts.len()];
    let mut seen: Vec<usize> = vec![];
    for &(k, side, _) in &widths {
        // Shortest walk along the contour from k, up to `along` (Dijkstra over the few points
        // within reach).
        for &j in &seen { dist[j] = f64::INFINITY }
        seen.clear();
        dist[k] = 0.0;
        seen.push(k);
        let mut queue = std::collections::BinaryHeap::new();
        queue.push((std::cmp::Reverse(0u64), k));
        let (mut sum, mut n) = (0.0, 0.0);
        while let Some((std::cmp::Reverse(d), j)) = queue.pop() {
            let d = d as f64 / 1e6;
            if d > dist[j] { continue }
            for &m in &by_point[j][side as usize] { sum += widths[m].2; n += 1.0 }
            let q = &pts[j];
            let (x, y) = (q.0[0] as i64, q.0[1] as i64);
            for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
                if dx == 0 && dy == 0 { continue }
                for &l in at_px(x + dx, y + dy) {
                    if q.1[0] * pts[l].1[0] + q.1[1] * pts[l].1[1] < 0.7 { continue }
                    let nd = d + ((dx * dx + dy * dy) as f64).sqrt();
                    if nd > along || nd >= dist[l] { continue }
                    if dist[l].is_infinite() { seen.push(l) }
                    dist[l] = nd;
                    queue.push((std::cmp::Reverse((nd * 1e6) as u64), l));
                }
            }
        }
        max_width = max_width.max((sum / n).abs());
    }
    let (num, den) = pts.iter().fold((0.0, 0.0), |(a, b), p| (a + p.3, b + p.2));
    let why = if flips > 0 { Some("a pixel is solid on one side and less than half covered on the other") }
        else if ridge_changes > 0 { Some("a line one pixel wide changed width") }
        else if clipped > 0 { Some("an edge pixel lies beyond the colours of its edge") }
        else if max_move > MAX_MOVE_PX { Some("the edges moved") }
        else if max_width > MAX_WIDTH_PX { Some("a stroke or a shape changed width") } else { None };
    Fit { edge_px: n, mean_move: -num / den, max_move, max_width, flips, ridge_changes, clipped, same: why.is_none(), why, measured }
}

/// The log line that totals the rule's work in a run: the edge pixels it let through, and in how
/// many parts of how many control checks, from the `edges` entries of the report's visual checks.
pub fn summary(visual: &[serde_json::Value]) -> String {
    let (mut px, mut parts, mut checks) = (0u64, 0u64, 0u64);
    for c in visual.iter().filter_map(|v| v["controls"].as_array()).flatten() {
        let Some(e) = c["edges"].as_object() else { continue };
        let n: Vec<u64> = e.values().filter_map(|p| p["let_through_px"].as_u64()).filter(|&n| n > 0).collect();
        if n.is_empty() { continue }
        checks += 1;
        parts += n.len() as u64;
        px += n.iter().sum::<u64>();
    }
    format!("EDGES (#671): {px} anti-aliased edge pixels let through, in {parts} parts of {checks} control checks")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An SVG of a filled circle and a stroked ring, `dx` to the right, the ring's stroke `dw`
    /// wider and its radius `dr` larger, rasterized at 2x by resvg (`skia` false) or by Ruwel's port
    /// of Skia's analytic anti-aliasing (`skia` true).
    fn draw(skia: bool, dx: f32, dw: f32, dr: f32) -> (usize, usize, Vec<[u8; 4]>) {
        let svg = format!(r##"<svg width="32" height="22" xmlns="http://www.w3.org/2000/svg">
            <rect width="32" height="22" fill="#f7f8fa"/>
            <circle cx="{}" cy="11" r="5" fill="#3871e1"/>
            <circle cx="{}" cy="11" r="{}" stroke="#6c707e" stroke-width="{}" fill="none"/></svg>"##,
            8.3 + dx, 22.6 + dx, 6.0 + dr, 1.5 + dw);
        let (w, h, rgba) = if skia { ruwel::icons::analytic::svg_rgba(svg.as_bytes(), 64) } else { resvg_rgba(svg.as_bytes(), 64) }.unwrap();
        (w as usize, h as usize, rgba.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect())
    }

    fn resvg_rgba(bytes: &[u8], px: u32) -> Option<(u32, u32, Vec<u8>)> {
        use resvg::{tiny_skia, usvg};
        let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
        let k = px as f32 / tree.size().width().max(tree.size().height());
        let (w, h) = ((tree.size().width() * k).round() as u32, (tree.size().height() * k).round() as u32);
        let mut pm = tiny_skia::Pixmap::new(w, h)?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
        Some((w, h, pm.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()))
    }

    /// The fit over all edge pixels of Jewel's frame `a`, and how many edge pixels differ by more
    /// than the cap, and how many other pixels differ by more than 3.
    fn judge(a: &(usize, usize, Vec<[u8; 4]>), b: &(usize, usize, Vec<[u8; 4]>)) -> (Fit, usize, usize) {
        let (fa, fb) = (Frame { w: a.0, h: a.1, px: &a.2 }, Frame { w: b.0, h: b.1, px: &b.2 });
        let edges: Vec<usize> = (0..a.2.len()).filter(|&i| fa.is_edge(i)).collect();
        let over_cap = edges.iter().filter(|&&i| delta(a.2[i], b.2[i]) > EDGE_CAP).count();
        let flat_bad = (0..a.2.len()).filter(|i| !fa.is_edge(*i) && delta(a.2[*i], b.2[*i]) > 3).count();
        (fit(fa, fb, &edges), over_cap, flat_bad)
    }

    /// Two rasterizers of the same shapes: the edge pixels differ, the geometry is the same.
    #[test]
    fn the_same_shapes_from_two_rasterizers_pass() {
        let (skia, resvg) = (draw(true, 0.0, 0.0, 0.0), draw(false, 0.0, 0.0, 0.0));
        let differ = skia.2.iter().zip(&resvg.2).filter(|(p, q)| delta(**p, **q) > 3).count();
        assert!(differ > 40, "the rasterizers should differ on the edges: {differ} pixels");
        let (fit, over_cap, flat_bad) = judge(&skia, &resvg);
        assert!(fit.same, "{fit:?}");
        assert_eq!((over_cap, flat_bad), (0, 0));
    }

    /// Each change of geometry from #671 fails against Skia's rasterizer of the original, drawn by
    /// either rasterizer: shapes moved by a quarter device pixel, a stroke a quarter pixel thicker
    /// and a radius half a pixel larger.
    #[test]
    fn moved_thickened_or_resized_shapes_fail() {
        let jewel = draw(true, 0.0, 0.0, 0.0);
        for (what, dx, dw, dr) in [("moved by 0.125 pt (0.25 px)", 0.125, 0.0, 0.0), ("stroke 0.25 px thicker", 0.0, 0.125, 0.0),
                                   ("radius 0.5 px larger", 0.0, 0.0, 0.25)] {
            for skia in [true, false] {
                let (fit, _, _) = judge(&jewel, &draw(skia, dx, dw, dr));
                assert!(!fit.same, "{what} (skia {skia}): the geometry check should catch it: {fit:?}");
            }
        }
    }

    /// An edge pixel over the cap fails even when the geometry is the same.
    #[test]
    fn an_edge_pixel_over_the_cap_fails() {
        let jewel = draw(true, 0.0, 0.0, 0.0);
        let mut rune = jewel.clone();
        let fa = Frame { w: jewel.0, h: jewel.1, px: &jewel.2 };
        let i = (0..jewel.2.len()).find(|&i| fa.is_edge(i) && jewel.2[i][2] > 120 && jewel.2[i][2] < 200).unwrap();
        rune.2[i][2] = rune.2[i][2].saturating_sub(EDGE_CAP + 10);
        let (_, over_cap, _) = judge(&jewel, &rune);
        assert_eq!(over_cap, 1);
    }

    /// A 16 by 32 frame: a black bar from `x0` to `x1` and from y 4 to 28 on white, each pixel
    /// covered by its exact area, in `ink` (#672's review).
    fn bar(x0: f64, x1: f64, ink: [u8; 3]) -> (usize, usize, Vec<[u8; 4]>) {
        let (w, h) = (16, 32);
        let px = (0..w * h).map(|i| {
            let (x, y) = ((i % w) as f64, (i / w) as f64);
            let cov = ((x + 1.0).min(x1) - x.max(x0)).clamp(0.0, 1.0) * if (4.0..28.0).contains(&y) { 1.0 } else { 0.0 };
            let mix = |c: u8| (255.0 + (c as f64 - 255.0) * cov).round() as u8;
            [mix(ink[0]), mix(ink[1]), mix(ink[2]), 255]
        }).collect();
        (w, h, px)
    }

    /// A straight stroke a quarter pixel wider moves each side by an eighth, under the move limit,
    /// and fails the width check (#672's review).
    #[test]
    fn a_straight_stroke_a_quarter_pixel_wider_fails() {
        let (fit, _, _) = judge(&bar(6.5, 9.5, [0; 3]), &bar(6.375, 9.625, [0; 3]));
        assert!(fit.max_move < MAX_MOVE_PX, "{fit:?}");
        assert!(!fit.same && fit.max_width > MAX_WIDTH_PX, "{fit:?}");
        let (fit, _, _) = judge(&bar(6.5, 9.5, [0; 3]), &bar(6.625, 9.625, [0; 3]));
        assert!(fit.same, "moved by an eighth, same width: {fit:?}");
    }

    /// A line one pixel wide narrowed by a quarter pixel in its middle: its middle pixels have no
    /// gradient, so only their coverage shows it (#672's review).
    #[test]
    fn a_line_one_pixel_wide_narrowed_fails() {
        let (w, h) = (16usize, 32usize);
        let frame = |narrow: bool| -> (usize, usize, Vec<[u8; 4]>) {
            (w, h, (0..w * h).map(|i| {
                let (x, y) = (i % w, i / w);
                let cov: f64 = if x == 7 && (4..28).contains(&y) { if narrow && (8..24).contains(&y) { 0.75 } else { 1.0 } } else { 0.0 };
                let v = (255.0 + (100.0 - 255.0) * cov).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        let (fit, _, _) = judge(&frame(false), &frame(true));
        assert!(!fit.same && fit.ridge_changes == 16, "{fit:?}");
        let (fit, _, _) = judge(&frame(false), &frame(false));
        assert!(fit.same, "{fit:?}");
    }

    /// A shape wider than any stroke, a quarter pixel wider: its two sides are far apart, and the
    /// width check still pairs them (#672's review).
    #[test]
    fn a_wide_shape_a_quarter_pixel_wider_fails() {
        let frame = |x0: f64, x1: f64| -> (usize, usize, Vec<[u8; 4]>) {
            let w = 32usize;
            (w, 32, (0..w * 32).map(|i| {
                let (x, y) = ((i % w) as f64, (i / w) as f64);
                let cov = ((x + 1.0).min(x1) - x.max(x0)).clamp(0.0, 1.0) * if (4.0..28.0).contains(&y) { 1.0 } else { 0.0 };
                let v = (255.0 - 255.0 * cov).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        let (fit, _, _) = judge(&frame(6.5, 25.5), &frame(6.375, 25.625));
        assert!(!fit.same && fit.max_width > MAX_WIDTH_PX, "{fit:?}");
        let (fit, _, _) = judge(&frame(6.5, 25.5), &frame(6.625, 25.625));
        assert!(fit.same, "moved by an eighth: {fit:?}");
    }

    /// A stripe recoloured next to a stripe of another colour: Ruwel's colour is near the line
    /// between two other colours of the neighbourhood, but no blend of the colours around it
    /// (#672's review).
    #[test]
    fn a_recoloured_stripe_among_three_colours_is_not_let_through() {
        let frame = |c: [u8; 3]| -> (usize, usize, Vec<[u8; 4]>) {
            (16, 32, (0..16 * 32).map(|i| {
                let (x, y) = (i % 16, i / 16);
                if !(4..28).contains(&y) { [255, 255, 255, 255] } else if x == 6 { [0, 0, 0, 255] } else if x == 8 { [c[0], c[1], c[2], 255] } else { [255, 255, 255, 255] }
            }).collect())
        };
        let (jewel, rune) = (frame([140, 80, 80]), frame([100, 120, 80]));
        let (fa, fb) = (Frame { w: 16, h: 32, px: &jewel.2 }, Frame { w: 16, h: 32, px: &rune.2 });
        let i = 10 * 16 + 8;
        assert!(fa.is_edge(i) && delta(jewel.2[i], rune.2[i]) <= EDGE_CAP);
        assert!(!same_colours(fa, fb, i));
    }

    /// A line on the frame's border cannot be measured, so its pixels are never let through
    /// (#672's review).
    #[test]
    fn a_line_on_the_border_is_not_measured() {
        let frame = |narrow: bool| -> (usize, usize, Vec<[u8; 4]>) {
            (16, 32, (0..16 * 32).map(|i| {
                let (x, y) = (i % 16, i / 16);
                let cov: f64 = if x == 0 && (4..28).contains(&y) { if narrow && (8..24).contains(&y) { 0.75 } else { 1.0 } } else { 0.0 };
                let v = (255.0 + (100.0 - 255.0) * cov).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        let (jewel, rune) = (frame(false), frame(true));
        let (fit, _, _) = judge(&jewel, &rune);
        let changed: Vec<usize> = (0..jewel.2.len()).filter(|&i| jewel.2[i] != rune.2[i]).collect();
        assert_eq!(changed.len(), 16);
        assert!(changed.iter().all(|i| !fit.measured.contains(i)), "{:?}", fit.why);
    }

    /// The resolution of the width check (#672's review): it averages over [`WIDTH_ALONG_PX`], so a
    /// bar a quarter pixel wider along 16 px fails, and along 12 px or less the change reads under
    /// the limit (0.163 px) and passes.
    #[test]
    fn a_width_change_is_seen_along_14_px_or_more() {
        let frame = |len: f64| -> (usize, usize, Vec<[u8; 4]>) {
            (16, 40, (0..16 * 40).map(|i| {
                let (x, y) = ((i % 16) as f64, (i / 16) as f64);
                let (x0, x1) = if (y - 20.0).abs() * 2.0 < len { (6.375, 9.625) } else { (6.5, 9.5) };
                let cov = ((x + 1.0).min(x1) - x.max(x0)).clamp(0.0, 1.0) * if (4.0..36.0).contains(&y) { 1.0 } else { 0.0 };
                let v = (255.0 - 255.0 * cov).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        assert!(!judge(&frame(0.0), &frame(16.0)).0.same);
        assert!(judge(&frame(0.0), &frame(12.0)).0.same);
    }

    /// A stripe recoloured to the colour of the stripe next to it: that colour is in the
    /// neighbourhood, but Ruwel's pixel is at the other end of the blend from Jewel's (#672's
    /// review).
    #[test]
    fn a_stripe_in_its_neighbours_colour_is_not_let_through() {
        let frame = |c: [u8; 3]| -> (usize, usize, Vec<[u8; 4]>) {
            (16, 32, (0..16 * 32).map(|i| {
                let (x, y) = (i % 16, i / 16);
                let p = if !(4..28).contains(&y) { [255, 255, 255] } else { match x { 6 => [0, 0, 0], 8 => c, 10 => [80, 120, 80], _ => [255, 255, 255] } };
                [p[0], p[1], p[2], 255]
            }).collect())
        };
        let (jewel, rune) = (frame([120, 80, 80]), frame([80, 120, 80]));
        let (fa, fb) = (Frame { w: 16, h: 32, px: &jewel.2 }, Frame { w: 16, h: 32, px: &rune.2 });
        let i = 10 * 16 + 8;
        assert!(fa.is_edge(i) && delta(jewel.2[i], rune.2[i]) <= EDGE_CAP);
        assert!(!same_colours(fa, fb, i));
    }

    /// A stripe recoloured halfway towards the stripe next to it (#672's review): neither colour is
    /// on the blend the geometry check measures there, so it keeps the strict comparison.
    #[test]
    fn a_stripe_halfway_to_its_neighbours_colour_is_not_let_through() {
        let frame = |c: [u8; 3]| -> (usize, usize, Vec<[u8; 4]>) {
            (16, 32, (0..16 * 32).map(|i| {
                let (x, y) = (i % 16, i / 16);
                let p = if !(4..28).contains(&y) { [255, 255, 255] } else { match x { 4 => [0, 0, 0], 6 => c, 8 => [80, 160, 80], _ => [255, 255, 255] } };
                [p[0], p[1], p[2], 255]
            }).collect())
        };
        let (jewel, rune) = (frame([160, 80, 80]), frame([120, 120, 80]));
        let (fa, fb) = (Frame { w: 16, h: 32, px: &jewel.2 }, Frame { w: 16, h: 32, px: &rune.2 });
        let i = 10 * 16 + 6;
        assert!(fa.is_edge(i) && delta(jewel.2[i], rune.2[i]) <= EDGE_CAP);
        assert!(!same_colours(fa, fb, i));
    }

    /// A dark bar between two light rectangles, a quarter pixel wider: the gaps beside it are
    /// nearer than its other side, and its own width is still checked (#672's review).
    #[test]
    fn a_shape_wider_than_the_gaps_beside_it_is_checked() {
        let frame = |shift: f64| -> (usize, usize, Vec<[u8; 4]>) {
            (40, 40, (0..40 * 40).map(|i| {
                let (x, y) = ((i % 40) as f64, (i / 40) as f64);
                let rows = if (4.0..36.0).contains(&y) { 1.0 } else { 0.0 };
                let cover = |x0: f64, x1: f64| ((x + 1.0).min(x1) - x.max(x0)).clamp(0.0, 1.0);
                let white = (cover(8.5 + shift, 12.5 + shift) + cover(24.5 - shift, 28.5 - shift)) * rows;
                let v = (255.0 * white).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        let (fit, _, _) = judge(&frame(0.0), &frame(0.125));
        assert!(!fit.same && fit.max_width > MAX_WIDTH_PX, "{fit:?}");
        let (fit, _, _) = judge(&frame(0.0), &frame(0.0));
        assert!(fit.same, "{fit:?}");
    }

    /// Two parallel bars, one a quarter pixel wider and one a quarter pixel narrower: their edges
    /// face the same way within the averaging distance, but they are two edges, and are averaged
    /// apart (#672's review).
    #[test]
    fn parallel_strokes_are_averaged_apart() {
        let frame = |g: f64| -> (usize, usize, Vec<[u8; 4]>) {
            (32, 48, (0..32 * 48).map(|i| {
                let (x, y) = ((i % 32) as f64, (i / 32) as f64);
                let rows = if (4.0..44.0).contains(&y) { 1.0 } else { 0.0 };
                let cover = |x0: f64, x1: f64| ((x + 1.0).min(x1) - x.max(x0)).clamp(0.0, 1.0);
                let black = (cover(6.5 - g, 9.5 + g) + cover(12.5 + g, 15.5 - g)) * rows;
                let v = (255.0 - 255.0 * black).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        let (fit, _, _) = judge(&frame(0.0), &frame(0.125));
        assert!(!fit.same && fit.max_width > MAX_WIDTH_PX, "{fit:?}");
    }

    /// Two bars a pixel apart, one a quarter pixel wider and one narrower: their edges are within
    /// the move check's neighbourhood, but they are two edges, and their moves are estimated apart
    /// (#672's review).
    #[test]
    fn near_parallel_strokes_move_apart() {
        let frame = |a: (f64, f64), b: (f64, f64)| -> (usize, usize, Vec<[u8; 4]>) {
            (32, 48, (0..32 * 48).map(|i| {
                let (x, y) = ((i % 32) as f64, (i / 32) as f64);
                let rows = if (4.0..44.0).contains(&y) { 1.0 } else { 0.0 };
                let cover = |x0: f64, x1: f64| ((x + 1.0).min(x1) - x.max(x0)).clamp(0.0, 1.0);
                let v = (255.0 - 255.0 * ((cover(a.0, a.1) + cover(b.0, b.1)) * rows).min(1.0)).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        let (fit, _, _) = judge(&frame((6.0, 7.5), (8.5, 10.0)), &frame((5.875, 7.625), (8.625, 9.875)));
        assert!(!fit.same, "{fit:?}");
    }

    /// A gray line one pixel wide, two pixels from a black one, narrowed by a quarter pixel: its
    /// coverage is measured between its own colours, gray and white, not black and white (#672's
    /// review).
    #[test]
    fn a_gray_line_near_a_black_one_is_measured_in_its_own_colours() {
        let frame = |narrow: bool| -> (usize, usize, Vec<[u8; 4]>) {
            (12, 48, (0..12 * 48).map(|i| {
                let (x, y) = (i % 12, i / 12);
                let v = if !(4..44).contains(&y) { 255 } else if x == 6 { 0 } else if x == 8 { if narrow && (8..40).contains(&y) { 199 } else { 180 } } else { 255 };
                [v, v, v, 255]
            }).collect())
        };
        let (fit, _, _) = judge(&frame(false), &frame(true));
        assert!(!fit.same && fit.ridge_changes > 0, "{fit:?}");
    }

    /// A gray bar between two black ones, narrowed by a quarter pixel: each edge is measured
    /// between its own colours, gray and white, not black and white (#672's review).
    #[test]
    fn a_gray_bar_between_black_ones_is_measured_in_its_own_colours() {
        let frame = |g: f64| -> (usize, usize, Vec<[u8; 4]>) {
            (16, 48, (0..16 * 48).map(|i| {
                let (x, y) = ((i % 16) as f64, (i / 16) as f64);
                if !(4.0..44.0).contains(&y) { return [255, 255, 255, 255] }
                let cover = |x0: f64, x1: f64| ((x + 1.0).min(x1) - x.max(x0)).clamp(0.0, 1.0);
                let (black, gray) = (cover(6.0, 7.0) + cover(13.0, 14.0), cover(8.75 + g, 11.25 - g));
                let v = (255.0 - 255.0 * black - 75.0 * gray).round() as u8;
                [v, v, v, 255]
            }).collect())
        };
        let (fit, _, _) = judge(&frame(0.0), &frame(0.125));
        assert!(!fit.same, "{fit:?}");
    }

    /// A pixel of another colour is never anti-aliasing, even where its brightness matches
    /// (#672's review): a gray stroke drawn purple.
    #[test]
    fn a_pixel_of_another_colour_is_not_let_through() {
        let (jewel, rune) = (bar(6.5, 9.5, [100, 100, 100]), bar(6.5, 9.5, [130, 70, 100]));
        let (fa, fb) = (Frame { w: jewel.0, h: jewel.1, px: &jewel.2 }, Frame { w: rune.0, h: rune.1, px: &rune.2 });
        let solid = 10 * 16 + 7;
        assert!(fa.is_edge(solid) && delta(jewel.2[solid], rune.2[solid]) <= EDGE_CAP);
        assert!(!same_colours(fa, fb, solid));
        // The same colours, drawn by another rasterizer, are.
        let (skia, resvg) = (draw(true, 0.0, 0.0, 0.0), draw(false, 0.0, 0.0, 0.0));
        let (fs, fr) = (Frame { w: skia.0, h: skia.1, px: &skia.2 }, Frame { w: resvg.0, h: resvg.1, px: &resvg.2 });
        let edges: Vec<usize> = (0..skia.2.len()).filter(|&i| fs.is_edge(i) && delta(skia.2[i], resvg.2[i]) > 3).collect();
        assert!(edges.iter().all(|&i| same_colours(fs, fr, i)));
    }

    /// The run total counts only the parts that let pixels through.
    #[test]
    fn the_summary_totals_the_pixels_let_through() {
        let visual = vec![serde_json::json!({"controls": [
            {"key": "a", "edges": {"chrome": {"let_through_px": 12}, "glyph": {"let_through_px": 3}}},
            {"key": "b", "edges": {"chrome": {"let_through_px": 0}}},
            {"key": "c"}]})];
        assert_eq!(summary(&visual), "EDGES (#671): 15 anti-aliased edge pixels let through, in 2 parts of 1 control checks");
    }

    /// A shape that is missing is not an anti-aliasing difference: its pixels flip.
    /// A bar 1.5 pixels wide has no solid pixel, so the colours beside an edge pixel can be lighter
    /// than the pixel itself, and its coverage would clamp. Widened by a quarter pixel, it fails
    /// (#672's review: it read 0.168 px of width and passed).
    #[test]
    fn a_thin_bar_without_solid_pixels_a_quarter_pixel_wider_fails() {
        let (fit, _, _) = judge(&bar(8.125, 9.625, [0; 3]), &bar(8.0, 9.75, [0; 3]));
        assert!(!fit.same, "{fit:?}");
        assert!(fit.clipped > 0, "{fit:?}");
    }

    /// A `w` by `h` frame: the union of black rectangles `(x0, x1, y0, y1)` on white, each pixel
    /// covered by its area, sampled at an eighth of a pixel (exact for edges on eighths).
    fn rects(w: usize, h: usize, rs: &[(f64, f64, f64, f64)]) -> (usize, usize, Vec<[u8; 4]>) {
        let px = (0..w * h).map(|i| {
            let (x, y) = ((i % w) as f64, (i / w) as f64);
            let n = (0..64).filter(|k| {
                let (sx, sy) = (x + ((k % 8) as f64 + 0.5) / 8.0, y + ((k / 8) as f64 + 0.5) / 8.0);
                rs.iter().any(|&(x0, x1, y0, y1)| sx > x0 && sx < x1 && sy > y0 && sy < y1)
            }).count();
            let v = (255.0 * (1.0 - n as f64 / 64.0)).round() as u8;
            [v, v, v, 255]
        }).collect();
        (w, h, px)
    }

    /// Two bars joined by a crossbar far away, one a quarter pixel wider and the other a quarter
    /// pixel narrower over 40 px: their width changes must not average out across the crossbar
    /// (#672's review: it read 0.051 px and passed; without the crossbar, 0.267).
    #[test]
    fn joined_bars_one_wider_one_narrower_fail() {
        let cross = (6.5, 15.5, 52.0, 56.0);
        let jewel = rects(32, 64, &[(6.5, 9.5, 4.0, 54.0), (12.5, 15.5, 4.0, 54.0), cross]);
        let rune = rects(32, 64, &[(6.5, 9.5, 4.0, 54.0), (6.375, 9.625, 10.0, 50.0),
            (12.5, 15.5, 4.0, 10.0), (12.625, 15.375, 10.0, 50.0), (12.5, 15.5, 50.0, 54.0), cross]);
        let (fit, _, _) = judge(&jewel, &rune);
        assert!(!fit.same, "{fit:?}");
    }

    /// A bar 1.875 pixels wide: its darkest pixels are gray 16, and widened by a quarter pixel
    /// they turn black. Clipping by 16 levels hid that (#672's review: 0.134 px of width, passed).
    #[test]
    fn a_bar_with_gray_cores_a_quarter_pixel_wider_fails() {
        let (fit, _, _) = judge(&bar(6.0625, 7.9375, [0; 3]), &bar(5.9375, 8.0625, [0; 3]));
        assert!(!fit.same, "{fit:?}");
        assert!(fit.clipped > 0, "{fit:?}");
    }

    /// A gray 207 bar 1.9 pixels wide on white, a quarter pixel wider: two levels of that edge
    /// are 0.04 of its coverage, so the tolerance is in coverage (#672's review: 0.174 px, passed).
    #[test]
    fn a_low_contrast_thin_bar_a_quarter_pixel_wider_fails() {
        let (fit, _, _) = judge(&bar(2.05, 3.95, [207; 3]), &bar(1.925, 4.075, [207; 3]));
        assert!(!fit.same, "{fit:?}");
    }

    #[test]
    fn a_missing_shape_flips_pixels() {
        let jewel = draw(true, 0.0, 0.0, 0.0);
        let rune = draw(true, 2.0, 0.0, 0.0);
        let (fit, _, _) = judge(&jewel, &rune);
        assert!(!fit.same && fit.flips > 0, "{fit:?}");
    }
}
