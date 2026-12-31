//! The showcase's Icons page: how a request picks its file. Each row shows the same icon asked
//! for in different ways, with the file it resolved to underneath. The Icon patching page draws one
//! icon through SVG patchers, and the Theme icons page draws icons through the theme's icon data.
use crate::ruwel::icons::{AllIconsKeys, AnimationFrame, CustomLayer, DeferredIcon, DrawMode, IconKey, IconLoader, LayerCanvas};
use crate::ruwel::{BlendMode, Horizontal, IconAlign, IconHints, IconLayer, IconLayout, IconScale, IconShape, IconUnit, Icons, SizeVariantPolicy, SvgPatcher, Theme, Tint, Vertical};
use rune::{El, col, el, row, text};

struct Ask<'a> { label: &'a str, path: &'a str, size: f32, scale: f32, sized: bool, key: Option<&'static str> }

fn cell(icons: Option<&Icons>, t: &Theme, w: f32, a: Ask) -> El {
    let dark = t.is_dark;
    let (mut image, file) = match icons {
        Some(i) => (
            if a.sized { i.icon_sized(a.path, dark, a.size, a.scale) } else { i.icon(a.path, dark, a.size, a.scale) },
            i.resolve(a.path, dark, a.size, a.scale, a.sized).map_or_else(|| "missing".to_string(), |r| short(&r.path)),
        ),
        None => (el().size(a.size, a.size), String::new()),
    };
    if let Some(k) = a.key { image = image.key(k).a11y_hidden(); }
    col().w(w).gap(2.0)
        .child(row().h(24.0).center_y().child(image))
        .child(text(a.label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal))
        .child(text(file).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info))
}

/// The file name without its folders.
fn short(path: &str) -> String { path.rsplit('/').next().unwrap_or(path).to_string() }

fn heading(t: &Theme, s: &str) -> El {
    text(s.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap()
}

fn sizes(icons: Option<&Icons>, t: &Theme, path: &str, scale: f32) -> El {
    let ask = |label, size, sized| Ask { label, path, size, scale, sized, key: None };
    row().gap(8.0)
        .child(cell(icons, t, 148.0, ask("16 pt", 16.0, false)))
        .child(cell(icons, t, 148.0, ask("20 pt, scaled", 20.0, false)))
        .child(cell(icons, t, 178.0, ask("20 pt, size variant", 20.0, true)))
}

pub fn page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    let bitmap = "expui/remoteServers/resumeScaled.png";
    col().gap(10.0)
        .child(heading(t, "Size variants: the 20 pt version is drawn for 20 pt, not the 16 pt one scaled up"))
        .child(sizes(icons, t, "expui/general/settings.svg", scale))
        .child(sizes(icons, t, "expui/general/add.svg", scale))
        .child(heading(t, "In a layout, a modifier chooses the file"))
        .child(row().gap(8.0).children(chosen(icons, t, scale)))
        .child(heading(t, "Bitmaps: HiDPI displays use the @2x file"))
        .child(row().gap(8.0)
            .child(cell(icons, t, 200.0, Ask { label: "At this display's scale", path: bitmap, size: 16.0, scale, sized: false, key: None }))
            .child(cell(icons, t, 200.0, Ask { label: "At 1x", path: bitmap, size: 16.0, scale: 1.0, sized: false, key: Some("icons_bitmap_1x") })))
}

/// `settings.svg` through the modifiers that choose an image's file.
fn chosen(icons: Option<&Icons>, t: &Theme, scale: f32) -> [El; 3] {
    let cell = |w: f32, label: &str, file: &str, points: f32, layout: IconLayout| {
        let layout = layout.scale(IconScale::Factor(points as f64 / 16.0));
        let image = match icons { Some(i) => i.icon_laid_out(SETTINGS, t.is_dark, &layout, None, scale), None => el().size(points, points) };
        col().w(w).gap(2.0)
            .child(row().h(24.0).center_y().child(image))
            .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal))
            .child(text(file.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info))
    };
    let plain = IconLayout::new;
    let (own, large, other) = if t.is_dark { ("settings_dark.svg", "settings@20x20_dark.svg", ("Forced light", "settings.svg", plain().force_light_variant())) }
        else { ("settings.svg", "settings@20x20.svg", ("Forced dark", "settings_dark.svg", plain().force_dark_variant())) };
    [
        cell(148.0, "20 pt, None", own, 20.0, plain().size_variants(SizeVariantPolicy::None)),
        cell(178.0, "24 pt, Fitting", large, 24.0, plain().size_variants(SizeVariantPolicy::Fitting)),
        cell(148.0, other.0, other.1, 16.0, other.2),
    ]
}

