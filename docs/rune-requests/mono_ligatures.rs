//! First frame of 2,000 lines of code in a clipped box, in a fixed-pitch font with contextual
//! ligatures. `cargo run --release -p rune --example mono_ligatures -- JetBrainsMono-Regular.ttf`
#![allow(unsafe_code)] // Reads the CPU time.
use rune::text::TextSystem;
use rune::{Cx, El, Env, Family, Runtime, Span, TextStyle, col, el};
use std::hash::{DefaultHasher, Hash, Hasher};

unsafe extern "C" { fn clock() -> u64; }
const LIGATURES: [([u8; 4], u16); 3] = [(*b"liga", 1), (*b"clig", 1), (*b"calt", 1)];
const CASES: [&str; 6] = ["mono", "mono, El::font_features", "mono, El::span_features", "by name", "by name, no wrap", "mono, font_features, colours"];

struct App { text: String, case: usize, y: f32 }
fn view(s: &App, _: &mut Cx<App>) -> El {
    let family = if s.case < 3 || s.case == 5 { Family::Mono } else { Family::Named("JetBrains Mono") };
    let mut at = 0;
    let spans = if s.case == 5 { s.text.split_inclusive('\n').map(|l| { at += l.len(); Span::new(at - l.len() + 4, at - l.len() + 7).color(rune::hex("#3366aa").unwrap()) }).collect() } else { vec![] };
    let t = rune::rich(s.text.as_str(), spans).by_line().font(TextStyle { family, line_height: 20.0, ..TextStyle::new(13.0, 400.0) });
    let t = match s.case { 1 | 5 => t.font_features(LIGATURES), 2 => t.span_features(0..s.text.len(), LIGATURES), 4 => t.nowrap(), _ => t };
    col().w(600.0).h(400.0).clip_rounded(0.0).child(el().w(600.0).mt(-s.y).child(t.w(600.0)))
}
type Drawn = (u64, usize, f32);
fn frame(font: &'static [u8], text: &str, case: usize, y: f32) -> (f64, Drawn) {
    let fonts: &'static [&'static [u8]] = Box::leak(Box::new([font]));
    let ts = TextSystem::new(fonts, ("JetBrains Mono", "JetBrains Mono"));
    let mut rt = Runtime::with_text(App { text: text.into(), case, y }, view, (600.0, 400.0), Env::new(false, 2.0), ts);
    let at = unsafe { clock() };
    rt.frame(0.0);
    let ms = (unsafe { clock() } - at) as f64 / 1e3;
    rt.frame(0.1);
    let mut h = DefaultHasher::new();
    for i in &rt.instances { format!("{:?} {:?} {:?} {:?}", i.rect, i.uv, i.params, i.fill).hash(&mut h); }
    (ms, (h.finish(), rt.instances.len(), rt.instances.iter().map(|i| i.rect[1]).fold(0.0, f32::max)))
}
fn main() {
    let font: &'static [u8] = Box::leak(std::fs::read(std::env::args().nth(1).expect("a font")).unwrap().into_boxed_slice());
    let make = |arrow: &str, long: bool| (0..2000).map(|n| format!("    let value_{n} = [1, 2, 3].map(|x| x {arrow} {n});{}\n", if long && n % 9 == 0 { " // a longer line, that != fits </b> in the box and so wraps -> twice" } else { "" })).collect::<String>();
    for (name, text) in [("with ligatures", make("=>", true)), ("none wraps", make("=>", false)), ("without", make("+", true).replace("!=", "is").replace("</b>", "well").replace("->", "to"))] {
        for (case, label) in CASES.iter().enumerate() {
            let mut t: Vec<f64> = (0..5).map(|_| frame(font, &text, case, 0.0).0).collect();
            t.sort_by(f64::total_cmp);
            let mut h = DefaultHasher::new();
            let mut seen = vec![];
            for y in [0.0, 1000.0, 20011.0, 39990.0, 43000.0] { let d = frame(font, &text, case, y).1; d.0.hash(&mut h); seen.push((d.1, d.2)); }
            println!("{name:15} {label:29} {:7.1} ms   drawn {:016x} {seen:?}", t[2], h.finish());
        }
    }
}
