//! Skia's analytic anti-aliasing, for SVG icons that must have Jewel's edge pixels (#505).
//!
//! Jewel draws an SVG icon through Compose's `SvgPainter`, which renders it into a CPU bitmap
//! with Skia's software rasteriser. Skia fills a path with analytic anti-aliasing (AAA,
//! `src/core/SkScan_AAAPath.cpp`): it turns each curve into a few line segments in 16.16 fixed
//! point, snaps their ends to quarter pixels in y, and computes the area each pixel covers. resvg
//! and tiny-skia fill with 4x4 supersampling instead, so a curved edge gets other coverage values:
//! up to 23 levels apart on the on/off button's knob at 2x.
//!
//! This module is a port of that rasteriser, at Skia's revision of 2026-11: the edges
//! (`SkAnalyticEdge.cpp`, `SkEdgeBuilder.cpp`), the two edge walkers and the additive blitters
//! (`SkScan_AAAPath.cpp`), and the legacy 32-bit blitter that blends a solid colour into the
//! bitmap (`SkBlitter_ARGB32.cpp`). Names follow Skia's, so the two can be read side by side.
//! [`svg_rgba`] draws an SVG with it; it draws only what an icon of solid fills and strokes needs,
//! and returns `None` for anything else, so the caller can use resvg instead.
//!
//! Known gaps, none of which the on/off button's images reach: a path that leaves the image
//! (Skia clips its edges first), a path that is a plain rectangle (Skia blits it as a "fat"
//! rectangle), conics (`<rect rx>` and `<circle>` reach here as cubics, from usvg), gradients,
//! group opacity, clips, masks, filters, images and text. Skia's SIMD blends round a little
//! differently per CPU; this module uses the portable formulas, within one level of each.
//!
//! Skia is under this license:
//!
//! Copyright (c) 2011 Google Inc. All rights reserved.
//!
//! Redistribution and use in source and binary forms, with or without
//! modification, are permitted provided that the following conditions are
//! met:
//!
//!   * Redistributions of source code must retain the above copyright
//!     notice, this list of conditions and the following disclaimer.
//!
//!   * Redistributions in binary form must reproduce the above copyright
//!     notice, this list of conditions and the following disclaimer in
//!     the documentation and/or other materials provided with the
//!     distribution.
//!
//!   * Neither the name of the copyright holder nor the names of its
//!     contributors may be used to endorse or promote products derived
//!     from this software without specific prior written permission.
//!
//! THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
//! "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
//! LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
//! A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
//! OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
//! SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
//! LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
//! DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
//! THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
//! (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
//! OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
use resvg::tiny_skia::{Path, PathSegment, Point};
use resvg::{tiny_skia, usvg};

type Fixed = i32;
type FDot6 = i32;

const FIXED_1: Fixed = 1 << 16;
const FIXED_HALF: Fixed = 1 << 15;
/// Skia's `SkAnalyticEdge::kDefaultAccuracy`: edge ends snap to 1/4 pixel in y.
const ACCURACY: i32 = 2;
/// `MAX_COEFF_SHIFT`: a curve is at most 64 line segments.
const MAX_COEFF_SHIFT: i32 = 6;
const NONE: usize = usize::MAX;

fn floor_to_int(x: Fixed) -> i32 { x >> 16 }
fn ceil_to_int(x: Fixed) -> i32 { x.wrapping_add(FIXED_1 - 1) >> 16 }
fn round_to_int(x: Fixed) -> i32 { x.wrapping_add(FIXED_HALF) >> 16 }
fn floor_to_fixed(x: Fixed) -> Fixed { ((x as u32) & 0xFFFF_0000) as i32 }
fn ceil_to_fixed(x: Fixed) -> Fixed { ((x as u32).wrapping_add((FIXED_1 - 1) as u32) & 0xFFFF_0000) as i32 }
fn round_to_fixed(x: Fixed) -> Fixed { ((x as u32).wrapping_add(FIXED_HALF as u32) & 0xFFFF_0000) as i32 }
fn fixed_mul(a: Fixed, b: Fixed) -> Fixed { ((a as i64 * b as i64) >> 16) as i32 }
fn fdot6_to_fixed(x: FDot6) -> Fixed { x.wrapping_shl(10) }
fn fixed_to_fdot6(x: Fixed) -> FDot6 { x >> 10 }
fn fdot6_round(x: FDot6) -> i32 { (x + 32) >> 6 }
fn pin_i32(x: i64) -> i32 { x.clamp(i32::MIN as i64, i32::MAX as i64) as i32 }
fn fixed_div(a: i32, b: i32) -> Fixed { pin_i32(((a as i64) << 16) / b as i64) }

/// `SkFDot6Div`.
fn fdot6_div(a: FDot6, b: FDot6) -> Fixed {
    if i16::try_from(a).is_ok() { (a << 16) / b } else { fixed_div(a, b) }
}

/// Skia's `quick_inverse`, whose table holds `-(1 << 22) / (1024 - i)`, rounded toward zero.
fn quick_inverse(x: FDot6) -> Fixed { if x == 0 { 0 } else { (1 << 22) / x } }

/// `quick_div`: the table's inverse when `b` is in its range, else `SkFDot6Div`.
fn quick_div(a: FDot6, b: FDot6) -> Fixed {
    if b.abs() >= 1 << 3 && b.abs() < 1024 && a.abs() < 1 << 12 { (a * quick_inverse(b)) >> 6 } else { fdot6_div(a, b) }
}

/// `SkAnalyticEdge::SnapY`.
fn snap_y(y: Fixed) -> Fixed {
    ((((y as u32).wrapping_add((FIXED_1 >> (ACCURACY + 1)) as u32)) >> (16 - ACCURACY)) << (16 - ACCURACY)) as i32
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Line, Quad, Cubic }

/// `SkAnalyticEdge` with the fields of its quadratic and cubic subclasses. The edges form a
/// doubly linked list by index in [`Edges::e`].
#[derive(Clone, Debug)]
struct Edge {
    next: usize,
    prev: usize,
    x: Fixed,
    dx: Fixed,
    upper_x: Fixed,
    y: Fixed,
    upper_y: Fixed,
    lower_y: Fixed,
    dy: Fixed,
    kind: Kind,
    curve_count: i8,
    curve_shift: u8,
    winding: i32,
    // SkAnalyticQuadraticEdge
    qx: Fixed, qy: Fixed, qdx: Fixed, qdy: Fixed, qddx: Fixed, qddy: Fixed, q_last_x: Fixed, q_last_y: Fixed,
    snapped_x: Fixed,
    snapped_y: Fixed,
    // SkAnalyticCubicEdge
    cx: Fixed, cy: Fixed, cdx: Fixed, cdy: Fixed, cddx: Fixed, cddy: Fixed, cdddx: Fixed, cdddy: Fixed,
    c_last_x: Fixed, c_last_y: Fixed,
    to_fixed_shift: u8,
}

impl Default for Edge {
    fn default() -> Self {
        Edge {
            next: NONE, prev: NONE, x: 0, dx: 0, upper_x: 0, y: 0, upper_y: 0, lower_y: 0, dy: 0, kind: Kind::Line,
            curve_count: 0, curve_shift: 0, winding: 1, qx: 0, qy: 0, qdx: 0, qdy: 0, qddx: 0, qddy: 0, q_last_x: 0,
            q_last_y: 0, snapped_x: 0, snapped_y: 0, cx: 0, cy: 0, cdx: 0, cdy: 0, cddx: 0, cddy: 0, cdddx: 0, cdddy: 0,
            c_last_x: 0, c_last_y: 0, to_fixed_shift: 0,
        }
    }
}

impl Edge {
    fn go_y(&mut self, y: Fixed) {
        if y == self.y.wrapping_add(FIXED_1) {
            self.x = self.x.saturating_add(self.dx);
            self.y = y;
        } else if y != self.y {
            self.x = pin_i32(self.upper_x as i64 + ((self.dx as i64 * (y - self.upper_y) as i64) >> 16));
            self.y = y;
        }
    }

    fn go_y_shift(&mut self, y: Fixed, y_shift: i32) {
        self.y = y;
        self.x = self.x.saturating_add(self.dx >> y_shift);
    }