/// One patched icon: the icon, the operation in words, and the code that builds it.
fn patched(icons: Option<&Icons>, t: &Theme, label: &str, code: &str, patcher: &SvgPatcher, scale: f32) -> El {
    let image = match icons { Some(i) => i.icon_patched(SETTINGS, t.is_dark, 20.0, scale, patcher), None => el().size(20.0, 20.0) };
    row().gap(12.0).center_y()
        .child(row().size(24.0, 24.0).center().child(image))
        .child(col().gap(2.0)
            .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal))
            .child(text(code.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info)))
}

const SETTINGS: &str = "expui/general/settings.svg";

/// The Icon patching page's last row: a half-unit stroke that outlines the icon without covering
/// its shape. `parity/tests/icons_render.rs` checks that it stays thinner than a one-unit stroke.
pub fn added_stroke() -> SvgPatcher { SvgPatcher::new().add("stroke", "#DB3B4B").add("stroke-width", "0.5") }

/// The Icon patching page: `settings.svg` through one SVG patcher per row.
pub fn patching_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    let p = SvgPatcher::new;
    col().gap(10.0)
        .child(heading(t, "settings.svg through one patcher per row."))
        .child(patched(icons, t, "No patch: #6C707E in light, #CED0D6 in dark", "SvgPatcher::new()", &p(), scale))
        .child(patched(icons, t, "Recolour #6C707E only (the dark icon keeps its colour)",
            "replace_if_matches(\"fill\", \"#6c707e\", \"#3574F0\")", &p().replace_if_matches("fill", "#6c707e", "#3574F0"), scale))
        .child(patched(icons, t, "Recolour every fill but none",
            "replace_unless_matches(\"fill\", \"none\", \"#DB3B4B\")", &p().replace_unless_matches("fill", "none", "#DB3B4B"), scale))
        .child(patched(icons, t, "A colour with alpha becomes fill plus fill-opacity",
            "replace_unless_matches(\"fill\", \"none\", \"#3574F080\")", &p().replace_unless_matches("fill", "none", "#3574F080"), scale))
        .child(patched(icons, t, "Add a stroke where there is none",
            "add(\"stroke\", \"#DB3B4B\").add(\"stroke-width\", \"0.5\")", &added_stroke(), scale))
}

/// The Theme icons page: checkbox and radio icons asked for by the path the theme's look-and-feel
/// folder gives them, drawn through Int UI's icon data. Both themes read the new UI's files; the
/// light theme recolours them with its palette.
pub fn theme_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    let (folder, note) = if t.is_dark {
        ("darcula", "Dark: darcula/ paths read the new UI's files, drawn in their own colours")
    } else {
        ("intellij", "Light: intellij/ paths read the new UI's files, recoloured with the light palette")
    };
    col().gap(10.0)
        .child(heading(t, note))
        .child(themed(icons, t, folder, scale))
}

