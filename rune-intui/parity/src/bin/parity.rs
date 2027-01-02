//! Parity comparator: Jewel oracle (out/jewel) vs Rune port (out/rune).
//! Visual: per keyed control, splits pixels into "chrome" (fill, border, corners: must match within a
//! tight tolerance) and "text" (label rect: glyph rasterizers differ, so a looser perceptual budget).
//! Tree: keyed nodes must agree on role, name, disabled and bounds (±0.5 pt).
//! Each frame's controls are judged at the bounds of that frame's trees: `normal.tree.json` for a
//! forced-state scene, and the trees both sides wrote at a scenario's snap (`<snap>.tree.json`), as
//! a step can move rows (#214).
//! In-window popups (#206): the nodes of an open popup sit under a node keyed with the popup's key,
//! in both trees. They are compared in each snap that shows them, and the popup's pixels are
//! judged over its box grown by its shadow. Where an open popup lies over a control's layer (a
//! window control under a menu, a menu item under its submenu), those pixels are the popup's, and
//! the control's check leaves them out (#263).
//! Native popups (#389): each popup is a window of its own on both sides. A snap's popups are listed
//! in `<snap>.popups.json` with their rectangles and frames; each frame is drawn over its main frame
//! at the popup's rectangle, on a canvas that can reach past the window, and the controls are judged
//! there. The rectangles must match the oracle's (`popup_frames`). Ruwel's tree holds each popup's
//! content under its native root, `rune.native_popup/<key>`, which is not a control of its own.
//! Behaviour: scenario observations must be equal. Writes out/report.json and diff heatmaps.
//! Tokens: every value in Jewel's styling dump must equal Ruwel's theme token with the same key, for
//! each theme, and the dump copy in parity/jewel_styling/ must equal the fresh dump in out/jewel/.
//! Known differences come from parity/allowed/, one file per fixture and shared.json (see `allowed`); every entry there
//! must apply in the run, or the run fails.
//! Lint: each fixture's `normal` scene and scenario snaps are checked by `ruwel::layout_lint`
//! (`out/rune/<fx>/lint.json`), with allowed findings in `parity/allowed_lint.json` (#278).
use ruwel::field_keys::{Part, give_fields_their_keys};
use ruwel::Theme;
use ruwel::layout_lint::{self, LintLedger, Scope as LintScope};
use ruwel::theme::compare::{self, Dump};
use serde_json::{Value, json};
use std::{fs::File, path::{Path, PathBuf}};

#[path = "parity/allowed.rs"]
mod allowed;
#[path = "parity/edges.rs"]
mod edges;
#[path = "parity/jewel_tags.rs"]
mod jewel_tags;
#[path = "parity/popup_frames.rs"]
mod popup_frames;
use allowed::{Ledger, Measure, Target};

/// Ruwel sources that may declare `*_SHIM` constants, as (path from the repository root, text).
/// The comparator's own sources are left out: their tests contain example shims.
fn shim_sources(repo: &Path) -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let p = e.unwrap().path();
            if p.is_dir() { if !p.ends_with("bin") { walk(&p, out); } } else if p.extension().is_some_and(|x| x == "rs") { out.push(p); }
        }
    }
    let mut files = vec![];
    walk(&repo.join("rune-intui/src"), &mut files);
    walk(&repo.join("rune-intui/parity/src"), &mut files);
    files.sort();
    files.iter().map(|p| (p.strip_prefix(repo).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read_to_string(p).unwrap())).collect()
}

struct Img { w: usize, h: usize, px: Vec<[u8; 4]> }
fn load(p: &Path) -> Img {
    let dec = png::Decoder::new(File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())));
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    let ch = info.color_type.samples();
    let px = buf[..info.buffer_size()].chunks(ch).map(|c| match ch { 4 => [c[0], c[1], c[2], c[3]], 3 => [c[0], c[1], c[2], 255], _ => [c[0], c[0], c[0], 255] }).collect();
    Img { w: info.width as usize, h: info.height as usize, px }
}
fn delta(a: [u8; 4], b: [u8; 4]) -> u8 { (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap() }

#[derive(Clone, Default)]
struct Node {
    key: String, role: String, name: String, disabled: bool, b: [f64; 4],
    /// The boxes of the keyed nodes inside this one, in Jewel's tree. Each has a pixel check of its
    /// own, so this node's chrome check leaves them out (#176).
    keyed_inside: Vec<[f64; 4]>,
    /// The key of the in-window popup this node is part of: the popup's own node, or a node inside
    /// it (#206). Such nodes are closed in `normal`, so they are compared in the snaps that show them.
    popup: Option<String>,
    /// How far the node's drawing reaches past its bounds, in pt: a popup's shadow size (#206). The
    /// pixel check grows the box by it above and at the sides, and by one and a half times it below.
    shadow: f64,
    /// The boxes of the controls of lower layers under this popup's shadow (#206). This popup's
    /// check leaves them out only where they lie under its shadow, outside its body: its body
    /// covers them, so its body's pixels are its own to judge (#263).
    neighbours: Vec<[f64; 4]>,
    /// The boxes of the open popups drawn over this node's layer (#263): what the user sees there is
    /// the popup, which has a pixel check of its own, so this node's check leaves those pixels out.
    covered: Vec<[f64; 4]>,
}
/// Rune's keyed nodes, with the bounds of each one's label child (`label`) and image child (`image`).
#[cfg(test)]
fn rune_nodes(v: &Value, out: &mut Vec<Node>, label: &mut Vec<(String, [f64; 4])>, image: &mut Vec<(String, [f64; 4])>) {
    rune_nodes_with(v, &[], out, label, image);
}
/// [`rune_nodes`] of a fixture whose popups have the keys `popups` (#206): a keyed node with one of
/// those keys, and every keyed node under it, is part of that popup.
fn rune_nodes_with(v: &Value, popups: &[String], out: &mut Vec<Node>, label: &mut Vec<(String, [f64; 4])>, image: &mut Vec<(String, [f64; 4])>) {
    rune_nodes_in(v, None, &Within { popups, popup: None }, out, label, image);
}
/// The popup a Rune node is in, while [`rune_nodes_in`] walks the tree.
struct Within<'a> { popups: &'a [String], popup: Option<String> }
/// [`rune_nodes`] under the ancestors that clip to `clip` (#181). Rune's tree gives every node its
/// full bounds and marks the elements that clip (a scroll viewport) with the `clips` state; Jewel's
/// tree gives a node its bounds clipped to those ancestors, and an empty rect at the origin when none
/// of it shows. So Rune's bounds are clipped here, and both sides compare as equals.
fn rune_nodes_in(v: &Value, clip: Option<[f64; 4]>, within: &Within, out: &mut Vec<Node>, label: &mut Vec<(String, [f64; 4])>, image: &mut Vec<(String, [f64; 4])>) {
    let clipped = |b: [f64; 4]| clip.map_or(b, |c| clip_rect(b, c));
    // A native popup's root (`El::native_popup`) only holds the popup's panel, which has the popup's
    // key: it is not a control of its own (#389). In a popup of Rune's own host, neither is the element that is the
    // dialog for a screen reader (`<key>__dialog`, `ruwel::shared_popup`).
    if v["key"].as_str().is_some_and(|k| k.starts_with(NATIVE_ROOT) || k.ends_with("__dialog")) {
        for c in v["children"].as_array().into_iter().flatten() { rune_nodes_in(c, clip, within, out, label, image); }
        return;
    }
    let opens = v["key"].as_str().filter(|k| within.popups.iter().any(|p| p == k));
    let inner_within = Within { popups: within.popups, popup: opens.map(str::to_string).or_else(|| within.popup.clone()) };
    let within = &inner_within;
    if let Some(k) = v["key"].as_str() {
        let kids = v["children"].as_array().cloned().unwrap_or_default();
        label.extend(label_rects(v).into_iter().map(clipped).filter(|b| b[2] > 0.0).map(|b| (k.to_string(), b)));
        if let Some(i) = kids.iter().find(|c| c["role"] == "image") { image.push((k.into(), clipped(bounds(&i["bounds"])))); }
        out.push(Node { key: k.into(), role: role(&v["role"]), name: v["name"].as_str().unwrap_or("").into(),
            disabled: v["states"].as_array().is_some_and(|s| s.iter().any(|x| x == "disabled")), b: clipped(bounds(&v["bounds"])), keyed_inside: vec![],
            popup: within.popup.clone(), shadow: 0.0, neighbours: vec![], covered: vec![] });
    }
    let clips = v["states"].as_array().is_some_and(|s| s.iter().any(|x| x == "clips"));
    let inner = if clips { Some(clipped(bounds(&v["bounds"]))) } else { clip };
    for c in v["children"].as_array().into_iter().flatten() { rune_nodes_in(c, inner, within, out, label, image); }
}
/// `v`, a key, as the Jewel test tag it stands for, when Ruwel derives it where Jewel's component
/// has a tag of its own (`jewel_tags`, #494): Ruwel keys a combo box popup's container
/// `<popup_key>.container`, and Jewel tags every one `Jewel.ComboBox.Popup`. Anything else is kept.
fn as_jewel_tag(v: &mut Value) {
    if let Some(tag) = v.as_str().and_then(jewel_tags::jewel_tag) { *v = Value::from(tag) }
}
/// Every `key` in a dump of Rune's, its accessibility tree and its elements, as [`as_jewel_tag`]
/// reads it. Paths are left as they are: they only locate elements under each other.
fn as_jewel_tags(v: &mut Value) {
    match v {
        Value::Object(o) => for (k, x) in o.iter_mut() { if k == "key" { as_jewel_tag(x) } else { as_jewel_tags(x) } },
        Value::Array(a) => a.iter_mut().for_each(as_jewel_tags),
        _ => {}
    }
}
/// `b` clipped to `c`, both `[x, y, w, h]`: what Compose's `boundsInRoot` gives, with an empty
/// rect at the origin when nothing is left.
fn clip_rect(b: [f64; 4], c: [f64; 4]) -> [f64; 4] {
    let (l, t) = (b[0].max(c[0]), b[1].max(c[1]));
    let (r, btm) = ((b[0] + b[2]).min(c[0] + c[2]), (b[1] + b[3]).min(c[1] + c[3]));
    if r <= l || btm <= t { [0.0; 4] } else { [l, t, r - l, btm - t] }
}
/// The text a keyed node's pixels are judged as text over: its first label child or, when it has
/// none, every label under its unkeyed descendants, as a segmented control's labels sit inside its
/// unkeyed buttons. A keyed descendant is a control of its own, so its labels are its own.
fn label_rects(v: &Value) -> Vec<[f64; 4]> {
    fn deep(v: &Value, out: &mut Vec<[f64; 4]>) {
        for c in v["children"].as_array().into_iter().flatten().filter(|c| c["key"].is_null()) {
            if c["role"] == "label" { out.push(bounds(&c["bounds"])) } else { deep(c, out) }
        }
    }
    let kids = v["children"].as_array().cloned().unwrap_or_default();
    if let Some(l) = kids.iter().find(|c| c["role"] == "label") { return vec![bounds(&l["bounds"])]; }
    let mut out = vec![];
    deep(v, &mut out);
    out
}
/// The boxes of the texts that the element keyed `key` draws, from the `elements` of Rune's dump,
/// which holds every element, those hidden from the accessibility tree too: each text element
/// under it but not under a keyed descendant, which is a control of its own, and each text input
/// there that holds text.
fn element_text_rects(elements: &[Value], key: &str) -> Vec<[f64; 4]> {
    let Some(base) = elements.iter().find(|e| e["key"] == key).and_then(|e| e["path"].as_str()) else { return vec![] };
    let prefix = format!("{base}/");
    // A text input that holds text draws it as text too: a text field's value.
    let is_text = |e: &&Value| e["role"] == "text" || (e["role"] == "textbox" && e["text"].as_str().is_some_and(|t| !t.is_empty()));
    // A keyed element on the way is a control of its own, unless it has no role of its own
    // ("presentation" or "none"), as a scrollable container's content: the accessibility tree
    // passes over that one, and so does this.
    let presentational = |path: &str| elements.iter().any(|e| e["path"] == path && matches!(e["role"].as_str(), Some("presentation" | "none")));
    elements.iter().filter(is_text).filter_map(|e| {
        let path = e["path"].as_str()?;
        let rest = path.strip_prefix(&prefix)?;
        let segs: Vec<&str> = rest.split('/').collect();
        // Every segment but the text's own, by the path that ends at it.
        let through = (0..segs.len()).all(|n| segs[n].starts_with('#') || (n + 1 < segs.len() && presentational(&format!("{base}/{}", segs[..=n].join("/")))));
        through.then(|| bounds(&e["rect"]))
    }).collect()
}
/// The box of the image that is a direct, unkeyed child of the element keyed `key` in a dump's
/// elements, as the accessibility tree would hold it as the control's image child.
fn element_image_rect(elements: &[Value], key: &str) -> Option<[f64; 4]> {
    let base = elements.iter().find(|e| e["key"] == key).and_then(|e| e["path"].as_str())?;
    let prefix = format!("{base}/");
    elements.iter().filter(|e| e["role"] == "image" && e["key"].is_null()).find_map(|e| {
        let rest = e["path"].as_str()?.strip_prefix(&prefix)?;
        (!rest.contains('/') && rest.starts_with('#')).then(|| bounds(&e["rect"]))
    })
}
fn jewel_nodes(v: &Value, out: &mut Vec<Node>) { jewel_nodes_in(v, None, None, out); }
/// [`jewel_nodes`] inside the popup `popup`. The oracle writes an open popup as a node with a
/// `popup` field (its anchor and its shadow size), whose children are the popup's nodes (#206).
///
/// A native popup (`"window": "native"`, #388) is a window of its own, which shows nothing of its
/// content past its edges, while the headless oracle's tree gives a node in it its bounds clipped
/// only to the scene: a list row half out of a combo box's list reaches past the list. So the nodes
/// inside a native popup are clipped to the popup's box (`clip`), as Rune's tree clips them to the
/// scroll viewport that holds them (#389).
fn jewel_nodes_in(v: &Value, popup: Option<&str>, clip: Option<[f64; 4]>, out: &mut Vec<Node>) {
    let opens = v["popup"].is_object().then(|| v["key"].as_str()).flatten();
    let popup = opens.or(popup);
    if let Some(k) = v["key"].as_str() {
        // The accessible name: the node's text, or its content description when it has no text (icons).
        let name = v["text"].as_str().or_else(|| v["description"].as_str()).unwrap_or("");
        let b = bounds(&v["bounds"]);
        out.push(Node { key: k.into(), role: role(&v["role"]), name: name.into(),
            disabled: v["disabled"].as_bool().unwrap_or(false), b: clip.map_or(b, |c| clip_rect(b, c)), keyed_inside: keyed_below(v),
            popup: popup.map(str::to_string), shadow: if opens.is_some() { v["popup"]["shadow"].as_f64().unwrap_or(0.0) } else { 0.0 },
            neighbours: vec![], covered: vec![] });
    }
    let native = opens.is_some() && v["popup"]["window"] == "native";
    let inner = if native { Some(bounds(&v["bounds"])) } else { clip };
    for c in v["children"].as_array().into_iter().flatten() { jewel_nodes_in(c, popup, inner, out); }
}
/// The boxes of every keyed node below `v`, at any depth.
fn keyed_below(v: &Value) -> Vec<[f64; 4]> {
    fn walk(v: &Value, out: &mut Vec<[f64; 4]>) {
        for c in v["children"].as_array().into_iter().flatten() {
            if c["key"].is_string() { out.push(bounds(&c["bounds"])); }
            walk(c, out);
        }
    }
    let mut out = vec![];
    walk(v, &mut out);
    out
}
/// A role as both sides can compare it: lowercase, without `-` or `_`. Rune's tree writes AccessKit's
/// role names (`check-box`, `radio-button`) and the oracle writes Compose's (`checkbox`,
/// `radiobutton`); only the spelling differs.
fn role(v: &Value) -> String { v.as_str().unwrap_or("").chars().filter(|c| *c != '-' && *c != '_').flat_map(char::to_lowercase).collect() }
/// Roles that are one role in the two vocabularies, as (Jewel, Rune), compared normalised: Compose's
/// `Role.DropdownList` is an accessibility combo box, and Rune has no dropdown list role (#205).
const SAME_ROLE: &[(&str, &str)] = &[("dropdownlist", "combobox")];

/// Rune's tree in the dump `rune`, with a node for each text field (#980). The field's node is its input, which has the name and
/// the state, and its key and its place are the box's, as in Jewel's tree. Jewel's node of a field has no role. A key that the
/// tree leaves out and that is no field's stays missing.
fn with_text_fields(rune: &Value, jewel: &[Node]) -> Value {
    fn change(node: &mut Value, key: &str, to: &dyn Fn(&mut Value)) {
        if node["key"] == key { to(node) }
        for child in node["children"].as_array_mut().into_iter().flatten() { change(child, key, to) }
    }
    // What scrolls the text of an area is inside the area's box: the field takes its place, or it would cut the box.
    fn unscroll(node: &mut Value, key: &str, place: [f64; 4]) {
        if node["role"] == "scroll-view" && node["children"][0]["key"] == key && clip_rect(bounds(&node["bounds"]), place) == bounds(&node["bounds"]) {
            *node = node["children"][0].take();
        }
        for child in node["children"].as_array_mut().into_iter().flatten() { unscroll(child, key, place) }
    }
    let mut tree = rune["accessibility"].clone();
    let elements: Vec<Part> = rune["elements"].as_array().into_iter().flatten().filter_map(Part::of).collect();
    for (key, place) in give_fields_their_keys(&mut tree, &elements) {
        let is_field = jewel.iter().any(|j| j.key == key && j.role.is_empty());
        change(&mut tree, &key, &|node| if is_field { node["bounds"] = json!(place) } else { node["key"] = Value::Null });
        if is_field { unscroll(&mut tree, &key, place) }
    }
    tree
}

/// The Jewel role to compare with Rune's `rune` role. Compose has no role for a plain container or a text field,
/// so the oracle writes none, and Rune writes `group` for a keyed element without a role. That pair
/// and the pairs in `SAME_ROLE` are the same; a Jewel node with any other role still needs that
/// exact role.
fn jewel_role_for(jewel: &str, rune: &str) -> String {
    if (jewel.is_empty() && ["group", "textinput", "multilinetextinput"].contains(&rune)) || SAME_ROLE.contains(&(jewel, rune)) { rune.into() } else { jewel.into() }
}
/// A node's `bounds`. Rune gives none to a node that a scroll viewport hides (`El::a11y_clip`), and Jewel gives an empty rect.
fn bounds(v: &Value) -> [f64; 4] {
    if v.is_null() { return [0.0; 4] }
    let a: Vec<f64> = v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    [a[0], a[1], a[2], a[3]]
}

const CHROME_TOL: u8 = 3;      // colour channels, 0-255: fills/borders must match the palette
const CHROME_BUDGET: f64 = 0.02; // share of chrome pixels allowed over CHROME_TOL (corner AA)
const TEXT_MEAN_BUDGET: f64 = 12.0; // mean channel delta over the label rect
// Mean channel delta over an image control's box (icons). An icon is almost all antialiased edge,
// so the chrome rule (share of pixels over CHROME_TOL) fails on any rasterizer difference; a mean,
// as for text, measures how far the drawings are apart instead.
const IMAGE_MEAN_BUDGET: f64 = 1.0; // same file on both sides: 0.49-0.76 (nightly 42297562318); smallest real difference (@2x bitmap): 1.86

// Text ink: the colour of the glyphs themselves. The text mean above is taken over the whole label
// box, which is mostly background, so a wrong text colour hardly moves it. On each side, the ink is
// the TEXT_INK_SHARE of label pixels furthest from the background (the box's most common colour),
// and its colour is the median of those pixels per channel. The two medians may differ by at most
// TEXT_INK_TOL in any channel.
//
// The share takes at most the text's pixels, those at least half as far from the background as
// the furthest one. In a wide box with a short text, such as a text field's box at
// its minimum width, a tenth of the box runs past the glyphs into their anti-aliasing, whose
// median moves with a fraction of a pixel (#239). A box whose furthest pixel is less than
// TEXT_INK_FLOOR from the background holds no text, and has no ink.
const TEXT_INK_SHARE: f64 = 0.10;
const TEXT_INK_FLOOR: f64 = 16.0;
// Calibrated on 2x on-screen goldens (Apple M1 Max, macOS 27.2): every text control of every current
// fixture measures 0 (264 controls over 40 scenes); the dark disabled radio label drawn with gray 7
// instead of gray 8 measures 23 (its text mean moves only to 6.5, under TEXT_MEAN_BUDGET). With the
// share capped at the text's pixels (#239), the headless run measures 0 in 2,382 of its 2,403 text
// controls over 230 frames, 1 in 9 and 2 in 12 (tab strip labels), as with the share alone except
// the speed search's input, whose 20 and 9 became 0; the gray 7 label still measures 23.
const TEXT_INK_TOL: f64 = 4.0;

/// The ink colour of the text pixels `idx` of `im`, or None when there are none or none is
/// TEXT_INK_FLOOR from the background: the median, per channel, of the TEXT_INK_SHARE of pixels
/// furthest from the background behind them, but of no more than the text's pixels.
///
/// `idx` is the label box. The background behind a pixel is local: in its column, the colour
/// between the pixel just above the box and the pixel just below it, interpolated by the row. On a
/// flat fill this is the fill colour. On a gradient, such as the title bar's, each pixel is
/// measured against its own part of the gradient; a single background colour for the whole box
/// would make the gradient's far end look like ink. Where the box touches the image edge, the
/// other side's pixel stands in for the missing one.
#[cfg(test)]
fn ink_colour(im: &Img, idx: &[usize]) -> Option<[u8; 3]> { ink_colour_visible(im, idx, &|_| false) }
/// [`ink_colour`] where `hidden(i)` says pixel `i` is covered by a popup (#263): a background
/// sample there is the popup's, not the text's, so the sample on the other side stands in.
#[cfg(test)]
fn ink_colour_visible(im: &Img, idx: &[usize], hidden: &dyn Fn(usize) -> bool) -> Option<[u8; 3]> {
    let ink = ink_pixels(im, idx, hidden)?;
    Some(ink.colour(&(0..ink.px.len()).collect::<Vec<_>>()))
}

/// The text pixels of a label box: each one's distance from the background behind it (the largest
/// channel), its colour and its offset from the background. `share` is how many pixels the ink
/// takes: TEXT_INK_SHARE of the box.
struct InkPx { px: Vec<(f64, [u8; 3], [f64; 3])>, share: f64 }

impl InkPx {
    /// The ink colour of the pixels `sel`: the median of their part of the `share` pixels furthest
    /// from the background, but of no more than the pixels themselves.
    fn colour(&self, sel: &[usize]) -> [u8; 3] {
        let mut mine: Vec<&(f64, [u8; 3], [f64; 3])> = sel.iter().map(|&k| &self.px[k]).collect();
        mine.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let n = ((self.share * sel.len() as f64 / self.px.len() as f64).ceil() as usize).clamp(1, sel.len());
        median3(&mine.iter().take(n).map(|p| p.1).collect::<Vec<_>>())
    }
}

/// The text pixels of the label box `idx` of `im`, or None when no pixel is TEXT_INK_FLOOR from
/// the background. The text's pixels are those at least half as far from the background as the
/// furthest one.
fn ink_pixels(im: &Img, idx: &[usize], hidden: &dyn Fn(usize) -> bool) -> Option<InkPx> {
    if idx.is_empty() { return None; }
    let ys = idx.iter().map(|i| i / im.w);
    let (y0, y1) = (ys.clone().min().unwrap(), ys.max().unwrap() + 1);
    // A box as tall as the image has no pixels above or below it: its most common colour stands in.
    let mut counts: std::collections::HashMap<[u8; 4], usize> = std::collections::HashMap::new();
    for &i in idx { *counts.entry(im.px[i]).or_default() += 1; }
    let mode = counts.iter().max_by(|x, y| x.1.cmp(y.1).then(y.0.cmp(x.0))).map(|(c, _)| *c).unwrap();
    let bg = |x: usize, y: usize| -> [f64; 3] {
        let above = (y0 > 0 && !hidden((y0 - 1) * im.w + x)).then(|| im.px[(y0 - 1) * im.w + x]);
        let below = (y1 < im.h && !hidden(y1 * im.w + x)).then(|| im.px[y1 * im.w + x]);
        let (a, b) = match (above, below) { (Some(a), Some(b)) => (a, b), (Some(a), None) => (a, a), (None, Some(b)) => (b, b), (None, None) => (mode, mode) };
        let t = (y - y0) as f64 + 0.5;
        let t = t / (y1 - y0) as f64;
        [0, 1, 2].map(|c| a[c] as f64 + (b[c] as f64 - a[c] as f64) * t)
    };
    let px: Vec<(f64, [u8; 3], [f64; 3])> = idx.iter().map(|&i| {
        let b = bg(i % im.w, i / im.w);
        let o = [0, 1, 2].map(|c| im.px[i][c] as f64 - b[c]);
        (o.iter().fold(0.0f64, |m, v| m.max(v.abs())), [im.px[i][0], im.px[i][1], im.px[i][2]], o)
    }).collect();
    let furthest = px.iter().map(|p| p.0).fold(0.0, f64::max);
    if furthest < TEXT_INK_FLOOR { return None; }
    let text = px.into_iter().filter(|p| p.0 >= furthest / 2.0).collect();
    Some(InkPx { px: text, share: (idx.len() as f64 * TEXT_INK_SHARE).ceil() })
}

