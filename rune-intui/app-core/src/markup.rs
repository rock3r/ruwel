//! Marks on a picture, such as a screenshot for a bug report: a crop, a box, an arrow, and a block that hides something. The
//! picture that comes out has nothing of what is under a block or outside the crop. See `docs/bug-report.md`.
use rune::FramePixels;

/// The colour of a box and of an arrow.
pub const LINE: [u8; 3] = [0xE5, 0x3E, 0x4D];
/// The colour of the block over hidden pixels. It can be seen on a light and on a dark window.
pub const BLOCK: [u8; 3] = [0x6C, 0x70, 0x7E];
/// An arrow's head is this many lines long, and as wide.
pub const HEAD: f32 = 5.0;

/// Straight sRGB pixels, four bytes for each, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture { width: u32, height: u32, rgba: Vec<u8> }

impl Picture {
    /// `None` if there are no pixels, or if `rgba` has another length than the size needs.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        let bytes = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        (bytes > 0 && rgba.len() == bytes).then_some(Self { width, height, rgba })
    }
    pub fn width(&self) -> u32 { self.width }
    pub fn height(&self) -> u32 { self.height }
    pub fn rgba(&self) -> &[u8] { &self.rgba }

    /// A PNG with only the pixels in it: no time, no names, no text.
    pub fn png(&self) -> Option<Vec<u8>> {
        FramePixels { width: self.width, height: self.height, scale: 1.0, rgba: self.rgba.as_slice().into() }.to_png()
    }

    fn all(&self) -> Area { Area { left: 0, top: 0, right: self.width, bottom: self.height } }

    /// The pixels in `area`, which must be in the picture.
    fn part(&self, area: Area) -> Self {
        let row = |y: u32| { let at = |x: u32| (y as usize * self.width as usize + x as usize) * 4; &self.rgba[at(area.left)..at(area.right)] };
        Self { width: area.right - area.left, height: area.bottom - area.top, rgba: (area.top..area.bottom).flat_map(row).copied().collect() }
    }

    /// Replaces the pixels in an area of the original, of which this picture has the part `seen`.
    fn fill(&mut self, area: Area, seen: Area, color: [u8; 3]) {
        let Some(area) = area.and(seen) else { return };
        for y in area.top - seen.top..area.bottom - seen.top {
            let at = |x: u32| (y as usize * self.width as usize + (x - seen.left) as usize) * 4;
            for pixel in self.rgba[at(area.left)..at(area.right)].as_chunks_mut().0 { *pixel = [color[0], color[1], color[2], 255] }
        }
    }

    fn arrow(&mut self, from: [f32; 2], to: [f32; 2], line: f32, seen: Area) {
        let origin = [seen.left as f32, seen.top as f32];
        let [from, to] = [from, to].map(|[x, y]| [x - origin[0], y - origin[1]]);
        let Some([left, right, base]) = head(from, to, line) else { return };
        let points = [from, to, left, right];
        let (low, high) = (|i: usize| points.iter().map(|p| p[i]).fold(f32::MAX, f32::min) - line, |i: usize| points.iter().map(|p| p[i]).fold(f32::MIN, f32::max) + line);
        for y in low(1).max(0.0) as u32..(high(1).max(0.0).ceil() as u32).min(self.height) {
            for x in low(0).max(0.0) as u32..(high(0).max(0.0).ceil() as u32).min(self.width) {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let covered = (0.5 - (to_line(p, from, base) - line / 2.0).min(to_triangle(p, [to, left, right]))).clamp(0.0, 1.0);
                let at = (y as usize * self.width as usize + x as usize) * 4;
                if covered > 0.0 { over(&mut self.rgba[at..at + 4], LINE, covered) }
            }
        }
    }
}

/// The two back corners of an arrow's head, and the middle between them, where the line ends. `None` if the arrow has no length.
pub fn head(from: [f32; 2], to: [f32; 2], line: f32) -> Option<[[f32; 2]; 3]> {
    let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    let length = dx.hypot(dy);
    if length <= 0.0 || !length.is_finite() { return None }
    let (x, y, size) = (dx / length, dy / length, (HEAD * line).min(length));
    let base = [to[0] - x * size, to[1] - y * size];
    Some([[base[0] - y * size / 2.0, base[1] + x * size / 2.0], [base[0] + y * size / 2.0, base[1] - x * size / 2.0], base])
}