fn themed(icons: Option<&Icons>, t: &Theme, folder: &str, scale: f32) -> El {
    let hints = IconHints::int_ui(t.is_dark);
    let cell = |file: &str, label: &str| {
        let path = format!("com/intellij/ide/ui/laf/icons/{folder}/{file}.svg");
        let image = match icons { Some(i) => i.icon_themed(&path, &hints, 24.0, scale), None => el().size(24.0, 24.0) };
        col().w(150.0).gap(2.0).child(row().h(24.0).center_y().child(image))
            .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info))
    };
    col().gap(8.0)
        .child(row().gap(8.0)
            .child(cell("checkBox", "checkBox.svg"))
            .child(cell("checkBoxSelected", "checkBoxSelected.svg"))
            .child(cell("checkBoxDisabled", "checkBoxDisabled.svg")))
        .child(row().gap(8.0)
            .child(cell("radio", "radio.svg"))
            .child(cell("radioSelected", "radioSelected.svg"))
            .child(cell("radioDisabled", "radioDisabled.svg")))
}

/// The Icon layout page: `settings.svg` through each layout modifier. A thin frame shows the
/// space the icon takes, so margins and areas are visible.
pub fn layout_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    use IconUnit::{Dp, Px};
    let row_of = |label: &str, code: &str, layout: IconLayout, icon_scale: Option<IconScale>| {
        let image = match icons {
            Some(i) => i.icon_laid_out(SETTINGS, t.is_dark, &layout, icon_scale, scale),
            None => el().size(16.0, 16.0),
        };
        row().gap(12.0).center_y()
            .child(row().size(40.0, 40.0).center().child(el().border(1.0, t.global_colors.borders.normal).child(image)))
            .child(col().gap(2.0)
                .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal))
                .child(text(code.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info)))
    };
    col().gap(10.0)
        .child(heading(t, "One layout modifier per row. The frame shows the space the icon takes."))
        .child(row_of("No modifier: the SVG's 16 pt", "IconLayout::new()", IconLayout::new(), None))
        .child(row_of("Margins: 2, 1, 3 pt and 4 px", "margin(Dp(2.0), Dp(1.0), Dp(3.0), Px(4))",
            IconLayout::new().margin(Dp(2.0), Dp(1.0), Dp(3.0), Px(4)), None))
        .child(row_of("A factor scales the icon", "scale(Factor(1.25))", IconLayout::new().scale(IconScale::Factor(1.25)), None))
        .child(row_of("Fit area: the largest size that fits 24 x 20 pt", "scale(FitArea { 24 pt, 20 pt })",
            IconLayout::new().scale(IconScale::FitArea { width: Dp(24.0), height: Dp(20.0), relative: true, upscale: true, downscale: true }), None))
        .child(row_of("Fit area as a maximum: the 16 pt icon is not enlarged", "scale(FitArea { 24 pt, 20 pt, upscale: false })",
            IconLayout::new().scale(IconScale::FitArea { width: Dp(24.0), height: Dp(20.0), relative: true, upscale: false, downscale: true }), None))
        .child(row_of("Fill area: covers 24 x 20 pt, and cuts the rest", "scale(FillArea { 24 pt, 20 pt })",
            IconLayout::new().scale(IconScale::FillArea { width: Dp(24.0), height: Dp(20.0), relative: true }), None))
}

/// The Icon paint page: `class.svg` faded, then tinted red in each blend mode.
pub fn paint_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    let cell = |label: &str, layout: IconLayout| {
        let image = match icons {
            Some(i) => i.icon_laid_out("expui/nodes/class.svg", t.is_dark, &layout.scale(IconScale::Factor(1.5)), None, scale),
            None => el().size(24.0, 24.0),
        };
        col().w(96.0).gap(4.0).child(row().h(28.0).center_y().child(image))
            .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info))
    };
    let red = |mode| IconLayout::new().tint(Tint::hex("#DB3B4B", mode).expect("valid hex"));
    col().gap(12.0)
        .child(heading(t, "class.svg at 1.5x: alpha 0.5, then a #DB3B4B tint in each blend mode."))
        .child(row().gap(8.0)
            .child(cell("No paint", IconLayout::new()))
            .child(cell("alpha(0.5)", IconLayout::new().alpha(0.5)))
            .child(cell("SrcIn", red(BlendMode::SrcIn)))
            .child(cell("Hue", red(BlendMode::Hue))))
        .child(row().gap(8.0)
            .child(cell("Saturation", red(BlendMode::Saturation)))
            .child(cell("Luminosity", red(BlendMode::Luminosity)))
            .child(cell("Color", red(BlendMode::Color)))
            .child(cell("Multiply", red(BlendMode::Multiply))))
        .child(heading(t, "Tinted icons by key, as Jewel's Icon(key, tint = ..): Icons::of(key).tint(color)."))
        .child(row().gap(8.0).children(icons.map(|i| {
            let tinted = |key, color: &str| i.icon_key_tinted(key, t.is_dark, 24.0, scale, rune::color::hex(color).expect("valid hex"));
            [tinted(AllIconsKeys::Actions::Refresh, "#3574F0"), tinted(AllIconsKeys::General::Settings, "#DB3B4B"),
             tinted(AllIconsKeys::General::Add, "#DB3B4B80")]
        }).into_iter().flatten()))
}