// A label box can hold text in more than one colour, such as a Got It body with a link (#352). The
// median of all its ink is then a mix that neither side draws, and it flips with a few pixels when
// two colours are near half each. So the text's pixels of both sides are first grouped together by
// the direction of their offset from the background. A colour's anti-aliased edges lie between the
// colour and the background, in the same direction as the colour, so they stay in its group; another
// colour points another way. Gray 7 and gray 8 point the same way, so a wrong gray is one group.
//
// A group starts from a direction that at least INK_SPLIT_SHARE of the pixels share (on a grid of
// INK_SPLIT), so a few odd pixels never make a group. Groups closer than INK_SPLIT, or smaller than
// INK_SPLIT_SHARE, join the nearest other group. With one group, the ink is as for one colour.
// Grouping both sides together gives both the same groups, so a colour near the share limit cannot
// make a group on one side only.
const INK_SPLIT: f64 = 0.1; // the dark Got It body: link blue and text white are 0.21 apart
const INK_SPLIT_SHARE: f64 = 0.15;
const INK_COLOURS_MAX: usize = 3;
// A side holds a group's colour when it has at least this share of its text's pixels in the group.
const INK_PRESENT_SHARE: f64 = 0.02;

fn median3(px: &[[u8; 3]]) -> [u8; 3] {
    [0, 1, 2].map(|c| { let mut v: Vec<u8> = px.iter().map(|p| p[c]).collect(); v.sort_unstable(); v[v.len() / 2] })
}
fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 { (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f64::max) }
fn unit3(o: [f64; 3]) -> [f64; 3] { let l = (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt().max(1e-9); o.map(|v| v / l) }
fn nearest3(u: [f64; 3], cs: &[[f64; 3]]) -> usize {
    (0..cs.len()).fold(0, |b, k| if dist3(u, cs[k]) < dist3(u, cs[b]) { k } else { b })
}

/// The directions of the text colours in `u` (unit offsets): one, or up to INK_COLOURS_MAX.
fn ink_centres(u: &[[f64; 3]]) -> Vec<[f64; 3]> {
    if u.is_empty() { return vec![]; }
    let n = u.len() as f64;
    let mean = |sel: &mut dyn Iterator<Item = [f64; 3]>| -> Option<[f64; 3]> {
        let (mut m, mut k) = ([0.0; 3], 0.0f64);
        for p in sel { for c in 0..3 { m[c] += p[c]; } k += 1.0; }
        (k > 0.0).then(|| m.map(|v| v / k))
    };
    // Seeds: the fullest cells of a grid of INK_SPLIT, each a share of the pixels and INK_SPLIT from
    // the seeds before it. Ties go to the smaller cell, so the result is the same on every run.
    let mut cells: std::collections::BTreeMap<[i64; 3], Vec<[f64; 3]>> = std::collections::BTreeMap::new();
    for p in u { cells.entry(p.map(|v| (v / INK_SPLIT).round() as i64)).or_default().push(*p); }
    let mut by_size: Vec<(&[i64; 3], &Vec<[f64; 3]>)> = cells.iter().collect();
    by_size.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    let mut cs: Vec<[f64; 3]> = vec![];
    for (_, ps) in &by_size {
        if cs.len() == INK_COLOURS_MAX { break; }
        let c = mean(&mut ps.iter().copied()).unwrap();
        if cs.is_empty() || ((ps.len() as f64) >= n * INK_SPLIT_SHARE && cs.iter().all(|s| dist3(*s, c) >= INK_SPLIT)) { cs.push(c); }
    }
    loop {
        for _ in 0..16 {
            let next: Vec<[f64; 3]> = (0..cs.len())
                .filter_map(|k| mean(&mut u.iter().copied().filter(|p| nearest3(*p, &cs) == k))).collect();
            if next == cs { break; }
            cs = next;
        }
        if cs.len() < 2 { return cs; }
        // Drop the smallest group when it is too small or too close to another, and group again.
        let sizes: Vec<usize> = (0..cs.len()).map(|k| u.iter().filter(|p| nearest3(**p, &cs) == k).count()).collect();
        let close = |k: usize| (0..cs.len()).any(|j| j != k && dist3(cs[j], cs[k]) < INK_SPLIT);
        let small = (0..cs.len()).min_by_key(|k| (sizes[*k], *k)).unwrap();
        if (sizes[small] as f64) < n * INK_SPLIT_SHARE || close(small) { cs.remove(small); } else { return cs; }
    }
}

/// The ink of two label boxes, compared: the delta, and each side's colours, largest group first.
/// With one text colour, each side's ink is the median of its furthest pixels and the delta is the
/// largest channel difference. With more, each group's colour on one side is compared with the
/// same group's on the other; a colour that only one side holds is compared with the nearest
/// colour on the other side. A side with no ink at all differs by 255.
/// A side's ink colours, largest group first, or None when it has no ink.
type InkColours = Option<Vec<[u8; 3]>>;
fn ink_compare(a: Option<&InkPx>, b: Option<&InkPx>) -> (f64, InkColours, InkColours) {
    let all = |i: &InkPx| (0..i.px.len()).collect::<Vec<_>>();
    let (a, b) = match (a, b) {
        (None, None) => return (0.0, None, None),
        (Some(a), None) => return (255.0, Some(vec![a.colour(&all(a))]), None),
        (None, Some(b)) => return (255.0, None, Some(vec![b.colour(&all(b))])),
        (Some(a), Some(b)) => (a, b),
    };
    let dirs = |i: &InkPx| i.px.iter().map(|p| unit3(p.2)).collect::<Vec<_>>();
    let (da, db) = (dirs(a), dirs(b));
    let cs = ink_centres(&da.iter().chain(&db).copied().collect::<Vec<_>>());
    if cs.len() < 2 {
        let (ca, cb) = (a.colour(&all(a)), b.colour(&all(b)));
        return (ink_delta(ca, cb), Some(vec![ca]), Some(vec![cb]));
    }
    // Each side's colour per group, when it holds the group, with the group's size on that side.
    let side = |i: &InkPx, d: &[[f64; 3]]| -> Vec<Option<(usize, [u8; 3])>> {
        (0..cs.len()).map(|k| {
            let sel: Vec<usize> = (0..d.len()).filter(|j| nearest3(d[*j], &cs) == k).collect();
            let min = (i.px.len() as f64 * INK_PRESENT_SHARE).ceil().max(4.0) as usize;
            (sel.len() >= min).then(|| (sel.len(), i.colour(&sel)))
        }).collect()
    };
    let (ga, gb) = (side(a, &da), side(b, &db));
    let colours = |g: &[Option<(usize, [u8; 3])>]| {
        let mut v: Vec<(usize, [u8; 3])> = g.iter().flatten().copied().collect();
        v.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
        v.into_iter().map(|(_, c)| c).collect::<Vec<_>>()
    };
    let (ca, cb) = (colours(&ga), colours(&gb));
    // A tiny or mostly covered label can leave a side with no group large enough to hold a colour.
    // Its ink is then judged as one colour, as without groups.
    if ca.is_empty() || cb.is_empty() {
        let (ca, cb) = (a.colour(&all(a)), b.colour(&all(b)));
        return (ink_delta(ca, cb), Some(vec![ca]), Some(vec![cb]));
    }
    let near = |c: [u8; 3], other: &[[u8; 3]]| other.iter().map(|o| ink_delta(c, *o)).fold(255.0, f64::min);
    let d = (0..cs.len()).map(|k| match (ga[k], gb[k]) {
        (Some((_, x)), Some((_, y))) => ink_delta(x, y),
        (Some((_, x)), None) => near(x, &cb),
        (None, Some((_, y))) => near(y, &ca),
        (None, None) => 0.0,
    }).fold(0.0, f64::max);
    (d, Some(ca), Some(cb))
}
/// The largest per-channel difference of two ink colours.
fn ink_delta(a: [u8; 3], b: [u8; 3]) -> f64 { (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap() as f64 }

/// How a control's pixels are judged.
#[derive(Debug, PartialEq)]
enum PixelRule { ChromeAndText, Image }
fn pixel_rule(role: &str) -> PixelRule { if role == "image" { PixelRule::Image } else { PixelRule::ChromeAndText } }

/// The side of the icon cell that checkboxes and radio buttons draw their SVG glyph in, by role, in
/// pt. Neither tree gives the glyph bounds of its own, so the size is Jewel's metric from the styling
/// dump: `checkbox.metrics.checkboxSize` and `radioButton.metrics.radioButtonSize`. Jewel's
/// `CheckboxImpl` and `RadioButtonImpl` put the cell at the start of the row, centred vertically.
/// The glyph is judged by the image rule, as an icon is: both sides rasterize the same SVG.
#[derive(Clone, Copy, Debug, Default)]
struct Glyphs { checkbox: Option<f64>, radio: Option<f64> }
impl Glyphs {
    fn from_dump(dump: &Value) -> Glyphs {
        let v = |k: &str| dump["values"][k].as_f64().or_else(|| dump[k].as_f64());
        Glyphs { checkbox: v("checkbox.metrics.checkboxSize.width"), radio: v("radioButton.metrics.radioButtonSize.width") }
    }
    /// The glyph's box for a control of `role` with row bounds `b`, or None for other roles.
    fn rect(&self, role: &str, b: [f64; 4]) -> Option<[f64; 4]> {
        let side = match role { "checkbox" => self.checkbox, "radiobutton" => self.radio, _ => None }?;
        Some([b[0], b[1] + (b[3] - side) / 2.0, side, side])
    }
}

/// Whether Rune's image child `r` can be judged as a glyph of a control with bounds `b`: it must lie
/// inside `b` and cover less than half of it. The rectangle comes from Rune, so an icon inflated by
/// mistake is ignored, and the whole control stays under the chrome rule.
fn plausible_image(r: [f64; 4], b: [f64; 4]) -> bool {
    let inside = r[0] >= b[0] && r[1] >= b[1] && r[0] + r[2] <= b[0] + b[2] && r[1] + r[3] <= b[1] + b[3];
    inside && r[2] * r[3] < b[2] * b[3] / 2.0
}

/// `g`, a glyph's rect, cut back where it covers a label beside it: the label's pixels, such as a
/// link's underline running up to its icon, are text, not glyph. A label on the glyph's left moves
/// its left edge, and one on its right its right edge.
fn outside_labels(g: [f64; 4], labels: &[[f64; 4]]) -> [f64; 4] {
    let (mut x0, mut x1) = (g[0], g[0] + g[2]);
    for l in labels.iter().filter(|l| l[1] < g[1] + g[3] && g[1] < l[1] + l[3]) {
        let (l0, l1) = (l[0], l[0] + l[2]);
        if l1 <= x0 || x1 <= l0 { continue; }
        if (l0 + l1) / 2.0 < (x0 + x1) / 2.0 { x0 = x0.max(l1) } else { x1 = x1.min(l0) }
    }
    [x0, g[1], (x1 - x0).max(0.0), g[3]]
}

/// `r` grown by `by` on every side, without leaving `within`.
fn grown_within(r: [f64; 4], by: f64, within: [f64; 4]) -> [f64; 4] {
    let (x0, y0) = ((r[0] - by).max(within[0]), (r[1] - by).max(within[1]));
    let (x1, y1) = ((r[0] + r[2] + by).min(within[0] + within[2]), (r[1] + r[3] + by).min(within[1] + within[3]));
    [x0, y0, x1 - x0, y1 - y0]
}

/// What Rune's tree says about a control that Jewel's does not: its role, and the bounds of its image
/// child. Jewel's `IconButton` merges its `Icon` into the button, so Jewel's tree has no image child;
/// Ruwel's icon button keeps its icon as a child with the image role.
#[derive(Clone, Copy, Debug, Default)]
struct RuneFacts<'a> { role: Option<&'a str>, image: Option<[f64; 4]> }

/// The role that places a control's glyph: Jewel's, or Rune's when Jewel's node has no role and
/// Rune's is a checkbox or a radio button. Jewel's `RadioButton` without a label drops its semantics
/// (docs/JEWEL_FINDINGS.md), so its fixture node is a tagged box with no role, but it still draws the
/// radio glyph. Only the glyph uses this: the pixel rule and the tree keep Jewel's role, so the role
/// difference still fails the tree check unless an allowed difference records it.
fn glyph_role<'a>(jewel: &'a str, rune: Option<&'a str>) -> &'a str {
    match rune {
        Some(r @ ("checkbox" | "radiobutton")) if jewel.is_empty() => r,
        _ => jewel,
    }
}
const BOUNDS_TOL_PT: f64 = 0.5;
const MARGIN_PT: f64 = 3.5; // focus ring reach (expand 1.5 + half stroke 1) + 1 pt AA

/// The keyed nodes that a frame's controls are judged at: Jewel's (`jn`), and Rune's (`rn`) with
/// the label and image boxes of each one, from one tree on each side.
/// The key prefix of a native popup's root in Rune's tree (`rune.native_popup/<name>`).
const NATIVE_ROOT: &str = "rune.native_popup/";

#[derive(Clone)]
struct Geometry { jn: Vec<Node>, rn: Vec<Node>, labels: Vec<(String, [f64; 4])>, images: Vec<(String, [f64; 4])>, tree_only: Vec<String> }
impl Geometry {
    /// This geometry with each Jewel-internal key (`allowed::is_jewel_internal`, such as
    /// `Jewel.SplitButton.Popup`) qualified by the fixture `fx`, as `<fx>:<key>`: the pixel checks
    /// then name one fixture's control, so an allowed difference can cover it (#389). Jewel draws
    /// no border in a native popup on dark macOS (JEWEL-1481), and the container that holds a
    /// popup's border often has only Jewel's internal tag.
    fn qualified(&self, fx: &str) -> Geometry {
        let q = |k: &str| if allowed::is_jewel_internal(k) { format!("{fx}:{k}") } else { k.to_string() };
        let node = |n: &Node| Node { key: q(&n.key), popup: n.popup.as_deref().map(q), ..n.clone() };
        Geometry { jn: self.jn.iter().map(node).collect(), rn: self.rn.iter().map(node).collect(),
            labels: self.labels.iter().map(|(k, b)| (q(k), *b)).collect(), images: self.images.iter().map(|(k, b)| (q(k), *b)).collect(),
            tree_only: self.tree_only.iter().map(|k| q(k)).collect() }
    }
    /// This geometry moved by `(dx, dy)` points, for a canvas whose origin is not the window's
    /// (`popup_frames::canvas`).
    fn moved(&self, dx: f64, dy: f64) -> Geometry {
        let mv = |b: [f64; 4]| [b[0] + dx, b[1] + dy, b[2], b[3]];
        let node = |n: &Node| Node { b: mv(n.b), keyed_inside: n.keyed_inside.iter().copied().map(mv).collect(),
            neighbours: n.neighbours.iter().copied().map(mv).collect(), covered: n.covered.iter().copied().map(mv).collect(), ..n.clone() };
        Geometry { jn: self.jn.iter().map(node).collect(), rn: self.rn.iter().map(node).collect(),
            labels: self.labels.iter().map(|(k, b)| (k.clone(), mv(*b))).collect(), images: self.images.iter().map(|(k, b)| (k.clone(), mv(*b))).collect(),
            tree_only: self.tree_only.clone() }
    }
    /// The geometry of one frame's trees, for a fixture whose popups have the keys `popups`.
    fn from_trees(jewel: &Value, rune: &Value, popups: &[String]) -> Geometry {
        let mut g = Geometry { jn: vec![], rn: vec![], labels: vec![], images: vec![], tree_only: vec![] };
        jewel_nodes(jewel, &mut g.jn);
        rune_nodes_with(&with_text_fields(rune, &g.jn), popups, &mut g.rn, &mut g.labels, &mut g.images);
        // A text hidden from the accessibility tree, as a tab's label that the tab carries as its
        // name (#255), is still drawn: its box comes from the dump's elements.
        let elements = rune["elements"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let hidden: Vec<(String, [f64; 4])> = g.rn.iter().filter(|n| !g.labels.iter().any(|(k, _)| *k == n.key))
            .flat_map(|n| element_text_rects(elements, &n.key).into_iter().map(|b| (n.key.clone(), clip_rect(b, n.b))))
            .filter(|(_, b)| b[2] > 0.0).collect();
        g.labels.extend(hidden);
        // An icon inside a button or a link is left out of Rune's accessibility tree, as a part of a
        // control that its name already says (Rune 32eb7811): its box comes from the elements too.
        let icons: Vec<(String, [f64; 4])> = g.rn.iter().filter(|n| !g.images.iter().any(|(k, _)| *k == n.key))
            .filter_map(|n| element_image_rect(elements, &n.key).map(|b| (n.key.clone(), clip_rect(b, n.b))))
            .filter(|(_, b)| b[2] > 0.0).collect();
        g.images.extend(icons);
        g
    }
    /// The geometry in the `name` trees of fixture `fx`: `out/{jewel,rune}/<fx>/<name>.tree.json`.
    /// Rune's keys derived where Jewel has a test tag of its own are read as that tag (#494).
    fn read(root: &Path, fx: &str, name: &str) -> Geometry {
        let read = |side: &str| -> Value {
            let p = root.join(side).join(fx).join(format!("{name}.tree.json"));
            serde_json::from_reader(File::open(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
                .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        };
        let mut rune = read("rune");
        as_jewel_tags(&mut rune);
        let mut g = Geometry::from_trees(&read("jewel"), &rune, &popup_keys(root, fx));
        g.tree_only = tree_only_keys(root, fx);
        g
    }
}

/// The keys that fixture `fx` leaves to the tree check, from the `tree_only` field of the oracle's
/// `fixture.json`: derived keys that name a node with no accessible name by its place
/// (`DerivedKey.unnamed`), such as a link in a text. Jewel's node has no text, so the judge can't tell
/// its glyphs from its chrome, and its glyphs are judged already, as the text of its parent.
fn tree_only_keys(root: &Path, fx: &str) -> Vec<String> {
    let manifest: Value = std::fs::read_to_string(root.join("jewel").join(fx).join("fixture.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    manifest["tree_only"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect()
}

/// The keys of the popups that fixture `fx` declares, from the `popups` field of the oracle's
/// `fixture.json` (#206): none when the fixture has no popups, or has no `fixture.json`.
fn popup_keys(root: &Path, fx: &str) -> Vec<String> {
    let manifest: Value = std::fs::read_to_string(root.join("jewel").join(fx).join("fixture.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    manifest["popups"].as_array().into_iter().flatten().filter_map(|p| p["key"].as_str().map(str::to_string)).collect()
}

/// The geometry of frame `s` of fixture `fx`, and what the report says about it. A forced-state
/// scene (`snap` false) takes `normal` (None here). A snap of a scenario takes the trees that both
/// sides wrote at that snap, `<snap>.tree.json` (#214). When either is missing, as in outputs made
/// before #214, the snap falls back to `normal`, and the report names the missing files.
fn frame_geometry(root: &Path, fx: &str, s: &str, snap: bool) -> (Option<Geometry>, Value) {
    if !snap { return (None, json!("normal")); }
    let missing: Vec<String> = ["jewel", "rune"].iter().map(|side| format!("{side}/{fx}/{s}.tree.json"))
        .filter(|p| !root.join(p).is_file()).collect();
    if missing.is_empty() { (Some(Geometry::read(root, fx, s)), json!("snapshot")) }
    else { (None, json!({"fallback": "normal", "missing": missing})) }
}

/// One log line for each snap that was judged at `normal` because its own trees were missing.
fn geometry_lines(visual: &[Value]) -> Vec<String> {
    visual.iter().filter(|v| v["geometry"]["fallback"].is_string()).map(|v| {
        let missing: Vec<&str> = v["geometry"]["missing"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        format!("GEOMETRY {}/{}: judged at normal.tree.json, because {} is missing", v["fixture"].as_str().unwrap_or("-"),
            v["scene"].as_str().unwrap_or("-"), missing.join(" and "))
    }).collect()
}

/// Whether a node with bounds `b` shows: a node wholly out of a scroll viewport has an empty rect
/// in both trees (#181), and has no pixels to judge.
fn shown(b: [f64; 4]) -> bool { b[2] > 0.0 && b[3] > 0.0 }

/// `n` with the controls under its shadow left out of its chrome (#206). A popup's box grows by its
/// shadow's reach ([`shadow_reach`]), so it covers controls of the window around it, such as the
/// button that opened it. Each of those is judged on its own, over its box and the usual margin, so
/// the popup's chrome leaves out that area: every keyed control of Jewel's or Rune's tree in `g`
/// that is not part of this popup and meets the grown box, where it lies outside the popup's body.
/// Inside the body the popup covers the control, so those pixels stay the popup's (#263). A node
/// without a shadow is unchanged.
fn with_neighbours_left_out(n: &Node, g: &Geometry) -> Node {
    let mut out = n.clone();
    if n.shadow <= 0.0 { return out; }
    let area = shadow_reach(n.b, n.shadow);
    let meets = |b: [f64; 4]| b[0] < area[0] + area[2] && area[0] < b[0] + b[2] && b[1] < area[1] + area[3] && area[1] < b[1] + b[3];
    let own = |m: &Node| m.key == n.key || m.popup.as_deref() == Some(n.key.as_str());
    for m in g.jn.iter().chain(&g.rn).filter(|m| !own(m) && shown(m.b)) {
        let b = [m.b[0] - MARGIN_PT, m.b[1] - MARGIN_PT, m.b[2] + 2.0 * MARGIN_PT, m.b[3] + 2.0 * MARGIN_PT];
        if meets(b) { out.neighbours.push(b); }
    }
    out
}

/// `n` with the open popups over its layer left out of its pixels (#263). The window is the lowest
/// layer, and each popup lies over the window and over every popup that comes before it in the
/// tree, as a submenu lies over its menu. Where a popup's box (its body, not its shadow, which lets
/// the control show through) meets the control, the user sees the popup, which is judged on its
/// own. The order and the boxes are Jewel's: Ruwel stacking two popups the other way fails the
/// check of the popup Jewel puts on top.
fn with_covered_left_out(n: &Node, g: &Geometry) -> Node {
    let mut out = n.clone();
    // Jewel's order alone: a popup that Ruwel stacks the other way then shows Jewel's lower popup
    // where Jewel shows the upper one, and the upper one's check fails there.
    let side = &g.jn;
    let rank = |key: &str| side.iter().position(|m| m.key == key);
    let Some(own) = n.popup.as_deref().map_or(Some(-1), |p| rank(p).map(|r| r as i64)) else { return out };
    for (i, m) in side.iter().enumerate() {
        let is_popup = m.popup.as_deref() == Some(m.key.as_str());
        if !is_popup || (i as i64) <= own || !shown(m.b) { continue; }
        let meets = m.b[0] < n.b[0] + n.b[2] && n.b[0] < m.b[0] + m.b[2] && m.b[1] < n.b[1] + n.b[3] && n.b[1] < m.b[1] + m.b[3];
        if meets { out.covered.push(m.b); }
    }
    out
}

/// The pixel checks of one frame (Jewel golden `a`, Rune render `b`): every keyed control that
/// Jewel's tree in `g` shows, at its bounds there, with the labels and image of Rune's node with
/// the same key in `g`. A control that only one side shows in this frame, while both `normal` trees
/// have it, fails as `presence` and is not judged: its box on one side would be the wrong place on
/// the other. A key that one side's `normal` tree lacks is the tree check's to report, so a control
/// only Jewel has is judged at Jewel's box, as before, and one only Rune has is not judged.
/// An allowed difference with the pixel field `presence` of that control in that scene can cover
/// a one-sided control: `"allow": {"rune": "hidden"}` when only Jewel shows it, `"shown"` when only
/// Rune does (#472).
#[allow(clippy::too_many_arguments)]
fn judge_frame(g: &Geometry, normal: &Geometry, glyphs: &Glyphs, a: &Img, b: &Img, scale: f64, s: &str, ledger: &mut Ledger, heat: &mut [u8]) -> Vec<Value> {
    let one_sided = |ledger: &mut Ledger, key: &str, side: &str, other: &str| {
        let (jewel, rune) = if side == "Jewel" { ("shown", "hidden") } else { ("hidden", "shown") };
        let verdict = ledger.judge(&Target::pixels(key, s, "presence"), &Measure::Exact { jewel: json!(jewel), rune: json!(rune) });
        let issues: Vec<String> = if verdict.ok { vec![] } else { vec![format!("shown in {side}'s tree of this frame, not in {other}'s: not judged")] };
        json!({"key": key, "rule": "presence", "ok": verdict.ok, "issues": issues, "allowed": verdict.allowed_by.into_iter().collect::<Vec<_>>()})
    };
    let mut controls = vec![];
    for n in g.jn.iter().filter(|n| shown(n.b)) {
        // A node named by its place has its glyphs judged as its parent's text (`tree_only_keys`).
        if g.tree_only.contains(&n.key) {
            controls.push(json!({"key": n.key, "rule": "tree_only", "ok": true}));
            continue;
        }
        let r = g.rn.iter().find(|r| r.key == n.key);
        // A popup's node is closed in `normal`, so a popup node only Jewel shows fails here too (#206).
        if !r.is_some_and(|r| shown(r.b)) && (normal.rn.iter().any(|r| r.key == n.key) || n.popup.is_some()) {
            controls.push(one_sided(ledger, &n.key, "Jewel", "Rune"));
            continue;
        }
        let rune = RuneFacts { role: r.map(|r| r.role.as_str()), image: g.images.iter().find(|(k, _)| *k == n.key).map(|(_, b)| *b) };
        let n = &with_covered_left_out(&with_neighbours_left_out(n, g), g);
        controls.push(judge_control(n, rune, &g.labels, glyphs, a, b, scale, s, ledger, heat));
    }
    for r in g.rn.iter().filter(|r| shown(r.b) && !g.jn.iter().any(|j| j.key == r.key && shown(j.b))) {
        if normal.jn.iter().any(|j| j.key == r.key) || r.popup.is_some() { controls.push(one_sided(ledger, &r.key, "Rune", "Jewel")); }
    }
    controls
}

/// The fixtures to compare: every directory under `out/jewel/` with a `fixture.json` (the oracle
/// writes one per fixture in its registry: name, window size in dp, forced-state scenes). A fixture
/// that only one side produced is a failed check, so a fixture can never be skipped silently.
/// Scenes that only Rune renders (such as an expected-files `reference` scene) are not compared here.
fn fixture_list(root: &Path) -> (Vec<(String, Value)>, Vec<Value>) {
    let dirs = |side: &str, marker: &str| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(root.join(side)).into_iter().flatten().flatten()
            .filter(|e| e.path().join(marker).is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    };
    let (jewel, rune) = (dirs("jewel", "fixture.json"), dirs("rune", "normal.tree.json"));
    let mut issues = vec![];
    for r in rune.iter().filter(|r| !jewel.contains(r)) {
        issues.push(json!({"fixture": r, "key": "<fixture>", "ok": false, "issues": ["Rune output exists but the Jewel oracle wrote no fixture.json for it"]}));
    }
    let mut list = vec![];
    for j in &jewel {
        if !rune.contains(j) {
            issues.push(json!({"fixture": j, "key": "<fixture>", "ok": false, "issues": ["the Jewel oracle wrote it but Rune produced no output"]}));
            continue;
        }
        let m: Value = serde_json::from_reader(File::open(root.join("jewel").join(j).join("fixture.json")).unwrap()).unwrap();
        list.push((j.clone(), m));
    }
    if jewel.is_empty() { issues.push(json!({"fixture": null, "key": "<fixture>", "ok": false, "issues": ["the Jewel oracle wrote no fixtures"]})); }
    (list, issues)
}

/// Allowed differences name a control by its key alone, so keys must be unique across fixtures:
/// every key of Jewel's tree, and every key that only Rune's has, which a presence entry can cover
/// (#179). `seen` holds the keys of the fixtures checked before.
///
/// Jewel's own test tags (`allowed::is_jewel_internal`, such as `Jewel.ComboBox.Popup`) are the exception:
/// Jewel puts them on every component of a kind, so every fixture of that kind has them. They skip
/// the check, and an allowed difference can't name one (`parity/allowed.rs`), since it would cover
/// every fixture at once. The tree check of each node is unchanged.
fn key_checks(fx: &str, jn: &[Node], rn: &[Node], seen: &mut Vec<String>) -> Vec<Value> {
    let mut issues = vec![];
    for j in jn.iter().filter(|j| !allowed::is_jewel_internal(&j.key)) {
        if seen.contains(&j.key) { issues.push(json!({"fixture": fx, "key": j.key, "ok": false, "issues": ["key used by another fixture"]})); }
        seen.push(j.key.clone());
    }
    for r in rn.iter().filter(|r| !allowed::is_jewel_internal(&r.key) && !jn.iter().any(|j| j.key == r.key)) {
        if seen.contains(&r.key) { issues.push(json!({"fixture": fx, "key": r.key, "ok": false, "issues": ["key used by another node"]})); }
        seen.push(r.key.clone());
    }
    issues
}

/// The tree check of one fixture: every keyed node of Jewel's tree against Rune's node with the
/// same key, field by field, and every keyed node that only one side has. A node that only one side
/// has is judged as its `presence` (#179), so an allowed difference can cover it by its exact key.
fn tree_checks(fx: &str, jn: &[Node], rn: &[Node], ledger: &mut Ledger) -> Vec<Value> {
    let mut tree = vec![];
    // Only one side has the node: "present" on that side, "absent" on the other.
    let presence = |ledger: &mut Ledger, key: &str, in_rune: bool, issue: &str| {
        let (jewel, rune) = if in_rune { ("absent", "present") } else { ("present", "absent") };
        let verdict = ledger.judge(&Target::tree(key, "presence"), &Measure::Exact { jewel: json!(jewel), rune: json!(rune) });
        let issues: Vec<&str> = if verdict.ok { vec![] } else { vec![issue] };
        json!({"fixture": fx, "key": key, "ok": verdict.ok, "issues": issues, "allowed": verdict.allowed_by.into_iter().collect::<Vec<_>>()})
    };
    for j in jn {
        let Some(r) = rn.iter().find(|r| r.key == j.key) else {
            tree.push(presence(ledger, &j.key, false, "missing in Rune"));
            continue;
        };
        let mut allowed_by = vec![];
        let fields = [
            ("role", Measure::Exact { jewel: json!(jewel_role_for(&j.role, &r.role)), rune: json!(r.role) }),
            ("name", Measure::Exact { jewel: json!(j.name), rune: json!(r.name) }),
            ("disabled", Measure::Exact { jewel: json!(j.disabled), rune: json!(r.disabled) }),
            ("bounds", Measure::Bounds { jewel: j.b, rune: r.b, tolerance: BOUNDS_TOL_PT }),
        ];
        let mut issues = vec![];
        for (field, m) in fields {
            let verdict = ledger.judge(&Target::tree(&j.key, field), &m);
            allowed_by.extend(verdict.allowed_by);
            if !verdict.ok {
                issues.push(match m { Measure::Exact { jewel, rune } => format!("{field}: Rune {rune}, Jewel {jewel}"),
                    _ => format!("{field}: Rune {:?}, Jewel {:?}", r.b, j.b) });
            }
        }
        tree.push(json!({"fixture": fx, "key": j.key, "ok": issues.is_empty(), "issues": issues, "allowed": allowed_by}));
    }
    for r in rn.iter().filter(|r| !jn.iter().any(|j| j.key == r.key)) {
        tree.push(presence(ledger, &r.key, true, "extra in Rune, absent from the Jewel oracle"));
    }
    tree
}

/// The box `b` grown by the reach of a shadow of size `shadow` (#206): Jewel's in-window popup draws
/// a drop shadow of radius `shadow`, offset down by half of it (`PopupShadowAndBorder.kt`), so it
/// reaches `shadow` past the box above and at the sides, and one and a half times `shadow` below.
/// The box may leave the window; the pixel loop stops at the image's edges.
fn shadow_reach(b: [f64; 4], shadow: f64) -> [f64; 4] {
    [b[0] - shadow, b[1] - shadow, b[2] + 2.0 * shadow, b[3] + shadow + shadow * 1.5]
}

/// The tree checks of the popup nodes in the snap `s` of fixture `fx` (#206): every node of an open
/// popup, on either side, against the node with the same key on the other side, as [`tree_checks`]
/// compares the nodes of `normal`, where the popups are closed. Each entry names the snap. The
/// first time a popup key shows in the fixture, it is also checked for uniqueness across fixtures
/// ([`key_checks`]); `checked` holds the keys checked before.
fn popup_tree_checks(fx: &str, s: &str, g: &Geometry, checked: &mut Vec<String>, seen: &mut Vec<String>, ledger: &mut Ledger) -> Vec<Value> {
    let jp: Vec<Node> = g.jn.iter().filter(|n| n.popup.is_some()).cloned().collect();
    let rp: Vec<Node> = g.rn.iter().filter(|n| n.popup.is_some()).cloned().collect();
    let (jnew, rnew): (Vec<Node>, Vec<Node>) = (jp.iter().filter(|n| !checked.contains(&n.key)).cloned().collect(),
        rp.iter().filter(|n| !checked.contains(&n.key)).cloned().collect());
    checked.extend(jnew.iter().chain(&rnew).map(|n| n.key.clone()));
    let mut out = key_checks(fx, &jnew, &rnew, seen);
    for mut c in tree_checks(fx, &jp, &rp, ledger) {
        c["frame"] = json!(s);
        out.push(c);
    }
    out
}

/// The index, in a frame `w` × `h` pixels at `scale`, of the pixel that the text diagnostics take as
/// the fill of a control with the box `b` (points): 6 px right of its left edge, at half its height.
/// `None` when that pixel is not in the frame, as for a native popup's node past the window's edge.
fn fill_sample(b: [f64; 4], scale: f64, w: usize, h: usize) -> Option<usize> {
    let (x, y) = ((b[0] * scale).round() + 6.0, ((b[1] + b[3] / 2.0) * scale).round());
    (x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h).then(|| y as usize * w + x as usize)
}

/// Judges one control's pixels in one scene (Jewel golden `a`, Rune render `b`) and returns its
/// report entry. Image controls use the image rule; others the chrome and text rules. Writes the
/// control's box into the `heat` diff image.
#[allow(clippy::too_many_arguments)]
fn judge_control(n: &Node, rune: RuneFacts, labels: &[(String, [f64; 4])], glyphs: &Glyphs, a: &Img, b: &Img, scale: f64, s: &str, ledger: &mut Ledger, heat: &mut [u8]) -> Value {
    let image = pixel_rule(&n.role) == PixelRule::Image;
    // Every label of the control is text, for the text rules and the text ink; the diagnostics below
    // look at the first.
    let labs: Vec<[f64; 4]> = if image { vec![] } else { labels.iter().filter(|(k, _)| *k == n.key).map(|(_, b)| *b).collect() };
    let lab = labs.first().copied();
    // The control's image child (an icon button's icon), or else a checkbox or radio glyph: judged
    // as an image, as both sides rasterize the same SVG. An image child takes the margin an image
    // control takes, inside the control, so its icon is measured as the icons fixture measures one.
    // It comes first: a selectable icon button has Jewel's radio button role, but its glyph is its
    // icon, not the whole radio cell with its rounded fill. The pixel rule and the tree keep Jewel's role.
    let glyph = if image { None } else {
        let icon = rune.image.filter(|r| plausible_image(*r, n.b)).map(|r| grown_within(r, MARGIN_PT, n.b));
        icon.or_else(|| glyphs.rect(glyph_role(&n.role, rune.role), n.b)).map(|g| outside_labels(g, &labs))
    };
    let (mut tn, mut tsum, mut tmax) = (0usize, 0f64, 0u8);
    // Each pixel of the chrome, the glyph and the image, with its difference.
    let (mut chrome_px, mut glyph_px, mut im_px) = (Vec::<(usize, u8)>::new(), Vec::<(usize, u8)>::new(), Vec::<(usize, u8)>::new());
    let mut text_px = vec![];
    let px = |v: f64| (v * scale).round() as usize;
    let area = shadow_reach(n.b, n.shadow);
    for y in px(area[1]).saturating_sub(px(MARGIN_PT))..(px(area[1] + area[3]) + px(MARGIN_PT)).min(a.h) {
        for x in px(area[0]).saturating_sub(px(MARGIN_PT))..(px(area[0] + area[2]) + px(MARGIN_PT)).min(a.w) {
            let i = y * a.w + x;
            let d = delta(a.px[i], b.px[i]);
            let (fx, fy) = (x as f64 / scale, y as f64 / scale);
            // A popup over this control's layer hides it there: the popup's own check judges it.
            if n.covered.iter().any(|k| fx >= k[0] && fx < k[0] + k[2] && fy >= k[1] && fy < k[1] + k[3]) { continue; }
            let in_text = labs.iter().any(|l| fx >= l[0] - 1.0 && fx < l[0] + l[2] + 1.0 && fy >= l[1] && fy < l[1] + l[3]);
            let in_glyph = glyph.is_some_and(|g| fx >= g[0] && fx < g[0] + g[2] && fy >= g[1] && fy < g[1] + g[3]);
            // A control of a lower layer under this popup's shadow, outside its body, is judged by its
            // own check (#206); inside the body, the popup covers it.
            let in_body = fx >= n.b[0] && fx < n.b[0] + n.b[2] && fy >= n.b[1] && fy < n.b[1] + n.b[3];
            if !in_body && n.neighbours.iter().any(|k| fx >= k[0] && fx < k[0] + k[2] && fy >= k[1] && fy < k[1] + k[3]) { continue; }
            // A keyed node inside this one is judged by its own check, not as this one's chrome.
            let in_keyed = n.keyed_inside.iter().any(|k| fx >= k[0] && fx < k[0] + k[2] && fy >= k[1] && fy < k[1] + k[3]);
            if in_keyed && !image && !in_glyph && !in_text { continue; }
            if image { im_px.push((i, d)); }
            else if in_glyph { glyph_px.push((i, d)); }
            else if in_text { tn += 1; tsum += d as f64; tmax = tmax.max(d); text_px.push(i); } else { chrome_px.push((i, d)); }
            heat[i * 3] = d.saturating_mul(4); heat[i * 3 + 1] = if in_text { 60 } else { 0 };
        }
    }
    // Anti-aliasing on edges whose geometry matches Jewel's is let through, up to a cap (#671):
    // each part (chrome, glyph, image) is judged as a whole, and its let-through pixels count as 0.
    let (fa, fb) = (edges::Frame { w: a.w, h: a.h, px: &a.px }, edges::Frame { w: b.w, h: b.h, px: &b.px });
    let mut edge_reports = serde_json::Map::new();
    let mut lenient = |part: &str, px: &[(usize, u8)], tol: u8| -> Vec<u8> {
        let mut ds: Vec<u8> = px.iter().map(|p| p.1).collect();
        if !px.iter().any(|&(_, d)| d > tol) { return ds }
        let on_edge: Vec<usize> = px.iter().map(|p| p.0).filter(|&i| fa.is_edge(i)).collect();
        if on_edge.is_empty() { return ds }
        let fit = edges::fit(fa, fb, &on_edge);
        let mut let_through = 0;
        if fit.same {
            for (k, &(i, d)) in px.iter().enumerate() {
                if d > tol && d <= edges::EDGE_CAP && fit.measured.contains(&i) && edges::same_colours(fa, fb, i) { ds[k] = 0; let_through += 1; }
            }
        }
        let mut r = fit.json();
        r["let_through_px"] = json!(let_through);
        edge_reports.insert(part.to_string(), r);
        ds
    };
    let chrome_d = lenient("chrome", &chrome_px, CHROME_TOL);
    let glyph_d = lenient("glyph", &glyph_px, CHROME_TOL);
    let image_d = lenient("image", &im_px, CHROME_TOL);
    let cn = chrome_d.len();
    let cbad = chrome_d.iter().filter(|&&d| d > CHROME_TOL).count();
    let (gn, gsum, gmax) = (glyph_d.len(), glyph_d.iter().map(|&d| d as f64).sum::<f64>(), glyph_px.iter().map(|p| p.1).max().unwrap_or(0));
    let (im_n, im_sum, im_max) = (image_d.len(), image_d.iter().map(|&d| d as f64).sum::<f64>(), im_px.iter().map(|p| p.1).max().unwrap_or(0));
    let edge_reports = (!edge_reports.is_empty()).then_some(Value::Object(edge_reports));
    // Text diagnostics: ink centroid (weighted by distance from the fill colour) and ink mass,
    // so "glyphs sit in a different place" separates from "glyphs rasterize differently".
    // A node of a native popup can lie past the frame's edge (#389): no diagnostics where its fill
    // or its label is not in the frame.
    let mut text_diag = json!(null);
    if let Some(l) = lab && let Some(bg_i) = fill_sample(n.b, scale, a.w, a.h) {
        let (x0, y0, x1, y1) = (px((l[0] - 2.0).max(0.0)), px(l[1].max(0.0)), px(l[0] + l[2] + 2.0).min(a.w), px(l[1] + l[3]).min(a.h));
        let ink = |im: &Img| {
            let bg = im.px[bg_i];
            let (mut m, mut sx, mut sy) = (0f64, 0f64, 0f64);
            for y in y0..y1 { for x in x0..x1 { let w = delta(im.px[y * a.w + x], bg) as f64; m += w; sx += w * x as f64; sy += w * y as f64; } }
            (m, sx / m.max(1.0), sy / m.max(1.0))
        };
        let ((ma, xa, ya), (mb, xb, yb)) = (ink(a), ink(b));
        let mut best = (0i32, 0i32, f64::MAX);
        for dy in -3i32..=3 { for dx in -3i32..=3 {
            let mut sum = 0f64; let mut n_ = 0f64;
            for y in y0..y1 { for x in x0..x1 {
                let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                if xx < 0 || yy < 0 || xx as usize >= a.w || yy as usize >= a.h { continue; }
                sum += delta(a.px[y * a.w + x], b.px[yy as usize * a.w + xx as usize]) as f64; n_ += 1.0;
            }}
            if sum / n_ < best.2 { best = (dx, dy, sum / n_); }
        }}
        text_diag = json!({"centroid_dx_px": ((xb - xa) * 100.0).round() / 100.0, "centroid_dy_px": ((yb - ya) * 100.0).round() / 100.0,
            "ink_ratio_rune_over_jewel": (mb / ma.max(1.0) * 1000.0).round() / 1000.0,
            "best_int_shift_px": [best.0, best.1], "mean_delta_at_best_shift": (best.2 * 100.0).round() / 100.0});
    }
    if image {
        let mean = im_sum / im_n.max(1) as f64;
        let v = ledger.judge(&Target::pixels(&n.key, s, "image_mean_delta"), &Measure::Metric { value: mean, budget: IMAGE_MEAN_BUDGET });
        let mut out = json!({"key": n.key, "rule": "image", "image_px": im_n, "image_mean_delta": allowed::metric_json(mean),
            "image_max_delta": im_max, "allowed": v.allowed_by.into_iter().collect::<Vec<_>>(), "ok": v.ok});
        if let Some(e) = edge_reports { out["edges"] = e }
        return out;
    }
    let chrome_ratio = cbad as f64 / cn.max(1) as f64;
    let text_mean = tsum / tn.max(1) as f64;
    let chrome = ledger.judge(&Target::pixels(&n.key, s, "chrome_ratio"), &Measure::Metric { value: chrome_ratio, budget: CHROME_BUDGET });
    let text = ledger.judge(&Target::pixels(&n.key, s, "text_mean_delta"), &Measure::Metric { value: text_mean, budget: TEXT_MEAN_BUDGET });
    let mut allowed_by: Vec<String> = chrome.allowed_by.into_iter().chain(text.allowed_by).collect();
    let mut out = json!({"key": n.key, "rule": "chrome_and_text", "chrome_px": cn, "chrome_over_tol": cbad, "chrome_ratio": allowed::metric_json(chrome_ratio),
        "text_mean_delta": allowed::metric_json(text_mean), "text_max_delta": tmax, "text_diag": text_diag});
    let mut ok = chrome.ok && text.ok;
    // Ink on one side only is a text missing on the other (or drawn in its background's colour),
    // which the text mean alone can miss for a short text in a wide box: it fails as the largest
    // delta. With no ink on either side there is no text to judge.
    let hidden = |i: usize| { let (fx, fy) = ((i % a.w) as f64 / scale, (i / a.w) as f64 / scale);
        n.covered.iter().any(|k| fx >= k[0] && fx < k[0] + k[2] && fy >= k[1] && fy < k[1] + k[3]) };
    let (jp, rp) = (ink_pixels(a, &text_px, &hidden), ink_pixels(b, &text_px, &hidden));
    let (d, jc, rc) = ink_compare(jp.as_ref(), rp.as_ref());
    let (ja, rb) = (jc.as_ref().map(|c| c[0]), rc.as_ref().map(|c| c[0]));
    if ja.is_some() || rb.is_some() {
        let v = ledger.judge(&Target::pixels(&n.key, s, "text_ink_delta"), &Measure::Metric { value: d, budget: TEXT_INK_TOL });
        out["text_ink_delta"] = allowed::metric_json(d);
        out["text_ink_jewel"] = json!(ja);
        out["text_ink_rune"] = json!(rb);
        // A box with text in two colours lists both, larger part first (#352).
        if jc.as_ref().is_some_and(|c| c.len() > 1) || rc.as_ref().is_some_and(|c| c.len() > 1) {
            out["text_ink_colours_jewel"] = json!(jc);
            out["text_ink_colours_rune"] = json!(rc);
        }
        if ja.is_none() != rb.is_none() { out["text_ink_missing"] = json!(if ja.is_none() { "jewel" } else { "rune" }); }
        allowed_by.extend(v.allowed_by);
        ok = ok && v.ok;
    }
    if glyph.is_some() {
        let mean = gsum / gn.max(1) as f64;
        let g = ledger.judge(&Target::pixels(&n.key, s, "glyph_mean_delta"), &Measure::Metric { value: mean, budget: IMAGE_MEAN_BUDGET });
        out["rule"] = json!("glyph_chrome_and_text");
        out["glyph_px"] = json!(gn);
        out["glyph_mean_delta"] = allowed::metric_json(mean);
        out["glyph_max_delta"] = json!(gmax);
        allowed_by.extend(g.allowed_by);
        ok = ok && g.ok;
    }
    if let Some(e) = edge_reports { out["edges"] = e }
    out["allowed"] = json!(allowed_by);
    out["ok"] = json!(ok);
    out
}

/// The fixtures whose on-screen capture was unstable (#690): tools/golden_cache.py marks them in
/// the on-screen record and keeps no goldens for them.
fn unstable_goldens(record: &Value) -> Vec<String> {
    record["goldens"].as_object().map_or_else(Vec::new, |g| {
        g.iter().filter(|(_, v)| v["unstable"] == true).map(|(fx, _)| fx.clone()).collect()
    })
}

/// Whether the on-screen oracle plays the scenario `sc`, so its frames are captured on screen: unless it says
/// `"screen": false` (docs/ADDING_A_COMPONENT.md). The oracle's `playsOnScreen` reads the same field.
fn plays_on_screen(sc: &Value) -> bool {
    match &sc["screen"] { Value::Null => true, Value::Bool(b) => *b, other => panic!("\"screen\" is true or false, not {other}") }
}

fn main() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = repo.join("out");
    // A --skip-jewel run after an unstable capture would find no goldens for those fixtures.
    let screen_record = std::fs::read_to_string(root.join("jewel_screen/provenance.json")).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(Value::Null);
    let unstable = unstable_goldens(&screen_record);
    if !unstable.is_empty() {
        eprintln!("The on-screen goldens of {} were unstable in their capture, so out/jewel_screen has none for them. \
                   Run ./run_parity.sh without --skip-jewel to capture them again.", unstable.join(", "));
        std::process::exit(1);
    }
    let allowances = allowed::load_dir(&repo.join(allowed::DIR)).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    // The pixel limits were measured against on-screen goldens. A --headless run's goldens are the
    // headless oracle's frames, which measure differently, so it does not judge them as loose.
    let headless = std::fs::read_to_string(root.join("jewel_screen/provenance.json")).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()).is_some_and(|p| p["kind"] == "headless");
    let mut ledger = Ledger::new(&allowances.entries);
    if headless { ledger = ledger.without_loose_pixels(); }
    let lint_allowances = layout_lint::load_allowances(&repo.join("parity/allowed_lint.json"))
        .unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    let mut lint_ledger = LintLedger::new(&lint_allowances, LintScope::Fixture);
    // The glyph sizes from the fresh dump. Without it the token checks below fail, so the glyphs
    // falling back to the chrome rule cannot pass a run on their own.
    let glyphs = std::fs::read_to_string(root.join("jewel/styling_light.json")).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()).map_or_else(Glyphs::default, |d| Glyphs::from_dump(&d));
    let (fixtures, fixture_issues) = fixture_list(&root);
    let (mut tree, mut visual, mut behaviour, mut lint) = (fixture_issues, vec![], vec![], vec![]);
    let mut seen_keys: Vec<String> = vec![];
    for (fx, manifest) in &fixtures {
    let fx = fx.as_str();
    // Every check from here to the end of the loop is this fixture's, so the ledger can tell an
    // entry that is not in this fixture's file of allowed differences.
    ledger.in_fixture(Some(fx));
    let normal = Geometry::read(&root, fx, "normal");
    let (jn, rn) = (&normal.jn, &normal.rn);

    tree.extend(key_checks(fx, jn, rn, &mut seen_keys));
    tree.extend(tree_checks(fx, jn, rn, &mut ledger));
    if jn.is_empty() { tree.push(json!({"fixture": fx, "key": "<oracle>", "ok": false, "issues": ["oracle has no keyed nodes"]})); }

    // Forced-state scenes (resolver checks) plus every `snap` step of the shared scenarios
    // (real input on both sides).
    let forced: Vec<String> = manifest["scenes"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    let mut scenes = forced.clone();
    let mut snaps: Vec<String> = vec![];
    let mut off_screen: Vec<String> = vec![];
    let scen_dir = root.join("../scenarios").join(fx);
    let mut scenarios: Vec<Value> = vec![];
    for e in std::fs::read_dir(&scen_dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "json") {
            let sc: Value = serde_json::from_reader(File::open(&p).unwrap()).unwrap();
            let on_screen = plays_on_screen(&sc);
            for st in sc["steps"].as_array().unwrap() {
                if let Some(n) = st["snap"].as_str() {
                    scenes.push(n.into());
                    if !on_screen { off_screen.push(n.into()); }
                    if !snaps.iter().any(|x| x == n) { snaps.push(n.into()); }
                }
            }
            scenarios.push(sc);
        }
    }
    assert!(!scenarios.is_empty(), "{fx}: no scenarios");
    snaps.sort();
    let mut lint_frames = vec!["normal".to_string()];
    lint_frames.extend(snaps);
    lint.extend(fixture_lint_checks(&root, fx, &lint_frames, &mut lint_ledger));
    // The keys of popup nodes already checked for uniqueness in this fixture (#206).
    let mut popup_keys_seen: Vec<String> = vec![];
    for s in scenes.iter().map(String::as_str) {
        // A visual golden is real Jewel as shown on screen (Compose's GPU path), captured by the
        // on-screen oracle. The test runner's software render is used for pixels only in a scenario
        // that the on-screen oracle doesn't play (`plays_on_screen`). A
        // clocked fixture's golden is a paused test's scene drawn on the window's GPU canvas
        // (#247, docs/ADDING_A_COMPONENT.md, "Clocked fixtures").
        let clocked = manifest["clocked"] == true;
        let headless_frame = off_screen.iter().any(|n| n == s);
        let side = if headless_frame { "jewel" } else { "jewel_screen" };
        let golden = format!("{side}/{fx}/{s}.png");
        let (a, b) = (load(&root.join(golden)), load(&root.join(format!("rune/{fx}/{s}.png"))));
        assert_eq!((a.w, a.h), (b.w, b.h), "{s}: size differs");
        let scale = a.w as f64 / manifest["width"].as_f64().unwrap();
        let (own, geometry) = frame_geometry(&root, fx, s, !forced.iter().any(|f| f == s));
        if let Some(g) = &own { tree.extend(popup_tree_checks(fx, s, g, &mut popup_keys_seen, &mut seen_keys, &mut ledger)); }
        // Native popups (#389): each side's popup frames over its main frame, on a canvas that holds
        // every popup, and the popups' rectangles against the oracle's.
        let (jdir, rdir) = (root.join(side).join(fx), root.join("rune").join(fx));
        let (jp, rp) = (popup_frames::read(&jdir, s), popup_frames::read(&rdir, s));
        tree.extend(popup_frames::rect_checks(fx, s, jp.as_ref(), rp.as_ref(), &mut ledger));
        let size = (manifest["width"].as_f64().unwrap(), manifest["height"].as_f64().unwrap());
        let c = popup_frames::canvas_for(size, jp.as_ref(), rp.as_ref());
        let has_frames = [jp.as_ref(), rp.as_ref()].iter().flatten().any(|f| f.popups.iter().any(|p| p.frame.is_some()));
        let (a, b, moved) = if has_frames {
            let g = own.as_ref().unwrap_or(&normal).moved(-c[0], -c[1]);
            (popup_frames::compose(&a, jp.as_ref(), &jdir, c, scale), popup_frames::compose(&b, rp.as_ref(), &rdir, c, scale), Some(g))
        } else { (a, b, None) };
        let mut heat = vec![0u8; a.w * a.h * 3];
        let judged = moved.as_ref().or(own.as_ref()).unwrap_or(&normal).qualified(fx);
        let controls = judge_frame(&judged, &normal.qualified(fx), &glyphs, &a, &b, scale, s, &mut ledger, &mut heat);
        let f = File::create(root.join(format!("diff_{fx}_{s}.png"))).unwrap();
        let mut e = png::Encoder::new(f, a.w as u32, a.h as u32);
        e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&heat).unwrap();
        let all = a.px.iter().zip(&b.px).filter(|(x, y)| delta(**x, **y) > CHROME_TOL).count();
        visual.push(json!({"fixture": fx, "scene": s, "golden": if headless_frame { "headless" } else if clocked { "on_screen_scene" } else { "on_screen" }, "geometry": geometry,
            "px_over_tol": all, "px_total": a.w * a.h, "controls": controls}));
    }

    // Behaviour: every field the oracle observes must exist on the Rune side and be equal,
    // after every step. A missing field or step count mismatch is a failure, never a pass.
    for sc in &scenarios {
        let name = sc["name"].as_str().unwrap();
        let load = |side: &str| -> Value { serde_json::from_reader(File::open(root.join(format!("{side}/{fx}/steps_{name}.json")))
            .unwrap_or_else(|e| panic!("{side} steps for {name}: {e}"))).unwrap() };
        let (j, mut r) = (load("jewel"), load("rune"));
        // The keys Rune's steps name, focused, pressed or hovered, as Jewel's tags where Rune derives
        // a key for one (#494).
        for step in r.as_array_mut().into_iter().flatten() {
            for field in ["focused", "pressed", "hovered"] { if let Some(v) = step.get_mut(field) { as_jewel_tag(v) } }
        }
        let (j, r) = (j.as_array().unwrap(), r.as_array().unwrap());
        let steps = sc["steps"].as_array().unwrap();
        if j.len() != steps.len() || r.len() != steps.len() {
            behaviour.push(json!({"fixture": fx, "scenario": name, "step": null, "ok": false, "issues": [format!("step counts: scenario {}, jewel {}, rune {}", steps.len(), j.len(), r.len())]}));
            continue;
        }
        for (i, (jo, ro)) in j.iter().zip(r).enumerate() {
            let jo = jo.as_object().unwrap();
            if jo.is_empty() { behaviour.push(json!({"fixture": fx, "scenario": name, "step": i + 1, "ok": false, "issues": ["oracle observed nothing"]})); continue; }
            let mut allowed_by = vec![];
            let issues: Vec<String> = jo.iter().filter_map(|(k, jv)| match ro.get(k) {
                None => Some(format!("{k}: missing on Rune side")),
                Some(rv) => {
                    let verdict = ledger.judge(&Target::behaviour(fx, name, i as u64 + 1, k), &Measure::Exact { jewel: jv.clone(), rune: rv.clone() });
                    allowed_by.extend(verdict.allowed_by);
                    (!verdict.ok).then(|| format!("{k}: jewel {jv}, rune {rv}"))
                }
            }).collect();
            behaviour.push(json!({"fixture": fx, "scenario": name, "step": i + 1, "op": steps[i], "ok": issues.is_empty(), "issues": issues, "allowed": allowed_by}));
        }
    }
    }

    // Which runs made the outputs compared here (tools/provenance.py, Provenance.kt); null if not recorded.
    let provenance = |record: &str| -> Value { std::fs::read_to_string(root.join(record)).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null) };
    let themes: Vec<(&str, Theme)> = Theme::VARIANTS.iter().map(|(id, f)| (*id, f())).collect();
    // The token checks belong to no fixture: their entries are in shared.json.
    ledger.in_fixture(None);
    let tokens = token_checks(&root, &repo, &themes, &mut ledger);
    let entries = ledger.report();
    let lint_entries = lint_ledger.report();
    let shims = allowed::check_shims(&allowances.shims, &shim_sources(&repo));
    // Where each fixture's on-screen goldens came from: the golden cache or a capture in this run,
    // with the cache key (tools/golden_cache.py writes it into the on-screen record). Null when no
    // record says, as after a --headless run.
    let goldens = provenance("jewel_screen/provenance.json")["goldens"].clone();
    let report = json!({"goldens": goldens, "tree": tree, "visual": visual, "behaviour": behaviour, "tokens": tokens, "lint": lint,
        "allowed_differences": entries, "allowed_lint": lint_entries, "shims": shims,
        "provenance": {"jewel": provenance("jewel/provenance.json"), "jewel_styling": provenance("jewel/styling.provenance.json"),
            "jewel_screen": provenance("jewel_screen/provenance.json"), "rune": provenance("rune/provenance.json")},
        "budgets": {"chrome_tol": CHROME_TOL, "chrome_budget": CHROME_BUDGET, "text_mean_budget": TEXT_MEAN_BUDGET, "text_ink_tol": TEXT_INK_TOL, "text_ink_share": TEXT_INK_SHARE, "text_ink_floor": TEXT_INK_FLOOR, "ink_split": INK_SPLIT, "ink_split_share": INK_SPLIT_SHARE, "ink_present_share": INK_PRESENT_SHARE, "image_mean_budget": IMAGE_MEAN_BUDGET, "bounds_tol_pt": BOUNDS_TOL_PT}});
    std::fs::write(root.join("report.json"), serde_json::to_string_pretty(&report).unwrap()).unwrap();
    let fails = report.to_string().matches("\"ok\":false").count();
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    println!("ALLOWED DIFFERENCES (parity/allowed/): {} entries, {} shims", entries.len(), shims.len());
    for e in &entries {
        println!("  {} {} [{}] {} ({}): {}", if e["ok"] == true { "ok  " } else { "FAIL" }, e["id"].as_str().unwrap(), e["at"].as_array().unwrap().iter()
            .map(|t| t.as_str().unwrap()).collect::<Vec<_>>().join(", "), e["reason"].as_str().unwrap(), e["owner"].as_str().unwrap(), e["status"].as_str().unwrap());
    }
    for s in &shims {
        println!("  {} shim {} in {}: {} ({}): {}", if s["ok"] == true { "ok  " } else { "FAIL" }, s["constant"].as_str().unwrap(), s["file"].as_str().unwrap(),
            s["reason"].as_str().unwrap_or("-"), s["owner"].as_str().unwrap_or("-"), s["status"].as_str().unwrap());
    }
    if headless { println!("  (headless goldens: pixel limits are not judged as loose; see docs/PARITY_HARNESS.md)"); }
    println!("ALLOWED LINT (parity/allowed_lint.json): {} fixture entries", lint_entries.len());
    for e in &lint_entries {
        println!("  {} {} [{}] {} ({}): {}", if e["ok"] == true { "ok  " } else { "FAIL" }, e["id"].as_str().unwrap(), e["at"].as_array().unwrap().iter()
            .map(|t| t.as_str().unwrap()).collect::<Vec<_>>().join(", "), e["reason"].as_str().unwrap(), e["owner"].as_str().unwrap(), e["status"].as_str().unwrap());
    }
    for line in golden_lines(&report["goldens"]) { println!("{line}"); }
    for line in geometry_lines(report["visual"].as_array().unwrap()) { println!("{line}"); }
    println!("{}", edges::summary(report["visual"].as_array().unwrap()));
    println!("FAILED CHECKS: {fails}");
    if fails > 0 { std::process::exit(1); }
}

/// Layout lint checks for fixture `fx` (#278): reads `out/rune/<fx>/lint.json` written by the Rune
/// fixture test pass, checks that `normal` and every scenario `snap` are present, and judges each
/// violation against `parity/allowed_lint.json`, reporting the element's key and path.
fn fixture_lint_checks(root: &Path, fx: &str, expected_frames: &[String], ledger: &mut LintLedger) -> Vec<Value> {
    let path = root.join("rune").join(fx).join("lint.json");
    let frames = match std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|s| serde_json::from_str::<Value>(&s).map_err(|e| format!("{}: {e}", path.display())))
        .and_then(|v| layout_lint::frames_from_json(&v).map_err(|e| format!("{}: {e}", path.display())))
    {
        Ok(f) => f,
        Err(e) => return vec![json!({"fixture": fx, "scene": null, "rule": "<lint>", "key": "<lint>", "path": "", "ok": false, "issues": [e]})],
    };
    let mut out = Vec::new();
    for s in expected_frames {
        let Some(vs) = frames.get(s) else {
            out.push(json!({"fixture": fx, "scene": s, "rule": "<lint>", "key": "<lint>", "path": "", "ok": false,
                "issues": [format!("missing frame {s:?} in out/rune/{fx}/lint.json")]}));
            continue;
        };
        if vs.is_empty() {
            out.push(json!({"fixture": fx, "scene": s, "ok": true, "issues": [], "allowed": []}));
            continue;
        }
        for v in vs {
            let verdict = ledger.judge(Some(fx), s, v);
            let issues = if verdict.ok { vec![] } else { vec![format!("[{}] {}: {}", v.rule, v.key, v.detail)] };
            out.push(json!({
                "fixture": fx,
                "scene": s,
                "rule": v.rule,
                "key": v.key,
                "element_key": v.element_key,
                "path": v.path,
                "overflow_pt": (v.overflow_pt as f64 * 100.0).round() / 100.0,
                "ok": verdict.ok,
                "issues": issues,
                "allowed": verdict.allowed_by.into_iter().collect::<Vec<_>>(),
            }));
        }
    }
    out
}

/// One log line per fixture: where its on-screen goldens came from, and the cache key.
fn golden_lines(goldens: &Value) -> Vec<String> {
    let Some(m) = goldens.as_object() else { return vec!["GOLDENS: no record of where the goldens came from".into()] };
    m.iter().map(|(fx, g)| {
        let key = g["key"].as_str().unwrap_or("-");
        let line = match g["source"].as_str() {
            Some("cache") => format!("GOLDENS {fx}: from the cache (key {key}, captured {})", g["captured"].as_str().unwrap_or("-")),
            Some("capture") => format!("GOLDENS {fx}: captured in this run (key {key})"),
            _ => format!("GOLDENS {fx}: unknown source (key {key})"),
        };
        // A clocked fixture's goldens are a paused test's scene on the window's canvas (#247).
        if g["method"] == "on_screen_scene" { line + ", as a paused test's scene on the window's GPU canvas (clocked)" } else { line }
    }).collect()
}

/// Token checks for every theme: the committed dump copy against the fresh dump from
/// `./gradlew dumpStyling` (run_parity.sh writes it to out/jewel/), then every key of the fresh dump
/// against Ruwel's token. A different value can be an allowed difference: a `tokens` entry whose
/// `component` is the theme id and whose `field` is the dump key.
fn token_checks(out: &Path, repo: &Path, themes: &[(&str, Theme)], ledger: &mut Ledger) -> Vec<Value> {
    let mut checks = vec![];
    for (id, theme) in themes {
        let file = format!("styling_{id}.json");
        let read = |p: PathBuf| std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()));
        let (fresh, committed) = match (read(out.join("jewel").join(&file)), read(repo.join("parity/jewel_styling").join(&file))) {
            (Ok(f), Ok(c)) => (f, c),
            (Err(e), _) | (_, Err(e)) => {
                checks.push(json!({"theme": id, "check": "dump", "ok": false, "issues": [format!("{e} (run ./gradlew dumpStyling in jewel-oracle/)")]}));
                continue;
            }
        };
        let same = serde_json::from_str::<Value>(&fresh).ok() == serde_json::from_str::<Value>(&committed).ok();
        let stale = format!("parity/jewel_styling/{file} differs from a fresh dump; update it: cd jewel-oracle && ./gradlew dumpStyling -PoutDir=../parity/jewel_styling");
        checks.push(json!({"theme": id, "check": "committed copy", "ok": same, "issues": if same { vec![] } else { vec![stale] }}));
        let dump = match Dump::parse(&fresh) {
            Ok(d) => d,
            Err(e) => { checks.push(json!({"theme": id, "check": "tokens", "ok": false, "issues": [format!("out/jewel/{file}: {e}")]})); continue; }
        };
        let mut issues: Vec<String> = dump.unsupported.iter().map(|u| format!("the dump could not write {u}")).collect();
        let mut allowed_by = vec![];
        for d in compare::differences(theme, &dump) {
            match (&d.jewel, &d.ruwel) {
                (Some(jewel), Some(rune)) => {
                    let v = ledger.judge(&Target::tokens(id, &d.key), &Measure::Exact { jewel: jewel.clone(), rune: rune.clone() });
                    if !v.ok { issues.push(d.to_string()); }
                    allowed_by.extend(v.allowed_by);
                }
                // A missing token, or a token Jewel does not have, cannot be allowed.
                _ => issues.push(d.to_string()),
            }
        }
        checks.push(json!({"theme": id, "check": "tokens", "checked": dump.values.len(), "ok": issues.is_empty(),
            "issues": issues, "allowed": allowed_by}));
    }
    checks
}

#[cfg(test)]
mod unstable_tests {
    use super::*;

    #[test]
    fn a_record_names_the_fixtures_whose_capture_was_unstable() {
        let record = json!({"goldens": {"buttons": {"source": "cache"}, "icons": {"source": "capture", "unstable": true}}});
        assert_eq!(vec!["icons".to_string()], unstable_goldens(&record));
        assert!(unstable_goldens(&json!({"goldens": {"buttons": {"source": "capture"}}})).is_empty());
        assert!(unstable_goldens(&Value::Null).is_empty());
    }
}

#[cfg(test)]
mod token_tests {
    use super::*;

    fn repo() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../..") }

    /// Runs the token checks with the committed dump as the fresh one, after `edit` changes the dark dump.
    fn run(themes: &[(&str, Theme)], entries: &[allowed::Entry], edit: impl Fn(&mut Value)) -> (Vec<Value>, Vec<Value>) {
        let out = std::env::temp_dir().join(format!("ruwel-tokens-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(out.join("jewel")).unwrap();
        for (id, _) in Theme::VARIANTS {
            let file = format!("styling_{id}.json");
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(repo().join("parity/jewel_styling").join(&file)).unwrap()).unwrap();
            if id == "dark" { edit(&mut v); }
            std::fs::write(out.join("jewel").join(&file), v.to_string()).unwrap();
        }
        let mut ledger = Ledger::new(entries);
        let checks = token_checks(&out, &repo(), themes, &mut ledger);
        std::fs::remove_dir_all(&out).unwrap();
        (checks, ledger.report())
    }
    fn themes() -> Vec<(&'static str, Theme)> { Theme::VARIANTS.iter().map(|(id, f)| (*id, f())).collect() }
    fn failed(checks: &[Value]) -> Vec<String> {
        checks.iter().filter(|c| c["ok"] == false).map(|c| format!("{} {}: {}", c["theme"], c["check"], c["issues"])).collect()
    }

    /// The token comparison on the committed dump, with the repository's allowed differences: what
    /// `cargo test` checks without Gradle.
    #[test]
    fn every_theme_matches_jewels_dump() {
        let allowances = allowed::load_dir(&repo().join(allowed::DIR)).unwrap();
        let (checks, report) = run(&themes(), &allowances.entries, |_| {});
        assert_eq!(checks.len(), 6);
        assert!(failed(&checks).is_empty(), "{:#?}", failed(&checks));
        for e in report.iter().filter(|e| e["check"] == "tokens") { assert_eq!(e["ok"], true, "{e}"); }
    }

    #[test]
    fn a_changed_ruwel_token_fails() {
        let mut t = themes();
        t[1].1.radio_button.colors.content_disabled = t[1].1.palette.gray(7);
        let (checks, _) = run(&t, &[], |_| {});
        assert_eq!(failed(&checks), vec![r##""dark" "tokens": ["radioButton.colors.contentDisabled: Jewel \"#868A91FF\", Ruwel \"#6F737AFF\""]"##]);
    }

    #[test]
    fn a_changed_jewel_value_fails_twice() {
        let (checks, _) = run(&themes(), &[], |v| v["values"]["textField.metrics.minSize.width"] = json!(150.0));
        let f = failed(&checks);
        assert_eq!(f.len(), 2, "{f:?}");
        assert!(f[0].starts_with(r#""dark" "committed copy""#), "{f:?}");
        assert!(f[1].contains("textField.metrics.minSize.width: Jewel 150.0, Ruwel 144.0"), "{f:?}");
    }

    #[test]
    fn a_recorded_token_difference_applies_only_while_needed() {
        let file = |rune: &str| format!(r##"{{"version": 1, "entries": [{{"id": "dark-outlined-bg", "check": "tokens",
            "target": {{"component": "dark", "field": "button.outlined.colors.background"}}, "allow": {{"rune": "{rune}"}},
            "reason": "A test.", "owner": "#19"}}], "shims": []}}"##);
        let mut t = themes();
        t[1].1.button.outlined.colors.background = Some(t[1].1.palette.gray(2));
        let entries = allowed::parse(&file("#2B2D30FF")).unwrap().entries;
        let (checks, report) = run(&t, &entries, |_| {});
        assert!(failed(&checks).is_empty(), "{:?}", failed(&checks));
        assert_eq!((report[0]["ok"].clone(), report[0]["status"].clone()), (json!(true), json!("applied")));
        // Ruwel changed again: the entry no longer covers it.
        let entries = allowed::parse(&file("#393B40FF")).unwrap().entries;
        let (checks, report) = run(&t, &entries, |_| {});
        assert_eq!(failed(&checks).len(), 1);
        assert_eq!(report[0]["ok"], false);
        // Ruwel matches Jewel again: the entry is stale.
        let entries = allowed::parse(&file("#2B2D30FF")).unwrap().entries;
        let (checks, report) = run(&themes(), &entries, |_| {});
        assert!(failed(&checks).is_empty());
        assert_eq!(report[0]["ok"], false, "{}", report[0]);
    }
}

#[cfg(test)]
mod glyph_tests {
    use super::*;

    /// A checkbox row at (10, 10), 100 x 24 pt at scale 1, whose glyph cell is the first 24 pt and
    /// whose label is the box (40, 14, 60, 16). `edit` changes the Rune render.
    fn verdict(role: &str, edit: impl Fn(&mut Img)) -> Value { verdict_with(role, None, edit) }
    /// As `verdict`, with the role of Rune's node for the same key.
    fn verdict_with(role: &str, rune_role: Option<&str>, edit: impl Fn(&mut Img)) -> Value {
        let white = Img { w: 120, h: 44, px: vec![[255, 255, 255, 255]; 120 * 44] };
        let mut rune = Img { w: 120, h: 44, px: white.px.clone() };
        edit(&mut rune);
        let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
        let mut ledger = Ledger::new(&allowances.entries);
        let mut heat = vec![0u8; 120 * 44 * 3];
        let n = Node { key: "cb".into(), role: role.into(), name: "cb".into(), disabled: false, b: [10.0, 10.0, 100.0, 24.0], keyed_inside: vec![], ..Default::default() };
        let labels = [("cb".to_string(), [40.0, 14.0, 60.0, 16.0])];
        judge_control(&n, RuneFacts { role: rune_role, image: None }, &labels, &Glyphs { checkbox: Some(24.0), radio: Some(24.0) }, &white, &rune, 1.0, "normal", &mut ledger, &mut heat)
    }
    /// Changes `count` pixels of the box starting at (x, y), 10 pixels a row, by `by`.
    fn mark(img: &mut Img, x: usize, y: usize, count: usize, by: u8) {
        for k in 0..count { let (xx, yy) = (x + k % 10, y + k / 10); img.px[yy * img.w + xx] = [255 - by, 255 - by, 255 - by, 255]; }
    }

    /// A native popup's item past the frame's bottom edge (#389), whose label starts inside the
    /// frame: the text diagnostics took its fill pixel from outside the frame and panicked with an
    /// index out of bounds. It is judged without diagnostics now.
    #[test]
    fn a_node_past_the_frames_edge_is_judged_without_text_diagnostics() {
        let white = Img { w: 120, h: 44, px: vec![[255, 255, 255, 255]; 120 * 44] };
        let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
        let mut ledger = Ledger::new(&allowances.entries);
        let mut heat = vec![0u8; 120 * 44 * 3];
        let n = Node { key: "item".into(), role: "button".into(), name: "Item".into(), disabled: false, b: [10.0, 30.0, 100.0, 40.0], ..Default::default() };
        let labels = [("item".to_string(), [16.0, 36.0, 60.0, 16.0])];
        let v = judge_control(&n, RuneFacts { role: None, image: None }, &labels, &Glyphs { checkbox: None, radio: None }, &white, &white, 1.0, "normal", &mut ledger, &mut heat);
        assert_eq!(v["text_diag"], json!(null), "{v}");
        assert_eq!(v["ok"], json!(true), "{v}");
        assert_eq!(fill_sample([10.0, 30.0, 100.0, 40.0], 1.0, 120, 44), None);
        assert_eq!(fill_sample([10.0, 10.0, 100.0, 24.0], 1.0, 120, 44), Some(22 * 120 + 16));
        assert_eq!(fill_sample([-20.0, 10.0, 100.0, 24.0], 1.0, 120, 44), None);
    }

    #[test]
    fn checkbox_and_radio_glyphs_are_judged_as_images() {
        // 60 glyph pixels differ by 8, as anti-aliasing along a curve: a mean of 0.83 over the 576
        // glyph pixels, but 2.6% of the row's pixels over the chrome tolerance.
        for role in ["checkbox", "radiobutton"] {
            let v = verdict(role, |im| mark(im, 12, 12, 60, 8));
            assert_eq!(v["rule"], json!("glyph_chrome_and_text"), "{role}");
            assert!(v["glyph_mean_delta"].as_f64().unwrap() < IMAGE_MEAN_BUDGET, "{v}");
            assert_eq!(v["ok"], json!(true), "{v}");
        }
        // The same pixels judged as chrome, as for a button, fail.
        assert_eq!(verdict("button", |im| mark(im, 12, 12, 60, 8))["ok"], json!(false));
    }

    #[test]
    fn a_wrong_glyph_with_the_right_label_fails() {
        // 100 glyph pixels differ by 100, as a glyph from another file: a mean of about 17.
        let v = verdict("checkbox", |im| mark(im, 12, 12, 100, 100));
        assert!(v["glyph_mean_delta"].as_f64().unwrap() > IMAGE_MEAN_BUDGET, "{v}");
        assert!(v["text_mean_delta"].as_f64().unwrap() < TEXT_MEAN_BUDGET, "{v}");
        assert_eq!(v["ok"], json!(false));
    }

    #[test]
    fn a_wrong_label_with_the_right_glyph_fails() {
        // Every label pixel differs by 40: a text mean of 40, over the budget of 12.
        let v = verdict("radiobutton", |im| for y in 14..30 { for x in 39..101 { im.px[y * 120 + x] = [215, 215, 215, 255]; } });
        assert_eq!(v["glyph_mean_delta"].as_f64().unwrap(), 0.0, "{v}");
        assert!(v["text_mean_delta"].as_f64().unwrap() > TEXT_MEAN_BUDGET, "{v}");
        assert_eq!(v["ok"], json!(false));
    }

    /// Jewel's `RadioButton` without a label has no semantics, so its fixture node is a tagged box
    /// with no role. Its glyph is still judged as an image when Rune's node is a radio button; with
    /// the same anti-aliasing as above, the chrome rule alone would fail it.
    #[test]
    fn a_glyph_without_a_jewel_role_takes_runes_role() {
        let edit = |im: &mut Img| mark(im, 12, 12, 60, 8);
        let v = verdict_with("", Some("radiobutton"), edit);
        assert_eq!((v["rule"].clone(), v["ok"].clone()), (json!("glyph_chrome_and_text"), json!(true)), "{v}");
        let v = verdict_with("", None, edit);
        assert_eq!((v["rule"].clone(), v["ok"].clone()), (json!("chrome_and_text"), json!(false)), "without Rune's role: {v}");
        assert_eq!(glyph_role("", Some("checkbox")), "checkbox");
        assert_eq!(glyph_role("", Some("button")), "", "only checkboxes and radio buttons fall back");
        assert_eq!(glyph_role("button", Some("radiobutton")), "button", "a Jewel role always wins");
    }

    /// A 24 pt icon button at (10, 10) with no label; `image` is Rune's image child. `edit`
    /// changes the Rune render.
    fn icon_button_verdict(image: Option<[f64; 4]>, edit: impl Fn(&mut Img)) -> Value {
        let white = Img { w: 120, h: 44, px: vec![[255, 255, 255, 255]; 120 * 44] };
        let mut rune = Img { w: 120, h: 44, px: white.px.clone() };
        edit(&mut rune);
        let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
        let mut ledger = Ledger::new(&allowances.entries);
        let mut heat = vec![0u8; 120 * 44 * 3];
        let n = Node { key: "ib".into(), role: "button".into(), name: "Settings".into(), disabled: false, b: [10.0, 10.0, 24.0, 24.0], keyed_inside: vec![], ..Default::default() };
        judge_control(&n, RuneFacts { role: Some("button"), image }, &[], &Glyphs { checkbox: Some(24.0), radio: Some(24.0) },
            &white, &rune, 1.0, "normal", &mut ledger, &mut heat)
    }

    /// An icon button's icon is judged as an image when Rune's node has an image child: 30 pixels
    /// differ by 8, as anti-aliasing along the icon's edges, a mean of 0.45 over the icon and its
    /// 3.5 pt margin (23 x 23 pt). Without the image child the same pixels count as chrome, and the
    /// check fails.
    #[test]
    fn an_image_child_is_judged_as_a_glyph() {
        let edit = |im: &mut Img| mark(im, 16, 16, 30, 8);
        let v = icon_button_verdict(Some([14.0, 14.0, 16.0, 16.0]), edit);
        assert_eq!((v["rule"].clone(), v["ok"].clone()), (json!("glyph_chrome_and_text"), json!(true)), "{v}");
        assert_eq!(v["glyph_px"], json!(23 * 23), "the icon and its margin, inside the button: {v}");
        assert!(v["glyph_mean_delta"].as_f64().unwrap() < IMAGE_MEAN_BUDGET, "{v}");
        let v = icon_button_verdict(None, edit);
        assert_eq!((v["rule"].clone(), v["ok"].clone()), (json!("chrome_and_text"), json!(false)), "without the image child: {v}");
    }

    /// An image child that covers half the button or more, or reaches past it, is ignored: the
    /// whole icon button stays under the chrome rule, so the same anti-aliasing fails it.
    #[test]
    fn an_implausible_image_child_is_ignored() {
        let edit = |im: &mut Img| mark(im, 16, 16, 30, 8);
        for (image, why) in [([10.0, 10.0, 24.0, 24.0], "the whole button"), ([10.0, 10.0, 17.0, 17.0], "half of it"),
                             ([20.0, 20.0, 16.0, 16.0], "past its edge")] {
            let v = icon_button_verdict(Some(image), edit);
            assert_eq!((v["rule"].clone(), v["ok"].clone()), (json!("chrome_and_text"), json!(false)), "{why}: {v}");
        }
        assert!(plausible_image([14.0, 14.0, 16.0, 16.0], [10.0, 10.0, 24.0, 24.0]), "an icon button's 16 pt icon: 44%");
    }

    /// A node with the radio button role (a selectable icon button) and an image child is judged on
    /// its icon and margin, not on the radio cell, whose rounded fill would count as glyph. A radio
    /// button without an image child still takes the cell.
    #[test]
    fn an_image_child_comes_before_the_role_glyph() {
        let judge = |image: Option<[f64; 4]>| {
            let white = Img { w: 120, h: 44, px: vec![[255, 255, 255, 255]; 120 * 44] };
            let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
            let mut ledger = Ledger::new(&allowances.entries);
            let mut heat = vec![0u8; 120 * 44 * 3];
            let n = Node { key: "sib".into(), role: "radiobutton".into(), name: "List".into(), disabled: false, b: [10.0, 10.0, 24.0, 24.0], keyed_inside: vec![], ..Default::default() };
            judge_control(&n, RuneFacts { role: Some("radiobutton"), image }, &[], &Glyphs { checkbox: Some(24.0), radio: Some(24.0) },
                &white, &white, 1.0, "normal", &mut ledger, &mut heat)
        };
        assert_eq!(judge(Some([14.0, 14.0, 16.0, 16.0]))["glyph_px"], json!(23 * 23), "the icon and its margin");
        assert_eq!(judge(None)["glyph_px"], json!(24 * 24), "the radio cell");
    }

    /// A text button has a label child and no image child, so it keeps the chrome and text rules.
    #[test]
    fn a_button_with_a_label_takes_no_glyph_rule() {
        let v = verdict_with("button", Some("button"), |_| {});
        assert_eq!(v["rule"], json!("chrome_and_text"), "{v}");
        assert!(v.get("glyph_mean_delta").is_none(), "{v}");
    }

    #[test]
    fn the_glyph_size_comes_from_jewels_metrics() {
        let g = Glyphs::from_dump(&json!({"values": {"checkbox.metrics.checkboxSize.width": 24.0, "radioButton.metrics.radioButtonSize.width": 20.0}}));
        assert_eq!(g.rect("checkbox", [10.0, 10.0, 100.0, 30.0]), Some([10.0, 13.0, 24.0, 24.0]));
        assert_eq!(g.rect("radiobutton", [0.0, 0.0, 50.0, 24.0]), Some([0.0, 2.0, 20.0, 20.0]));
        assert_eq!(g.rect("button", [0.0, 0.0, 50.0, 24.0]), None);
    }
}

#[cfg(test)]
mod text_ink_tests {
    use super::*;

    const BG: [u8; 4] = [43, 45, 48, 255]; // Int UI dark panel
    const GRAY_8: [u8; 3] = [134, 138, 145];
    const GRAY_7: [u8; 3] = [111, 115, 122];

    fn mix(ink: [u8; 3], share: f64) -> [u8; 4] {
        let m = |c: usize| (BG[c] as f64 + (ink[c] as f64 - BG[c] as f64) * share).round() as u8;
        [m(0), m(1), m(2), 255]
    }
    /// A 120 x 44 image on the dark background with "text" in the label box (20, 14, 80, 16) at
    /// scale 1: 8 stems, each 2 pixels of solid `ink` with one anti-aliased column on each side at
    /// `aa` coverage, 12 rows high.
    fn text(ink: [u8; 3], aa: f64) -> Img { glyphs(ink, aa, 8) }
    /// `n` glyphs of 4 columns, from x 24 on, 9 apart: an edge column at `aa`, two at full ink, an
    /// edge column at 1 - `aa`.
    fn glyphs(ink: [u8; 3], aa: f64, n: usize) -> Img {
        let mut im = Img { w: 120, h: 44, px: vec![BG; 120 * 44] };
        for k in 0..n {
            let x = 24 + k * 9;
            for y in 16..28 {
                im.px[y * 120 + x] = mix(ink, aa);
                im.px[y * 120 + x + 1] = mix(ink, 1.0);
                im.px[y * 120 + x + 2] = mix(ink, 1.0);
                im.px[y * 120 + x + 3] = mix(ink, 1.0 - aa);
            }
        }
        im
    }
    fn verdict(jewel: &Img, rune: &Img) -> Value {
        let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
        let mut ledger = Ledger::new(&allowances.entries);
        let mut heat = vec![0u8; 120 * 44 * 3];
        let n = Node { key: "b".into(), role: "button".into(), name: "b".into(), disabled: true, b: [10.0, 10.0, 100.0, 24.0], keyed_inside: vec![], ..Default::default() };
        let labels = [("b".to_string(), [20.0, 14.0, 80.0, 16.0])];
        judge_control(&n, RuneFacts::default(), &labels, &Glyphs::default(), jewel, rune, 1.0, "normal", &mut ledger, &mut heat)
    }

    #[test]
    fn the_right_text_colour_passes() {
        let v = verdict(&text(GRAY_8, 0.4), &text(GRAY_8, 0.4));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
        assert_eq!(v["text_ink_jewel"], json!(GRAY_8));
        assert_eq!(v["ok"], json!(true), "{v}");
    }

    #[test]
    fn gray_7_instead_of_gray_8_fails_the_ink_check_but_not_the_text_mean() {
        // As in the dark disabled radio label: the text mean stays far under its budget.
        let v = verdict(&text(GRAY_8, 0.4), &text(GRAY_7, 0.4));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(23.0), "{v}");
        assert_eq!(v["text_ink_rune"], json!(GRAY_7));
        assert!(v["text_mean_delta"].as_f64().unwrap() < TEXT_MEAN_BUDGET, "{v}");
        assert_eq!(v["ok"], json!(false), "{v}");
    }

    #[test]
    fn different_anti_aliasing_with_the_same_colour_passes() {
        let v = verdict(&text(GRAY_8, 0.4), &text(GRAY_8, 0.15));
        assert!(v["text_max_delta"].as_u64().unwrap() > 0, "{v}");
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
        assert_eq!(v["ok"], json!(true), "{v}");
    }

    #[test]
    fn the_ink_is_the_text_not_the_background() {
        let im = text(GRAY_8, 0.4);
        let idx: Vec<usize> = (14..30).flat_map(|y| (20..100).map(move |x| y * 120 + x)).collect();
        assert_eq!(ink_colour(&im, &idx), Some(GRAY_8));
        // Dark text on a light background.
        let mut light = Img { w: 4, h: 4, px: vec![[255, 255, 255, 255]; 16] };
        for i in [5, 6, 9, 10] { light.px[i] = [0, 0, 0, 255]; }
        assert_eq!(ink_colour(&light, &(0..16).collect::<Vec<_>>()), Some([0, 0, 0]));
        assert_eq!(ink_colour(&light, &[]), None);
    }

    /// Light text on a horizontal gradient from dark to light, as on the title bar. The text's
    /// solid pixels are the box's most common colour, so a single background for the whole box
    /// was the text itself and the "ink" was the gradient's dark end: both sides then measured
    /// the same colour, whatever the text colour.
    fn on_gradient(ink: [u8; 3]) -> Img {
        let mut im = text(ink, 0.4);
        for y in 0..44 {
            for x in 0..120 {
                let p = &mut im.px[y * 120 + x];
                if *p == BG { let v = (40.0 + 120.0 * x as f64 / 119.0).round() as u8; *p = [v, v - 5, v - 10, 255]; }
            }
        }
        im
    }

    #[test]
    fn the_ink_on_a_gradient_is_the_text_not_the_gradient() {
        let white = [235, 236, 240];
        let idx: Vec<usize> = (14..30).flat_map(|y| (19..101).map(move |x| y * 120 + x)).collect();
        assert_eq!(ink_colour(&on_gradient(white), &idx), Some(white));
        let v = verdict(&on_gradient(white), &on_gradient([200, 120, 120]));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(120.0), "{v}");
        assert_eq!(v["ok"], json!(false), "{v}");
        let v = verdict(&on_gradient(white), &on_gradient(white));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
    }

    /// A short text in a wide box, as in a text field at its minimum width (#239): two glyphs fill
    /// under a tenth of the label box, so a tenth of the box would reach into their anti-aliased
    /// edges, and edges 0.1 apart in coverage measured 10 apart in colour. Most of the text's pixels
    /// are its full-ink ones, the same on both sides.
    #[test]
    fn a_short_text_in_a_wide_box_is_judged_by_its_glyphs() {
        let v = verdict(&glyphs(GRAY_8, 0.4, 2), &glyphs(GRAY_8, 0.3, 2));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
        assert_eq!(v["text_ink_jewel"], json!(GRAY_8));
        assert_eq!(v["ok"], json!(true), "{v}");
        let v = verdict(&glyphs(GRAY_8, 0.4, 2), &glyphs(GRAY_7, 0.4, 2));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(23.0), "a wrong colour still fails: {v}");
    }

    /// A body with white text and a blue link, as in a Got It body (#352): `links` of the 8 glyphs
    /// are in `link`, the rest in white. With the link near half of the ink, the median of all of
    /// it was a mix of the two that flipped with one glyph.
    fn two_colours(link: [u8; 3], links: usize) -> Img { two_colours_aa(link, links, 0.4) }
    fn two_colours_aa(link: [u8; 3], links: usize, aa: f64) -> Img {
        let mut im = text(WHITE, aa);
        let blue = glyphs(link, aa, links);
        for (k, p) in blue.px.iter().enumerate() { if *p != BG { im.px[k] = *p; } }
        im
    }
    const WHITE: [u8; 3] = [223, 225, 229];
    const LINK: [u8; 3] = [136, 173, 247];

    #[test]
    fn text_in_two_colours_is_judged_by_each_colour() {
        // Four of eight glyphs blue on one side, five on the other: each colour is the same.
        let v = verdict(&two_colours(LINK, 4), &two_colours(LINK, 5));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
        assert_eq!(v["text_ink_colours_jewel"].as_array().map(|c| c.len()), Some(2), "{v}");
        assert_eq!(v["ok"], json!(true), "{v}");
        let ink = ink_pixels(&two_colours(LINK, 3), &(0..120 * 44).collect::<Vec<_>>(), &|_| false).unwrap();
        let (d, all, _) = ink_compare(Some(&ink), Some(&ink));
        assert_eq!(d, 0.0);
        let mut all = all.unwrap();
        all.sort();
        assert_eq!(all, vec![LINK, WHITE]);
    }

    #[test]
    fn a_wrong_or_missing_second_colour_still_fails() {
        // The link drawn in a darker blue.
        let v = verdict(&two_colours(LINK, 4), &two_colours([116, 153, 227], 4));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(20.0), "{v}");
        assert_eq!(v["ok"], json!(false), "{v}");
        // The link drawn in the text's colour: Jewel's blue has no match on Ruwel's side.
        let v = verdict(&two_colours(LINK, 4), &text(WHITE, 0.4));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(87.0), "{v}");
        assert_eq!(v["ok"], json!(false), "{v}");
    }

    /// A second colour near the share limit: one blue glyph of eight on one side (12.5% of the text)
    /// and two on the other (25%), as with the dropdown link's edge in the gate. Grouped one side at a
    /// time, only the second side split, and the white matched against a mix measured 198.
    #[test]
    fn a_colour_near_the_share_limit_groups_the_same_on_both_sides() {
        let v = verdict(&two_colours(LINK, 1), &two_colours(LINK, 2));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
        assert_eq!(v["ok"], json!(true), "{v}");
    }

    /// One link glyph of eight, with only the anti-aliasing different (Codex on #359): the link's
    /// share of the text's pixels moves from 12.5% to 22%, across the share limit. Grouped one side
    /// at a time, only one side had a link colour, and the same colours measured 87.
    #[test]
    fn anti_aliasing_alone_does_not_make_a_colour_on_one_side_only() {
        let v = verdict(&two_colours_aa(LINK, 1, 0.4), &two_colours_aa(LINK, 1, 0.5));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
        assert_eq!(v["ok"], json!(true), "{v}");
    }

    /// A label with only a few ink pixels in each colour (Codex on #359): no group is large enough
    /// to hold a colour, so the ink is judged as one colour instead of leaving a side with none.
    #[test]
    fn a_few_pixels_in_two_colours_are_judged_as_one() {
        let few = |a: [u8; 3], b: [u8; 3]| {
            let mut im = Img { w: 120, h: 44, px: vec![BG; 120 * 44] };
            for x in 30..33 { im.px[20 * 120 + x] = [a[0], a[1], a[2], 255]; }
            for x in 60..63 { im.px[20 * 120 + x] = [b[0], b[1], b[2], 255]; }
            im
        };
        let v = verdict(&few(WHITE, LINK), &few(WHITE, LINK));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(0.0), "{v}");
        let v = verdict(&few(WHITE, WHITE), &few(LINK, LINK));
        assert_eq!(v["text_ink_delta"].as_f64(), Some(87.0), "a wrong colour still fails: {v}");
    }

    /// Gray 7 and gray 8 are one text colour drawn wrong, not two colours: a box with both does
    /// not split, because they are 23 apart, under INK_SPLIT.
    #[test]
    fn close_colours_do_not_split() {
        let mut im = text(GRAY_8, 0.4);
        let g7 = glyphs(GRAY_7, 0.4, 4);
        for (k, p) in g7.px.iter().enumerate() { if *p != BG { im.px[k] = *p; } }
        let idx: Vec<usize> = (0..120 * 44).collect();
        let ink = ink_pixels(&im, &idx, &|_| false).unwrap();
        assert_eq!(ink_centres(&ink.px.iter().map(|p| unit3(p.2)).collect::<Vec<_>>()).len(), 1);
    }

    /// A box with no text in it has no ink, rather than the colour of its noise.
    #[test]
    fn a_box_without_text_has_no_ink() {
        let mut im = Img { w: 120, h: 44, px: vec![BG; 120 * 44] };
        let idx: Vec<usize> = (14..30).flat_map(|y| (20..100).map(move |x| y * 120 + x)).collect();
        assert_eq!(ink_colour(&im, &idx), None);
        // A faint smudge under TEXT_INK_FLOOR is still no text.
        for &i in &idx[..40] { im.px[i] = [BG[0] + 10, BG[1] + 10, BG[2] + 10, 255]; }
        assert_eq!(ink_colour(&im, &idx), None);
        let v = verdict(&im, &im);
        assert!(v["text_ink_delta"].is_null(), "{v}");
        assert_eq!(v["ok"], json!(true), "no text on either side: {v}");
    }

    /// A text on one side and none on the other fails, though a short text in a wide box moves the
    /// text mean less than TEXT_MEAN_BUDGET.
    #[test]
    fn a_text_missing_on_one_side_fails() {
        let empty = Img { w: 120, h: 44, px: vec![BG; 120 * 44] };
        let v = verdict(&glyphs(GRAY_8, 0.4, 2), &empty);
        assert!(v["text_mean_delta"].as_f64().unwrap() < TEXT_MEAN_BUDGET, "the mean alone would pass: {v}");
        assert_eq!(v["text_ink_delta"].as_f64(), Some(255.0), "{v}");
        assert_eq!(v["text_ink_missing"], json!("rune"), "{v}");
        assert_eq!(v["ok"], json!(false), "{v}");
        let v = verdict(&empty, &glyphs(GRAY_8, 0.4, 2));
        assert_eq!(v["text_ink_missing"], json!("jewel"), "{v}");
        assert_eq!(v["ok"], json!(false), "{v}");
    }
}

