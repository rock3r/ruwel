//! The pixels of the open popups, to compare the two ways to show them: Ruwel's patches to Rune, and Rune's own host
//! (`ruwel::shared_popup`).
use crate::Ui;
use ruwel::shared_popup;
use rune::Runtime;
use rune::render::cpu_boot::{CpuPainter, Scene, Target};
use rune::runtime::popup_surface::{shift_into, surface_pixels};
use std::collections::BTreeMap;

/// The pixels of an open popup: its width, its height, and straight sRGB RGBA8.
pub type Picture = (u32, u32, Vec<u8>);

impl<S: 'static> Ui<S> {
    /// [`popup_pictures`] of this window, with a caret that doesn't blink. Take it at the end of a test.
    pub fn popup_pictures(&mut self) -> BTreeMap<String, Picture> {
        self.keep_caret();
        popup_pictures(&mut self.rt)
    }
}

/// What each open popup draws on its own surface, by its key. Rune's CPU painter draws them all, because
/// `PopupHost::capture_popup` has no other.
///
/// On macOS the letters are at the same places in both ways only when the app has `App::skia_pens(false)`: a popup of Rune's own
/// host doesn't get that setting.
pub fn popup_pictures<S: 'static>(rt: &mut Runtime<S>) -> BTreeMap<String, Picture> {
    let mut pictures = patched(rt);
    for (key, id) in shared_popup::open::<S>() {
        let host = shared_popup::host_in_mut(&mut rt.state).expect("the host of an open popup");
        let f = host.capture_popup(id).unwrap_or_else(|e| panic!("{key}: {e}"));
        pictures.insert(key.to_string(), (f.width, f.height, f.rgba.to_vec()));
    }
    pictures
}

/// The popups that the patches show, each on a surface of its own.
fn patched<S: 'static>(rt: &mut Runtime<S>) -> BTreeMap<String, Picture> {
    let scale = rt.env.scale;
    let paints: Vec<_> = rt.popup_paints().iter().filter(|p| !p.exiting).map(|p| (p.name.clone(), p.rect, p.range.clone())).collect();
    paints.into_iter().map(|(name, rect, range)| {
        let ([x, y], (w, h)) = surface_pixels(rect, scale);
        let mut own = Vec::new();
        shift_into(&rt.instances[range], (-x, -y), &mut own);
        let mut painter = CpuPainter::new(1);
        if rt.text.atlas.has_pending_fills() { painter.fill_masks(&mut rt.text.atlas); }
        let mut px = vec![0; (w * h * 4) as usize];
        let scene = Scene::new(&own, &rt.text.atlas, &rt.images, (w, h), [0.0; 4]).lcd(false).srgb_blend(rt.srgb_blend()).dither(rt.dither())
            .fade_stops(rt.fade_stops()).compositor(false).font_smoothing(rt.font_smoothing());
        painter.paint(&scene, &mut Target::new(&mut px, w, h)).unwrap_or_else(|e| panic!("the CPU painter cannot draw {name}: {}", e.name()));
        rune::render::surface_alpha::premul_to_straight_rgba(&mut px, true, false);
        (name, (w, h, px))
    }).collect()
}

/// How the second picture differs from the first, if it does.
pub fn pixels_apart(a: &Picture, b: &Picture) -> Option<String> {
    if (a.0, a.1) != (b.0, b.1) { return Some(format!("{} x {} px, and not {} x {}", b.0, b.1, a.0, a.1)) }
    let apart: Vec<u8> = a.2.chunks(4).zip(b.2.chunks(4)).filter(|(p, q)| p != q).map(|(p, q)| p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).max().unwrap()).collect();
    (!apart.is_empty()).then(|| format!("{} of {} pixels differ, by up to {}", apart.len(), a.0 * a.1, apart.iter().max().unwrap()))
}