/// The Icon layers page: icons made of several layers, at 1.5x. A thin frame shows the space each
/// icon takes; the small class icon is drawn at half its size, so it has room to align.
pub fn layers_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    use IconUnit::Dp;
    const CLASS: &str = "expui/nodes/class.svg";
    let plain = IconLayout::new;
    let half = || IconLayout::new().scale(IconScale::Factor(0.5));
    let at = |vertical, horizontal| IconAlign { vertical, horizontal };
    let row_of = |label: &str, code: &str, layers: Vec<IconLayer>| {
        let image = match icons {
            Some(i) => i.icon_layered(&layers, t.is_dark, Some(IconScale::Factor(1.5)), scale),
            None => el().size(24.0, 24.0),
        };
        row().gap(12.0).center_y()
            .child(row().size(48.0, 40.0).center().child(el().border(1.0, t.global_colors.borders.normal).child(image)))
            .child(col().gap(2.0)
                .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal))
                .child(text(code.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info)))
    };
    col().gap(8.0)
        .child(heading(t, "Layered icons at 1.5x. The frame shows the space each icon takes."))
        .child(row_of("Two layers: the second aligns in the icon's slot", "[image(settings), image(class, half.align(BottomRight))]",
            vec![IconLayer::image(SETTINGS, plain()), IconLayer::image(CLASS, half().align(at(Vertical::Bottom, Horizontal::Right)))]))
        .child(row_of("A row: settings, a 1 pt spacer, class at the bottom", "row([image, spacer, image(half.align(BottomLeft))])",
            vec![IconLayer::row(plain(), vec![IconLayer::image(SETTINGS, plain()), IconLayer::spacer(plain()),
                IconLayer::image(CLASS, half().align(at(Vertical::Bottom, Horizontal::Left)))])]))
        .child(row_of("A column: class centred above settings", "column([image(half.align(TopCenter)), image])",
            vec![IconLayer::column(plain(), vec![IconLayer::image(CLASS, half().align(at(Vertical::Top, Horizontal::Center))),
                IconLayer::image(SETTINGS, plain())])]))
        .child(row_of("A box with 2 pt margins, class top-right", "boxed(margin(2 pt), [image, image(half.align(TopRight))])",
            vec![IconLayer::boxed(IconLayout::new().margin(Dp(2.0), Dp(2.0), Dp(2.0), Dp(2.0)), vec![IconLayer::image(SETTINGS, plain()),
                IconLayer::image(CLASS, half().align(at(Vertical::Top, Horizontal::Right)))])]))
}