#[cfg(test)]
mod role_tests {
    use super::*;

    #[test]
    fn roles_compare_without_case_dashes_or_underscores() {
        assert_eq!(role(&json!("check-box")), role(&json!("checkbox")));
        assert_eq!(role(&json!("radio-button")), role(&json!("RadioButton")));
        assert_eq!(role(&json!("radio_button")), role(&json!("radiobutton")));
        assert_ne!(role(&json!("checkbox")), role(&json!("radiobutton")));
        assert_eq!(role(&Value::Null), "");
    }

    /// A Compose container has no role and Rune's has `group`: that pair matches, nothing else does.
    #[test]
    fn a_jewel_node_without_a_role_matches_only_a_rune_group() {
        assert_eq!(jewel_role_for("", "group"), "group");
        assert_eq!(jewel_role_for("", "button"), "");
        assert_eq!(jewel_role_for("button", "group"), "button");
        assert_eq!(jewel_role_for("image", "image"), "image");
    }

    /// Compose's dropdown list is Rune's combo box (#205), and only that pair: neither role matches
    /// another.
    #[test]
    fn a_dropdown_list_is_a_combo_box() {
        assert_eq!(jewel_role_for(&role(&json!("DropdownList")), &role(&json!("combo-box"))), "combobox");
        assert_eq!(jewel_role_for("dropdownlist", "button"), "dropdownlist");
        assert_eq!(jewel_role_for("button", "combobox"), "button");
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    /// A glyph rect grown into the label beside it stops where the label starts, on either side; a
    /// label above or below it, or clear of it, leaves it as it is.
    #[test]
    fn a_glyph_rect_stops_at_the_label_beside_it() {
        let icon = [40.0, 10.0, 20.0, 20.0];
        assert_eq!(outside_labels(icon, &[[10.0, 12.0, 33.5, 16.0]]), [43.5, 10.0, 16.5, 20.0], "a label on the left");
        assert_eq!(outside_labels(icon, &[[55.0, 12.0, 30.0, 16.0]]), [40.0, 10.0, 15.0, 20.0], "a label on the right");
        assert_eq!(outside_labels(icon, &[[10.0, 40.0, 40.0, 16.0]]), icon, "a label below");
        assert_eq!(outside_labels(icon, &[[0.0, 12.0, 30.0, 16.0]]), icon, "a label clear of it");
    }

    fn label(x: f64) -> Value { json!({"role": "label", "bounds": [x, 0.0, 10.0, 10.0]}) }

    /// A control whose labels sit in its unkeyed buttons, as a segmented control's do, is judged as
    /// text over all of them; a label inside a keyed descendant belongs to that descendant.
    #[test]
    fn a_controls_labels_include_its_unkeyed_descendants_but_not_its_keyed_ones() {
        let control = json!({"key": "seg", "bounds": [0.0, 0.0, 60.0, 10.0], "children": [
            {"role": "radio-button", "children": [label(0.0)]},
            {"role": "radio-button", "children": [{"role": "group", "children": [label(20.0)]}]},
            {"key": "inner", "role": "button", "bounds": [40.0, 0.0, 10.0, 10.0], "children": [label(40.0)]},
        ]});
        assert_eq!(label_rects(&control), vec![[0.0, 0.0, 10.0, 10.0], [20.0, 0.0, 10.0, 10.0]]);
        let (mut nodes, mut labels, mut images) = (vec![], vec![], vec![]);
        rune_nodes(&control, &mut nodes, &mut labels, &mut images);
        assert_eq!(labels.iter().filter(|(k, _)| k == "seg").count(), 2);
        assert_eq!(labels.iter().filter(|(k, _)| k == "inner").map(|(_, b)| b[0]).collect::<Vec<_>>(), vec![40.0]);
    }

    /// A text field of Ruwel's is its input in Rune's tree, and its key is on the box around it, among the elements (#980). Its
    /// name and its disabled state are the input's, and its box is what Jewel's node has.
    #[test]
    fn a_text_field_is_compared_by_its_box_and_its_input() {
        let jewel = json!({"key": null, "bounds": [0.0, 0.0, 100.0, 60.0], "children": [
            {"key": "off", "role": null, "text": null, "disabled": true, "bounds": [10.0, 10.0, 80.0, 28.0]}]});
        let rune = json!({
            "accessibility": {"role": "window", "bounds": [0.0, 0.0, 100.0, 60.0], "children": [
                {"role": "text-input", "name": "Name", "value": "Ada", "states": ["disabled", "read-only"], "bounds": [19.0, 16.5, 62.0, 15.5]}]},
            "elements": [{"path": "off", "key": "off", "role": "none", "rect": [10.0, 10.0, 80.0, 28.0]},
                         {"path": "off/#0", "role": "textbox", "rect": [19.0, 16.5, 62.0, 15.5]}]});
        let g = Geometry::from_trees(&jewel, &rune, &[]);
        let field = g.rn.iter().find(|n| n.key == "off").expect("the field is found by its key");
        assert_eq!((field.name.as_str(), field.disabled, field.b), ("Name", true, [10.0, 10.0, 80.0, 28.0]));
        let mut ledger = Ledger::new(&[]);
        let report = tree_checks("f", &g.jn, &g.rn, &mut ledger);
        assert_eq!(report[0]["issues"], json!(["name: Rune \"Name\", Jewel \"\""]), "only the name differs: {report:?}");
    }

    /// A text area's input is in what scrolls it, which is inside the area's box, so it does not cut the box. What scrolls the area
    /// with the rest of a page does.
    #[test]
    fn a_text_area_is_compared_by_its_box_and_not_by_what_scrolls_its_text() {
        let jewel = json!({"key": null, "bounds": [0.0, 0.0, 200.0, 100.0], "children": [{"key": "notes", "role": null, "bounds": [10.0, 10.0, 100.0, 60.0]}]});
        let rune = |page: f64| json!({
            "accessibility": {"role": "window", "bounds": [0.0, 0.0, 200.0, 100.0], "children": [
                {"role": "scroll-view", "states": ["clips"], "bounds": [0.0, 0.0, 200.0, page], "children": [
                    {"role": "scroll-view", "states": ["clips"], "bounds": [16.0, 15.0, 88.0, 50.0], "children": [
                        {"role": "multiline-text-input", "value": "1", "bounds": [16.0, 14.0, 88.0, 140.0]}]}]}]},
            "elements": [{"path": "notes", "key": "notes", "role": "none", "rect": [10.0, 10.0, 100.0, 60.0]},
                         {"path": "notes/text", "key": "text", "role": "presentation", "rect": [16.0, 15.0, 88.0, 138.0]},
                         {"path": "notes/text/#0", "role": "textbox", "rect": [16.0, 14.0, 88.0, 140.0]}]});
        let place = |page: f64| Geometry::from_trees(&jewel, &rune(page), &[]).rn.into_iter().find(|n| n.key == "notes").expect("the area is found by its key").b;
        assert_eq!(place(100.0), [10.0, 10.0, 100.0, 60.0]);
        assert_eq!(place(40.0), [10.0, 10.0, 100.0, 30.0], "the page cuts it");
    }

    /// Any other key that Rune's tree leaves out is still missing: a panel's around one field, a panel's around two, and one that is
    /// a control in Jewel.
    #[test]
    fn a_key_that_is_no_text_field_is_still_missing() {
        let input = |y: f64| json!({"role": "text-input", "bounds": [10.0, y, 80.0, 16.0]});
        let element = |path: &str, key: Option<&str>, role: &str, y: f64| json!({"path": path, "key": key, "role": role, "rect": [10.0, y, 80.0, 16.0]});
        let jewel = |keys: &[(&str, Value)]| json!({"key": null, "bounds": [0.0, 0.0, 100.0, 90.0], "children":
            keys.iter().map(|(key, role)| json!({"key": key, "role": role, "bounds": [10.0, 10.0, 80.0, 16.0]})).collect::<Vec<_>>()});
        let missing = |jewel: Value, inputs: Vec<Value>, elements: Vec<Value>| {
            let rune = json!({"accessibility": {"role": "window", "bounds": [0.0, 0.0, 100.0, 90.0], "children": inputs}, "elements": elements});
            let g = Geometry::from_trees(&jewel, &rune, &[]);
            let report = tree_checks("f", &g.jn, &g.rn, &mut Ledger::new(&[]));
            report.iter().filter(|r| r["issues"] == json!(["missing in Rune"])).map(|r| r["key"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(missing(jewel(&[("panel", Value::Null), ("field", Value::Null)]), vec![input(10.0)],
            vec![element("panel", Some("panel"), "none", 10.0), element("panel/field", Some("field"), "none", 10.0), element("panel/field/#0", None, "textbox", 10.0)]), ["panel"]);
        assert_eq!(missing(jewel(&[("panel", Value::Null)]), vec![input(10.0), input(40.0)],
            vec![element("panel", Some("panel"), "none", 10.0), element("panel/#0", None, "textbox", 10.0), element("panel/#1", None, "textbox", 40.0)]), ["panel"]);
        assert_eq!(missing(jewel(&[("open", json!("button"))]), vec![input(10.0)],
            vec![element("open", Some("open"), "none", 10.0), element("open/#0", None, "textbox", 10.0)]), ["open"]);
    }

    /// A tab whose label is hidden from the accessibility tree (#255) is judged as text over the
    /// label it draws, which the dump's elements hold; a keyed descendant's text stays its own.
    #[test]
    fn a_text_hidden_from_the_accessibility_tree_is_still_judged_as_text() {
        let jewel = json!({"key": "tab", "role": "tab", "text": "Tab 2", "bounds": [0.0, 0.0, 100.0, 40.0]});
        let rune = json!({
            "accessibility": {"key": "tab", "role": "tab", "name": "Tab 2", "bounds": [0.0, 0.0, 100.0, 40.0], "children": [
                {"key": "close", "role": "button", "bounds": [80.0, 12.0, 16.0, 16.0], "children": []}]},
            "elements": [
                {"key": "tab", "path": "#0/tab", "role": "tab", "rect": [0.0, 0.0, 100.0, 40.0]},
                {"path": "#0/tab/#0", "role": "group", "rect": [8.0, 12.0, 60.0, 16.0]},
                {"path": "#0/tab/#0/#1", "role": "text", "text": "Tab 2", "rect": [28.0, 12.5, 34.5, 15.5]},
                {"key": "close", "path": "#0/tab/close", "role": "button", "rect": [80.0, 12.0, 16.0, 16.0]},
                {"path": "#0/tab/close/#0", "role": "text", "text": "x", "rect": [82.0, 12.0, 10.0, 16.0]},
            ]});
        let g = Geometry::from_trees(&jewel, &rune, &[]);
        assert_eq!(g.labels, vec![("tab".to_string(), [28.0, 12.5, 34.5, 15.5]), ("close".to_string(), [82.0, 12.0, 10.0, 16.0])]);
    }

    /// A text area's text sits under its scrollable container's content, a keyed column with no
    /// role of its own: that key is passed over, as the accessibility tree passes over it, so the
    /// text is the area's. A keyed control under that column keeps its text.
    #[test]
    fn a_text_under_a_presentational_key_is_judged_as_its_controls() {
        let jewel = json!({"key": "area", "role": "text-field", "text": "First", "bounds": [0.0, 0.0, 100.0, 60.0]});
        let rune = json!({
            "accessibility": {"key": "area", "role": "group", "bounds": [0.0, 0.0, 100.0, 60.0], "children": [
                {"role": "scroll-view", "bounds": [1.0, 1.0, 98.0, 58.0], "children": [
                    {"role": "multiline-text-input", "value": "First", "bounds": [6.0, 4.0, 80.0, 16.0]}]},
                {"key": "clear", "role": "button", "bounds": [80.0, 40.0, 16.0, 16.0], "children": []}]},
            "elements": [
                {"key": "area", "path": "#0/area", "role": "group", "rect": [0.0, 0.0, 100.0, 60.0]},
                {"path": "#0/area/#0", "role": "scroll-view", "rect": [1.0, 1.0, 98.0, 58.0]},
                {"key": "area_content", "path": "#0/area/#0/area_content", "role": "presentation", "rect": [1.0, 1.0, 98.0, 80.0]},
                {"path": "#0/area/#0/area_content/#0", "role": "textbox", "text": "First", "rect": [6.0, 4.0, 80.0, 16.0]},
                {"key": "clear", "path": "#0/area/#0/area_content/clear", "role": "button", "rect": [80.0, 40.0, 16.0, 16.0]},
                {"path": "#0/area/#0/area_content/clear/#0", "role": "text", "text": "x", "rect": [82.0, 40.0, 10.0, 16.0]},
            ]});
        let g = Geometry::from_trees(&jewel, &rune, &[]);
        assert_eq!(g.labels, vec![("area".to_string(), [6.0, 4.0, 80.0, 16.0]), ("clear".to_string(), [82.0, 40.0, 10.0, 16.0])]);
    }

    /// Rune leaves a button's icon out of its accessibility tree (32eb7811): the icon's box comes
    /// from the dump's elements, as a direct, unkeyed image child, so the icon is still judged as
    /// a glyph. A keyed image under it is a control of its own and isn't taken.
    #[test]
    fn an_icon_left_out_of_the_accessibility_tree_is_still_judged_as_a_glyph() {
        let jewel = json!({"key": "ib", "role": "button", "bounds": [12.0, 12.0, 24.0, 24.0]});
        let rune = json!({
            "accessibility": {"key": "ib", "role": "button", "name": "Settings", "bounds": [12.0, 12.0, 24.0, 24.0]},
            "elements": [
                {"key": "ib", "path": "#0/ib", "role": "button", "rect": [12.0, 12.0, 24.0, 24.0]},
                {"path": "#0/ib/#0", "role": "image", "rect": [16.0, 16.0, 16.0, 16.0]},
                {"key": "badge", "path": "#0/ib/badge", "role": "image", "rect": [30.0, 12.0, 6.0, 6.0]},
            ]});
        let g = Geometry::from_trees(&jewel, &rune, &[]);
        assert_eq!(g.images, vec![("ib".to_string(), [16.0, 16.0, 16.0, 16.0])]);
    }

    /// A control with a label of its own keeps only that one, as before.
    #[test]
    fn a_control_with_a_label_child_is_judged_over_that_label() {
        let button = json!({"key": "ok", "children": [label(0.0), {"role": "group", "children": [label(20.0)]}]});
        assert_eq!(label_rects(&button), vec![[0.0, 0.0, 10.0, 10.0]]);
    }
}

#[cfg(test)]
mod fixture_list_tests {
    use super::*;

    /// A fresh `out/` with the given Jewel fixtures (fixture.json) and Rune fixtures (normal.tree.json).
    fn out(jewel: &[&str], rune: &[&str]) -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ruwel-fixture-list-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        for j in jewel {
            std::fs::create_dir_all(root.join("jewel").join(j)).unwrap();
            std::fs::write(root.join("jewel").join(j).join("fixture.json"), json!({"name": j, "width": 200, "height": 96, "scenes": ["normal"]}).to_string()).unwrap();
        }
        for r in rune {
            std::fs::create_dir_all(root.join("rune").join(r)).unwrap();
            std::fs::write(root.join("rune").join(r).join("normal.tree.json"), "{}").unwrap();
        }
        root
    }
    fn names(l: &[(String, Value)]) -> Vec<&str> { l.iter().map(|(n, _)| n.as_str()).collect() }

    #[test]
    fn every_fixture_on_both_sides_is_compared() {
        let (list, issues) = fixture_list(&out(&["icons", "buttons"], &["buttons", "icons"]));
        assert_eq!(names(&list), ["buttons", "icons"]);
        assert_eq!(list[1].1["width"], json!(200));
        assert!(issues.is_empty());
    }

    #[test]
    fn a_fixture_only_one_side_produced_fails() {
        let (list, issues) = fixture_list(&out(&["buttons", "icons"], &["buttons", "lists"]));
        assert_eq!(names(&list), ["buttons"]);
        let failed: Vec<&str> = issues.iter().map(|i| i["fixture"].as_str().unwrap()).collect();
        assert_eq!(failed, ["lists", "icons"]);
        assert!(issues.iter().all(|i| i["ok"] == json!(false)));
    }

    #[test]
    fn a_jewel_node_without_text_is_named_by_its_content_description() {
        let tree = json!({"key": null, "children": [
            {"key": "light_settings16", "role": null, "text": null, "description": "light_settings16", "disabled": false, "bounds": [0, 0, 16, 16], "children": []},
            {"key": "ok", "role": "button", "text": "OK", "description": "ignored", "disabled": false, "bounds": [0, 0, 72, 28], "children": []}]});
        let mut nodes = vec![];
        jewel_nodes(&tree, &mut nodes);
        assert_eq!(nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["light_settings16", "OK"]);
    }

    /// A 40x40 white image, and a copy with `count` pixels inside the box (10..20, 10..20) changed by `by`.
    fn pair(count: usize, by: u8) -> (Img, Img) {
        let white = Img { w: 40, h: 40, px: vec![[255, 255, 255, 255]; 1600] };
        let mut changed = Img { w: 40, h: 40, px: white.px.clone() };
        for k in 0..count { let (x, y) = (10 + k % 10, 10 + k / 10); changed.px[y * 40 + x] = [255 - by, 255 - by, 255 - by, 255]; }
        (white, changed)
    }
    fn node(role: &str) -> Node { Node { key: "c".into(), role: role.into(), name: "c".into(), disabled: false, b: [10.0, 10.0, 10.0, 10.0], keyed_inside: vec![], ..Default::default() } }
    fn verdict(role: &str, (a, b): (Img, Img)) -> Value {
        let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
        let mut ledger = Ledger::new(&allowances.entries);
        let mut heat = vec![0u8; 40 * 40 * 3];
        judge_control(&node(role), RuneFacts::default(), &[], &Glyphs::default(), &a, &b, 1.0, "normal", &mut ledger, &mut heat)
    }

    /// A container keyed `c` around a keyed child whose box holds every changed pixel: the child's
    /// own check judges them, so the container's chrome does not (#176). Without the child's box,
    /// the same pixels fail the container's chrome.
    #[test]
    fn a_keyed_child_is_left_out_of_its_parents_chrome() {
        let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
        let mut ledger = Ledger::new(&allowances.entries);
        let mut heat = vec![0u8; 40 * 40 * 3];
        // The whole 10x10 child box differs: 7% of the container's chrome.
        let (a, b) = pair(100, 30);
        let with_child = |inside: Vec<[f64; 4]>, ledger: &mut Ledger, heat: &mut [u8]| {
            let n = Node { key: "c".into(), role: String::new(), name: String::new(), disabled: false, b: [5.0, 5.0, 30.0, 30.0], keyed_inside: inside, ..Default::default() };
            judge_control(&n, RuneFacts::default(), &[], &Glyphs::default(), &a, &b, 1.0, "normal", ledger, heat)
        };
        assert_eq!(with_child(vec![], &mut ledger, &mut heat)["ok"], json!(false));
        let v = with_child(vec![[10.0, 10.0, 10.0, 10.0]], &mut ledger, &mut heat);
        assert_eq!(v["ok"], json!(true));
        assert_eq!(v["chrome_over_tol"], json!(0));
    }

    #[test]
    fn keyed_below_finds_keyed_nodes_at_any_depth() {
        let tree = json!({"key": "c", "bounds": [0, 0, 100, 100], "children": [
            {"bounds": [0, 0, 100, 50], "children": [{"key": "row", "bounds": [0, 0, 100, 24]}]},
            {"key": "other", "bounds": [0, 50, 100, 50]}]});
        assert_eq!(keyed_below(&tree), vec![[0.0, 0.0, 100.0, 24.0], [0.0, 50.0, 100.0, 50.0]]);
    }

    #[test]
    fn small_antialiasing_differences_pass_the_image_rule_but_not_the_chrome_rule() {
        // 10 of the 18x18 box pixels (box plus margin) differ by 30: a 3% chrome ratio, a 0.93 mean.
        let image = verdict("image", pair(10, 30));
        assert_eq!(image["rule"], json!("image"));
        assert!(image["image_mean_delta"].as_f64().unwrap() < IMAGE_MEAN_BUDGET);
        assert_eq!(image["ok"], json!(true));
        let button = verdict("button", pair(10, 30));
        assert_eq!(button["rule"], json!("chrome_and_text"));
        assert_eq!(button["ok"], json!(false));
    }

    #[test]
    fn a_different_drawing_fails_the_image_rule() {
        // 20 pixels differ by 100: a mean of about 6, like an icon drawn from another file.
        let image = verdict("image", pair(20, 100));
        assert!(image["image_mean_delta"].as_f64().unwrap() > IMAGE_MEAN_BUDGET);
        assert_eq!(image["ok"], json!(false));
        assert_eq!(verdict("image", pair(0, 0))["ok"], json!(true));
    }

    #[test]
    fn image_controls_use_the_image_rule() {
        assert_eq!(pixel_rule("image"), PixelRule::Image);
        assert_eq!(pixel_rule("button"), PixelRule::ChromeAndText);
        assert_eq!(pixel_rule(""), PixelRule::ChromeAndText);
    }

    #[test]
    fn the_log_says_where_each_fixtures_goldens_came_from() {
        let g = json!({"buttons": {"source": "cache", "key": "k1", "captured": "2026-11-11T01:00:00Z"},
            "links": {"source": "capture", "key": "k2", "stored": true}, "spinners": {"source": "capture", "key": "k3", "method": "on_screen_scene"}});
        assert_eq!(golden_lines(&g), [
            "GOLDENS buttons: from the cache (key k1, captured 2026-11-11T01:00:00Z)",
            "GOLDENS links: captured in this run (key k2)",
            "GOLDENS spinners: captured in this run (key k3), as a paused test's scene on the window's GPU canvas (clocked)"]);
        assert_eq!(golden_lines(&Value::Null), ["GOLDENS: no record of where the goldens came from"]);
    }

    #[test]
    fn no_oracle_output_fails() {
        let (list, issues) = fixture_list(&out(&[], &[]));
        assert!(list.is_empty());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0]["ok"], json!(false));
    }
}

/// Rune's bounds clipped to the views around them, as Jewel's tree writes them (#181).
#[cfg(test)]
mod clip_tests {
    use super::*;