fn to_line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ([px, py], [bx, by]) = ([p[0] - a[0], p[1] - a[1]], [b[0] - a[0], b[1] - a[1]]);
    let along = ((px * bx + py * by) / (bx * bx + by * by).max(f32::EPSILON)).clamp(0.0, 1.0);
    (px - bx * along).hypot(py - by * along)
}

/// How far `p` is outside the triangle, or less than zero inside it.
fn to_triangle(p: [f32; 2], corners: [[f32; 2]; 3]) -> f32 {
    let side = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / (b[0] - a[0]).hypot(b[1] - a[1]);
    let turn = side(corners[0], corners[1], corners[2]).signum();
    (0..3).map(|i| -turn * side(corners[i], corners[(i + 1) % 3], p)).fold(f32::MIN, f32::max)
}

fn over(pixel: &mut [u8], color: [u8; 3], covered: f32) {
    let below = pixel[3] as f32 / 255.0 * (1.0 - covered);
    let alpha = covered + below;
    for (to, from) in pixel.iter_mut().zip(color) { *to = ((from as f32 * covered + *to as f32 * below) / alpha).round() as u8 }
    pixel[3] = (alpha * 255.0).round() as u8;
}

/// Whole pixels of the original picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area { pub left: u32, pub top: u32, pub right: u32, pub bottom: u32 }

impl Area {
    /// The area between two corners, in any order. A pixel that it only touches belongs to it.
    pub fn between(a: [f32; 2], b: [f32; 2]) -> Self {
        Self { left: a[0].min(b[0]).floor() as u32, top: a[1].min(b[1]).floor() as u32, right: a[0].max(b[0]).ceil() as u32, bottom: a[1].max(b[1]).ceil() as u32 }
    }
    pub fn width(self) -> u32 { self.right - self.left }
    pub fn height(self) -> u32 { self.bottom - self.top }

    fn and(self, other: Self) -> Option<Self> {
        let both = Self { left: self.left.max(other.left), top: self.top.max(other.top), right: self.right.min(other.right), bottom: self.bottom.min(other.bottom) };
        (both.left < both.right && both.top < both.bottom).then_some(both)
    }
}

/// One thing that the user does to the picture, in pixels of the original.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// Only this area stays.
    Crop(Area),
    /// Lines along the inside of the area.
    Box(Area),
    /// From the first point to the tip.
    Arrow([f32; 2], [f32; 2]),
    /// A block of one colour takes the place of the pixels.
    Hide(Area),
}

/// The original and the marks on it, so that the user can take a mark back. Drop it as soon as the picture is ready.
pub struct Markup { original: Picture, line: f32, marks: Vec<Mark> }

impl Markup {
    /// `line` is how thick the lines are, in pixels.
    pub fn new(original: Picture, line: f32) -> Self { Self { original, line: line.max(1.0), marks: Vec::new() } }

    pub fn line(&self) -> f32 { self.line }
    pub fn is_empty(&self) -> bool { self.marks.is_empty() }

    /// The part of the original that the crops leave.
    pub fn seen(&self) -> Area {
        self.marks.iter().fold(self.original.all(), |seen, mark| match mark { Mark::Crop(area) => area.and(seen).unwrap_or(seen), _ => seen })
    }

    /// Returns false, and changes nothing, if no pixel of the mark would be in the picture.
    pub fn add(&mut self, mark: Mark) -> bool {
        let seen = self.seen();
        let there = match mark { Mark::Crop(area) | Mark::Box(area) | Mark::Hide(area) => area.and(seen).is_some(), Mark::Arrow(from, to) => head(from, to, self.line).is_some() };
        if there { self.marks.push(mark) }
        there
    }

    /// Takes the last mark back.
    pub fn undo(&mut self) -> Option<Mark> { self.marks.pop() }

    /// A new picture with the marks in it, in their order.
    pub fn picture(&self) -> Picture {
        let seen = self.seen();
        let mut picture = self.original.part(seen);
        for mark in &self.marks {
            match *mark {
                Mark::Crop(_) => {}
                Mark::Hide(area) => picture.fill(area, seen, BLOCK),
                Mark::Arrow(from, to) => picture.arrow(from, to, self.line, seen),
                Mark::Box(area) => {
                    let line = self.line.round() as u32;
                    let (x, y) = (line.min(area.width()), line.min(area.height()));
                    for side in [Area { bottom: area.top + y, ..area }, Area { top: area.bottom - y, ..area }, Area { right: area.left + x, ..area }, Area { left: area.right - x, ..area }] { picture.fill(side, seen, LINE) }
                }
            }
        }
        picture
    }
}