    fn set_line(&mut self, p0: Point, p1: Point) -> bool {
        let m = (1 << ACCURACY) as f32;
        let fx = |v: f32| fdot6_to_fixed((v * m * 64.0) as i32) >> ACCURACY;
        let (mut x0, mut y0, mut x1, mut y1) = (fx(p0.x), snap_y(fx(p0.y)), fx(p1.x), snap_y(fx(p1.y)));
        let mut winding = 1;
        if y0 > y1 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
            winding = -1;
        }
        let dy = fixed_to_fdot6(y1 - y0);
        if dy == 0 { return false }
        let dx = fixed_to_fdot6(x1 - x0);
        let slope = quick_div(dx, dy);
        let abs_slope = slope.abs();
        self.x = x0;
        self.dx = slope;
        self.upper_x = x0;
        self.y = y0;
        self.upper_y = y0;
        self.lower_y = y1;
        self.dy = if dx == 0 || slope == 0 { i32::MAX } else if abs_slope < 1024 { quick_inverse(abs_slope) } else { quick_div(dy, dx).abs() };
        self.kind = Kind::Line;
        self.curve_count = 0;
        self.winding = winding;
        self.curve_shift = 0;
        true
    }

    fn update_line(&mut self, mut x0: Fixed, mut y0: Fixed, mut x1: Fixed, mut y1: Fixed, slope: Fixed) -> bool {
        if y0 > y1 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
            self.winding = -self.winding;
        }
        let dx = fixed_to_fdot6(x1 - x0);
        let dy = fixed_to_fdot6(y1 - y0);
        if dy == 0 { return false }
        let abs_slope = fixed_to_fdot6(slope).abs();
        self.x = x0;
        self.dx = slope;
        self.upper_x = x0;
        self.y = y0;
        self.upper_y = y0;
        self.lower_y = y1;
        self.dy = if dx == 0 || slope == 0 { i32::MAX } else if abs_slope < 1024 { quick_inverse(abs_slope) } else { quick_div(dy, dx).abs() };
        true
    }

    /// Moves a curve on to its next line segment. False when there is none.
    fn update(&mut self) -> bool {
        if self.curve_count < 0 { self.update_cubic() } else if self.curve_count > 0 { self.update_quadratic() } else { false }
    }

    fn set_quadratic(&mut self, pts: &[Point; 3]) -> bool {
        let scale = (1 << (ACCURACY + 6)) as f32;
        let f = |v: f32| (v * scale) as i32;
        let (mut x0, mut y0, x1, y1, mut x2, mut y2) = (f(pts[0].x), f(pts[0].y), f(pts[1].x), f(pts[1].y), f(pts[2].x), f(pts[2].y));
        let mut winding = 1;
        if y0 > y2 {
            std::mem::swap(&mut x0, &mut x2);
            std::mem::swap(&mut y0, &mut y2);
            winding = -1;
        }
        if fdot6_round(y0) == fdot6_round(y2) { return false }
        let mut shift = {
            let dx = ((x1 << 1) - x0 - x2) >> 2;
            let dy = ((y1 << 1) - y0 - y2) >> 2;
            diff_to_shift(dx, dy, ACCURACY)
        };
        if shift == 0 { shift = 1 } else if shift > MAX_COEFF_SHIFT { shift = MAX_COEFF_SHIFT }
        self.winding = winding;
        self.kind = Kind::Quad;
        self.curve_count = (1 << shift) as i8;
        self.curve_shift = (shift - 1) as u8;
        let div2 = |v: FDot6| v.wrapping_shl(16 - 6 - 1);
        let (a, b) = (div2(x0 - x1 - x1 + x2), fdot6_to_fixed(x1 - x0));
        self.qx = fdot6_to_fixed(x0);
        self.qdx = b + (a >> shift);
        self.qddx = a >> (shift - 1);
        let (a, b) = (div2(y0 - y1 - y1 + y2), fdot6_to_fixed(y1 - y0));
        self.qy = fdot6_to_fixed(y0);
        self.qdy = b + (a >> shift);
        self.qddy = a >> (shift - 1);
        self.q_last_x = fdot6_to_fixed(x2);
        self.q_last_y = fdot6_to_fixed(y2);
        for v in [&mut self.qx, &mut self.qy, &mut self.qdx, &mut self.qdy, &mut self.qddx, &mut self.qddy, &mut self.q_last_x, &mut self.q_last_y] {
            *v >>= ACCURACY;
        }
        self.qy = snap_y(self.qy);
        self.q_last_y = snap_y(self.q_last_y);
        self.snapped_x = self.qx;
        self.snapped_y = self.qy;
        self.update_quadratic()
    }

    fn update_quadratic(&mut self) -> bool {
        let mut success = false;
        let mut count = self.curve_count as i32;
        let (mut oldx, mut oldy, mut dx, mut dy) = (self.qx, self.qy, self.qdx, self.qdy);
        let (mut newx, mut newy, mut new_snapped_x, mut new_snapped_y);
        let shift = self.curve_shift as i32;
        loop {
            let slope;
            count -= 1;
            if count > 0 {
                newx = oldx + (dx >> shift);
                newy = oldy + (dy >> shift);
                if (dy >> shift).abs() >= FIXED_1 * 2 && ((dy.abs() as i64) << 6) > dx.abs() as i64 {
                    let diff_y = fixed_to_fdot6(newy - self.snapped_y);
                    slope = if diff_y != 0 { quick_div(fixed_to_fdot6(newx - self.snapped_x), diff_y) } else { i32::MAX };
                    new_snapped_y = self.q_last_y.min(round_to_fixed(newy));
                    new_snapped_x = newx - fixed_mul(slope, newy - new_snapped_y);
                } else {
                    new_snapped_y = self.q_last_y.min(snap_y(newy));
                    new_snapped_x = newx;
                    let diff_y = fixed_to_fdot6(new_snapped_y - self.snapped_y);
                    slope = if diff_y != 0 { quick_div(fixed_to_fdot6(newx - self.snapped_x), diff_y) } else { i32::MAX };
                }
                dx += self.qddx;
                dy += self.qddy;
            } else {
                newx = self.q_last_x;
                newy = self.q_last_y;
                new_snapped_y = newy;
                new_snapped_x = newx;
                let diff_y = fixed_to_fdot6(newy - self.snapped_y);
                slope = if diff_y != 0 { quick_div(fixed_to_fdot6(newx - self.snapped_x), diff_y) } else { i32::MAX };
            }
            if slope < i32::MAX {
                success = self.update_line(self.snapped_x, self.snapped_y, new_snapped_x, new_snapped_y, slope);
            }
            oldx = newx;
            oldy = newy;
            if !(count > 0 && !success) { break }
        }
        let _ = (oldx, oldy);
        self.qx = newx;
        self.qy = newy;
        self.qdx = dx;
        self.qdy = dy;
        self.snapped_x = new_snapped_x;
        self.snapped_y = new_snapped_y;
        self.curve_count = count as i8;
        success
    }

    fn set_cubic(&mut self, pts: &[Point; 4]) -> bool {
        let scale = (1 << (ACCURACY + 6)) as f32;
        let f = |v: f32| (v * scale) as i32;
        let (mut x0, mut y0, mut x1, mut y1) = (f(pts[0].x), f(pts[0].y), f(pts[1].x), f(pts[1].y));
        let (mut x2, mut y2, mut x3, mut y3) = (f(pts[2].x), f(pts[2].y), f(pts[3].x), f(pts[3].y));
        let mut winding = 1;
        if y0 > y3 {
            std::mem::swap(&mut x0, &mut x3);
            std::mem::swap(&mut x1, &mut x2);
            std::mem::swap(&mut y0, &mut y3);
            std::mem::swap(&mut y1, &mut y2);
            winding = -1;
        }
        if fdot6_round(y0) == fdot6_round(y3) { return false }
        let mut shift = diff_to_shift(cubic_delta_from_line(x0, x1, x2, x3), cubic_delta_from_line(y0, y1, y2, y3), 2) + 1;
        if shift > MAX_COEFF_SHIFT { shift = MAX_COEFF_SHIFT }
        let mut up_shift = 6;
        let mut down_shift = shift + up_shift - 10;
        if down_shift < 0 {
            down_shift = 0;
            up_shift = 10 - shift;
        }
        self.winding = winding;
        self.kind = Kind::Cubic;
        self.curve_count = (-1i32 << shift) as i8;
        self.curve_shift = shift as u8;
        self.to_fixed_shift = down_shift as u8;
        let coeffs = |a: FDot6, b: FDot6, c: FDot6, d: FDot6| {
            let bb = (3 * (b - a)) << up_shift;
            let cc = (3 * (a - b - b + c)) << up_shift;
            let dd = (d + 3 * (b - c) - a) << up_shift;
            (bb + (cc >> shift) + (dd >> (2 * shift)),
             (2 * cc as i64 + ((3 * dd as i64) >> (shift - 1))) as i32,
             ((3 * dd as i64) >> (shift - 1)) as i32)
        };
        let (cdx, cddx, cdddx) = coeffs(x0, x1, x2, x3);
        let (cdy, cddy, cdddy) = coeffs(y0, y1, y2, y3);
        (self.cx, self.cdx, self.cddx, self.cdddx) = (fdot6_to_fixed(x0), cdx, cddx, cdddx);
        (self.cy, self.cdy, self.cddy, self.cdddy) = (fdot6_to_fixed(y0), cdy, cddy, cdddy);
        self.c_last_x = fdot6_to_fixed(x3);
        self.c_last_y = fdot6_to_fixed(y3);
        for v in [&mut self.cx, &mut self.cy, &mut self.cdx, &mut self.cdy, &mut self.cddx, &mut self.cddy, &mut self.cdddx,
                  &mut self.cdddy, &mut self.c_last_x, &mut self.c_last_y] {
            *v >>= ACCURACY;
        }
        self.cy = snap_y(self.cy);
        self.snapped_y = self.cy;
        self.c_last_y = snap_y(self.c_last_y);
        self.update_cubic()
    }

    fn update_cubic(&mut self) -> bool {
        let mut success;
        let mut count = self.curve_count as i32;
        let (mut oldx, mut oldy) = (self.cx, self.cy);
        let (mut newx, mut newy);
        let ddshift = self.curve_shift as i32;
        let dshift = self.to_fixed_shift as i32;
        loop {
            count += 1;
            if count < 0 {
                newx = oldx + (self.cdx >> dshift);
                self.cdx += self.cddx >> ddshift;
                self.cddx += self.cdddx;
                newy = oldy + (self.cdy >> dshift);
                self.cdy += self.cddy >> ddshift;
                self.cddy += self.cdddy;
            } else {
                newx = self.c_last_x;
                newy = self.c_last_y;
            }
            if newy < oldy { newy = oldy }
            let mut new_snapped_y = snap_y(newy);
            if self.c_last_y < new_snapped_y {
                new_snapped_y = self.c_last_y;
                count = 0;
            }
            let slope = if fixed_to_fdot6(new_snapped_y - self.snapped_y) == 0 { i32::MAX } else {
                fdot6_div(fixed_to_fdot6(newx - oldx), fixed_to_fdot6(new_snapped_y - self.snapped_y))
            };
            success = self.update_line(oldx, self.snapped_y, newx, new_snapped_y, slope);
            oldx = newx;
            oldy = newy;
            self.snapped_y = new_snapped_y;
            if !(count < 0 && !success) { break }
        }
        self.cx = newx;
        self.cy = newy;
        self.curve_count = count as i8;
        success
    }

    fn keep_continuous(&mut self) {
        match self.kind {
            Kind::Cubic => { self.cx = self.x; self.snapped_y = self.y; }
            Kind::Quad => { self.snapped_x = self.x; self.snapped_y = self.y; }
            Kind::Line => {}
        }
    }
}

fn cheap_distance(dx: FDot6, dy: FDot6) -> FDot6 {
    let (dx, dy) = (dx.abs(), dy.abs());
    if dx > dy { dx + (dy >> 1) } else { dy + (dx >> 1) }
}

fn diff_to_shift(dx: FDot6, dy: FDot6, shift_aa: i32) -> i32 {
    let dist = cheap_distance(dx, dy);
    let dist = (dist + (1 << (2 + shift_aa))) >> (3 + shift_aa);
    (32 - (dist as u32).leading_zeros() as i32) >> 1
}

fn cubic_delta_from_line(a: FDot6, b: FDot6, c: FDot6, d: FDot6) -> FDot6 {
    let one_third = ((a * 8 - b * 15 + 6 * c + d) * 19) >> 9;
    let two_third = ((a + 6 * b - c * 15 + d * 8) * 19) >> 9;
    one_third.abs().max(two_third.abs())
}

/// `valid_unit_divide` in `SkGeometry.cpp`.
fn valid_unit_divide(mut numer: f32, mut denom: f32) -> Option<f32> {
    if numer < 0.0 {
        numer = -numer;
        denom = -denom;
    }
    if denom == 0.0 || numer == 0.0 || numer >= denom { return None }
    let r = numer / denom;
    if r.is_nan() || r == 0.0 { return None }
    Some(r)
}