/// Shape layers and badges (#74): a badge clears a margin of the icon under it, so the panel
/// shows between them.
pub fn shapes_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    use IconUnit::Dp;
    const RED: [u8; 4] = [0xDB, 0x3B, 0x4B, 0xFF];
    const BLUE: [u8; 4] = [0x35, 0x74, 0xF0, 0xFF];
    const GREEN: [u8; 4] = [0x20, 0x8A, 0x3C, 0xFF];
    let plain = IconLayout::new;
    let at = |vertical, horizontal| IconAlign { vertical, horizontal };
    let row_of = |label: &str, code: &str, layers: Vec<IconLayer>| {
        let image = match icons {
            Some(i) => i.icon_layered(&layers, t.is_dark, Some(IconScale::Factor(1.5)), scale),
            None => el().size(24.0, 24.0),
        };
        row().gap(12.0).center_y()
            .child(row().size(48.0, 40.0).center().child(image))
            .child(col().gap(2.0)
                .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal))
                .child(text(code.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info)))
    };
    col().gap(8.0)
        .child(heading(t, "Shapes and badges at 1.5x. A cutout clears the icon under the badge."))
        .child(row_of("The default badge: a 2.8 pt circle, top right, 1.2 pt cutout", "[image(settings), default_badge(red)]",
            vec![IconLayer::image(SETTINGS, plain()), IconLayer::default_badge(RED)]))
        .child(row_of("A rectangle badge at the bottom left, 1 pt cutout", "badge(blue, rectangle(6, 4 pt), BottomLeft, 1 pt)",
            vec![IconLayer::image(SETTINGS, plain()), IconLayer::badge(BLUE, IconShape::rectangle(Dp(6.0), Dp(4.0)), at(Vertical::Bottom, Horizontal::Left), Dp(1.0), plain())]))
        .child(row_of("A circle centred over the icon, 1.5 pt cutout", "shape(green, circle(3 pt), align(Center).cutout(1.5 pt))",
            vec![IconLayer::image(SETTINGS, plain()), IconLayer::shape(GREEN, IconShape::circle(Dp(3.0)), plain().align(at(Vertical::Center, Horizontal::Center)).cutout(Dp(1.5)))]))
        .child(row_of("Shapes alone: the icon is as big as the shape", "shape(red, circle(4 pt))",
            vec![IconLayer::shape(RED, IconShape::circle(Dp(4.0)), plain())]))
}

/// Stroked icons (#29): the same icons drawn as one-colour outlines.
pub fn stroke_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    const RUN: &str = "expui/run/run.svg";
    const STOP: &str = "expui/run/stop.svg";
    const CLASS: &str = "expui/nodes/class.svg";
    // The theme's normal text colour, so the outline reads as text does.
    let ink = Tint::hex(&t.global_colors.text.normal.hex(), BlendMode::SrcIn).map_or([0, 0, 0, 0xFF], |t| t.color);
    let row_of = |label: &str, path: &str| {
        let draw = |layout: IconLayout| match icons {
            Some(i) => i.icon_laid_out(path, t.is_dark, &layout, Some(IconScale::Factor(1.5)), scale),
            None => el().size(24.0, 24.0),
        };
        row().gap(12.0).center_y()
            .child(row().size(40.0, 32.0).center().child(draw(IconLayout::new())))
            .child(row().size(40.0, 32.0).center().child(draw(IconLayout::new().stroke(ink))))
            .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal))
    };
    col().gap(8.0)
        .child(heading(t, "Each icon as it is, then with stroke(color) in the theme's text colour, at 1.5x."))
        .child(row_of("run.svg: Ruwel reads the hand-drawn run_stroke.svg", RUN))
        .child(row_of("stop.svg: Ruwel reads the hand-drawn stop_stroke.svg", STOP))
        .child(row_of("settings.svg: the grey becomes the stroke colour", SETTINGS))
        .child(row_of("class.svg: the light fill goes, the blue takes the stroke colour", CLASS))
}

/// The showcase's own icons, built in: a logo with a dark file of its own, and a PPM bitmap that
/// only [`Ppm`] decodes.
pub static APP_ICONS: &[(&str, &[u8])] = &[
    ("app/ruwel.svg", include_bytes!("app-icons/ruwel.svg")),
    ("app/ruwel_dark.svg", include_bytes!("app-icons/ruwel_dark.svg")),
    ("app/ruwel.ppm", include_bytes!("app-icons/ruwel.ppm")),
];