    fn rune_tree() -> Value {
        json!({"role": "window", "bounds": [0, 0, 200, 200], "children": [
            {"role": "scroll-view", "states": ["clips"], "bounds": [10, 10, 100, 50], "children": [
                {"key": "whole", "role": "label", "name": "Whole", "bounds": [10, 10, 100, 24]},
                {"key": "part", "role": "label", "name": "Part", "bounds": [10, 58, 100, 24]},
                {"key": "out", "role": "label", "name": "Out", "bounds": [10, 82, 100, 24]}]},
            {"key": "free", "role": "label", "name": "Free", "bounds": [120, 150, 100, 80]}]})
    }

    #[test]
    fn rune_bounds_are_clipped_to_the_ancestors_that_clip() {
        let (mut nodes, mut labels, mut images) = (vec![], vec![], vec![]);
        rune_nodes(&rune_tree(), &mut nodes, &mut labels, &mut images);
        let b = |k: &str| nodes.iter().find(|n| n.key == k).unwrap().b;
        assert_eq!(b("whole"), [10.0, 10.0, 100.0, 24.0]);
        assert_eq!(b("part"), [10.0, 58.0, 100.0, 2.0]);
        assert_eq!(b("out"), [0.0; 4]);
        // Outside every view that clips, a node keeps its bounds, past the window too.
        assert_eq!(b("free"), [120.0, 150.0, 100.0, 80.0]);
    }