/// `SkFindUnitQuadRoots`.
fn find_unit_quad_roots(a: f32, b: f32, c: f32) -> Vec<f32> {
    if a == 0.0 { return valid_unit_divide(-c, b).into_iter().collect() }
    let dr = b as f64 * b as f64 - 4.0 * a as f64 * c as f64;
    if dr < 0.0 { return vec![] }
    let r = dr.sqrt() as f32;
    if !r.is_finite() { return vec![] }
    let q = if b < 0.0 { -(b - r) / 2.0 } else { -(b + r) / 2.0 };
    let mut roots: Vec<f32> = valid_unit_divide(q, a).into_iter().chain(valid_unit_divide(c, q)).collect();
    if roots.len() == 2 {
        if roots[0] > roots[1] { roots.swap(0, 1) } else if roots[0] == roots[1] { roots.pop(); }
    }
    roots
}

fn mix(a: Point, b: Point, t: f32) -> Point { Point::from_xy((b.x - a.x) * t + a.x, (b.y - a.y) * t + a.y) }

/// `SkChopCubicAt` at one `t`, into 7 points.
fn chop_cubic_at(src: &[Point; 4], t: f32) -> [Point; 7] {
    if t == 1.0 { return [src[0], src[1], src[2], src[3], src[3], src[3], src[3]] }
    let (ab, bc, cd) = (mix(src[0], src[1], t), mix(src[1], src[2], t), mix(src[2], src[3], t));
    let (abc, bcd) = (mix(ab, bc, t), mix(bc, cd, t));
    [src[0], ab, abc, mix(abc, bcd, t), bcd, cd, src[3]]
}

/// `SkChopCubicAtYExtrema`: the cubic cut into one to three pieces, each monotonic in y.
fn chop_cubic_at_y_extrema(src: &[Point; 4]) -> Vec<[Point; 4]> {
    let (a, b, c, d) = (src[0].y, src[1].y, src[2].y, src[3].y);
    let ts = find_unit_quad_roots(d - a + 3.0 * (b - c), 2.0 * (a - b - b + c), b - a);
    let mut out = Vec::new();
    let mut rest = *src;
    let mut last_t = 0.0f32;
    for (i, &t) in ts.iter().enumerate() {
        let local = if i == 0 { t } else { ((t - last_t) / (1.0 - last_t)).clamp(0.0, 1.0) };
        let p = chop_cubic_at(&rest, local);
        let mut first = [p[0], p[1], p[2], p[3]];
        rest = [p[3], p[4], p[5], p[6]];
        // flatten_double_cubic_extrema: the y extremum is flat.
        first[2].y = first[3].y;
        rest[1].y = rest[0].y;
        out.push(first);
        last_t = t;
    }
    out.push(rest);
    out
}

/// `SkChopQuadAtYExtrema`.
fn chop_quad_at_y_extrema(src: &[Point; 3]) -> Vec<[Point; 3]> {
    let (a, mut b, c) = (src[0].y, src[1].y, src[2].y);
    let ab = a - b;
    let bc = if ab < 0.0 { -(b - c) } else { b - c };
    if ab == 0.0 || bc < 0.0 {
        if let Some(t) = valid_unit_divide(a - b, a - b - b + c) {
            let p01 = mix(src[0], src[1], t);
            let p12 = mix(src[1], src[2], t);
            let mid = mix(p01, p12, t);
            let mut first = [src[0], p01, mid];
            let mut second = [mid, p12, src[2]];
            first[1].y = mid.y;
            second[1].y = mid.y;
            return vec![first, second];
        }
        b = if (a - b).abs() < (b - c).abs() { a } else { c };
    }
    vec![[Point::from_xy(src[0].x, a), Point::from_xy(src[1].x, b), Point::from_xy(src[2].x, c)]]
}

/// The edge list, with the sentinel head at index 0 and tail at index 1, as `aaa_fill_path` sets
/// them up.
struct Edges { e: Vec<Edge> }

const HEAD: usize = 0;
const TAIL: usize = 1;

impl Edges {
    fn remove(&mut self, i: usize) {
        let (p, n) = (self.e[i].prev, self.e[i].next);
        self.e[p].next = n;
        self.e[n].prev = p;
    }

    fn insert_after(&mut self, i: usize, after: usize) {
        let n = self.e[after].next;
        self.e[i].prev = after;
        self.e[i].next = n;
        self.e[n].prev = i;
        self.e[after].next = i;
    }

    fn backward_insert_based_on_x(&mut self, i: usize) {
        let x = self.e[i].x;
        let mut prev = self.e[i].prev;
        while self.e[prev].prev != NONE && self.e[prev].x > x { prev = self.e[prev].prev }
        if self.e[prev].next != i {
            self.remove(i);
            self.insert_after(i, prev);
        }
    }

    fn backward_insert_start(&self, mut prev: usize, x: Fixed) -> usize {
        while self.e[prev].prev != NONE && self.e[prev].x > x { prev = self.e[prev].prev }
        prev
    }
}

/// `SkAnalyticEdgeBuilder::buildEdges` for a path that lies inside the clip: the edges unsorted.
fn build_edges(path: &Path, can_cull_to_the_right: bool) -> Vec<Edge> {
    let mut list: Vec<Edge> = Vec::new();
    let add_line = |list: &mut Vec<Edge>, p0: Point, p1: Point| {
        let mut edge = Edge::default();
        if !edge.set_line(p0, p1) { return }
        let combine = if edge.dx == 0 && !list.is_empty() { combine_vertical(&edge, list.last_mut().unwrap(), can_cull_to_the_right) } else { Combine::No };
        match combine {
            Combine::Total => { list.pop(); }
            Combine::Partial => {}
            Combine::No => list.push(edge),
        }
    };
    // SkPathEdgeIter: each contour gets its closing line.
    let (mut move_pt, mut last, mut needs_close) = (Point::zero(), Point::zero(), false);
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                if needs_close { add_line(&mut list, last, move_pt); needs_close = false; }
                move_pt = p;
                last = p;
            }
            PathSegment::LineTo(p) => { add_line(&mut list, last, p); last = p; needs_close = true; }
            PathSegment::QuadTo(p1, p2) => {
                for q in chop_quad_at_y_extrema(&[last, p1, p2]) {
                    let mut edge = Edge::default();
                    if edge.set_quadratic(&q) { list.push(edge) }
                }
                last = p2;
                needs_close = true;
            }
            PathSegment::CubicTo(p1, p2, p3) => {
                for c in chop_cubic_at_y_extrema(&[last, p1, p2, p3]) {
                    let mut edge = Edge::default();
                    if edge.set_cubic(&c) { list.push(edge) }
                }
                last = p3;
                needs_close = true;
            }
            PathSegment::Close => {
                if needs_close { add_line(&mut list, last, move_pt); needs_close = false; }
                last = move_pt;
            }
        }
    }
    if needs_close { add_line(&mut list, last, move_pt) }
    list
}

enum Combine { No, Partial, Total }

/// `SkAnalyticEdgeBuilder::combineVertical`.
fn combine_vertical(edge: &Edge, last: &mut Edge, can_cull_to_the_right: bool) -> Combine {
    let approx = |a: Fixed, b: Fixed| (a - b).abs() < 0x100;
    if last.kind != Kind::Line || last.dx != 0 || edge.x != last.x { return Combine::No }
    if edge.winding == last.winding {
        if edge.lower_y == last.upper_y {
            last.upper_y = edge.upper_y;
            last.y = last.upper_y;
            return Combine::Partial;
        }
        if approx(edge.upper_y, last.lower_y) {
            last.lower_y = edge.lower_y;
            return Combine::Partial;
        }
        return Combine::No;
    }
    if !can_cull_to_the_right { return Combine::No }
    if approx(edge.upper_y, last.upper_y) {
        if approx(edge.lower_y, last.lower_y) { return Combine::Total }
        if edge.lower_y < last.lower_y {
            last.upper_y = edge.lower_y;
            last.y = last.upper_y;
            return Combine::Partial;
        }
        last.upper_y = last.lower_y;
        last.y = last.upper_y;
        last.lower_y = edge.lower_y;
        last.winding = edge.winding;
        return Combine::Partial;
    }
    if approx(edge.lower_y, last.lower_y) {
        if edge.upper_y > last.upper_y {
            last.lower_y = edge.upper_y;
            return Combine::Partial;
        }
        last.lower_y = last.upper_y;
        last.upper_y = edge.upper_y;
        last.y = last.upper_y;
        last.winding = edge.winding;
        return Combine::Partial;
    }
    Combine::No
}

/// A solid colour blended into premultiplied RGBA8 pixels as `SkARGB32_Blitter` and
/// `SkARGB32_Opaque_Blitter` blend it: the "real" blitter under the additive ones.
struct Dst<'a> { px: &'a mut [u8], w: i32, pm: [u32; 4] }

fn alpha_mul_q(c: [u32; 4], scale: u32) -> [u32; 4] { c.map(|v| (v * scale) >> 8) }

