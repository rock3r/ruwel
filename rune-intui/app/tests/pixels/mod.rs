//! Draws a popup with the patches and then with Rune's own host (`ruwel::shared_popup`), and compares each pixel.
use ruwel_test::{TestWindow, Ui, pictures::{pixels_apart, popup_pictures}};
use rune::App;
use std::collections::BTreeMap;

/// Runs the steps that open each popup, by its key, in a new window: at scale 1 and 2, light and dark. Both ways draw the same.
#[track_caller]
pub fn same<S: 'static>(size: (f32, f32), app: impl Fn() -> App<S>, popups: &[(&str, fn(&mut Ui<S>))]) {
    let mut patched = BTreeMap::new();
    let mut bad = Vec::new();
    // The thread stays connected after the second one.
    for connect in [false, true] {
        for (key, open) in popups {
            for (scale, dark) in [(1.0, false), (2.0, false), (1.0, true), (2.0, true)] {
                // A popup of Rune's host doesn't get this setting of the window (docs/popups.md).
                let app = app().skia_pens(false);
                // The other tests check the layout.
                let window = TestWindow::new(size.0, size.1).scale(scale).without_lint();
                let mut ui = if dark { window.dark() } else { window }.open_app(if connect { ruwel::shared_popup::connect(app) } else { app });
                open(&mut ui);
                let what = format!("{key} at scale {scale}, dark: {dark}");
                assert_eq!(ruwel::shared_popup::id::<S>(key).is_some(), connect, "{what}: Rune's host shows it");
                let picture = popup_pictures(&mut ui.rt).remove(*key).unwrap_or_else(|| panic!("{what}: no picture"));
                assert!(picture.2.chunks(4).any(|p| p != &picture.2[..4]), "{what}: the picture is empty");
                if !connect { patched.insert(what, picture); } else if let Some(apart) = pixels_apart(&patched[&what], &picture) { bad.push(format!("{what}: {apart}")) }
            }
        }
    }
    let pictures: std::collections::BTreeSet<_> = patched.values().collect();
    assert_eq!(pictures.len(), patched.len(), "each theme and scale has a picture of its own");
    assert!(bad.is_empty(), "Rune's host draws something else than the patches:\n{}", bad.join("\n"));
}