    #[test]
    fn clip_rect_keeps_what_shows() {
        assert_eq!(clip_rect([0.0, 0.0, 10.0, 10.0], [5.0, 5.0, 10.0, 10.0]), [5.0, 5.0, 5.0, 5.0]);
        assert_eq!(clip_rect([0.0, 0.0, 10.0, 10.0], [20.0, 0.0, 10.0, 10.0]), [0.0; 4]);
    }

    /// Rune's tree leaves out the bounds of a node that a viewport hides, and Jewel's has an empty rect there.
    #[test]
    fn a_node_without_bounds_has_an_empty_rect() {
        let tree = serde_json::json!({ "role": "scroll-view", "states": ["clips"], "bounds": [0.0, 0.0, 50.0, 20.0],
            "children": [{ "key": "out", "role": "button", "name": "Out", "children": [{ "role": "label", "name": "Out" }] }] });
        let (mut nodes, mut label, mut image) = (vec![], vec![], vec![]);
        rune_nodes(&tree, &mut nodes, &mut label, &mut image);
        assert_eq!((nodes.len(), nodes[0].b, label.len()), (1, [0.0; 4], 0));
    }
}

/// A keyed node that only one tree has (#179).
#[cfg(test)]
mod presence_tests {
    use super::*;

    fn n(key: &str) -> Node { Node { key: key.into(), role: String::new(), name: String::new(), disabled: false, b: [0.0, 0.0, 10.0, 10.0], keyed_inside: vec![], ..Default::default() } }
    fn checks(jn: &[Node], rn: &[Node], entries: Value) -> Vec<Value> {
        let a = allowed::parse(&json!({"version": 1, "entries": entries}).to_string()).unwrap();
        let mut ledger = Ledger::new(&a.entries);
        tree_checks("f", jn, rn, &mut ledger)
    }
    fn entry(key: &str, rune: &str) -> Value {
        json!([{"id": "p", "check": "tree", "target": {"component": key, "field": "presence"}, "allow": {"rune": rune},
            "reason": "On purpose.", "owner": "#14"}])
    }
    fn verdict<'a>(v: &'a [Value], key: &str) -> &'a Value { v.iter().find(|c| c["key"] == key).unwrap() }