impl Dst<'_> {
    fn at(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        if x < 0 || y < 0 || x >= self.w { return None }
        let i = ((y * self.w + x) * 4) as usize;
        self.px.get_mut(i..i + 4)
    }

    fn get(&mut self, x: i32, y: i32) -> Option<[u32; 4]> { self.at(x, y).map(|p| [p[0] as u32, p[1] as u32, p[2] as u32, p[3] as u32]) }

    fn put(&mut self, x: i32, y: i32, c: [u32; 4]) {
        if let Some(p) = self.at(x, y) { for i in 0..4 { p[i] = c[i] as u8 } }
    }

    /// `SkBlitRow::Color32` for one pixel: `color` (premultiplied) over the pixel.
    fn color32(&mut self, x: i32, y: i32, color: [u32; 4]) {
        match color[3] {
            0 => {}
            255 => self.put(x, y, color),
            a => if let Some(d) = self.get(x, y) { let d = alpha_mul_q(d, 256 - a); self.put(x, y, [0, 1, 2, 3].map(|i| d[i] + color[i])) }
        }
    }

    fn blit_h(&mut self, x: i32, y: i32, w: i32) { for i in 0..w { self.color32(x + i, y, self.pm) } }

    /// `blitAntiH` with runs of one pixel each.
    fn blit_anti_h(&mut self, x: i32, y: i32, alphas: &[u8]) {
        for (i, &aa) in alphas.iter().enumerate() {
            let x = x + i as i32;
            if aa == 255 && self.pm[3] == 255 { self.put(x, y, self.pm) } else if aa > 0 { self.color32(x, y, alpha_mul_q(self.pm, aa as u32 + 1)) }
        }
    }

    fn blit_v(&mut self, x: i32, y: i32, h: i32, alpha: u8) {
        if alpha == 0 || self.pm[3] == 0 { return }
        let color = if alpha != 255 { alpha_mul_q(self.pm, alpha as u32 + 1) } else { self.pm };
        let dst_scale = 256 - color[3];
        for j in 0..h {
            if let Some(d) = self.get(x, y + j) { let d = alpha_mul_q(d, dst_scale); self.put(x, y + j, [0, 1, 2, 3].map(|i| color[i] + d[i])) }
        }
    }

    fn blit_rect(&mut self, x: i32, y: i32, w: i32, h: i32) { for j in 0..h { self.blit_h(x, y + j, w) } }

    /// `SkBlitter::blitAntiRect`.
    fn blit_anti_rect(&mut self, x: i32, y: i32, w: i32, h: i32, left: u8, right: u8) {
        if left > 0 { self.blit_v(x, y, h, left) }
        if w > 0 { self.blit_rect(x + 1, y, w, h) }
        if right > 0 { self.blit_v(x + 1 + w.max(0), y, h, right) }
    }

    fn blit_anti_h2(&mut self, x: i32, y: i32, a0: u8, a1: u8) {
        for (i, a) in [a0, a1].into_iter().enumerate() {
            let x = x + i as i32;
            let Some(d) = self.get(x, y) else { continue };
            let s = self.pm;
            let scale = a as u32 + 1;
            let c = if s[3] == 255 {
                // SkFastFourByteInterp
                [0, 1, 2, 3].map(|i| (s[i] * scale + (256 - scale) * d[i]) >> 8)
            } else {
                // SkBlendARGB32
                let prod = 0xFFFF - s[3] * scale;
                let dst_scale = (prod + (prod >> 8)) >> 8;
                let (s, d) = (alpha_mul_q(s, scale), alpha_mul_q(d, dst_scale));
                [0, 1, 2, 3].map(|i| s[i] + d[i])
            };
            self.put(x, y, c);
        }
    }

    /// `blit_mask_d32_a8`: an A8 coverage mask, in its portable form.
    fn blit_mask(&mut self, left: i32, top: i32, w: i32, h: i32, mask: impl Fn(i32, i32) -> u8) {
        let pm = self.pm;
        for y in top..top + h {
            for x in left..left + w {
                let m = mask(x, y) as u32;
                let Some(d) = self.get(x, y) else { continue };
                let m256 = m + 1;
                let scale = if pm[3] == 255 { 256 - m } else { 256 - ((pm[3] * m256) >> 8) };
                let (s, d) = (alpha_mul_q(pm, m256), alpha_mul_q(d, scale));
                self.put(x, y, [0, 1, 2, 3].map(|i| (s[i] + d[i]).min(255)));
            }
        }
    }
}

/// The additive blitters of `SkScan_AAAPath.cpp`.
enum Additive {
    /// `MaskAdditiveBlitter`: a small path's coverage in a mask, blitted at the end. The mask is
    /// one flat buffer with a spare byte at each end, as Skia's, so a write one pixel left of a
    /// row lands at the end of the row above.
    Mask { left: i32, top: i32, w: i32, h: i32, buf: Vec<u8> },
    /// `RunBasedAdditiveBlitter` (`safe` false) and `SafeRLEAdditiveBlitter` (`safe` true): one
    /// row of coverage, blitted when the walk moves to another row.
    Rle { left: i32, top: i32, w: i32, cur_y: i32, row: Vec<u8>, safe: bool },
}

impl Additive {
    fn is_mask(&self) -> bool { matches!(self, Additive::Mask { .. }) }

    fn mask_index(&self, x: i32, y: i32) -> Option<usize> {
        let Additive::Mask { left, top, w, buf, .. } = self else { return None };
        let i = 1 + (y - top) as i64 * *w as i64 + (x - left) as i64;
        (i >= 0 && (i as usize) < buf.len()).then_some(i as usize)
    }

    fn mask_add(&mut self, x: i32, y: i32, delta: u8, safe: bool) {
        if let Some(i) = self.mask_index(x, y) && let Additive::Mask { buf, .. } = self {
            buf[i] = if safe { (buf[i] as u32 + delta as u32).min(255) as u8 } else { catch_overflow(buf[i] as u32 + delta as u32) };
        }
    }

    fn mask_set(&mut self, x: i32, y: i32, v: u8) {
        if let Some(i) = self.mask_index(x, y) && let Additive::Mask { buf, .. } = self { buf[i] = v }
    }

    fn flush(&mut self, dst: &mut Dst) {
        if let Additive::Rle { left, top, cur_y, row, .. } = self && *cur_y >= *top {
            // Blitting 0 and 255 is faster, so Skia snaps the coverage near them.
            let snapped: Vec<u8> = row.iter().map(|&a| if a > 247 { 255 } else if a < 8 { 0 } else { a }).collect();
            dst.blit_anti_h(*left, *cur_y, &snapped);
            row.iter_mut().for_each(|a| *a = 0);
            *cur_y = *top - 1;
        }
    }

    fn check_y(&mut self, y: i32, dst: &mut Dst) {
        if let Additive::Rle { cur_y, .. } = self && *cur_y != y {
            self.flush(dst);
            if let Additive::Rle { cur_y, .. } = self { *cur_y = y }
        }
    }

    fn flush_if_y_changed(&mut self, y: Fixed, next_y: Fixed, dst: &mut Dst) {
        if !self.is_mask() && floor_to_int(y) != floor_to_int(next_y) { self.flush(dst) }
    }

    fn rle_add(&mut self, x: i32, delta: u8) {
        if let Additive::Rle { left, w, row, safe, .. } = self {
            let x = x - *left;
            if x >= 0 && x < *w {
                let a = &mut row[x as usize];
                *a = if *safe { (*a as u32 + delta as u32).min(255) as u8 } else { catch_overflow(*a as u32 + delta as u32) };
            }
        }
    }

    /// `blitAntiH(x, y, alpha)`.
    fn anti_h1(&mut self, x: i32, y: i32, alpha: u8, dst: &mut Dst) {
        if self.is_mask() { return self.mask_add(x, y, alpha, false) }
        self.check_y(y, dst);
        self.rle_add(x, alpha);
    }

    /// `blitAntiH(x, y, width, alpha)`.
    fn anti_hw(&mut self, x: i32, y: i32, width: i32, alpha: u8, dst: &mut Dst) {
        if self.is_mask() {
            for i in 0..width { self.mask_add(x + i, y, alpha, false) }
            return;
        }
        self.check_y(y, dst);
        for i in 0..width { self.rle_add(x + i, alpha) }
    }

    /// `blitAntiH(x, y, antialias, len)`.
    fn anti_h(&mut self, x: i32, y: i32, alphas: &[u8], dst: &mut Dst) {
        self.check_y(y, dst);
        for (i, &a) in alphas.iter().enumerate() { self.rle_add(x + i as i32, a) }
    }

