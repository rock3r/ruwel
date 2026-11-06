//! The showcase's Icons page: how a request picks its file. Each row shows the same icon asked
//! for in different ways, with the file it resolved to underneath.
use super::super::{BASELINE_SHIM, Icons, Theme};
use rune::{El, col, el, row, text};

struct Ask<'a> { label: &'a str, path: &'a str, size: f32, scale: f32, sized: bool }

fn cell(icons: Option<&Icons>, t: &Theme, w: f32, a: Ask) -> El {
    let dark = t.is_dark;
    let (image, file) = match icons {
        Some(i) => (
            if a.sized { i.icon_sized(a.path, dark, a.size, a.scale) } else { i.icon(a.path, dark, a.size, a.scale) },
            i.resolve(a.path, dark, a.size, a.scale, a.sized).map_or_else(|| "missing".to_string(), |r| short(&r.path)),
        ),
        None => (el().size(a.size, a.size), String::new()),
    };
    col().w(w).gap(2.0)
        .child(row().h(24.0).center_y().child(image))
        .child(text(a.label.to_string()).font(t.body()).color(t.global_colors.text.normal).offset(0.0, BASELINE_SHIM))
        .child(text(file).font(t.body()).color(t.global_colors.text.info).offset(0.0, BASELINE_SHIM))
}

/// The file name without its folders.
fn short(path: &str) -> String { path.rsplit('/').next().unwrap_or(path).to_string() }

fn heading(t: &Theme, s: &str) -> El {
    text(s.to_string()).font(t.body()).color(t.global_colors.text.info).offset(0.0, BASELINE_SHIM)
}

fn sizes(icons: Option<&Icons>, t: &Theme, path: &str, scale: f32) -> El {
    let ask = |label, size, sized| Ask { label, path, size, scale, sized };
    row().gap(8.0)
        .child(cell(icons, t, 150.0, ask("16 pt", 16.0, false)))
        .child(cell(icons, t, 150.0, ask("20 pt, scaled", 20.0, false)))
        .child(cell(icons, t, 180.0, ask("20 pt, size variant", 20.0, true)))
}

pub fn page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    let bitmap = "expui/remoteServers/resumeScaled.png";
    col().gap(10.0)
        .child(heading(t, "Size variants: the 20 pt version is drawn for 20 pt, not the 16 pt one scaled up"))
        .child(sizes(icons, t, "expui/general/settings.svg", scale))
        .child(sizes(icons, t, "expui/general/add.svg", scale))
        .child(heading(t, "Bitmaps: HiDPI displays use the @2x file"))
        .child(row().gap(8.0)
            .child(cell(icons, t, 200.0, Ask { label: "At this display's scale", path: bitmap, size: 16.0, scale, sized: false }))
            .child(cell(icons, t, 200.0, Ask { label: "At 1x", path: bitmap, size: 16.0, scale: 1.0, sized: false })))
}