    #[test]
    fn a_presence_entry_covers_a_node_only_rune_has() {
        let v = checks(&[n("a")], &[n("a"), n("handle")], entry("handle", "present"));
        assert_eq!(verdict(&v, "handle")["ok"], json!(true));
        assert_eq!(verdict(&v, "handle")["allowed"], json!(["p"]));
    }

    #[test]
    fn a_node_only_rune_has_fails_without_an_entry_or_with_another_key() {
        for entries in [json!([]), entry("other", "present")] {
            let v = checks(&[n("a")], &[n("a"), n("handle")], entries);
            assert_eq!(verdict(&v, "handle")["ok"], json!(false));
            assert_eq!(verdict(&v, "handle")["issues"], json!(["extra in Rune, absent from the Jewel oracle"]));
        }
    }

    #[test]
    fn a_presence_entry_covers_a_node_only_jewel_has() {
        let v = checks(&[n("a"), n("box")], &[n("a")], entry("box", "absent"));
        assert_eq!(verdict(&v, "box")["ok"], json!(true));
    }

    #[test]
    fn a_node_only_jewel_has_fails_without_an_entry() {
        let v = checks(&[n("a"), n("box")], &[n("a")], json!([]));
        assert_eq!(verdict(&v, "box")["ok"], json!(false));
        assert_eq!(verdict(&v, "box")["issues"], json!(["missing in Rune"]));
        // An entry that says the wrong side has it does not cover it.
        assert_eq!(verdict(&checks(&[n("a"), n("box")], &[n("a")], entry("box", "present")), "box")["ok"], json!(false));
    }