/// A loader for binary PPM bitmaps (`P6`, 8 bits per channel), a format Ruwel does not read
/// itself.
pub struct Ppm;
impl IconLoader for Ppm {
    fn reads(&self, path: &str) -> bool { path.ends_with(".ppm") }
    fn decode(&self, bytes: &[u8], _px: u32) -> Option<(u32, u32, Vec<u8>)> {
        // The header is "P6", width, height and the maximum value, separated by whitespace.
        let mut fields = Vec::new();
        let mut at = 0;
        while fields.len() < 4 {
            while bytes.get(at)?.is_ascii_whitespace() { at += 1 }
            let start = at;
            while !bytes.get(at)?.is_ascii_whitespace() { at += 1 }
            fields.push(std::str::from_utf8(&bytes[start..at]).ok()?);
        }
        let (w, h): (u32, u32) = (fields[1].parse().ok()?, fields[2].parse().ok()?);
        if fields[0] != "P6" || fields[3] != "255" { return None }
        let rgb = bytes.get(at + 1..at + 1 + (w * h * 3) as usize)?;
        Some((w, h, rgb.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 0xFF]).collect()))
    }
}

/// A custom layer: a progress bar, a track with the done part filled in the theme's accent colour.
struct Progress { done: f32, track: [u8; 4], fill: [u8; 4] }
impl CustomLayer for Progress {
    fn id(&self) -> String { format!("progress {} {:?} {:?}", self.done, self.track, self.fill) }
    fn size(&self) -> (IconUnit, IconUnit) { (IconUnit::Dp(16.0), IconUnit::Dp(3.0)) }
    fn paint(&self, canvas: &mut LayerCanvas, [x, y, w, h]: [i32; 4], _scale: f32) {
        canvas.draw_rect(self.track, [x, y, w, h], DrawMode::Fill);
        canvas.draw_rect(self.fill, [x, y, (w as f32 * self.done).round() as i32, h], DrawMode::Fill);
    }
}

/// Typed keys, app icons, a custom loader and a custom layer (#34).
pub fn keys_page(icons: Option<&Icons>, t: &Theme, scale: f32) -> El {
    let label = |s: String, info: bool| text(s).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both)
        .color(if info { t.global_colors.text.info } else { t.global_colors.text.normal });
    let key_cell = |name: &str, key: IconKey| {
        let image = match icons { Some(i) => i.icon_key(key, t.is_dark, 16.0, scale), None => el().size(16.0, 16.0) };
        col().w(158.0).gap(2.0)
            .child(row().h(24.0).center_y().child(image))
            .child(label(name.replace('.', "::"), false))
            .child(label(short(key.new_ui_path()), true))
    };
    let shown = |path: &str, dark: bool, what: &str, key: Option<&'static str>| {
        let mut image = match icons { Some(i) => i.icon(path, dark, 16.0, scale), None => el().size(16.0, 16.0) };
        if let Some(k) = key { image = image.key(k).a11y_hidden(); }
        let file = icons.and_then(|i| i.resolve(path, dark, 16.0, scale, false)).map_or_else(|| "missing".to_string(), |r| short(&r.path));
        col().w(158.0).gap(2.0).child(row().h(24.0).center_y().child(image)).child(label(what.to_string(), false)).child(label(file, true))
    };
    let accent = t.global_colors.outlines.focused;
    let rgba = |c: rune::Color| Tint::hex(&c.hex(), BlendMode::SrcIn).map_or([0, 0, 0, 0xFF], |t| t.color);
    let progress = |done: f32| {
        let layer = Progress { done, track: rgba(t.global_colors.borders.normal), fill: rgba(accent) };
        let layers = vec![IconLayer::column(IconLayout::new(), vec![
            IconLayer::key(AllIconsKeys::General::Settings, IconLayout::new()),
            IconLayer::custom(layer, IconLayout::new().margin(IconUnit::Dp(0.0), IconUnit::Dp(2.0), IconUnit::Dp(0.0), IconUnit::Dp(0.0))),
        ])];
        let image = match icons { Some(i) => i.icon_layered(&layers, t.is_dark, Some(IconScale::Factor(1.5)), scale), None => el().size(24.0, 32.0) };
        col().w(158.0).gap(2.0).child(row().h(40.0).center_y().child(image)).child(label(format!("{}% done", (done * 100.0) as u32), true))
    };
    col().gap(10.0)
        .child(heading(t, "AllIconsKeys, with Jewel's names. Each key draws its new-UI file."))
        .child(row().gap(8.0)
            .child(key_cell("General.Settings", AllIconsKeys::General::Settings))
            .child(key_cell("Actions.Execute", AllIconsKeys::Actions::Execute))
            .child(key_cell("Debugger.RestoreLayout", AllIconsKeys::Debugger::RestoreLayout)))
        .child(heading(t, "A bundle of app icons with their own dark file, and a PPM a custom loader reads."))
        .child(row().gap(8.0)
            .child(shown("app/ruwel.svg", false, "App icon, light", None))
            .child(shown("app/ruwel.svg", true, "App icon, dark", None))
            .child(shown("app/ruwel.ppm", t.is_dark, "PPM, by the Ppm loader", Some("icons_ppm_1x"))))
        .child(heading(t, "A custom layer: a progress bar the app paints, under the icon in a column, at 1.5x."))
        .child(row().gap(8.0).child(progress(0.25)).child(progress(0.6)).child(progress(1.0)))
}