    /// The real blitter's `blitV`: the mask blitter sets its bytes, the RLE ones pass it on.
    fn real_blit_v(&mut self, x: i32, y: i32, h: i32, alpha: u8, dst: &mut Dst) {
        if self.is_mask() {
            if alpha == 0 { return }
            for j in 0..h { self.mask_set(x, y + j, alpha) }
        } else {
            dst.blit_v(x, y, h, alpha);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn real_blit_anti_rect(&mut self, x: i32, y: i32, w: i32, h: i32, la: u8, ra: u8, dst: &mut Dst) {
        if self.is_mask() {
            self.real_blit_v(x, y, h, la, dst);
            self.real_blit_v(x + 1 + w, y, h, ra, dst);
            for j in 0..h { for i in 0..w { self.mask_set(x + 1 + i, y + j, 0xFF) } }
        } else {
            dst.blit_anti_rect(x, y, w, h, la, ra);
        }
    }

    fn finish(self, dst: &mut Dst) {
        match self {
            mut rle @ Additive::Rle { .. } => rle.flush(dst),
            Additive::Mask { left, top, w, h, buf } => dst.blit_mask(left, top, w, h, |x, y| buf[(1 + (y - top) * w + (x - left)) as usize]),
        }
    }
}

/// `SkAlphaRuns::CatchOverflow`, then the byte store.
fn catch_overflow(a: u32) -> u8 { (a - (a >> 8)) as u8 }

fn trapezoid_to_alpha(l1: Fixed, l2: Fixed) -> u8 { (((l1 + l2) / 2) >> 8) as u8 }

fn partial_triangle_to_alpha(a: Fixed, b: Fixed) -> u8 {
    let area = (a >> 11).wrapping_mul(a >> 11).wrapping_mul(b >> 11);
    ((area >> 8) & 0xFF) as u8
}

fn partial_alpha_h(alpha: u32, partial_height: Fixed) -> u8 { round_to_int((alpha as i32).wrapping_mul(partial_height)) as u8 }
fn partial_alpha(alpha: u8, full: u8) -> u8 { ((alpha as u32 * full as u32) >> 8) as u8 }
fn fixed_to_alpha(f: Fixed) -> u8 { partial_alpha_h(0xFF, f) }

fn approximate_intersection(mut l1: Fixed, mut r1: Fixed, mut l2: Fixed, mut r2: Fixed) -> Fixed {
    if l1 > r1 { std::mem::swap(&mut l1, &mut r1) }
    if l2 > r2 { std::mem::swap(&mut l2, &mut r2) }
    (l1.max(l2) + r1.min(r2)) / 2
}

/// Writes `v` at `i`, or nothing past the end: a row's helpers never panic on a malformed path.
fn put(alphas: &mut [u8], i: usize, v: u8) { if let Some(a) = alphas.get_mut(i) { *a = v } }

fn compute_alpha_above_line(alphas: &mut [u8], l: Fixed, r: Fixed, dy: Fixed, full: u8) {
    let rr = ceil_to_int(r);
    if rr <= 0 { return }
    if rr == 1 {
        put(alphas, 0, partial_alpha(((((rr << 17) - l - r) >> 9) & 0xFF) as u8, full));
        return;
    }
    let first = FIXED_1 - l;
    let last = r - ((rr - 1) << 16);
    let first_h = fixed_mul(first, dy);
    put(alphas, 0, (fixed_mul(first, first_h) >> 9) as u8);
    let mut alpha16 = first_h.saturating_add(dy >> 1);
    for i in 1..(rr - 1) as usize {
        put(alphas, i, (alpha16 >> 8) as u8);
        alpha16 = alpha16.saturating_add(dy);
    }
    put(alphas, (rr - 1) as usize, full.wrapping_sub(partial_triangle_to_alpha(last, dy)));
}

fn compute_alpha_below_line(alphas: &mut [u8], l: Fixed, r: Fixed, dy: Fixed, full: u8) {
    let rr = ceil_to_int(r);
    if rr <= 0 { return }
    if rr == 1 {
        put(alphas, 0, partial_alpha(trapezoid_to_alpha(l, r), full));
        return;
    }
    let first = FIXED_1 - l;
    let last = r - ((rr - 1) << 16);
    let last_h = fixed_mul(last, dy);
    put(alphas, (rr - 1) as usize, (fixed_mul(last, last_h) >> 9) as u8);
    let mut alpha16 = last_h.saturating_add(dy >> 1);
    for i in (1..(rr - 1) as usize).rev() {
        put(alphas, i, ((alpha16 >> 8) & 0xFF) as u8);
        alpha16 = alpha16.saturating_add(dy);
    }
    put(alphas, 0, full.wrapping_sub(partial_triangle_to_alpha(first, dy)));
}

/// The state `blit_trapezoid_row` and its helpers share: the additive blitter, the real one and
/// whether the mask row is in use.
struct Blit<'a, 'b> { add: &'a mut Additive, dst: &'a mut Dst<'b> }

impl Blit<'_, '_> {
    fn single_alpha(&mut self, y: i32, x: i32, alpha: u8, full: u8, mask: bool, no_real: bool) {
        if mask {
            if full == 0xFF && !no_real { self.add.mask_set(x, y, alpha) } else { self.add.mask_add(x, y, partial_alpha(alpha, full), true) }
        } else if full == 0xFF && !no_real {
            self.add.real_blit_v(x, y, 1, alpha, self.dst);
        } else {
            self.add.anti_h1(x, y, partial_alpha(alpha, full), self.dst);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn two_alphas(&mut self, y: i32, x: i32, a1: u8, a2: u8, full: u8, mask: bool, no_real: bool) {
        if mask {
            self.add.mask_add(x, y, a1, true);
            self.add.mask_add(x + 1, y, a2, true);
        } else if full == 0xFF && !no_real {
            self.dst.blit_anti_h2(x, y, a1, a2);
        } else {
            self.add.anti_h1(x, y, a1, self.dst);
            self.add.anti_h1(x + 1, y, a2, self.dst);
        }
    }

    fn full_alpha(&mut self, y: i32, x: i32, len: i32, full: u8, mask: bool, no_real: bool) {
        if mask {
            for i in 0..len { self.add.mask_add(x + i, y, full, true) }
        } else if full == 0xFF && !no_real {
            self.dst.blit_h(x, y, len);
        } else {
            self.add.anti_hw(x, y, len, full, self.dst);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn aaa_trapezoid_row(&mut self, y: i32, ul: Fixed, ur: Fixed, ll: Fixed, lr: Fixed, l_dy: Fixed, r_dy: Fixed, full: u8,
                         mask: bool, no_real: bool) {
        let l = floor_to_int(ul);
        let r = ceil_to_int(lr);
        let len = r - l;
        if len == 1 {
            let alpha = trapezoid_to_alpha(ur - ul, lr - ll);
            return self.single_alpha(y, l, alpha, full, mask, no_real);
        }
        if len <= 1 { return }
        let n = len as usize;
        let mut alphas = vec![full; n];
        let mut temp = vec![0u8; n + 1];
        let u_l = floor_to_int(ul);
        let l_l = ceil_to_int(ll);
        if u_l + 2 == l_l {
            let first = (u_l << 16) + FIXED_1 - ul;
            let second = ll - ul - first;
            let a1 = full.wrapping_sub(partial_triangle_to_alpha(first, l_dy));
            let a2 = partial_triangle_to_alpha(second, l_dy);
            alphas[0] = alphas[0].saturating_sub(a1);
            if let Some(a) = alphas.get_mut(1) { *a = a.saturating_sub(a2) }
        } else {
            let off = (u_l - l).max(0) as usize;
            compute_alpha_below_line(temp.get_mut(off..).unwrap_or_default(), ul - (u_l << 16), ll - (u_l << 16), l_dy, full);
            for i in u_l..l_l {
                let k = (i - l) as usize;
                if k < n { alphas[k] = alphas[k].saturating_sub(temp[k]) }
            }
        }
        let u_r = floor_to_int(ur);
        let l_r = ceil_to_int(lr);
        if u_r + 2 == l_r {
            let first = (u_r << 16) + FIXED_1 - ur;
            let second = lr - ur - first;
            let a1 = partial_triangle_to_alpha(first, r_dy);
            let a2 = full.wrapping_sub(partial_triangle_to_alpha(second, r_dy));
            alphas[n - 2] = alphas[n - 2].saturating_sub(a1);
            alphas[n - 1] = alphas[n - 1].saturating_sub(a2);
        } else {
            let off = (u_r - l).max(0) as usize;
            compute_alpha_above_line(temp.get_mut(off..).unwrap_or_default(), ur - (u_r << 16), lr - (u_r << 16), r_dy, full);
            for i in u_r..l_r {
                let k = (i - l) as usize;
                if k < n { alphas[k] = alphas[k].saturating_sub(temp[k]) }
            }
        }
        if mask {
            for (i, &a) in alphas.iter().enumerate() { self.add.mask_add(l + i as i32, y, a, true) }
        } else if full == 0xFF && !no_real {
            self.dst.blit_anti_h(l, y, &alphas);
        } else {
            self.add.anti_h(l, y, &alphas, self.dst);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trapezoid_row(&mut self, y: i32, mut ul: Fixed, mut ur: Fixed, mut ll: Fixed, mut lr: Fixed, l_dy: Fixed, r_dy: Fixed,
                     full: u8, mask: bool, no_real: bool) {
        if ul > ur { return }
        if ll > lr {
            ll = approximate_intersection(ul, ll, ur, lr);
            lr = ll;
        }
        if ul == ur && ll == lr { return }
        if ul > ll { std::mem::swap(&mut ul, &mut ll) }
        if ur > lr { std::mem::swap(&mut ur, &mut lr) }
        let join_left = ceil_to_fixed(ll);
        let join_rite = floor_to_fixed(ur);
        if join_left <= join_rite {
            if ul < join_left {
                let len = ceil_to_int(join_left - ul);
                if len == 1 {
                    let alpha = trapezoid_to_alpha(join_left - ul, join_left - ll);
                    self.single_alpha(y, ul >> 16, alpha, full, mask, no_real);
                } else if len == 2 {
                    let first = join_left - FIXED_1 - ul;
                    let second = ll - ul - first;
                    let a1 = partial_triangle_to_alpha(first, l_dy);
                    let a2 = full.wrapping_sub(partial_triangle_to_alpha(second, l_dy));
                    self.two_alphas(y, ul >> 16, a1, a2, full, mask, no_real);
                } else {
                    self.aaa_trapezoid_row(y, ul, join_left, ll, join_left, l_dy, i32::MAX, full, mask, no_real);
                }
            }
            if join_left < join_rite {
                self.full_alpha(y, floor_to_int(join_left), floor_to_int(join_rite - join_left), full, mask, no_real);
            }
            if lr > join_rite {
                let len = ceil_to_int(lr - join_rite);
                if len == 1 {
                    let alpha = trapezoid_to_alpha(ur - join_rite, lr - join_rite);
                    self.single_alpha(y, join_rite >> 16, alpha, full, mask, no_real);
                } else if len == 2 {
                    let first = join_rite + FIXED_1 - ur;
                    let second = lr - ur - first;
                    let a1 = full.wrapping_sub(partial_triangle_to_alpha(first, r_dy));
                    let a2 = partial_triangle_to_alpha(second, r_dy);
                    self.two_alphas(y, join_rite >> 16, a1, a2, full, mask, no_real);
                } else {
                    self.aaa_trapezoid_row(y, join_rite, ur, join_rite, lr, i32::MAX, r_dy, full, mask, no_real);
                }
            }
        } else {
            self.aaa_trapezoid_row(y, ul, ur, ll, lr, l_dy, r_dy, full, mask, no_real);
        }
    }
}

fn is_smooth_enough_one(edges: &Edges, this: usize, next: usize) -> bool {
    let t = &edges.e[this];
    if t.curve_count < 0 {
        let dd = t.curve_shift as i32;
        return t.cdx.abs() >> 1 >= t.cddx.abs() >> dd && t.cdy.abs() >> 1 >= t.cddy.abs() >> dd
            && (t.cdy - (t.cddy >> dd)) >> t.to_fixed_shift >= FIXED_1;
    } else if t.curve_count > 0 {
        return t.qdx.abs() >> 1 >= t.qddx.abs() && t.qdy.abs() >> 1 >= t.qddy.abs()
            && (t.qdy - t.qddy) >> t.curve_shift >= FIXED_1;
    }
    let n = &edges.e[next];
    n.dx.saturating_sub(t.dx).saturating_abs() <= FIXED_1 && n.lower_y - n.upper_y >= FIXED_1
}

fn is_smooth_enough(edges: &Edges, left: usize, rite: usize, curr: usize, stop_y: i32) -> bool {
    if edges.e[curr].upper_y >= stop_y << 16 { return false }
    let (le, re) = (&edges.e[left], &edges.e[rite]);
    if le.lower_y + FIXED_1 < re.lower_y { return is_smooth_enough_one(edges, left, curr) }
    if le.lower_y > re.lower_y + FIXED_1 { return is_smooth_enough_one(edges, rite, curr) }
    let mut curr = curr;
    let mut next_curr = edges.e[curr].next;
    if edges.e[next_curr].upper_y >= stop_y << 16 { return false }
    if edges.e[next_curr].upper_x < edges.e[curr].upper_x { std::mem::swap(&mut curr, &mut next_curr) }
    is_smooth_enough_one(edges, left, curr) && is_smooth_enough_one(edges, rite, next_curr)
}

/// `aaa_walk_convex_edges`.
fn walk_convex_edges(edges: &mut Edges, b: &mut Blit, stop_y: i32, left_bound: Fixed, rite_bound: Fixed, is_mask: bool) {
    let mut left_e = edges.e[HEAD].next;
    let mut rite_e = edges.e[left_e].next;
    let mut curr_e = edges.e[rite_e].next;
    let mut y = edges.e[left_e].upper_y.max(edges.e[rite_e].upper_y);
    'walk: loop {
        while edges.e[left_e].lower_y <= y || edges.e[rite_e].lower_y <= y {
            while edges.e[left_e].lower_y <= y {
                if !edges.e[left_e].update() {
                    if floor_to_int(edges.e[curr_e].upper_y) >= stop_y { break 'walk }
                    left_e = curr_e;
                    curr_e = edges.e[curr_e].next;
                }
            }
            while edges.e[rite_e].lower_y <= y {
                if !edges.e[rite_e].update() {
                    if floor_to_int(edges.e[curr_e].upper_y) >= stop_y { break 'walk }
                    rite_e = curr_e;
                    curr_e = edges.e[curr_e].next;
                }
            }
            let prev_y = y;
            y = y.max(edges.e[left_e].upper_y).max(edges.e[rite_e].upper_y);
            b.add.flush_if_y_changed(prev_y, y, b.dst);
        }
        if floor_to_int(y) >= stop_y { break }
        edges.e[left_e].go_y(y);
        edges.e[rite_e].go_y(y);
        {
            let (l, r) = (&edges.e[left_e], &edges.e[rite_e]);
            if l.x > r.x || (l.x == r.x && l.dx > r.dx) { std::mem::swap(&mut left_e, &mut rite_e) }
        }
        let mut local_bot = edges.e[left_e].lower_y.min(edges.e[rite_e].lower_y);
        if is_smooth_enough(edges, left_e, rite_e, curr_e, stop_y) { local_bot = ceil_to_fixed(local_bot) }
        local_bot = local_bot.min(stop_y << 16);

        let mut left = edges.e[left_e].x.clamp(left_bound, rite_bound);
        let d_left = edges.e[left_e].dx;
        let mut rite = edges.e[rite_e].x.clamp(left_bound, rite_bound);
        let d_rite = edges.e[rite_e].dx;
        if (d_left | d_rite) == 0 {
            let full_left = ceil_to_int(left);
            let full_rite = floor_to_int(rite);
            let partial_left = (full_left << 16) - left;
            let partial_rite = rite - (full_rite << 16);
            let full_top = ceil_to_int(y);
            let full_bot = floor_to_int(local_bot);
            let mut partial_top = (full_top << 16) - y;
            let mut partial_bot = local_bot - (full_bot << 16);
            if full_top > full_bot {
                partial_top -= FIXED_1 - partial_bot;
                partial_bot = 0;
            }
            if full_rite >= full_left {
                if partial_top > 0 {
                    if partial_left > 0 { b.add.anti_h1(full_left - 1, full_top - 1, fixed_to_alpha(fixed_mul(partial_top, partial_left)), b.dst) }
                    b.add.anti_hw(full_left, full_top - 1, full_rite - full_left, fixed_to_alpha(partial_top), b.dst);
                    if partial_rite > 0 { b.add.anti_h1(full_rite, full_top - 1, fixed_to_alpha(fixed_mul(partial_top, partial_rite)), b.dst) }
                    b.add.flush_if_y_changed(y, y + partial_top, b.dst);
                }
                if full_bot > full_top && (full_rite > full_left || fixed_to_alpha(partial_left) > 0 || fixed_to_alpha(partial_rite) > 0) {
                    b.add.real_blit_anti_rect(full_left - 1, full_top, full_rite - full_left, full_bot - full_top,
                                              fixed_to_alpha(partial_left), fixed_to_alpha(partial_rite), b.dst);
                }
                if partial_bot > 0 {
                    if partial_left > 0 { b.add.anti_h1(full_left - 1, full_bot, fixed_to_alpha(fixed_mul(partial_bot, partial_left)), b.dst) }
                    b.add.anti_hw(full_left, full_bot, full_rite - full_left, fixed_to_alpha(partial_bot), b.dst);
                    if partial_rite > 0 { b.add.anti_h1(full_rite, full_bot, fixed_to_alpha(fixed_mul(partial_bot, partial_rite)), b.dst) }
                }
            } else {
                let width = rite - left;
                if width > 0 {
                    if partial_top > 0 {
                        b.add.anti_hw(full_left - 1, full_top - 1, 1, fixed_to_alpha(fixed_mul(partial_top, width)), b.dst);
                        b.add.flush_if_y_changed(y, y + partial_top, b.dst);
                    }
                    if full_bot > full_top { b.add.real_blit_v(full_left - 1, full_top, full_bot - full_top, fixed_to_alpha(width), b.dst) }
                    if partial_bot > 0 { b.add.anti_hw(full_left - 1, full_bot, 1, fixed_to_alpha(fixed_mul(partial_bot, width)), b.dst) }
                }
            }
            y = local_bot;
        } else {
            const SNAP_DIGIT: Fixed = FIXED_1 >> 4;
            const SNAP_HALF: Fixed = SNAP_DIGIT >> 1;
            const SNAP_MASK: Fixed = !(SNAP_DIGIT - 1);
            left += SNAP_HALF;
            rite += SNAP_HALF;
            let min_x = left_bound + SNAP_HALF;
            let max_x = rite_bound + SNAP_HALF;
            let mut count = ceil_to_int(local_bot) - floor_to_int(y);
            let (l_dy, r_dy) = (edges.e[left_e].dy, edges.e[rite_e].dy);
            if count > 1 {
                if (y as u32 & 0xFFFF_0000) as i32 != y {
                    count -= 1;
                    let next_y = ceil_to_fixed(y + 1);
                    let d_y = next_y - y;
                    let next_left = left.saturating_add(fixed_mul(d_left, d_y)).clamp(min_x, max_x);
                    let next_rite = rite.saturating_add(fixed_mul(d_rite, d_y)).clamp(min_x, max_x);
                    b.trapezoid_row(y >> 16, left & SNAP_MASK, rite & SNAP_MASK, next_left & SNAP_MASK, next_rite & SNAP_MASK,
                                    l_dy, r_dy, partial_alpha_h(0xFF, d_y), is_mask, false);
                    b.add.flush_if_y_changed(y, next_y, b.dst);
                    left = next_left;
                    rite = next_rite;
                    y = next_y;
                }
                while count > 1 {
                    count -= 1;
                    let next_y = y + FIXED_1;
                    let next_left = left.saturating_add(d_left).clamp(min_x, max_x);
                    let next_rite = rite.saturating_add(d_rite).clamp(min_x, max_x);
                    b.trapezoid_row(y >> 16, left & SNAP_MASK, rite & SNAP_MASK, next_left & SNAP_MASK, next_rite & SNAP_MASK,
                                    l_dy, r_dy, 0xFF, is_mask, false);
                    b.add.flush_if_y_changed(y, next_y, b.dst);
                    left = next_left;
                    rite = next_rite;
                    y = next_y;
                }
            }
            let d_y = local_bot - y;
            let next_left = left.saturating_add(fixed_mul(d_left, d_y)).clamp(min_x, max_x);
            let next_rite = rite.saturating_add(fixed_mul(d_rite, d_y)).clamp(min_x, max_x);
            b.trapezoid_row(y >> 16, left & SNAP_MASK, rite & SNAP_MASK, next_left & SNAP_MASK, next_rite & SNAP_MASK,
                            l_dy, r_dy, partial_alpha_h(0xFF, d_y), is_mask, false);
            b.add.flush_if_y_changed(y, local_bot, b.dst);
            left = next_left;
            rite = next_rite;
            y = local_bot;
            left -= SNAP_HALF;
            rite -= SNAP_HALF;
        }
        edges.e[left_e].x = left;
        edges.e[rite_e].x = rite;
        edges.e[left_e].y = y;
        edges.e[rite_e].y = y;
    }
}

fn update_next_next_y(y: Fixed, next_y: Fixed, next_next_y: &mut Fixed) {
    if y > next_y && y < *next_next_y { *next_next_y = y }
}

fn check_intersection(edges: &Edges, i: usize, next_y: Fixed, next_next_y: &mut Fixed) {
    let p = edges.e[i].prev;
    let e = &edges.e[i];
    if edges.e[p].prev != NONE && edges.e[p].x.wrapping_add(edges.e[p].dx) > e.x.wrapping_add(e.dx) {
        *next_next_y = next_y + (FIXED_1 >> ACCURACY);
    }
}

fn check_intersection_fwd(edges: &Edges, i: usize, next_y: Fixed, next_next_y: &mut Fixed) {
    let n = edges.e[i].next;
    let e = &edges.e[i];
    if edges.e[n].next != NONE && e.x.wrapping_add(e.dx) > edges.e[n].x.wrapping_add(edges.e[n].dx) {
        *next_next_y = next_y + (FIXED_1 >> ACCURACY);
    }
}

fn insert_new_edges(edges: &mut Edges, mut new_edge: usize, y: Fixed, next_next_y: &mut Fixed) {
    if edges.e[new_edge].upper_y > y {
        update_next_next_y(edges.e[new_edge].upper_y, y, next_next_y);
        return;
    }
    let prev = edges.e[new_edge].prev;
    if edges.e[prev].x <= edges.e[new_edge].x {
        while edges.e[new_edge].upper_y <= y {
            check_intersection(edges, new_edge, y, next_next_y);
            update_next_next_y(edges.e[new_edge].lower_y, y, next_next_y);
            new_edge = edges.e[new_edge].next;
        }
        update_next_next_y(edges.e[new_edge].upper_y, y, next_next_y);
        return;
    }
    let mut start = edges.backward_insert_start(prev, edges.e[new_edge].x);
    loop {
        let next = edges.e[new_edge].next;
        let mut placed = false;
        loop {
            if edges.e[start].next == new_edge { placed = true; break }
            let after = edges.e[start].next;
            if edges.e[after].x >= edges.e[new_edge].x { break }
            start = after;
        }
        if !placed {
            edges.remove(new_edge);
            edges.insert_after(new_edge, start);
        }
        check_intersection(edges, new_edge, y, next_next_y);
        check_intersection_fwd(edges, new_edge, y, next_next_y);
        update_next_next_y(edges.e[new_edge].lower_y, y, next_next_y);
        start = new_edge;
        new_edge = next;
        if edges.e[new_edge].upper_y > y { break }
    }
    update_next_next_y(edges.e[new_edge].upper_y, y, next_next_y);
}

fn edges_too_close(edges: &Edges, prev: usize, next: usize, lower_y: Fixed) -> bool {
    if next == NONE || prev == NONE { return false }
    let (p, n) = (&edges.e[prev], &edges.e[next]);
    n.upper_y < lower_y && p.x.saturating_add(FIXED_1) >= n.x.saturating_sub(n.dx.saturating_abs())
}

fn edges_too_close_rite(prev_rite: i32, ul: Fixed, ll: Fixed) -> bool { prev_rite > floor_to_int(ul) || prev_rite > floor_to_int(ll) }

/// `aaa_walk_edges`, for a path that is not convex. Never inverse, never forced to RLE.
#[allow(clippy::too_many_arguments)]
fn walk_edges(edges: &mut Edges, even_odd: bool, b: &mut Blit, start_y: i32, stop_y: i32, left_clip: Fixed, right_clip: Fixed,
              is_mask: bool, skip_intersect: bool) {
    edges.e[HEAD].x = left_clip;
    edges.e[HEAD].upper_x = left_clip;
    edges.e[TAIL].x = right_clip;
    edges.e[TAIL].upper_x = right_clip;
    let mut y = edges.e[edges.e[HEAD].next].upper_y.max(start_y << 16);
    let mut next_next_y = i32::MAX;
    {
        let mut edge = edges.e[HEAD].next;
        while edges.e[edge].upper_y <= y {
            edges.e[edge].go_y(y);
            update_next_next_y(edges.e[edge].lower_y, y, &mut next_next_y);
            edge = edges.e[edge].next;
        }
        update_next_next_y(edges.e[edge].upper_y, y, &mut next_next_y);
    }
    let winding_mask = if even_odd { 1 } else { -1 };
    loop {
        let mut w = 0i32;
        let mut in_interval = false;
        let mut prev_x = edges.e[HEAD].x;
        let mut next_y = next_next_y.min(ceil_to_fixed(y + 1));
        let mut curr_e = edges.e[HEAD].next;
        let mut left_e = HEAD;
        let mut left = left_clip;
        let mut left_dy = 0;
        let mut prev_rite = floor_to_int(left_clip);
        next_next_y = i32::MAX;
        let mut y_shift = 0;
        if (next_y - y) & (FIXED_1 >> 2) != 0 {
            y_shift = 2;
            next_y = y + (FIXED_1 >> 2);
        } else if (next_y - y) & (FIXED_1 >> 1) != 0 {
            y_shift = 1;
        }
        let full = fixed_to_alpha(next_y - y);
        let no_real = false;
        while edges.e[curr_e].upper_y <= y {
            w += edges.e[curr_e].winding;
            let prev_in = in_interval;
            in_interval = (w & winding_mask) != 0;
            let is_left = in_interval && !prev_in;
            let is_rite = !in_interval && prev_in;
            if is_rite {
                let mut rite = edges.e[curr_e].x;
                edges.e[curr_e].go_y_shift(next_y, y_shift);
                let next_left = left_clip.max(edges.e[left_e].x);
                rite = right_clip.min(rite);
                let next_rite = right_clip.min(edges.e[curr_e].x);
                let too_close = full == 0xFF && (edges_too_close_rite(prev_rite, left, edges.e[left_e].x)
                    || edges_too_close(edges, curr_e, edges.e[curr_e].next, next_y));
                b.trapezoid_row(y >> 16, left, rite, next_left, next_rite, left_dy, edges.e[curr_e].dy, full, is_mask, no_real || too_close);
                prev_rite = ceil_to_int(rite.max(edges.e[curr_e].x));
            } else {
                if is_left {
                    left = edges.e[curr_e].x.max(left_clip);
                    left_dy = edges.e[curr_e].dy;
                    left_e = curr_e;
                }
                edges.e[curr_e].go_y_shift(next_y, y_shift);
            }
            let next = edges.e[curr_e].next;
            while edges.e[curr_e].lower_y <= next_y {
                if edges.e[curr_e].curve_count == 0 { break }
                edges.e[curr_e].keep_continuous();
                if !edges.e[curr_e].update() { break }
            }
            if edges.e[curr_e].lower_y <= next_y {
                edges.remove(curr_e);
            } else {
                update_next_next_y(edges.e[curr_e].lower_y, next_y, &mut next_next_y);
                let new_x = edges.e[curr_e].x;
                if new_x < prev_x { edges.backward_insert_based_on_x(curr_e) } else { prev_x = new_x }
                if !skip_intersect { check_intersection(edges, curr_e, next_y, &mut next_next_y) }
            }
            curr_e = next;
        }
        if in_interval {
            let too_close = full == 0xFF && edges_too_close(edges, edges.e[left_e].prev, left_e, next_y);
            b.trapezoid_row(y >> 16, left, right_clip, left_clip.max(edges.e[left_e].x), right_clip, left_dy, 0, full, is_mask, no_real || too_close);
        }
        y = next_y;
        if y >= stop_y << 16 { break }
        insert_new_edges(edges, curr_e, y, &mut next_next_y);
    }
}

/// Skia's convexity, simplified: one contour whose turns all go the same way and whose direction
/// changes sign at most three times on each axis (`SkPath::computeConvexity`).
fn is_convex(path: &Path) -> bool {
    let mut contours = 0;
    let mut pts: Vec<Point> = Vec::new();
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => { contours += 1; pts.push(p); }
            PathSegment::LineTo(p) => pts.push(p),
            PathSegment::QuadTo(a, p) => pts.extend([a, p]),
            PathSegment::CubicTo(a, c, p) => pts.extend([a, c, p]),
            PathSegment::Close => {}
        }
    }
    if contours != 1 { return false }
    pts.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    if pts.len() > 1 && pts[0].x == pts[pts.len() - 1].x && pts[0].y == pts[pts.len() - 1].y { pts.pop(); }
    let n = pts.len();
    if n < 3 { return true }
    let (mut sign, mut dx_changes, mut dy_changes) = (0f32, 0, 0);
    let (mut last_dx, mut last_dy) = (0f32, 0f32);
    for i in 0..n {
        let (a, b, c) = (pts[i], pts[(i + 1) % n], pts[(i + 2) % n]);
        let (v1, v2) = ((b.x - a.x, b.y - a.y), (c.x - b.x, c.y - b.y));
        let cross = v1.0 * v2.1 - v1.1 * v2.0;
        if cross != 0.0 {
            if sign == 0.0 { sign = cross.signum() } else if cross.signum() != sign { return false }
        }
        if v1.0 != 0.0 { if last_dx != 0.0 && v1.0.signum() != last_dx.signum() { dx_changes += 1 } last_dx = v1.0 }
        if v1.1 != 0.0 { if last_dy != 0.0 && v1.1.signum() != last_dy.signum() { dy_changes += 1 } last_dy = v1.1 }
    }
    dx_changes <= 3 && dy_changes <= 3
}

/// True when a path is one axis-aligned rectangle, which Skia fills another way.
fn is_rect(path: &Path) -> bool {
    let mut pts = Vec::new();
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => pts.push(p),
            PathSegment::Close => {}
            _ => return false,
        }
    }
    pts.len() >= 4 && pts.len() <= 5 && pts.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y)
}

/// Fills `path`, in device pixels, into `px` (premultiplied RGBA8, `w` by `h`) with the
/// premultiplied colour `pm`, as Skia's `SkScan::AntiFillPath` and the ARGB32 blitter do. False
/// when Skia would take a path this port does not have (see the module's documentation).
fn fill_path(px: &mut [u8], w: i32, h: i32, path: &Path, even_odd: bool, pm: [u32; 4]) -> bool {
    let bounds = path.bounds();
    let ir = (bounds.left().floor() as i32, bounds.top().floor() as i32, bounds.right().ceil() as i32, bounds.bottom().ceil() as i32);
    if ir.2 <= ir.0 || ir.3 <= ir.1 { return true }
    if ir.0 < 0 || ir.1 < 0 || ir.2 > w || ir.3 > h { return false }
    let (iw, ih) = (ir.2 - ir.0, ir.3 - ir.1);
    let can_mask = iw <= 32 && ((iw + 3) & !3) as i64 * ih as i64 <= 1024;
    if can_mask && is_rect(path) { return false }
    let convex = is_convex(path);
    let list = build_edges(path, !convex);
    if list.is_empty() { return true }
    let mut add = if can_mask {
        Additive::Mask { left: ir.0, top: ir.1, w: iw, h: ih, buf: vec![0; (iw * ih + 2) as usize] }
    } else {
        Additive::Rle { left: ir.0, top: ir.1, w: iw, cur_y: ir.1 - 1, row: vec![0; iw as usize], safe: !convex }
    };
    let count = list.len();
    let mut sorted = list;
    sorted.sort_by(|a, b| a.upper_y.cmp(&b.upper_y).then(a.x.cmp(&b.x)).then(a.dx.cmp(&b.dx)));
    let sentinel = |y: Fixed, x: Fixed| Edge { upper_y: y, lower_y: y, x, upper_x: x, dx: 0, dy: i32::MAX, ..Edge::default() };
    let mut e = vec![sentinel(i32::MIN, i32::MIN), sentinel(i32::MAX, i32::MAX)];
    e.extend(sorted);
    for i in 2..e.len() {
        e[i].prev = if i == 2 { HEAD } else { i - 1 };
        e[i].next = if i + 1 == e.len() { TAIL } else { i + 1 };
    }
    e[HEAD].next = 2;
    e[TAIL].prev = e.len() - 1;
    let mut edges = Edges { e };
    let (mut left_bound, mut rite_bound) = (0, w << 16);
    if can_mask {
        left_bound = left_bound.max(ir.0 << 16);
        rite_bound = rite_bound.min(ir.2 << 16);
    }
    let mut dst = Dst { px, w, pm };
    {
        let mut b = Blit { add: &mut add, dst: &mut dst };
        if convex && count >= 2 {
            walk_convex_edges(&mut edges, &mut b, ir.3, left_bound, rite_bound, can_mask);
        } else {
            let skip_intersect = path.points().len() > ((ir.3 - ir.1) * 2) as usize;
            walk_edges(&mut edges, even_odd, &mut b, ir.1, ir.3, left_bound, rite_bound, can_mask, skip_intersect);
        }
    }
    add.finish(&mut dst);
    true
}

/// `SkPreMultiplyColor`.
fn premultiply(c: usvg::Color, alpha: u8) -> [u32; 4] {
    let a = alpha as u32;
    let mul = |v: u8| { let p = v as u32 * a + 128; (p + (p >> 8)) >> 8 };
    [mul(c.red), mul(c.green), mul(c.blue), a]
}

/// An SVG scaled to fit `px` square, as straight-alpha sRGB RGBA8, filled with Skia's analytic
/// anti-aliasing: the same size and transform as `icons::svg_rgba`. `None` when the SVG holds
/// something this port does not draw.
pub fn svg_rgba(bytes: &[u8], px: u32) -> Option<(u32, u32, Vec<u8>)> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let k = px as f32 / size.width().max(size.height());
    let (w, h) = (((size.width() * k).round() as u32).clamp(1, px), ((size.height() * k).round() as u32).clamp(1, px));
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    draw_group(tree.root(), tiny_skia::Transform::from_scale(k, k), &mut pixels, w as i32, h as i32)?;
    let out = pixels.as_chunks::<4>().0.iter().flat_map(|p| {
        let c = tiny_skia::PremultipliedColorU8::from_rgba(p[0], p[1], p[2], p[3]).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT).demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    Some((w, h, out))
}

/// `SkDrawTreatAsHairline` for an anti-aliased stroke: one no wider than a device pixel on both
/// axes is drawn as a hairline, not filled as an outline.
fn is_hairline(width: f32, ts: tiny_skia::Transform) -> bool {
    if width == 0.0 { return true }
    let len = |x: f32, y: f32| (ts.sx * x + ts.kx * y).hypot(ts.ky * x + ts.sy * y);
    len(width, 0.0) <= 1.0 && len(0.0, width) <= 1.0
}

/// A hairline stroke, drawn by tiny-skia: its anti-aliased hairlines are a port of Skia's
/// (`SkScan_Antihair.cpp`), so they are Skia's pixels already.
fn draw_hairline(px: &mut [u8], w: i32, h: i32, data: &Path, s: &usvg::Stroke, ts: tiny_skia::Transform) -> Option<()> {
    let usvg::Paint::Color(c) = s.paint() else { return None };
    let mut pixmap = tiny_skia::PixmapMut::from_bytes(px, w as u32, h as u32)?;
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(c.red, c.green, c.blue, (s.opacity().get() * 255.0).round() as u8);
    paint.anti_alias = true;
    pixmap.stroke_path(data, &paint, &s.to_tiny_skia(), ts, None);
    Some(())
}

fn draw_group(g: &usvg::Group, base: tiny_skia::Transform, px: &mut [u8], w: i32, h: i32) -> Option<()> {
    if g.opacity().get() != 1.0 || g.clip_path().is_some() || g.mask().is_some() || !g.filters().is_empty() { return None }
    for node in g.children() {
        match node {
            usvg::Node::Group(c) => draw_group(c, base, px, w, h)?,
            usvg::Node::Path(p) => {
                if !p.is_visible() { continue }
                let ts = base.pre_concat(p.abs_transform());
                // Each layer as Skia draws it: the device path, its fill rule and its colour.
                let fill = || -> Option<Option<(Path, bool, [u32; 4])>> {
                    let Some(f) = p.fill() else { return Some(None) };
                    let usvg::Paint::Color(c) = f.paint() else { return None };
                    let path = p.data().clone().transform(ts)?;
                    Some(Some((path, f.rule() == usvg::FillRule::EvenOdd, premultiply(*c, (f.opacity().get() * 255.0).round() as u8))))
                };
                let stroke = || -> Option<Option<(Path, bool, [u32; 4])>> {
                    let Some(s) = p.stroke() else { return Some(None) };
                    let usvg::Paint::Color(c) = s.paint() else { return None };
                    if s.dasharray().is_some() { return None }
                    if is_hairline(s.width().get(), ts) { return Some(None) }
                    let res_scale = tiny_skia::PathStroker::compute_resolution_scale(&ts);
                    let outline = p.data().stroke(&s.to_tiny_skia(), res_scale)?.transform(ts)?;
                    Some(Some((outline, false, premultiply(*c, (s.opacity().get() * 255.0).round() as u8))))
                };
                let layers = match p.paint_order() {
                    usvg::PaintOrder::FillAndStroke => [fill()?, stroke()?],
                    usvg::PaintOrder::StrokeAndFill => [stroke()?, fill()?],
                };
                let hairline = p.stroke().filter(|s| is_hairline(s.width().get(), ts));
                let stroke_first = p.paint_order() == usvg::PaintOrder::StrokeAndFill;
                if stroke_first && let Some(s) = hairline { draw_hairline(px, w, h, p.data(), s, ts)? }
                for (path, even_odd, pm) in layers.into_iter().flatten() {
                    if !fill_path(px, w, h, &path, even_odd, pm) { return None }
                }
                if !stroke_first && let Some(s) = hairline { draw_hairline(px, w, h, p.data(), s, ts)? }
            }
            _ => return None,
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::PathBuilder;

    /// The alpha of `path` filled in opaque black on a `w` by `h` bitmap, row by row.
    fn alphas(path: &Path, w: i32, h: i32) -> Vec<Vec<u8>> {
        let mut px = vec![0u8; (w * h * 4) as usize];
        assert!(fill_path(&mut px, w, h, path, false, [0, 0, 0, 255]));
        px.chunks(w as usize * 4).map(|row| row.chunks(4).map(|p| p[3]).collect()).collect()
    }

    fn polygon(points: &[(f32, f32)]) -> Path {
        let mut b = PathBuilder::new();
        b.move_to(points[0].0, points[0].1);
        for p in &points[1..] { b.line_to(p.0, p.1) }
        b.close();
        b.finish().unwrap()
    }

    /// Skia's analytic coverage of straight edges, as skia-python 144 draws them
    /// (`SkCanvas::drawPath` with an anti-aliased paint on an N32 raster). A 4x4 supersampler,
    /// as resvg's, counts sample rows and points instead: 4 by 4 of them per pixel.
    #[test]
    fn straight_edges_get_skias_coverage() {
        // Small: Skia's mask blitter.
        let rows = alphas(&polygon(&[(0.0, 0.0), (8.0, 3.0), (8.0, 8.0), (0.0, 8.0)]), 8, 8);
        assert_eq!(rows[..3], [vec![207, 111, 22, 0, 0, 0, 0, 0], vec![255, 255, 251, 177, 81, 4, 0, 0],
                               vec![255, 255, 255, 255, 255, 233, 141, 48]]);
        // Wider than 32 pixels: the run-based blitter, which blits full rows straight through.
        let rows = alphas(&polygon(&[(0.0, 0.0), (40.0, 3.0), (40.0, 8.0), (0.0, 8.0)]), 40, 8);
        let row = |head: &[u8]| head.iter().copied().chain(std::iter::repeat(0)).take(40).collect::<Vec<u8>>();
        assert_eq!(rows[0], row(&[246, 227, 208, 188, 169, 150, 131, 112, 92, 73, 54, 35, 16]));
        assert_eq!(rows[1], row(&[255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 251, 233, 214, 194, 175, 156, 137,
                                  118, 98, 79, 60, 41, 22, 3]));
        assert_eq!(rows[2][..27], [255; 27]);
        assert_eq!(rows[2][27..], [240, 221, 202, 182, 163, 144, 125, 106, 86, 67, 48, 29, 8]);
    }

    /// Pixels where any premultiplied channel differs by more than the parity tolerance (3), and
    /// the largest difference.
    fn over_tolerance(a: &[u8], b: &[u8]) -> (usize, u8) {
        a.chunks(4).zip(b.chunks(4)).fold((0, 0), |(n, max), (p, q)| {
            let d = p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
            (n + (d > 3) as usize, max.max(d))
        })
    }

    fn premultiplied((_, _, rgba): (u32, u32, Vec<u8>)) -> Vec<u8> {
        rgba.chunks(4).flat_map(|c| {
            let p = tiny_skia::ColorU8::from_rgba(c[0], c[1], c[2], c[3]).premultiply();
            [p.red(), p.green(), p.blue(), p.alpha()]
        }).collect()
    }

    /// The on/off button's six images at 1x and 2x against Skia's rasters of the same files
    /// (`skia_reference/`, made by `tools/skia_reference.py`). Skia's stroker and this one
    /// (tiny-skia's port of an older Skia) place a few points of a stroked circle differently, so
    /// up to 2 pixels of an image may differ; resvg's supersampling misses on 18 to 324.
    #[test]
    fn toggle_images_are_skias() {
        let icons = super::super::Icons::new(std::sync::Arc::new(|| {}));
        for name in ["toggleOn", "toggleOnFocused", "toggleOnDisabled", "toggleOff", "toggleOffFocused", "toggleOffDisabled"] {
            let svg = icons.read(&format!("com/intellij/ide/ui/laf/icons/{name}.svg")).unwrap_or_else(|| panic!("{name}.svg"));
            for px in [32u32, 64] {
                let reference = std::fs::read(format!("{}/src/ruwel/icons/skia_reference/{name}@{px}.png", env!("CARGO_MANIFEST_DIR"))).unwrap();
                let (w, h, skia) = super::super::png_rgba(&reference).unwrap();
                let ours = svg_rgba(&svg, px).unwrap_or_else(|| panic!("{name} at {px} px is drawn by the port"));
                assert_eq!((ours.0, ours.1), (w, h), "{name}@{px}");
                let (n, max) = over_tolerance(&premultiplied(ours), &skia);
                assert!(n <= 2 && max <= 11, "{name}@{px}: {n} pixels over the tolerance, largest difference {max}");
                let (n_resvg, _) = over_tolerance(&premultiplied(super::super::svg_rgba(&svg, px).unwrap()), &skia);
                assert!(n_resvg >= 15, "{name}@{px}: resvg is off on {n_resvg} pixels, so the reference does not tell them apart");
            }
        }
    }

    /// What the port does not draw is left to resvg.
    #[test]
    fn unsupported_svgs_are_refused() {
        let gradient = br##"<svg width="16" height="16" xmlns="http://www.w3.org/2000/svg"><linearGradient id="g"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient><path d="M1 1H15V15Z" fill="url(#g)"/></svg>"##;
        assert!(svg_rgba(gradient, 32).is_none());
        let group_opacity = br##"<svg width="16" height="16" xmlns="http://www.w3.org/2000/svg"><g opacity="0.5"><path d="M1 1H15V15Z" fill="red"/><path d="M1 2H15V15Z" fill="red"/></g></svg>"##;
        assert!(svg_rgba(group_opacity, 32).is_none());
        let outside = br##"<svg width="16" height="16" xmlns="http://www.w3.org/2000/svg"><path d="M-1 1H15V15Z" fill="red"/></svg>"##;
        assert!(svg_rgba(outside, 32).is_none());
        let plain = br##"<svg width="16" height="16" xmlns="http://www.w3.org/2000/svg"><path d="M1 1L15 3V15Z" fill="red"/></svg>"##;
        assert!(svg_rgba(plain, 32).is_some());
    }
}