    /// A presence entry names a node by its key alone, so a key only Rune has must be unique too.
    #[test]
    fn a_key_only_rune_has_is_used_once_across_fixtures() {
        let mut seen = vec![];
        let once = key_checks("f", &[n("a")], &[n("a"), n("handle")], &mut seen);
        assert_eq!(once, Vec::<Value>::new());
        let twice = key_checks("f", &[], &[n("box"), n("box")], &mut seen);
        assert_eq!(twice.len(), 1);
        assert_eq!(twice[0]["key"], json!("box"));
        let again = key_checks("g", &[n("b")], &[n("b"), n("handle")], &mut seen);
        assert_eq!(again, vec![json!({"fixture": "g", "key": "handle", "ok": false, "issues": ["key used by another node"]})]);
        // A Jewel key another fixture used still fails as before.
        assert_eq!(key_checks("h", &[n("a")], &[n("a")], &mut seen)[0]["issues"], json!(["key used by another fixture"]));
    }

    /// Rune's keys derived where Jewel has a test tag of its own read as that tag (#494), in a dump's
    /// accessibility tree and its elements, while every other key, path and name stays as it is.
    #[test]
    fn derived_keys_read_as_jewels_tags() {
        let mut dump = json!({
            "accessibility": {"key": "root", "children": [
                {"key": "cb_popup", "children": [{"key": "cb_popup.container", "name": "x.list", "children": []}]},
                {"key": "lcb_popup.list", "children": []}, {"key": "files.search_input", "children": []}]},
            "elements": [{"key": "cb_popup.container", "path": "root/cb_popup/cb_popup.container"}, {"key": "cb_popup_1", "path": "root/x"}],
        });
        as_jewel_tags(&mut dump);
        let a = &dump["accessibility"]["children"];
        assert_eq!((a[0]["key"].as_str(), a[0]["children"][0]["key"].as_str()), (Some("cb_popup"), Some("Jewel.ComboBox.Popup")));
        assert_eq!(a[0]["children"][0]["name"], "x.list", "a name is not a key");
        assert_eq!((a[1]["key"].as_str(), a[2]["key"].as_str()), (Some("Jewel.ComboBox.List"), Some("SpeedSearchArea.Input")));
        assert_eq!(dump["elements"][0], json!({"key": "Jewel.ComboBox.Popup", "path": "root/cb_popup/cb_popup.container"}));
        assert_eq!(dump["elements"][1]["key"], "cb_popup_1");
        let mut focused = json!("files.search_input");
        as_jewel_tag(&mut focused);
        assert_eq!(focused, "SpeedSearchArea.Input");
    }

    /// Jewel's own test tags are on every component of a kind, so two fixtures may both have one,
    /// on either side.
    #[test]
    fn a_jewel_internal_key_may_be_in_several_fixtures() {
        let mut seen = vec![];
        let popup = "Jewel.ComboBox.Popup";
        assert_eq!(key_checks("combo_boxes", &[n(popup)], &[n(popup), n("Jewel.ComboBox.List")], &mut seen), Vec::<Value>::new());
        assert_eq!(key_checks("list_combo_boxes", &[n(popup)], &[n(popup), n("Jewel.ComboBox.List")], &mut seen), Vec::<Value>::new());
    }

    /// The speed search input's tag, `SpeedSearchArea.Input`, is Jewel's own as an exact key: two
    /// fixtures may both have it, while a key that only starts with it, or a key of Ruwel's, is
    /// still used once, and a true duplicate still fails.
    #[test]
    fn the_speed_search_inputs_tag_is_jewel_internal_as_an_exact_key() {
        assert!(allowed::is_jewel_internal("SpeedSearchArea.Input"));
        assert!(!allowed::is_jewel_internal("SpeedSearchArea.InputX") && !allowed::is_jewel_internal("ss_files_input"));
        let mut seen = vec![];
        let input = "SpeedSearchArea.Input";
        assert_eq!(key_checks("speed_search_lists", &[n(input), n("ss_files_input")], &[n(input), n("ss_files_input")], &mut seen), Vec::<Value>::new());
        assert_eq!(key_checks("speed_search_trees", &[n(input), n("sst_input")], &[n(input), n("sst_input")], &mut seen), Vec::<Value>::new());
        let near = key_checks("a", &[n("SpeedSearchArea.InputX")], &[n("SpeedSearchArea.InputX")], &mut seen);
        assert_eq!(near, Vec::<Value>::new(), "the first use of a key that only starts with the tag");
        let again = key_checks("b", &[n("SpeedSearchArea.InputX")], &[n("SpeedSearchArea.InputX")], &mut seen);
        assert_eq!(again[0]["issues"], json!(["key used by another fixture"]));
        assert_eq!(key_checks("c", &[n("ss_files_input")], &[n("ss_files_input")], &mut seen)[0]["issues"], json!(["key used by another fixture"]));
    }

    #[test]
    fn presence_is_present_or_absent() {
        let bad = json!({"version": 1, "entries": [{"id": "p", "check": "tree", "target": {"component": "h", "field": "presence"},
            "allow": {"rune": "yes"}, "reason": "r", "owner": "#14"}]});
        assert!(allowed::parse(&bad.to_string()).is_err());
    }
}

/// Each frame's controls are judged at the bounds of that frame's own trees (#214).
#[cfg(test)]
mod frame_geometry_tests {
    use super::*;

    /// Jewel's tree with the keyed row `row` at `y`, plus the keyed nodes `more` as (key, y).
    fn jewel(row: Option<f64>, more: &[(&str, f64)]) -> Value {
        let node = |k: &str, y: f64| json!({"key": k, "role": null, "text": null, "description": null, "disabled": false,
            "bounds": [0.0, y, 40.0, if y < 0.0 { 0.0 } else { 10.0 }], "children": []});
        let kids: Vec<Value> = row.map(|y| node("row", y)).into_iter().chain(more.iter().map(|(k, y)| node(k, *y))).collect();
        json!({"key": null, "role": null, "text": null, "description": null, "disabled": false, "bounds": [0, 0, 40, 40], "children": kids})
    }
    /// Rune's tree with the same nodes. A negative `y` gives an empty rect: out of view.
    fn rune(row: Option<f64>, more: &[(&str, f64)]) -> Value {
        let node = |k: &str, y: f64| json!({"key": k, "role": "group", "name": "",
            "bounds": if y < 0.0 { json!([0, 0, 0, 0]) } else { json!([0.0, y, 40.0, 10.0]) }, "children": []});
        let kids: Vec<Value> = row.map(|y| node("row", y)).into_iter().chain(more.iter().map(|(k, y)| node(k, *y))).collect();
        json!({"accessibility": {"key": null, "role": "group", "bounds": [0, 0, 40, 40], "children": kids}})
    }

    /// A fresh `out/` for the fixture `fx` with the given trees, as `(side, frame, tree)`.
    fn out(trees: &[(&str, &str, Value)]) -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ruwel-geometry-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        for (side, frame, tree) in trees {
            std::fs::create_dir_all(root.join(side).join("fx")).unwrap();
            std::fs::write(root.join(side).join("fx").join(format!("{frame}.tree.json")), tree.to_string()).unwrap();
        }
        root
    }

    /// A row drawn 10 pt tall at y = 20 on both sides, and, on Rune's side only, a dark block at
    /// y = 0, where the row was before a step moved it. Jewel shows nothing there.
    fn frames() -> (Img, Img) {
        let mut jewel = Img { w: 40, h: 40, px: vec![[255, 255, 255, 255]; 1600] };
        for y in 20..30 { for x in 0..40 { jewel.px[y * 40 + x] = [200, 200, 200, 255]; } }
        let mut rune = Img { w: 40, h: 40, px: jewel.px.clone() };
        for y in 0..10 { for x in 0..40 { rune.px[y * 40 + x] = [40, 40, 40, 255]; } }
        (jewel, rune)
    }

    /// The controls judged in frame `s` of the fixture in `root` (a snap when `snap`), and the
    /// geometry the report gives for it.
    fn judge(root: &Path, s: &str, snap: bool) -> (Vec<Value>, Value) {
        let (a, b) = frames();
        let allowances = allowed::parse(&json!({"version": 1, "entries": []}).to_string()).unwrap();
        let mut ledger = Ledger::new(&allowances.entries);
        let mut heat = vec![0u8; 40 * 40 * 3];
        let normal = Geometry::read(root, "fx", "normal");
        let (own, geometry) = frame_geometry(root, "fx", s, snap);
        (judge_frame(own.as_ref().unwrap_or(&normal), &normal, &Glyphs::default(), &a, &b, 1.0, s, &mut ledger, &mut heat), geometry)
    }
    fn row(controls: &[Value]) -> &Value { controls.iter().find(|c| c["key"] == "row").unwrap() }

    /// The row sits at y = 0 in `normal` and at y = 20 in the snap `moved`.
    fn moved_row() -> PathBuf {
        out(&[("jewel", "normal", jewel(Some(0.0), &[])), ("rune", "normal", rune(Some(0.0), &[])),
              ("jewel", "moved", jewel(Some(20.0), &[])), ("rune", "moved", rune(Some(20.0), &[]))])
    }

    #[test]
    fn a_row_that_moved_is_judged_where_the_snap_shows_it() {
        let root = moved_row();
        // At its `normal` place, the box covers the block that Rune draws at y = 0: a false failure.
        let (at_normal, geometry) = judge(&root, "moved", false);
        assert_eq!(geometry, json!("normal"));
        assert_eq!(row(&at_normal)["ok"], json!(false), "{}", row(&at_normal));
        let (at_snap, geometry) = judge(&root, "moved", true);
        assert_eq!(geometry, json!("snapshot"));
        assert_eq!(row(&at_snap)["ok"], json!(true), "{}", row(&at_snap));
        assert_eq!(row(&at_snap)["chrome_over_tol"], json!(0));
    }

    #[test]
    fn a_snap_without_its_trees_falls_back_to_normal_and_says_so() {
        let root = moved_row();
        std::fs::remove_file(root.join("rune/fx/moved.tree.json")).unwrap();
        let (controls, geometry) = judge(&root, "moved", true);
        assert_eq!(geometry, json!({"fallback": "normal", "missing": ["rune/fx/moved.tree.json"]}));
        assert_eq!(row(&controls)["ok"], json!(false), "judged at the normal place");
        let visual = [json!({"fixture": "fx", "scene": "moved", "geometry": geometry}),
            json!({"fixture": "fx", "scene": "normal", "geometry": "normal"})];
        assert_eq!(geometry_lines(&visual), ["GEOMETRY fx/moved: judged at normal.tree.json, because rune/fx/moved.tree.json is missing"]);
    }

    #[test]
    fn a_control_only_one_side_shows_in_a_snap_is_reported_not_judged() {
        // Rune's snap has the row out of view (an empty rect); Jewel's shows it.
        let root = out(&[("jewel", "normal", jewel(Some(0.0), &[])), ("rune", "normal", rune(Some(0.0), &[])),
            ("jewel", "moved", jewel(Some(20.0), &[])), ("rune", "moved", rune(Some(-1.0), &[]))]);
        let (controls, _) = judge(&root, "moved", true);
        assert_eq!(row(&controls)["rule"], json!("presence"));
        assert_eq!(row(&controls)["ok"], json!(false));
        assert!(row(&controls)["issues"][0].as_str().unwrap().contains("shown in Jewel's tree of this frame, not in Rune's"));
        // And the other way: Jewel's snap lacks the row that Rune's shows.
        let root = out(&[("jewel", "normal", jewel(Some(0.0), &[])), ("rune", "normal", rune(Some(0.0), &[])),
            ("jewel", "moved", jewel(None, &[])), ("rune", "moved", rune(Some(20.0), &[]))]);
        let (controls, _) = judge(&root, "moved", true);
        assert_eq!(row(&controls)["rule"], json!("presence"));
        assert!(row(&controls)["issues"][0].as_str().unwrap().contains("shown in Rune's tree of this frame, not in Jewel's"));
    }

    /// A pixel `presence` entry for the control in that scene covers a control only one side shows
    /// (#472), and only with the side it names.
    #[test]
    fn a_presence_entry_covers_a_control_only_one_side_shows_in_a_frame() {
        let root = out(&[("jewel", "normal", jewel(Some(0.0), &[])), ("rune", "normal", rune(Some(0.0), &[])),
            ("jewel", "moved", jewel(Some(20.0), &[])), ("rune", "moved", rune(Some(-1.0), &[]))]);
        let normal = Geometry::read(&root, "fx", "normal");
        let (own, _) = frame_geometry(&root, "fx", "moved", true);
        let (a, b) = frames();
        let judged = |rune: &str| {
            let allowances = allowed::parse(&json!({"version": 1, "entries": [{"id": "p", "check": "pixels",
                "target": {"component": "row", "scene": "moved", "field": "presence"}, "allow": {"rune": rune},
                "reason": "test", "owner": "#472"}]}).to_string()).unwrap();
            let mut ledger = Ledger::new(&allowances.entries);
            let mut heat = vec![0u8; 40 * 40 * 3];
            let controls = judge_frame(own.as_ref().unwrap_or(&normal), &normal, &Glyphs::default(), &a, &b, 1.0, "moved", &mut ledger, &mut heat);
            row(&controls).clone()
        };
        let covered = judged("hidden");
        assert_eq!(covered["ok"], json!(true), "{covered}");
        assert_eq!(covered["allowed"], json!(["p"]));
        assert_eq!(judged("shown")["ok"], json!(false), "an entry for the other side does not cover it");
    }

    #[test]
    fn a_control_neither_side_shows_is_not_judged() {
        // Scrolled out of view: absent from Jewel's lazy list, an empty rect in Rune's tree.
        let root = out(&[("jewel", "normal", jewel(Some(0.0), &[])), ("rune", "normal", rune(Some(0.0), &[])),
            ("jewel", "moved", jewel(None, &[])), ("rune", "moved", rune(Some(-1.0), &[]))]);
        assert_eq!(judge(&root, "moved", true).0, Vec::<Value>::new());
    }

    #[test]
    fn a_key_one_side_never_has_is_left_to_the_tree_check() {
        // `handle` is only in Rune's trees, and `glyph` only in Jewel's: the tree check reports both.
        let root = out(&[("jewel", "normal", jewel(Some(20.0), &[("glyph", 20.0)])), ("rune", "normal", rune(Some(20.0), &[("handle", 0.0)])),
            ("jewel", "moved", jewel(Some(20.0), &[("glyph", 20.0)])), ("rune", "moved", rune(Some(20.0), &[("handle", 0.0)]))]);
        let (controls, _) = judge(&root, "moved", true);
        let keys: Vec<&str> = controls.iter().map(|c| c["key"].as_str().unwrap()).collect();
        assert_eq!(keys, ["row", "glyph"], "the Jewel-only key is judged at Jewel's box; the Rune-only key is not judged");
        assert!(controls.iter().all(|c| c["rule"] != "presence"));
    }
}

/// In-window popups (#206): their nodes are compared in the snaps that show them, and the popup's
/// pixels are judged over its box grown by its shadow.
#[cfg(test)]
mod popup_tests {
    use super::*;

    fn ledger() -> Ledger<'static> { Ledger::new(&[]) }

    /// A Jewel-internal key is qualified by its fixture for the pixel checks, and an allowed
    /// difference can name the qualified key, while it still refuses the bare one (#389).
    #[test]
    fn a_jewel_internal_key_is_qualified_by_its_fixture() {
        let node = |k: &str, popup: Option<&str>| Node { key: k.into(), popup: popup.map(str::to_string), ..Default::default() };
        let g = Geometry { jn: vec![node("Jewel.SplitButton.Popup", Some("Jewel.SplitButton.Popup")), node("sb_run", None)], rn: vec![],
            labels: vec![("Jewel.SplitButton.Popup".into(), [0.0; 4])], images: vec![], tree_only: vec![] }.qualified("split_buttons");
        let keys: Vec<(&str, Option<&str>)> = g.jn.iter().map(|n| (n.key.as_str(), n.popup.as_deref())).collect();
        assert_eq!(keys, [("split_buttons:Jewel.SplitButton.Popup", Some("split_buttons:Jewel.SplitButton.Popup")), ("sb_run", None)]);
        assert_eq!(g.labels[0].0, "split_buttons:Jewel.SplitButton.Popup");
        let entry = |component: &str| json!({"version": 1, "entries": [{"id": "x", "check": "pixels", "owner": "#388", "reason": "r",
            "target": {"component": component, "scene": "real_sb_dark_open", "field": "chrome_ratio"}, "allow": {"max": 0.1}}]}).to_string();
        assert!(allowed::parse(&entry("split_buttons:Jewel.SplitButton.Popup")).is_ok());
        assert!(allowed::parse(&entry("Jewel.SplitButton.Popup")).is_err());
    }

    /// A native popup's root in Rune's tree (`rune.native_popup/<key>`, #389) is not a control: its
    /// panel, keyed with the popup's key, and the panel's nodes are, as part of the popup. Moving a
    /// geometry moves every box in it.
    #[test]
    fn a_native_popups_root_is_not_a_node_and_its_panel_is_the_popup() {
        let tree = json!({"role": "window", "bounds": [0.0, 0.0, 240.0, 120.0], "children": [
            {"key": "rune.native_popup/menu", "role": "group", "bounds": [16.0, 46.0, 88.0, 44.0], "children": [
                {"key": "menu__dialog", "role": "dialog", "bounds": [16.0, 46.0, 88.0, 44.0], "children": [
                    {"key": "menu", "role": "group", "bounds": [16.0, 46.0, 88.0, 44.0], "children": [
                        {"key": "item", "role": "button", "name": "Item", "bounds": [24.0, 54.0, 72.0, 28.0]}]}]}]}]});
        let (mut out, mut label, mut image) = (vec![], vec![], vec![]);
        rune_nodes_with(&tree, &["menu".to_string()], &mut out, &mut label, &mut image);
        let seen: Vec<(&str, Option<&str>)> = out.iter().map(|n| (n.key.as_str(), n.popup.as_deref())).collect();
        assert_eq!(seen, [("menu", Some("menu")), ("item", Some("menu"))]);
        let g = Geometry { jn: vec![], rn: out, labels: vec![("item".into(), [30.0, 60.0, 20.0, 10.0])], images: vec![], tree_only: vec![] }.moved(4.0, -2.0);
        assert_eq!((g.rn[1].b, g.labels[0].1), ([28.0, 52.0, 72.0, 28.0], [34.0, 58.0, 20.0, 10.0]));
    }

    /// A node inside a native popup of Jewel's tree is clipped to the popup's box, which its window
    /// shows nothing past, as a list row half out of a combo box's list (#389); inside an in-window
    /// popup it keeps its bounds.
    #[test]
    fn a_node_in_a_native_popup_is_clipped_to_the_popup() {
        let tree = |window: &str| json!({"role": "window", "bounds": [0.0, 0.0, 240.0, 320.0], "children": [
            {"key": "list", "role": "list", "bounds": [16.0, 46.0, 120.0, 256.0], "popup": {"anchor": "combo", "shadow": 0.0, "window": window}, "children": [
                {"key": "row_10", "role": "listitem", "bounds": [16.0, 294.0, 120.0, 24.0]},
                {"key": "row_0", "role": "listitem", "bounds": [16.0, 38.0, 120.0, 24.0]}]}]});
        let rows = |window: &str| { let mut out = vec![]; jewel_nodes(&tree(window), &mut out); out.into_iter().skip(1).map(|n| n.b).collect::<Vec<_>>() };
        assert_eq!(rows("native"), [[16.0, 294.0, 120.0, 8.0], [16.0, 46.0, 120.0, 16.0]]);
        assert_eq!(rows("in_window"), [[16.0, 294.0, 120.0, 24.0], [16.0, 38.0, 120.0, 24.0]]);
    }

    /// Jewel's tree of a snap: a button `open`, and, when `open`, the popup `menu` the oracle writes
    /// for an open popup, with the button `item` inside it.
    fn jewel(open: bool) -> Value {
        let node = |k: &str, b: [f64; 4], kids: Vec<Value>| json!({"key": k, "role": "button", "text": k, "description": null, "disabled": false, "bounds": b, "children": kids});
        let mut kids = vec![node("open", [16.0, 16.0, 72.0, 28.0], vec![])];
        if open {
            kids.push(json!({"key": "menu", "role": null, "text": null, "description": null, "disabled": false, "bounds": [16.0, 46.0, 88.0, 44.0],
                "popup": {"anchor": "open", "shadow": 12.0}, "children": [node("item", [24.0, 54.0, 72.0, 28.0], vec![])]}));
        }
        json!({"key": null, "role": null, "text": null, "description": null, "disabled": false, "bounds": [0, 0, 240, 140], "children": kids})
    }
    /// Rune's tree of the same frame: the popup is a group keyed `menu` at the window root, when
    /// `popup`; its item is in it when `item`.
    fn rune(popup: bool, item: bool) -> Value {
        let node = |k: &str, b: [f64; 4]| json!({"key": k, "role": "button", "name": k, "bounds": b});
        let mut kids = vec![node("open", [16.0, 16.0, 72.0, 28.0])];
        if popup {
            let inner: Vec<Value> = item.then(|| node("item", [24.0, 54.0, 72.0, 28.0])).into_iter().collect();
            kids.push(json!({"key": "menu", "role": "group", "bounds": [16.0, 46.0, 88.0, 44.0], "children": inner}));
        }
        json!({"accessibility": {"role": "window", "bounds": [0, 0, 240, 140], "children": kids}})
    }
    fn failed(checks: &[Value]) -> Vec<(String, String)> {
        checks.iter().filter(|c| c["ok"] == json!(false)).map(|c| (c["key"].as_str().unwrap().to_string(), c["issues"][0].as_str().unwrap_or("").to_string())).collect()
    }
    fn checks(jewel_open: bool, rune_popup: bool, rune_item: bool) -> Vec<Value> {
        let g = Geometry::from_trees(&jewel(jewel_open), &rune(rune_popup, rune_item), &["menu".to_string()]);
        popup_tree_checks("fx", "snap", &g, &mut vec![], &mut vec![], &mut ledger())
    }

    #[test]
    fn both_trees_mark_the_popups_nodes() {
        let g = Geometry::from_trees(&jewel(true), &rune(true, true), &["menu".to_string()]);
        let popup = |ns: &[Node]| -> Vec<(String, Option<String>, f64)> { ns.iter().map(|n| (n.key.clone(), n.popup.clone(), n.shadow)).collect() };
        let want = vec![("open".to_string(), None, 0.0), ("menu".into(), Some("menu".to_string()), 12.0), ("item".into(), Some("menu".to_string()), 0.0)];
        assert_eq!(popup(&g.jn), want);
        // Rune's tree has no shadow: the pixel check takes Jewel's.
        assert_eq!(popup(&g.rn), want.iter().map(|(k, p, _)| (k.clone(), p.clone(), 0.0)).collect::<Vec<_>>());
    }