/// The deferred icon of the Icon animation page: a grey circle until its work, which takes 1.5
/// seconds, gives the settings icon with a green badge.
pub fn slow_icon() -> DeferredIcon {
    let placeholder = vec![IconLayer::shape([0x81, 0x84, 0x94, 0xFF], IconShape::circle(IconUnit::Dp(6.0)), IconLayout::new().margin(IconUnit::Dp(2.0), IconUnit::Dp(2.0), IconUnit::Dp(0.0), IconUnit::Dp(0.0)))];
    DeferredIcon::new(Some(placeholder), || {
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::sleep(std::time::Duration::from_millis(1500));
        vec![IconLayer::image(SETTINGS, IconLayout::new()), IconLayer::default_badge([0x20, 0x8A, 0x3C, 0xFF])]
    })
}

/// Animated and deferred icons (#33).
pub fn animation_page(icons: Option<&Icons>, deferred: &DeferredIcon, t: &Theme, scale: f32) -> El {
    let plain = IconLayout::new;
    let row_of = |label: &str, code: &str, layers: Vec<IconLayer>| {
        let image = match icons {
            Some(i) => i.icon_layered(&layers, t.is_dark, Some(IconScale::Factor(1.5)), scale),
            None => el().size(24.0, 24.0),
        };
        row().gap(12.0).center_y()
            .child(row().size(48.0, 40.0).center().child(image))
            .child(col().grow(1.0).min_w(0.0).gap(2.0)
                .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.normal).wrap())
                .child(text(code.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap()))
    };
    let run = |l: IconLayout| IconLayer::image("expui/run/run.svg", l);
    let stop = |l: IconLayout| IconLayer::image("expui/run/stop.svg", l);
    col().gap(8.0)
        .child(heading(t, "Animated icons move on the window's frame clock, at 1.5x."))
        .child(row_of("Two frames, 600 ms each", "animation { frame(600) { run }; frame(600) { stop } }",
            vec![IconLayer::animation(plain(), vec![AnimationFrame::new(600, vec![run(plain())]), AnimationFrame::new(600, vec![stop(plain())])])]))
        .child(row_of("Each frame fades in for 300 ms, stays 700 ms and fades out for 300 ms", "frame(fadeIn = 300, stay = 700, fadeOut = 300)",
            vec![IconLayer::animation(plain(), vec![
                AnimationFrame::fading(300, 700, 300, vec![IconLayer::image(SETTINGS, plain())]),
                AnimationFrame::fading(300, 700, 300, vec![IconLayer::image("expui/nodes/class.svg", plain())]),
            ])]))
        .child(row_of("A deferred icon: a grey circle for 1.5 s, then the result", "icon(deferredIconDescriptor(placeholder) { ... })",
            vec![IconLayer::deferred(deferred, plain())]))
}