    #[test]
    fn a_popup_in_both_trees_passes_the_tree_check_in_its_snap() {
        let c = checks(true, true, true);
        assert_eq!(failed(&c), vec![]);
        assert_eq!(c.iter().map(|c| c["key"].as_str().unwrap()).collect::<Vec<_>>(), ["menu", "item"]);
        assert!(c.iter().all(|c| c["frame"] == "snap"), "each entry names the snap");
    }

    #[test]
    fn a_popup_node_missing_on_one_side_fails_the_tree_check() {
        assert_eq!(failed(&checks(true, true, false)), [("item".to_string(), "missing in Rune".to_string())]);
        assert_eq!(failed(&checks(true, false, false)), [("menu".to_string(), "missing in Rune".to_string()), ("item".to_string(), "missing in Rune".to_string())]);
        assert_eq!(failed(&checks(false, true, true)).iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["menu", "item"]);
        assert!(failed(&checks(false, true, true))[0].1.contains("extra in Rune"));
    }

    #[test]
    fn a_popup_key_used_by_another_fixture_fails_once() {
        let g = Geometry::from_trees(&jewel(true), &rune(true, true), &["menu".to_string()]);
        let (mut checked, mut seen) = (vec![], vec!["item".to_string()]);
        let first = popup_tree_checks("fx", "a", &g, &mut checked, &mut seen, &mut ledger());
        assert_eq!(failed(&first), [("item".to_string(), "key used by another fixture".to_string())]);
        // The next snap with the same popup checks the nodes again, but not the keys.
        assert_eq!(failed(&popup_tree_checks("fx", "b", &g, &mut checked, &mut seen, &mut ledger())), vec![]);
    }

    /// A popup node that only one side's snap shows fails the pixel check as `presence`, although
    /// `normal` has no popup on either side.
    #[test]
    fn a_popup_shown_on_one_side_fails_the_pixel_check_as_presence() {
        let normal = Geometry::from_trees(&jewel(false), &rune(false, false), &["menu".to_string()]);
        let (a, b) = (Img { w: 240, h: 140, px: vec![[255; 4]; 240 * 140] }, Img { w: 240, h: 140, px: vec![[255; 4]; 240 * 140] });
        let judge = |g: &Geometry| {
            let mut heat = vec![0u8; 240 * 140 * 3];
            judge_frame(g, &normal, &Glyphs::default(), &a, &b, 1.0, "snap", &mut ledger(), &mut heat)
        };
        let only_jewel = judge(&Geometry::from_trees(&jewel(true), &rune(false, false), &["menu".to_string()]));
        let presence: Vec<&str> = only_jewel.iter().filter(|c| c["rule"] == "presence").map(|c| c["key"].as_str().unwrap()).collect();
        assert_eq!(presence, ["menu", "item"]);
        let only_rune = judge(&Geometry::from_trees(&jewel(false), &rune(true, true), &["menu".to_string()]));
        let presence: Vec<&str> = only_rune.iter().filter(|c| c["rule"] == "presence").map(|c| c["key"].as_str().unwrap()).collect();
        assert_eq!(presence, ["menu", "item"]);
    }

    /// A control of the window under the popup's shadow, here the button that opened it, is judged
    /// on its own: a difference inside its box (and margin) does not fail the popup's chrome.
    #[test]
    fn a_neighbour_under_the_shadow_is_left_out_of_the_popups_chrome() {
        let g = Geometry::from_trees(&jewel(true), &rune(true, true), &["menu".to_string()]);
        let normal = Geometry::from_trees(&jewel(false), &rune(false, false), &["menu".to_string()]);
        let jewel_img = Img { w: 240, h: 140, px: vec![[255; 4]; 240 * 140] };
        let mut rune_img = Img { w: 240, h: 140, px: jewel_img.px.clone() };
        // The opener's lower edge, [16, 16, 72, 28], differs: inside the popup's grown box (y from 34).
        for y in 38..44 { for x in 16..88 { rune_img.px[y * 240 + x] = [120, 120, 120, 255]; } }
        let mut heat = vec![0u8; 240 * 140 * 3];
        let c = judge_frame(&g, &normal, &Glyphs::default(), &jewel_img, &rune_img, 1.0, "snap", &mut ledger(), &mut heat);
        let verdict = |k: &str| c.iter().find(|c| c["key"] == k).unwrap().clone();
        assert_eq!(verdict("open")["ok"], json!(false), "the opener's own check still sees it");
        assert_eq!(verdict("menu")["chrome_over_tol"], json!(0), "{}", verdict("menu"));
        assert_eq!(verdict("menu")["ok"], json!(true));
        // Without leaving the neighbour out, the same pixels fail the popup.
        let menu = g.jn.iter().find(|n| n.key == "menu").unwrap();
        let mut heat = vec![0u8; 240 * 140 * 3];
        let raw = judge_control(menu, RuneFacts::default(), &[], &Glyphs::default(), &jewel_img, &rune_img, 1.0, "snap", &mut ledger(), &mut heat);
        assert_eq!(raw["ok"], json!(false), "{raw}");
    }

    /// A popup over a control's layer hides that part of the control (#263): a submenu over its
    /// menu's `history` item, and the menu over the window's `behind` button. Those pixels are the
    /// popup's, judged by the popup's own check, so they don't fail the control under it. A popup
    /// never hides one over it: the submenu keeps all its pixels.
    #[test]
    fn a_popup_over_a_control_leaves_its_pixels_out() {
        let jnode = |k: &str, b: [f64; 4]| json!({"key": k, "role": "button", "text": k, "description": null, "disabled": false, "bounds": b, "children": []});
        let jpopup = |k: &str, b: [f64; 4], kids: Vec<Value>| json!({"key": k, "role": null, "text": null, "description": null, "disabled": false,
            "bounds": b, "popup": {"anchor": "x", "shadow": 0.0}, "children": kids});
        let sub = jpopup("sub", [80.0, 70.0, 60.0, 30.0], vec![jnode("sub_item", [84.0, 74.0, 52.0, 22.0])]);
        let menu = jpopup("menu", [16.0, 30.0, 88.0, 80.0], vec![jnode("item", [24.0, 38.0, 72.0, 24.0]), jnode("history", [24.0, 70.0, 72.0, 24.0]), sub]);
        let jewel = json!({"key": null, "role": null, "text": null, "description": null, "disabled": false, "bounds": [0, 0, 240, 140],
            "children": [jnode("behind", [8.0, 100.0, 40.0, 24.0]), menu]});
        let rnode = |k: &str, b: [f64; 4]| json!({"key": k, "role": "button", "name": k, "bounds": b});
        let rune = json!({"accessibility": {"role": "window", "bounds": [0, 0, 240, 140], "children": [
            rnode("behind", [8.0, 100.0, 40.0, 24.0]),
            {"key": "menu", "role": "group", "bounds": [16.0, 30.0, 88.0, 80.0], "children": [rnode("item", [24.0, 38.0, 72.0, 24.0]), rnode("history", [24.0, 70.0, 72.0, 24.0])]},
            {"key": "sub", "role": "group", "bounds": [80.0, 70.0, 60.0, 30.0], "children": [rnode("sub_item", [84.0, 74.0, 52.0, 22.0])]}]}});
        let popups = ["menu".to_string(), "sub".to_string(), "x".to_string()];
        let g = Geometry::from_trees(&jewel, &rune, &popups);
        let covered = |k: &str| with_covered_left_out(g.jn.iter().find(|n| n.key == k).unwrap(), &g).covered;
        assert_eq!(covered("history"), vec![[80.0, 70.0, 60.0, 30.0]], "the submenu, from Jewel's tree");
        assert_eq!(covered("behind"), vec![[16.0, 30.0, 88.0, 80.0]], "the menu over the window");
        assert!(covered("sub").is_empty() && covered("sub_item").is_empty(), "nothing lies over the submenu");
        assert!(covered("item").is_empty(), "the submenu doesn't reach the first item");
        // The two sides draw the submenu's corner over `history` and the menu's edge over `behind` differently.
        let jewel_img = Img { w: 240, h: 140, px: vec![[255; 4]; 240 * 140] };
        let mut rune_img = Img { w: 240, h: 140, px: jewel_img.px.clone() };
        for y in 70..94 { for x in 80..96 { rune_img.px[y * 240 + x] = [120, 120, 120, 255]; } }
        for y in 100..110 { for x in 16..48 { rune_img.px[y * 240 + x] = [120, 120, 120, 255]; } }
        let normal = Geometry::from_trees(&jewel, &rune, &popups);
        let mut heat = vec![0u8; 240 * 140 * 3];
        let c = judge_frame(&g, &normal, &Glyphs::default(), &jewel_img, &rune_img, 1.0, "snap", &mut ledger(), &mut heat);
        let verdict = |k: &str| c.iter().find(|c| c["key"] == k).unwrap().clone();
        assert_eq!(verdict("history")["ok"], json!(true), "{}", verdict("history"));
        assert_eq!(verdict("behind")["ok"], json!(true), "{}", verdict("behind"));
        assert_eq!(verdict("sub")["ok"], json!(false), "the submenu's own check sees its corner: {}", verdict("sub"));
        // Without leaving the submenu out, the same pixels fail the item under it.
        let history = g.jn.iter().find(|n| n.key == "history").unwrap();
        let raw = judge_control(history, RuneFacts::default(), &[], &Glyphs::default(), &jewel_img, &rune_img, 1.0, "snap", &mut ledger(), &mut heat);
        assert_eq!(raw["ok"], json!(false), "{raw}");
    }

    /// A popup with a shadow over a window control keeps its body's pixels there (#263): the control
    /// leaves out what the popup covers, so the popup must judge it. Only the part of the control
    /// under the shadow, outside the body, is left to the control.
    #[test]
    fn a_popup_judges_its_body_over_a_control_under_it() {
        let jnode = |k: &str, b: [f64; 4]| json!({"key": k, "role": "button", "text": k, "description": null, "disabled": false, "bounds": b, "children": []});
        let jewel = json!({"key": null, "role": null, "text": null, "description": null, "disabled": false, "bounds": [0, 0, 240, 140], "children": [
            jnode("behind", [8.0, 90.0, 60.0, 24.0]),
            {"key": "menu", "role": null, "text": null, "description": null, "disabled": false, "bounds": [16.0, 30.0, 88.0, 80.0],
             "popup": {"anchor": "x", "shadow": 12.0}, "children": []}]});
        let rnode = |k: &str, b: [f64; 4]| json!({"key": k, "role": "button", "name": k, "bounds": b});
        let rune = json!({"accessibility": {"role": "window", "bounds": [0, 0, 240, 140], "children": [
            rnode("behind", [8.0, 90.0, 60.0, 24.0]), {"key": "menu", "role": "group", "bounds": [16.0, 30.0, 88.0, 80.0], "children": []}]}});
        let popups = ["menu".to_string()];
        let g = Geometry::from_trees(&jewel, &rune, &popups);
        let jewel_img = Img { w: 240, h: 140, px: vec![[255; 4]; 240 * 140] };
        let judge = |rune_img: &Img| {
            let mut heat = vec![0u8; 240 * 140 * 3];
            judge_frame(&g, &g, &Glyphs::default(), &jewel_img, rune_img, 1.0, "snap", &mut ledger(), &mut heat)
        };
        let verdict = |c: &[Value], k: &str| c.iter().find(|c| c["key"] == k).unwrap().clone();
        // The menu's body over `behind` differs: the menu fails, and `behind`, which it covers, passes.
        let mut body = Img { w: 240, h: 140, px: jewel_img.px.clone() };
        for y in 90..110 { for x in 16..68 { body.px[y * 240 + x] = [120, 120, 120, 255]; } }
        let c = judge(&body);
        assert_eq!(verdict(&c, "menu")["ok"], json!(false), "{}", verdict(&c, "menu"));
        assert_eq!(verdict(&c, "behind")["ok"], json!(true), "{}", verdict(&c, "behind"));
        // The part of `behind` below the body, under the shadow, differs: `behind` fails, the menu passes.
        let mut below = Img { w: 240, h: 140, px: jewel_img.px.clone() };
        for y in 110..114 { for x in 8..68 { below.px[y * 240 + x] = [120, 120, 120, 255]; } }
        let c = judge(&below);
        assert_eq!(verdict(&c, "menu")["chrome_over_tol"], json!(0), "{}", verdict(&c, "menu"));
        assert_eq!(verdict(&c, "behind")["ok"], json!(false), "{}", verdict(&c, "behind"));
    }

    /// Jewel's order decides which popup lies on top (#263). With Ruwel's tree in the other order,
    /// the menu still leaves nothing of the submenu out, so a Ruwel that draws the menu over the
    /// submenu fails the submenu's check where they overlap.
    #[test]
    fn jewels_order_decides_which_popup_is_on_top() {
        let jpopup = |k: &str, b: [f64; 4]| json!({"key": k, "role": null, "text": null, "description": null, "disabled": false,
            "bounds": b, "popup": {"anchor": "x", "shadow": 0.0}, "children": []});
        let jewel = json!({"key": null, "role": null, "text": null, "description": null, "disabled": false, "bounds": [0, 0, 240, 140],
            "children": [jpopup("menu", [16.0, 30.0, 88.0, 80.0]), jpopup("sub", [80.0, 70.0, 60.0, 30.0])]});
        let rgroup = |k: &str, b: [f64; 4]| json!({"key": k, "role": "group", "bounds": b, "children": []});
        let rune = json!({"accessibility": {"role": "window", "bounds": [0, 0, 240, 140], "children": [
            rgroup("sub", [80.0, 70.0, 60.0, 30.0]), rgroup("menu", [16.0, 30.0, 88.0, 80.0])]}});
        let g = Geometry::from_trees(&jewel, &rune, &["menu".to_string(), "sub".to_string()]);
        let covered = |k: &str| with_covered_left_out(g.jn.iter().find(|n| n.key == k).unwrap(), &g).covered;
        assert_eq!(covered("menu"), vec![[80.0, 70.0, 60.0, 30.0]]);
        assert!(covered("sub").is_empty(), "{:?}", covered("sub"));
        // Ruwel draws the menu's fill over the submenu: the submenu's check sees it.
        let jewel_img = Img { w: 240, h: 140, px: vec![[255; 4]; 240 * 140] };
        let mut rune_img = Img { w: 240, h: 140, px: jewel_img.px.clone() };
        for y in 70..100 { for x in 80..104 { rune_img.px[y * 240 + x] = [120, 120, 120, 255]; } }
        let mut heat = vec![0u8; 240 * 140 * 3];
        let c = judge_frame(&g, &g, &Glyphs::default(), &jewel_img, &rune_img, 1.0, "snap", &mut ledger(), &mut heat);
        let sub = c.iter().find(|c| c["key"] == "sub").unwrap();
        assert_eq!(sub["ok"], json!(false), "{sub}");
    }

    /// A node the fixture leaves to the tree (`tree_only`, a link in a text that Jewel's tree gives
    /// no text) isn't judged in pixels, however much its box differs: its glyphs are its parent's.
    #[test]
    fn a_tree_only_node_is_not_judged_in_pixels() {
        let node = |k: &str, b: [f64; 4]| json!({"key": k, "role": null, "text": null, "description": null, "disabled": false, "bounds": b, "children": []});
        let jewel = json!({"key": null, "role": null, "text": null, "description": null, "disabled": false, "bounds": [0, 0, 60, 40],
            "children": [node("link", [10.0, 10.0, 30.0, 12.0])]});
        let rune = json!({"accessibility": {"role": "window", "bounds": [0, 0, 60, 40], "children": [
            {"key": "link", "role": "link", "bounds": [10.0, 10.0, 30.0, 12.0], "children": []}]}});
        let jewel_img = Img { w: 60, h: 40, px: vec![[255; 4]; 60 * 40] };
        let mut rune_img = Img { w: 60, h: 40, px: jewel_img.px.clone() };
        for y in 10..22 { for x in 10..40 { rune_img.px[y * 60 + x] = [0, 0, 0, 255]; } }
        let mut heat = vec![0u8; 60 * 40 * 3];
        let mut g = Geometry::from_trees(&jewel, &rune, &[]);
        let judged = judge_frame(&g, &g, &Glyphs::default(), &jewel_img, &rune_img, 1.0, "snap", &mut ledger(), &mut heat);
        assert_eq!(judged[0]["ok"], json!(false), "judged, it fails: {}", judged[0]);
        g.tree_only = vec!["link".to_string()];
        let left = judge_frame(&g, &g, &Glyphs::default(), &jewel_img, &rune_img, 1.0, "snap", &mut ledger(), &mut heat);
        assert_eq!((left[0]["rule"].clone(), left[0]["ok"].clone()), (json!("tree_only"), json!(true)));
    }

    /// A popup over the lower half of a label hides the row under the visible text (#263): the ink's
    /// background comes from the row above, not from the popup, so a change of the visible glyphs'
    /// colour still fails. Codex's case: a white label at y 40..59, a gray popup from y 50, and the
    /// glyph rows 47..49 black in Jewel and gray 32 in Ruwel.
    #[test]
    fn a_popup_under_visible_text_is_not_its_background() {
        let (w, h) = (60usize, 80usize);
        let mut jewel = Img { w, h, px: vec![[255; 4]; w * h] };
        for y in 50..h { for x in 0..w { jewel.px[y * w + x] = [64, 64, 64, 255]; } }
        let mut rune = Img { w, h, px: jewel.px.clone() };
        for y in 47..50 { for x in 10..30 { jewel.px[y * w + x] = [0, 0, 0, 255]; rune.px[y * w + x] = [32, 32, 32, 255]; } }
        let text: Vec<usize> = (40..50).flat_map(|y| (5..50).map(move |x| y * w + x)).collect();
        let hidden = |i: usize| i / w >= 50;
        let (ja, rb) = (ink_colour_visible(&jewel, &text, &hidden).unwrap(), ink_colour_visible(&rune, &text, &hidden).unwrap());
        assert!(ink_delta(ja, rb) > TEXT_INK_TOL, "{ja:?} {rb:?}");
    }

    /// The shadow reaches `shadow` above and at the sides, and one and a half times it below.
    #[test]
    fn the_shadow_grows_the_box_more_below() {
        assert_eq!(shadow_reach([16.0, 46.0, 88.0, 44.0], 12.0), [4.0, 34.0, 112.0, 74.0]);
        assert_eq!(shadow_reach([16.0, 46.0, 88.0, 44.0], 0.0), [16.0, 46.0, 88.0, 44.0]);
    }

    /// A difference in the shadow below a popup, past the usual margin, fails the popup's pixel check
    /// only when the popup has a shadow.
    #[test]
    fn the_pixel_check_covers_the_shadow() {
        let jewel = Img { w: 40, h: 40, px: vec![[255; 4]; 1600] };
        let mut rune = Img { w: 40, h: 40, px: jewel.px.clone() };
        // A box at y 10..20, shadow 4: the shadow reaches y = 26 below. Row 25 is past the 3.5 pt margin.
        for x in 8..32 { rune.px[25 * 40 + x] = [180, 180, 180, 255]; }
        let verdict = |shadow: f64| {
            let n = Node { key: "menu".into(), b: [10.0, 10.0, 20.0, 10.0], shadow, popup: Some("menu".into()), ..Default::default() };
            let mut heat = vec![0u8; 1600 * 3];
            judge_control(&n, RuneFacts::default(), &[], &Glyphs::default(), &jewel, &rune, 1.0, "snap", &mut ledger(), &mut heat)
        };
        assert_eq!(verdict(0.0)["chrome_over_tol"], json!(0), "{}", verdict(0.0));
        assert_eq!(verdict(4.0)["ok"], json!(false), "{}", verdict(4.0));
        assert!(verdict(4.0)["chrome_over_tol"].as_u64().unwrap() >= 20);
    }
}

#[cfg(test)]
mod lint_tests {
    use super::*;
    use ruwel::layout_lint::{Violation, frames_to_json, parse_allowances};

    fn tmp_out(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ruwel-lint-{tag}-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("rune/demo")).unwrap();
        p
    }

    #[test]
    fn clean_frames_pass_and_unallowed_violation_reports_key_and_path() {
        let out = tmp_out("report");
        let v = Violation {
            rule: "text-overflow".into(),
            element_key: Some("body_copy".into()),
            key: "body_copy \"Too wide\"".into(),
            path: "#0/card/body_copy".into(),
            text: Some("Too wide".into()),
            overflow_pt: 24.5,
            detail: "24.5pt past parent \"card\"".into(),
        };
        let lint_json = frames_to_json(&[("normal".into(), vec![]), ("snap_open".into(), vec![v])]);
        std::fs::write(out.join("rune/demo/lint.json"), lint_json.to_string()).unwrap();

        let mut ledger = LintLedger::new(&[], LintScope::Fixture);
        let checks = fixture_lint_checks(&out, "demo", &["normal".into(), "snap_open".into()], &mut ledger);
        std::fs::remove_dir_all(&out).unwrap();

        assert_eq!(checks.len(), 2);
        assert_eq!(checks[0]["ok"], json!(true));
        assert_eq!(checks[1]["ok"], json!(false));
        assert_eq!(checks[1]["rule"], json!("text-overflow"));
        assert_eq!(checks[1]["element_key"], json!("body_copy"));
        assert_eq!(checks[1]["key"], json!("body_copy \"Too wide\""));
        assert_eq!(checks[1]["path"], json!("#0/card/body_copy"));
    }

    #[test]
    fn allowed_violation_passes_and_unused_allowance_fails_ledger() {
        let out = tmp_out("allow");
        let v = Violation {
            rule: "clip".into(),
            element_key: None,
            key: "col6/…/#0 \"Column 6\"".into(),
            path: "#0/h_always/col6/#0".into(),
            text: Some("Column 6".into()),
            overflow_pt: 51.0,
            detail: "51.0pt cut horizontally".into(),
        };
        std::fs::write(out.join("rune/demo/lint.json"), frames_to_json(&[("normal".into(), vec![v])]).to_string()).unwrap();

        let allowances = parse_allowances(r##"{
            "version": 1,
            "entries": [
                {
                    "id": "demo-peek",
                    "scope": "fixture",
                    "rule": "clip",
                    "target": { "fixture": "demo", "scene": "normal", "path": "*/col6/#0" },
                    "allow": { "max_overflow_pt": 52.0 },
                    "reason": "Horizontal scroll fixture peeks Column 6 at rest.",
                    "owner": "#10"
                },
                {
                    "id": "demo-stale",
                    "scope": "fixture",
                    "rule": "escape",
                    "target": { "fixture": "demo", "scene": "normal", "key": "gone" },
                    "allow": { "max_overflow_pt": 2.0 },
                    "reason": "No longer occurs.",
                    "owner": "#10"
                }
            ]
        }"##).unwrap();
        let mut ledger = LintLedger::new(&allowances, LintScope::Fixture);
        let checks = fixture_lint_checks(&out, "demo", &["normal".into()], &mut ledger);
        std::fs::remove_dir_all(&out).unwrap();

        assert_eq!(checks[0]["ok"], json!(true));
        assert_eq!(checks[0]["allowed"], json!(["demo-peek"]));
        let rep = ledger.report();
        assert_eq!(rep[0]["ok"], json!(true));
        assert_eq!(rep[1]["ok"], json!(false));
    }

    #[test]
    fn missing_file_or_snap_frame_fails() {
        let out = tmp_out("missing");
        let mut ledger = LintLedger::new(&[], LintScope::Fixture);
        let missing_file = fixture_lint_checks(&out, "demo", &["normal".into()], &mut ledger);
        assert_eq!(missing_file[0]["ok"], json!(false));

        std::fs::write(out.join("rune/demo/lint.json"), frames_to_json(&[("normal".into(), vec![])]).to_string()).unwrap();
        let missing_snap = fixture_lint_checks(&out, "demo", &["normal".into(), "snap_after".into()], &mut ledger);
        std::fs::remove_dir_all(&out).unwrap();
        assert_eq!(missing_snap[0]["ok"], json!(true));
        assert_eq!(missing_snap[1]["ok"], json!(false));
    }

    /// A scenario is played on screen unless it says no, and a value that is not a boolean stops the run.
    #[test]
    fn a_scenario_says_whether_it_plays_on_screen() {
        assert!(plays_on_screen(&json!({"steps": []})));
        assert!(plays_on_screen(&json!({"screen": true})));
        assert!(!plays_on_screen(&json!({"screen": false})));
        assert!(std::panic::catch_unwind(|| plays_on_screen(&json!({"screen": "no"}))).is_err());
    }
}
