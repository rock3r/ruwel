//! Layout linter for Rune trees, painter instances, and accessibility dumps (#278, #314).
//!
//! [`lint`] checks a settled frame's [`ElementInfo`] list against eleven tree rules:
//! 1. `text-overflow`: a text whose laid-out glyphs ([`laid_out_text_size`]) run past its own
//!    content box horizontally (unless `truncate` is set) or vertically, whose box extends past a
//!    non-scrolling ancestor on either axis, or whose unshrunk width pushes a row mate past an
//!    ancestor's width, when `clip` or `offscreen` has not already reported the same excess.
//! 2. `clip`: a text, control, icon, or image that a non-scrolling ancestor clip cuts, whether at
//!    rest or scrolled, including elements cut completely to zero visible size.
//! 3. `escape`: a drawn non-text element whose visible part leaves a non-scrolling, non-raised
//!    ancestor horizontally. Vertical spill is not flagged, so vertical scroll content stays quiet.
//! 4. `offscreen`: a text, control, icon, image, separator, progress bar, or popup frame extending
//!    past the window on an axis where no scroll viewport clips it.
//! 5. `text-overlap`: two texts in the same paint layer whose visible boxes overlap, unless one is
//!    stuck sticky, one is set in the other's lines (`El::inline`), or an opaque fill painted
//!    between them covers the earlier text.
//! 6. `duplicate-key`: two mounted elements in the same frame sharing one `El::key`.
//! 7. `control-overlap`: two interactive controls in the same paint layer whose visible boxes
//!    overlap on both axes when neither is an ancestor of the other.
//! 8. `focus-occluded`: a focused element that is `inert`, invisible, clipped to zero visible area
//!    at rest, covered by a later opaque surface in its paint layer, or left behind an open modal
//!    dialog.
//! 9. `caret-clipped`: a focused text input whose caret extends past its box, visible clip, or
//!    window.
//! 10. `unnecessary-ellipsis`: a single-line truncated text (`text_cut == true`) whose parent flex
//!     container still has unused horizontal space where the label failed to grow.
//! 11. `text-hygiene`: a non-editable text containing `U+FFFD`, unformatted `{}` / `{:?}`
//!     placeholders, control characters, or trailing whitespace. A text with elements set in its
//!     lines (`El::inline`) may end in a space before its last one, as a link before its arrow.
//!
//! [`lint_runtime`] runs [`lint`] plus eight checks over `Runtime::instances` and
//! `Runtime::accessibility_value()`:
//! 12. `border-overpaint`: a clipped child fill, glyph, or image in `rt.instances` intrudes into a
//!     clipped ancestor's border strip while painted after that border (#243, #312).
//! 13. `a11y-unnamed-control`: an enabled interactive control (a button, check box, radio button,
//!     combo box, tab, link, slider or switch) in `rt.accessibility_value()` has an
//!     empty accessible name.
//! 14. `a11y-input-role`: a single-line-height (`<= 32 pt`) text input is exposed as
//!     `multiline-text-input`.
//! 15. `tiny-hit-target`: an enabled interactive control has a target box smaller than `12x12 pt`.
//! 16. `icon-raster-mismatch`: a visible image `Instance` stretches its source texels by more than
//!     `1.25x` into its drawn pixel box.
//! 17. `icon-pixel-grid`: a crisp `1:1` icon sits more than `0.2 px` off an integer device-pixel
//!     origin.
//! 18. `invisible-text-contrast`: enabled, non-placeholder text whose linear-light luminance
//!     contrast against the composited fill behind it is below `1.9:1`.
//! 19. `stale-image`: an `async_image` inside `memo_pure` shows an old revision of its slot (#634).
//!
//! Known cases where a fixture or showcase page trips a rule because of an upstream Jewel bug live
//! in `parity/allowed_lint.json`, judged through [`LintLedger`] with the same rules as
//! `parity/allowed/` (the allowed differences): every entry needs a one-line reason and an open owner issue
//! tracking a fix, and stale, exceeded or loose entries fail.

use rune::render::{
    Instance, SpatialNode, KIND_BACKDROP_BLUR, KIND_EFFECT, KIND_GLYPH, KIND_GRADIENT, KIND_IMAGE, KIND_LAYER,
    KIND_LAYER_END, KIND_RADIAL, KIND_RECT,
};
use rune::{A11yAuditOptions, A11yIssue, ElementInfo, PopupHost, PopupId, PopupScene, Runtime, TextStyle};
use rune_host::runtime::RuntimeCore;
use serde_json::{Map, Value, json};
use crate::ruwel::AccessibilityValue;
use std::collections::HashMap;

/// Tolerance in points for box comparisons (sub-pixel rounding, 1 pt borders).
pub const TOL: f32 = 1.5;

/// Every rule name that [`lint`], [`lint_runtime`] and `ruwel::a11y_audit` can report.
pub const RULES: &[&str] = &[
    "text-overflow",
    "clip",
    "escape",
    "offscreen",
    "text-overlap",
    "duplicate-key",
    "control-overlap",
    "focus-occluded",
    "caret-clipped",
    "unnecessary-ellipsis",
    "text-hygiene",
    "border-overpaint",
    "a11y-unnamed-control",
    "a11y-input-role",
    "tiny-hit-target",
    "icon-raster-mismatch",
    "icon-pixel-grid",
    "invisible-text-contrast",
    "hover-shift",
    "stale-image",
    "low-text-contrast",
    "unnamed-control",
    "unnamed-image",
    "label-in-name-mismatch",
    "pressable-group",
    "focus-trap",
    "unreachable-control",
];

/// Categorical rules that report `overflow_pt == 0.0` and use `"allow": {}` in
/// `parity/allowed_lint.json`.
pub const BOOLEAN_RULES: &[&str] = &[
    "duplicate-key",
    "focus-occluded",
    "text-hygiene",
    "a11y-unnamed-control",
    "a11y-input-role",
    "invisible-text-contrast",
    "stale-image",
    "low-text-contrast",
    "unnamed-control",
    "unnamed-image",
    "label-in-name-mismatch",
    "pressable-group",
    "focus-trap",
    "unreachable-control",
];

/// One layout problem found in a settled frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub rule: String,
    /// The element's explicit key (`El::key`), when it has one.
    pub element_key: Option<String>,
    /// Display name: the element's key, or `ancestor/…/segment`, plus its quoted text.
    pub key: String,
    pub path: String,
    pub text: Option<String>,
    /// How far, in points, the element is past the limit the rule checks.
    pub overflow_pt: f32,
    pub detail: String,
}

impl Violation {
    pub fn to_json(&self) -> Value {
        json!({
            "rule": self.rule,
            "element_key": self.element_key,
            "key": self.key,
            "path": self.path,
            "text": self.text,
            "overflow_pt": (self.overflow_pt as f64 * 100.0).round() / 100.0,
            "detail": self.detail,
        })
    }

    pub fn from_json(v: &Value) -> Result<Violation, String> {
        let o = v.as_object().ok_or("violation must be a JSON object")?;
        let req = |k: &str| -> Result<String, String> {
            o.get(k).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("violation missing string {k:?}"))
        };
        let opt = |k: &str| -> Result<Option<String>, String> {
            match o.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(s)) => Ok(Some(s.clone())),
                Some(_) => Err(format!("violation {k:?} must be string or null")),
            }
        };
        let overflow_pt = o.get("overflow_pt").and_then(Value::as_f64).ok_or("violation missing number \"overflow_pt\"")? as f32;
        Ok(Violation {
            rule: req("rule")?,
            element_key: opt("element_key")?,
            key: req("key")?,
            path: req("path")?,
            text: opt("text")?,
            overflow_pt,
            detail: req("detail")?,
        })
    }
}

/// Lints one settled frame. `viewport` is the window size in points.
pub fn lint(els: &[ElementInfo], viewport: (f32, f32)) -> Vec<Violation> {
    // Rune reports `inset` and `text_size` in the element's own layout points; the rules compare
    // them with drawn rectangles, so they are scaled as the element draws.
    let drawn: Vec<ElementInfo> = els.iter().cloned().map(drawn_metrics).collect();
    let els = &drawn[..];
    let mut out = Vec::new();
    let by_path: HashMap<&str, usize> = els.iter().enumerate().map(|(i, e)| (e.path.as_str(), i)).collect();
    let parent_of = |e: &ElementInfo| -> Option<&ElementInfo> {
        let mut p = e.path.as_str();
        while let Some((head, _)) = p.rsplit_once('/') {
            if let Some(&i) = by_path.get(head) {
                return Some(&els[i]);
            }
            p = head;
        }
        None
    };
    // An animated section on its way cuts its content on purpose (#694): Rune's own transitions set
    // `moving` or `revealing`, but this one is a layout that changes every frame.
    // And the copy of a popup that the window lays out only to measure it shows nowhere.
    let not_at_rest = |e: &ElementInfo| -> bool {
        std::iter::successors(parent_of(e), |a| parent_of(a)).any(|a| matches!(a.trace_name, Some(super::animated_section::MOVING | super::shared_popup::MEASURED)))
    };
    let present = |e: &ElementInfo| -> bool {
        if !candidate(e) || not_at_rest(e) {
            return false;
        }
        if has_visible_area(e) {
            return true;
        }
        let mut fixed = [(e.rect[0], e.rect[0] + e.rect[2]), (e.rect[1], e.rect[1] + e.rect[3])];
        let mut cur = e;
        while let Some(a) = parent_of(cur) {
            if a.clips {
                for axis in [0, 1] {
                    let (e0, e1) = (e.rect[axis], e.rect[axis] + e.rect[axis + 2]);
                    let (a0, a1) = (a.rect[axis], a.rect[axis] + a.rect[axis + 2]);
                    if a.scroll_axes[axis] {
                        if e1.min(a1) - e0.max(a0) <= 0.5 {
                            return false;
                        }
                    } else {
                        fixed[axis] = (fixed[axis].0.max(a0), fixed[axis].1.min(a1));
                    }
                }
            }
            cur = a;
        }
        fixed[0].1 <= fixed[0].0 || fixed[1].1 <= fixed[1].0
    };
    let layers: Vec<&str> = els
        .iter()
        .map(|e| {
            let mut cur = e;
            loop {
                if cur.raised || is_layer_root(cur) {
                    return cur.path.as_str();
                }
                let Some(a) = parent_of(cur) else { return "" };
                cur = a;
            }
        })
        .collect();

    let mut push = |rule: &str, e: &ElementInfo, overflow_pt: f32, detail: String| {
        out.push(Violation {
            rule: rule.to_owned(),
            element_key: e.key.clone(),
            key: name(e),
            path: e.path.clone(),
            text: e.text.clone(),
            overflow_pt,
            detail,
        });
    };

    // Mounted children and present children by parent path, used by `text-overflow` and
    // `unnecessary-ellipsis` to inspect sibling items and flex spacers along a row.
    let mut all_kids: HashMap<&str, Vec<&ElementInfo>> = HashMap::new();
    let mut kids: HashMap<&str, Vec<&ElementInfo>> = HashMap::new();
    for e in els.iter() {
        if !e.exiting
            && !e.virtual_extent
            && !is_inline_span(&e.path)
            && let Some(p) = parent_of(e)
        {
            all_kids.entry(p.path.as_str()).or_default().push(e);
        }
        if present(e)
            && let Some(p) = parent_of(e)
        {
            kids.entry(p.path.as_str()).or_default().push(e);
        }
    }

    // 6. Duplicate keys: two mounted elements sharing one `El::key` break focus, scroll, hover,
    // and parity tree lookup, even when one is zero-sized or transparent. Rune renames duplicate
    // siblings `key#dup1`, `key#dup2`, ... while leaving cousin duplicates under `key`; strip that
    // suffix so both sibling and cross-container collisions fail. Exiting elements are ignored.
    let mut first_by_key: HashMap<&str, &ElementInfo> = HashMap::new();
    for e in els.iter().filter(|e| !e.exiting && !e.virtual_extent && !is_inline_span(&e.path)) {
        if let Some(raw_k) = e.key.as_deref() {
            let base_k = raw_k
                .rsplit_once("#dup")
                .filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                .map_or(raw_k, |(b, _)| b);
            if let Some(first) = first_by_key.get(base_k) {
                push("duplicate-key", e, 0.0, format!("shares El::key {base_k:?} with {:?}", first.path));
            } else if base_k != raw_k {
                push("duplicate-key", e, 0.0, format!("duplicate sibling key renamed {raw_k:?} by Rune"));
            } else {
                first_by_key.insert(base_k, e);
            }
        }
    }

    // 8 & 9. Focus occlusion and caret clipping on focused elements (including zero-size,
    // transparent, or `inert` ones that `present()` would otherwise skip).
    for (idx, e) in els.iter().enumerate() {
        if !e.focused || e.exiting || e.moving || is_inline_span(&e.path) {
            continue;
        }
        if e.inert {
            push("focus-occluded", e, 0.0, "focused element is inert".into());
        } else if e.opacity <= 0.01 || e.rect[2] <= 0.5 || e.rect[3] <= 0.5 {
            push(
                "focus-occluded",
                e,
                0.0,
                format!("focused element is invisible (rect {:?}, opacity {:.2})", e.rect, e.opacity),
            );
        } else if !has_visible_area(e) && e.scrolled[0].abs() < 0.01 && e.scrolled[1].abs() < 0.01 {
            push("focus-occluded", e, 0.0, "focused element is clipped to zero visible area at rest".into());
        } else if has_visible_area(e) {
            let modal = els[idx + 1..].iter().find(|m| {
                candidate(m)
                    && !m.inert
                    && matches!(m.role, "dialog" | "alertdialog")
                    && !is_ancestor_path(&m.path, &e.path)
            });
            if let Some(m) = modal {
                push("focus-occluded", e, 0.0, format!("focused element sits behind open modal {:?}", name(m)));
            } else if let Some(cov) = (idx + 1..els.len()).find_map(|k| {
                let c = &els[k];
                (layers[k] == layers[idx]
                    && candidate(c)
                    && c.stuck.abs() <= 0.01
                    && c.opacity > 0.9
                    && c.fill.a >= 0.9
                    && !is_ancestor_path(&c.path, &e.path)
                    && !is_ancestor_path(&e.path, &c.path)
                    && covers_rect(c.visible, e.visible))
                .then_some(c)
            }) {
                push("focus-occluded", e, 0.0, format!("focused element is covered by {:?}", name(cov)));
            }
        }

        if let Some([cx, cy, cw, ch]) = e.caret {
            let [rx, ry, rw, rh] = e.rect;
            let box_over = (rx - cx).max(cx + cw - (rx + rw)).max(ry - cy).max(cy + ch - (ry + rh));
            let vis_over = if has_visible_area(e) && e.scrolled[0].abs() < 0.01 && e.scrolled[1].abs() < 0.01 {
                let vx0 = e.visible[0].max(0.0);
                let vy0 = e.visible[1].max(0.0);
                let vx1 = (e.visible[0] + e.visible[2]).min(viewport.0);
                let vy1 = (e.visible[1] + e.visible[3]).min(viewport.1);
                (vx0 - cx).max(cx + cw - vx1).max(vy0 - cy).max(cy + ch - vy1)
            } else {
                0.0
            };
            let caret_over = box_over.max(vis_over);
            if caret_over > TOL {
                push(
                    "caret-clipped",
                    e,
                    caret_over,
                    format!("caret [{cx:.1}, {cy:.1}, {cw:.1}, {ch:.1}] extends {caret_over:.1}pt past input or window"),
                );
            }
        }
    }

    let unused_row_space = |item: &ElementInfo, p: &ElementInfo| -> f32 {
        if p.scroll_axes[0] {
            return 0.0;
        }
        let p_x0 = p.rect[0] + p.inset[0];
        let p_x1 = p.rect[0] + p.rect[2] - p.inset[2];
        let p_inner_w = (p_x1 - p_x0).max(0.0);
        if p_inner_w <= TOL {
            return 0.0;
        }
        let spacer_w = all_kids.get(p.path.as_str()).map_or(0.0, |ks| {
            ks.iter()
                .filter(|k| {
                    k.path != item.path
                        && !k.raised
                        && k.text.is_none()
                        && k.key.is_none()
                        && !k.focusable
                        && k.fill.a <= 0.01
                        && matches!(k.role, "group" | "none" | "presentation")
                        && !all_kids.contains_key(k.path.as_str())
                        && k.rect[2] > 24.0
                })
                .map(|k| k.rect[2])
                .fold(0.0_f32, f32::max)
        });
        let mut line_items: Vec<&ElementInfo> = kids
            .get(p.path.as_str())
            .map(|ks| {
                ks.iter()
                    .copied()
                    .filter(|k| {
                        k.path == item.path
                            || (!k.raised
                                && k.rect[1] < item.rect[1] + item.rect[3] - 0.5
                                && item.rect[1] < k.rect[1] + k.rect[3] - 0.5)
                    })
                    .collect()
            })
            .unwrap_or_default();
        line_items.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
        if line_items.len() <= 1 {
            return (p_inner_w - item.rect[2]).max(spacer_w);
        }
        let first_x0 = line_items[0].rect[0];
        let last_x1 = line_items.last().map_or(item.rect[0] + item.rect[2], |k| k.rect[0] + k.rect[2]);
        let trailing = if first_x0 - p_x0 <= TOL + 0.5 { (p_x1 - last_x1).max(0.0) } else { 0.0 };
        let pos = line_items.iter().position(|k| k.path == item.path);
        let gap_excess = match pos.filter(|&i| i + 1 < line_items.len()) {
            Some(i) => {
                let gap_after = line_items[i + 1].rect[0] - (item.rect[0] + item.rect[2]);
                if gap_after <= 24.0 {
                    0.0
                } else if line_items.len() >= 3 {
                    let min_other = (0..line_items.len() - 1)
                        .filter(|&j| j != i)
                        .map(|j| (line_items[j + 1].rect[0] - (line_items[j].rect[0] + line_items[j].rect[2])).max(0.0))
                        .fold(f32::INFINITY, f32::min);
                    let excess = gap_after - min_other;
                    if excess > 24.0 { excess } else { 0.0 }
                } else {
                    gap_after
                }
            }
            None => 0.0,
        };
        trailing.max(spacer_w).max(gap_excess)
    };

    let unmasked_axis_excess = |e: &ElementInfo, axis: usize, win: f32| -> f32 {
        let (e0, e1) = (e.rect[axis], e.rect[axis] + e.rect[axis + 2]);
        let (mut b0, mut b1) = (e0, e1);
        let vis_ok = has_visible_area(e);
        let mut cur = e;
        while let Some(a) = parent_of(cur) {
            if a.clips {
                let (a0, a1) = (a.rect[axis], a.rect[axis] + a.rect[axis + 2]);
                if a.scroll_axes[axis] || (matches!(a.role, "icon" | "image") && vis_ok) {
                    b0 = b0.max(a0);
                    b1 = b1.min(a1);
                } else {
                    if a0 > TOL && a0 < win - TOL {
                        b0 = b0.max(a0);
                    }
                    if a1 > TOL && a1 < win - TOL {
                        b1 = b1.min(a1);
                    }
                }
            }
            cur = a;
        }
        if b1 <= b0 { 0.0 } else { (-b0).max(b1 - win) }
    };

    let non_scroll_edge_cut = |e: &ElementInfo, axis: usize, min_edge: bool, e_edge: f32, vis_edge: f32| {
        let span = e.rect[axis + 2];
        let raw_cut = (if min_edge { vis_edge - e_edge } else { e_edge - vis_edge }).clamp(0.0, span);
        if raw_cut <= TOL {
            return 0.0;
        }
        let vis_ok = has_visible_area(e);
        let mut cur_edge = e_edge;
        let mut fixed_cut = 0.0_f32;
        let mut saw_clip = false;
        let mut cur = e;
        while let Some(a) = parent_of(cur) {
            if a.clips {
                saw_clip = true;
                let a_edge = if min_edge { a.rect[axis] } else { a.rect[axis] + a.rect[axis + 2] };
                let icon_cover = matches!(a.role, "icon" | "image") && vis_ok;
                if !a.scroll_axes[axis] && !icon_cover {
                    let c = (if min_edge { a_edge - cur_edge } else { cur_edge - a_edge }).max(0.0);
                    fixed_cut += c;
                }
                cur_edge = if min_edge { cur_edge.max(a_edge) } else { cur_edge.min(a_edge) };
            }
            cur = a;
        }
        if saw_clip { fixed_cut.min(raw_cut) } else { raw_cut }
    };

    let is_editable = |e: &ElementInfo| -> bool {
        if matches!(e.role, "textbox" | "searchbox") || e.caret.is_some() {
            return true;
        }
        if in_speed_search(e) {
            return true;
        }
        let mut cur = e;
        while let Some(a) = parent_of(cur) {
            if matches!(a.role, "textbox" | "searchbox") {
                return true;
            }
            cur = a;
        }
        false
    };

    // A native popup's root is a surface of its own (`ruwel::popup`): what is inside it neither
    // overflows nor escapes the window's elements around it.
    let native_root = |e: &ElementInfo| e.key.as_deref().is_some_and(|k| k.starts_with(rune::runtime::popup_surface::KEY_PREFIX));
    let mut texts_by_layer: HashMap<&str, Vec<(usize, &ElementInfo)>> = HashMap::new();
    let mut controls_by_layer: HashMap<&str, Vec<(usize, &ElementInfo)>> = HashMap::new();
    for (idx, e) in els.iter().enumerate().filter(|(_, e)| present(e)) {
        if !e.inert && e.visible[2] > 0.5 && e.visible[3] > 0.5 && is_interactive_control(e) {
            controls_by_layer.entry(layers[idx]).or_default().push((idx, e));
        }

        // 11. Text hygiene on non-editable rendered text.
        if let Some(t) = e.text.as_deref()
            && !t.is_empty()
            && !is_editable(e)
            && let Some(reason) = text_hygiene_issue(t, e.role == "code", has_inline_children(els, e))
        {
            push("text-hygiene", e, 0.0, reason.to_owned());
        }

        let is_text = e.role == "text" && e.text.as_deref().is_some_and(|t| !t.trim().is_empty());
        let p = parent_of(e);
        let check_control = is_control_or_graphic(e, p);
        let [x, y, w, h] = e.rect;
        let [vx, vy, vw, vh] = e.visible;

        // 4. Offscreen: check bounds on axes not clipped by a scroll viewport or an interior clip.
        // A native popup is a window of its own, placed on the screen: it may lie past the
        // window's edge (`ruwel::popup`), so nothing inside one is offscreen.
        // Rune escapes the `/` of a key in a path (`%2F`), so the popup's root reads either way.
        let prefix = rune::runtime::popup_surface::KEY_PREFIX;
        let in_native_popup = e.path.contains(prefix) || e.path.contains(&prefix.replace('/', "%2F"));
        let off = if in_native_popup { 0.0 } else { unmasked_axis_excess(e, 0, viewport.0).max(unmasked_axis_excess(e, 1, viewport.1)) };
        if off > TOL && (is_text || check_control) {
            push("offscreen", e, off, format!("{off:.1}pt outside the {}x{} window", viewport.0, viewport.1));
        }

        let Some(p) = p else { continue };

        // 2. Clip: cut by a non-scrolling clip, whether at rest, scrolled, or cut completely to 0.
        // Walk outward from `e` so a scroll viewport absorbs its own edge cut before an outer
        // rounded frame sitting flush around it. The walk goes past raised elements: raising
        // changes the paint order, not what clips them, and `visible` already holds the cut (#295).
        let mut clip_over = 0.0_f32;
        if is_text || check_control {
            let hclip = non_scroll_edge_cut(e, 0, true, x, vx).max(non_scroll_edge_cut(e, 0, false, x + w, vx + vw));
            let vclip = non_scroll_edge_cut(e, 1, true, y, vy).max(non_scroll_edge_cut(e, 1, false, y + h, vy + vh));
            clip_over = (if hclip > TOL { hclip } else { 0.0 }).max(if vclip > TOL { vclip } else { 0.0 });
            if clip_over > TOL {
                push("clip", e, clip_over, format!("{hclip:.1}pt cut horizontally, {vclip:.1}pt vertically by a non-scrolling clip"));
            }
        }

        if is_text {
            // 10. Unnecessary ellipsis: single-line truncated text whose parent row still has room.
            if !e.wrap && e.truncate && e.text_cut {
                let mut slack = unused_row_space(e, p);
                let mut slack_box = p;
                let p_inner_w = (p.rect[2] - p.inset[0] - p.inset[2]).max(0.0);
                if slack <= TOL
                    && (p_inner_w - w).abs() <= TOL
                    && !p.clips
                    && p.fill.a <= 0.01
                    && matches!(p.role, "group" | "none" | "presentation")
                    && let Some(gp) = parent_of(p)
                {
                    let gp_is_row = all_kids.get(gp.path.as_str()).is_some_and(|ks| {
                        ks.iter().any(|k| {
                            k.path != p.path
                                && !k.raised
                                && ((k.rect[2] > 24.0 && k.text.is_none() && k.key.is_none() && !k.focusable && k.fill.a <= 0.01)
                                    || (present(k) && k.rect[1] < p.rect[1] + p.rect[3] - 0.5 && p.rect[1] < k.rect[1] + k.rect[3] - 0.5))
                        })
                    });
                    if gp_is_row {
                        slack = unused_row_space(p, gp);
                        slack_box = gp;
                    }
                }
                if slack > TOL {
                    push(
                        "unnecessary-ellipsis",
                        e,
                        slack,
                        format!("truncated with {slack:.1}pt of unused horizontal space in {:?}", name(slack_box)),
                    );
                }
            }

            // 1. Text overflow: exact laid-out width/height against the element's inner content
            // box, plus horizontal/vertical overflow past non-scrolling, non-raised ancestors.
            // A row mate's span counts against this text only when this text refuses to shrink
            // (`w >= tw - 0.5`) and removing its width resolves the ancestor excess. Its width
            // pushes the mates after it past the end; the mates before it go past the start only
            // when the row is pressed against its end, as end-packed content that overflows (#295).
            let inner_w = (w - e.inset[0] - e.inset[2]).max(0.0);
            let inner_h = (h - e.inset[1] - e.inset[3]).max(0.0);
            let [tw, th] = laid_out_text_size(e);
            let h_spill = if e.truncate { 0.0 } else { (tw - inner_w).max(0.0) };
            let v_spill = (th - inner_h).max(0.0);

            let refuses_to_shrink = !e.truncate && w >= tw - 0.5 && tw > TOL;
            let row_span = refuses_to_shrink.then(|| {
                kids.get(p.path.as_str()).map_or((x, x + w), |ks| {
                    ks.iter()
                        .filter(|k| {
                            k.path == e.path
                                || (!k.raised
                                    && k.rect[1] < y + h - 1.0
                                    && y < k.rect[1] + k.rect[3] - 1.0
                                    && (k.rect[0] >= x + w - 0.5 || k.rect[0] + k.rect[2] <= x + 0.5))
                        })
                        .fold((x, x + w), |(lo, hi), k| (lo.min(k.rect[0]), hi.max(k.rect[0] + k.rect[2])))
                })
            });

            let mut over_x = 0.0_f32;
            let mut cur = e;
            while !cur.raised
                && !native_root(cur)
                && let Some(a) = parent_of(cur)
            {
                if a.scroll_axes[0] {
                    break;
                }
                let [ax, _, aw, _] = a.rect;
                if aw > 0.5 {
                    over_x = over_x.max(ax - x).max(x + w - (ax + aw));
                    if let Some((span_x0, span_x1)) = row_span {
                        let end_over = span_x1 - (ax + aw);
                        let start_over = if span_x1 >= ax + aw - TOL { ax - span_x0 } else { 0.0 };
                        let span_over = start_over.max(end_over);
                        if span_over - w <= TOL {
                            over_x = over_x.max(span_over);
                        }
                    }
                }
                cur = a;
            }

            let mut over_y = 0.0_f32;
            let mut cur = e;
            while !cur.raised
                && !native_root(cur)
                && let Some(a) = parent_of(cur)
            {
                if a.scroll_axes[1] {
                    break;
                }
                let [_, ay, _, ah] = a.rect;
                if ah > 0.5 {
                    over_y = over_y.max(ay - y).max(y + h - (ay + ah));
                }
                cur = a;
            }

            let text_over = over_x.max(over_y).max(h_spill).max(v_spill);
            let covered_by_other = (clip_over > TOL && (!has_visible_area(e) || clip_over >= text_over - 0.5))
                || (off > TOL && off >= text_over - 0.5);
            if text_over > TOL && !covered_by_other {
                push(
                    "text-overflow",
                    e,
                    text_over,
                    format!(
                        "box overflow ({over_x:.1}pt x, {over_y:.1}pt y), glyph spill ({h_spill:.1}pt x, {v_spill:.1}pt y) inside {:?}",
                        name(p)
                    ),
                );
            }
            if has_visible_area(e) {
                texts_by_layer.entry(layers[idx]).or_default().push((idx, e));
            }
        } else if e.text.is_none() && has_visible_area(e) && (e.role != "group" || e.fill.a > 0.01) {
            // 3. Escape: still visible outside a non-scrolling, non-raised ancestor horizontally.
            let mut worst: Option<(f32, &ElementInfo)> = None;
            if e.scrolled[0].abs() < 0.01 {
                let mut cur = e;
                while !cur.raised
                    && !native_root(cur)
                    && let Some(a) = parent_of(cur)
                {
                    if a.scroll_axes[0] {
                        break;
                    }
                    let [ax, _, aw, _] = a.rect;
                    if aw > 1.0 {
                        let vis_over = (ax - vx).max(vx + vw - (ax + aw));
                        if vis_over > TOL && worst.is_none_or(|(w0, _)| vis_over > w0) {
                            worst = Some((vis_over, a));
                        }
                    }
                    cur = a;
                }
            }
            if let Some((vis_over, anc)) = worst {
                push("escape", e, vis_over, format!("{vis_over:.1}pt outside ancestor {:?}", name(anc)));
            }
        }
    }

    // 5. Texts in the same paint layer that overlap. Stuck sticky elements and pairs separated by
    // an opaque surface covering the earlier text are skipped (#295, #310).
    for (layer, texts) in &texts_by_layer {
        for (i, &(idx_a, a)) in texts.iter().enumerate() {
            for &(idx_b, b) in &texts[i + 1..] {
                if a.stuck.abs() > 0.01 || b.stuck.abs() > 0.01 || is_ancestor_path(&a.path, &b.path) || is_ancestor_path(&b.path, &a.path) {
                    continue;
                }
                let ow = (a.visible[0] + a.visible[2]).min(b.visible[0] + b.visible[2]) - a.visible[0].max(b.visible[0]);
                let oh = (a.visible[1] + a.visible[3]).min(b.visible[1] + b.visible[3]) - a.visible[1].max(b.visible[1]);
                if ow <= 2.0 || oh <= 2.0 {
                    continue;
                }
                let occluded = (idx_a + 1..=idx_b).any(|k| {
                    layers[k] == *layer
                        && candidate(&els[k])
                        && els[k].opacity > 0.9
                        && els[k].fill.a >= 0.9
                        && !is_ancestor_path(&els[k].path, &a.path)
                        && covers_rect(els[k].visible, a.visible)
                });
                if !occluded {
                    push("text-overlap", a, ow.min(oh), format!("overlaps {:?} by {ow:.1}x{oh:.1}pt", name(b)));
                }
            }
        }
    }

    let is_focus_backing = |proxy: &ElementInfo, inner: &ElementInfo| -> bool {
        proxy.role == "group"
            && proxy.focusable
            && proxy.fill.a <= 0.01
            && proxy.text.is_none()
            && !all_kids.contains_key(proxy.path.as_str())
            && parent_of(proxy).is_some_and(|pa| {
                is_ancestor_path(&pa.path, &inner.path)
                    && (proxy.rect[0] - pa.rect[0]).abs() <= TOL
                    && (proxy.rect[1] - pa.rect[1]).abs() <= TOL
                    && (proxy.rect[2] - pa.rect[2]).abs() <= TOL
                    && (proxy.rect[3] - pa.rect[3]).abs() <= TOL
            })
    };

    // 7. Interactive controls in the same paint layer whose visible hit boxes collide.
    for controls in controls_by_layer.values() {
        for (i, &(_, a)) in controls.iter().enumerate() {
            for &(_, b) in &controls[i + 1..] {
                if a.stuck.abs() > 0.01
                    || b.stuck.abs() > 0.01
                    || is_ancestor_path(&a.path, &b.path)
                    || is_ancestor_path(&b.path, &a.path)
                    || is_focus_backing(a, b)
                    || is_focus_backing(b, a)
                {
                    continue;
                }
                let ow = (a.visible[0] + a.visible[2]).min(b.visible[0] + b.visible[2]) - a.visible[0].max(b.visible[0]);
                let oh = (a.visible[1] + a.visible[3]).min(b.visible[1] + b.visible[3]) - a.visible[1].max(b.visible[1]);
                if ow <= TOL || oh <= TOL {
                    continue;
                }
                push("control-overlap", a, ow.min(oh), format!("overlaps {:?} by {ow:.1}x{oh:.1}pt", name(b)));
            }
        }
    }
    out
}

/// The frame's instances in window device pixels, with plain kinds in `params[1]`. Rune paints what
/// is in a scroll viewport in the content's own pixels, tags each instance with the id of a node
/// (`Instance::spatial_id`), and keeps the content's offset and clip in that node.
pub fn window_instances<S: 'static>(rt: &Runtime<S>) -> Vec<rune::render::Instance> { in_window(&rt.instances, rt.spatial_nodes()) }

fn in_window(instances: &[Instance], nodes: &[SpatialNode]) -> Vec<Instance> {
    instances.iter().map(|&i| {
        let Some(node) = nodes.get(usize::from(i.spatial_id())).filter(|_| i.spatial_id() != 0) else { return i };
        let ([dx, dy], c) = (node.offset, node.clip);
        let mut i = i.with_spatial_id(0);
        i.rect[0] += dx;
        i.rect[1] += dy;
        i.clip = [(i.clip[0] + dx).max(c[0]), (i.clip[1] + dy).max(c[1]), (i.clip[2] + dx).min(c[2]), (i.clip[3] + dy).min(c[3])];
        i
    }).collect()
}

/// What the checks read of a frame: the tree of a window, or of an open popup that Rune's own host shows.
#[derive(Clone, Copy)]
pub enum Tree<'a> { Window(&'a RuntimeCore), Popup(&'a PopupHost, PopupId) }

impl Tree<'_> {
    pub(super) fn elements(&self) -> Vec<ElementInfo> {
        match *self { Self::Window(rt) => rt.elements(), Self::Popup(host, id) => host.popup_elements(id) }
    }
    /// What a screen reader gets. `els` are the tree's elements.
    fn accessibility(&self, els: &[ElementInfo]) -> Value {
        match *self {
            Self::Window(rt) => rt.accessibility_value(),
            Self::Popup(host, id) => host.popup_accessibility_json(id).map_or(Value::Null, |json| super::accessibility_value(&json.to_string(), els)),
        }
    }
    /// `None` for a popup that has drawn nothing yet.
    fn drawn(&self) -> Option<Drawn> {
        match *self { Self::Window(rt) => Some(Drawn::of(rt)), Self::Popup(host, id) => host.popup_scene(id).map(Drawn::of_popup) }
    }
    pub(super) fn issues(&self, rules: &A11yAuditOptions) -> Vec<A11yIssue> {
        match *self { Self::Window(rt) => rt.a11y_audit_with(rules), Self::Popup(host, id) => host.popup_a11y_audit_with(id, rules).unwrap_or_default() }
    }
}

/// What Rune drew of the window, or of a popup of its own host.
pub(super) struct Drawn {
    /// As [`window_instances`] gives them.
    instances: Vec<Instance>,
    scale: f32,
    srgb: bool,
    clear: [f32; 4],
}

impl Drawn {
    fn of(rt: &RuntimeCore) -> Self {
        Self { instances: in_window(rt.instances(), rt.spatial_nodes()), scale: rt.env.scale.max(0.25), srgb: rt.srgb_blend(), clear: rt.clear_color() }
    }

    pub fn of_popup(scene: PopupScene<'_>) -> Self {
        Self { instances: in_window(scene.instances, scene.spatial_nodes), scale: scene.scale.max(0.25), srgb: scene.srgb_blend, clear: scene.clear_color }
    }
}

/// Lints one settled [`Runtime`] frame against all 18 rules: the eleven [`ElementInfo`] checks in
/// [`lint`] plus seven checks over `Runtime::accessibility_value()` and `Runtime::instances` (#314).
pub fn lint_runtime<S: 'static>(rt: &Runtime<S>, viewport: (f32, f32)) -> Vec<Violation> { lint_tree(Tree::Window(rt.core()), viewport) }

/// [`lint_runtime`] for the tree of a popup that Rune's own host shows. `ruwel-test` uses it.
pub fn lint_tree(tree: Tree<'_>, viewport: (f32, f32)) -> Vec<Violation> {
    let els = tree.elements();
    let mut out = lint(&els, viewport);
    let disabled_paths = lint_a11y(&tree.accessibility(&els), &els, &mut out);
    if let Some(drawn) = tree.drawn() { lint_drawn(&drawn, &els, &disabled_paths, &mut out) }
    #[cfg(debug_assertions)]
    out.extend(super::image::async_image_lint::stale().into_iter().map(|at| Violation {
        rule: "stale-image".into(),
        element_key: None,
        key: "async_image".into(),
        path: String::new(),
        text: None,
        overflow_pt: 0.0,
        detail: format!("the async_image at {at} shows an old state: its memo_pure must take the slot's revision as an input"),
    }));
    out
}

/// Checks that hovering an interactive control keeps non-popup layout geometry within `0.5 pt` of
/// `rest` (#315). Popup layers (`*__layer`), raised overlays (`El::raise`), exiting elements, and
/// newly mounted hover ornaments (such as `link`'s pinned hover underline) are exempt.
pub fn lint_hover_stability(rest: &[ElementInfo], hovered: &[ElementInfo]) -> Vec<Violation> {
    const HOVER_TOL: f32 = 0.5;
    fn index_paths(els: &[ElementInfo]) -> HashMap<&str, usize> {
        els.iter().enumerate().map(|(i, e)| (e.path.as_str(), i)).collect()
    }
    fn parent_path<'a>(by_path: &HashMap<&str, usize>, e: &'a ElementInfo) -> &'a str {
        let mut p = e.path.as_str();
        while let Some((head, _)) = p.rsplit_once('/') {
            if by_path.contains_key(head) {
                return head;
            }
            p = head;
        }
        ""
    }
    fn in_popup(els: &[ElementInfo], by_path: &HashMap<&str, usize>, e: &ElementInfo) -> bool {
        let mut cur = e;
        loop {
            if cur.raised || is_layer_root(cur) {
                return true;
            }
            let mut p = cur.path.as_str();
            let mut next = None;
            while let Some((head, _)) = p.rsplit_once('/') {
                if let Some(&i) = by_path.get(head) {
                    next = Some(&els[i]);
                    break;
                }
                p = head;
            }
            let Some(a) = next else { return false };
            cur = a;
        }
    }
    // An element that animates in a loop (`El::looping`, such as an indeterminate progress bar's
    // strip) is somewhere else in each frame, hovered or not (#564).
    fn eligible(els: &[ElementInfo], by_path: &HashMap<&str, usize>, e: &ElementInfo) -> bool {
        !e.exiting && !e.virtual_extent && e.loop_phase.is_none() && !is_inline_span(&e.path) && !in_popup(els, by_path, e)
    }

    let by_rest = index_paths(rest);
    let by_hov = index_paths(hovered);

    let mut rest_by_key: HashMap<&str, &ElementInfo> = HashMap::new();
    let mut rest_groups: HashMap<(&str, &str, Option<&str>), Vec<&ElementInfo>> = HashMap::new();
    for e in rest.iter().filter(|e| eligible(rest, &by_rest, e)) {
        if let Some(k) = e.key.as_deref() {
            rest_by_key.entry(k).or_insert(e);
        } else {
            rest_groups
                .entry((parent_path(&by_rest, e), e.role, e.text.as_deref()))
                .or_default()
                .push(e);
        }
    }

    let mut hov_groups: HashMap<(&str, &str, Option<&str>), Vec<&ElementInfo>> = HashMap::new();
    let mut out = Vec::new();
    let mut check_pair = |r: &ElementInfo, h: &ElementInfo| {
        let shift = (0..4).map(|i| (h.rect[i] - r.rect[i]).abs()).fold(0.0_f32, f32::max);
        if shift > HOVER_TOL {
            out.push(violation_for(
                "hover-shift",
                h,
                shift,
                format!("rect shifted by {shift:.2}pt on hover ({:?} -> {:?})", r.rect, h.rect),
            ));
        }
    };

    for h in hovered.iter().filter(|e| eligible(hovered, &by_hov, e)) {
        if let Some(k) = h.key.as_deref() {
            if let Some(&r) = rest_by_key.get(k) {
                check_pair(r, h);
            }
        } else {
            hov_groups
                .entry((parent_path(&by_hov, h), h.role, h.text.as_deref()))
                .or_default()
                .push(h);
        }
    }

    // Sort group keys by tree order of the first hovered element so violation output is deterministic.
    let mut ordered_groups: Vec<_> = hov_groups.into_iter().collect();
    ordered_groups.sort_by_key(|(_, hs)| by_hov.get(hs[0].path.as_str()).copied().unwrap_or(usize::MAX));
    for (group_key, hs) in ordered_groups {
        if let Some(rs) = rest_groups.get(&group_key)
            && rs.len() == hs.len()
        {
            for (r, h) in rs.iter().zip(hs.iter()) {
                check_pair(r, h);
            }
        }
    }
    out
}

pub(super) fn violation_for(rule: &str, e: &ElementInfo, overflow_pt: f32, detail: String) -> Violation {
    Violation {
        rule: rule.to_owned(),
        element_key: e.key.clone(),
        key: name(e),
        path: e.path.clone(),
        text: e.text.clone(),
        overflow_pt,
        detail,
    }
}

struct A11yWalk<'a> {
    els: &'a [ElementInfo],
    by_key: HashMap<&'a str, &'a ElementInfo>,
    disabled_paths: Vec<String>,
}

impl<'a> A11yWalk<'a> {
    fn new(els: &'a [ElementInfo]) -> Self {
        let mut by_key = HashMap::new();
        for e in els.iter().filter(|e| !e.exiting && !e.virtual_extent && !is_inline_span(&e.path)) {
            if let Some(k) = e.key.as_deref() {
                by_key.entry(k).or_insert(e);
            }
        }
        A11yWalk { els, by_key, disabled_paths: Vec::new() }
    }

    fn match_el(&self, key: Option<&str>, bounds: Option<[f32; 4]>) -> Option<&'a ElementInfo> {
        if let Some(k) = key
            && let Some(&e) = self.by_key.get(k)
        {
            return Some(e);
        }
        let bounds = bounds?;
        let at = |place: fn(&ElementInfo) -> [f32; 4]| {
            self.els
                .iter()
                .filter(|e| !e.exiting && !e.virtual_extent && place(e).iter().zip(bounds).all(|(a, b)| (a - b).abs() <= 0.35))
                .max_by_key(|e| (is_interactive_control(e) as u8, e.path.len()))
        };
        // A scroll viewport cuts a node's bounds to the part that is in view (`El::a11y_clip`).
        at(|e| e.rect).or_else(|| at(|e| e.visible))
    }
}

/// What a screen reader gets for one element.
pub(super) struct A11yNode<'a> {
    pub role: String,
    pub key: Option<String>,
    pub name: Option<String>,
    pub pressable: bool,
    pub element: Option<&'a ElementInfo>,
}

/// Every node that a screen reader gets for the frame (`els` are its elements), parents first.
pub(super) fn a11y_nodes<'a>(tree: Tree<'_>, els: &'a [ElementInfo]) -> Vec<A11yNode<'a>> {
    fn add<'a>(walk: &A11yWalk<'a>, node: &Value, out: &mut Vec<A11yNode<'a>>) {
        let text = |field: &str| node.get(field).and_then(Value::as_str).map(str::to_owned);
        let list = |field: &str| node.get(field).and_then(Value::as_array).into_iter().flatten();
        let key = text("key");
        out.push(A11yNode {
            role: text("role").unwrap_or_default(),
            name: text("name"),
            pressable: list("actions").any(|action| action == "click"),
            element: walk.match_el(key.as_deref(), a11y_bounds(node)),
            key,
        });
        for child in list("children") { add(walk, child, out) }
    }
    let mut out = Vec::new();
    add(&A11yWalk::new(els), &tree.accessibility(els), &mut out);
    out
}

fn a11y_bounds(node: &Value) -> Option<[f32; 4]> {
    let arr = node.get("bounds")?.as_array()?;
    if arr.len() != 4 {
        return None;
    }
    Some([
        arr[0].as_f64()? as f32,
        arr[1].as_f64()? as f32,
        arr[2].as_f64()? as f32,
        arr[3].as_f64()? as f32,
    ])
}

/// The rules for what a screen reader gets of `els`. Returns the paths of the disabled ones.
pub(super) fn lint_a11y(a11y: &Value, els: &[ElementInfo], out: &mut Vec<Violation>) -> Vec<String> {
    if a11y.is_null() {
        return Vec::new();
    }
    let mut walk = A11yWalk::new(els);
    walk_a11y_node(&mut walk, a11y, true, false, "#a11y", out);
    walk.disabled_paths
}

fn walk_a11y_node(
    walk: &mut A11yWalk<'_>,
    node: &Value,
    is_root: bool,
    anc_disabled: bool,
    a11y_path: &str,
    out: &mut Vec<Violation>,
) {
    let role = node.get("role").and_then(Value::as_str).unwrap_or("");
    let key = node.get("key").and_then(Value::as_str);
    let name_str = node.get("name").and_then(Value::as_str);
    let bounds = a11y_bounds(node);
    let self_disabled = node
        .get("states")
        .and_then(Value::as_array)
        .is_some_and(|st| st.iter().any(|v| v.as_str() == Some("disabled")));
    let disabled = anc_disabled || self_disabled;
    let matched = walk.match_el(key, bounds);
    if self_disabled && let Some(e) = matched {
        walk.disabled_paths.push(e.path.clone());
    }

    // Rune cuts a node's bounds to the scroll viewport around it, and gives none out of view (`El::a11y_clip`): the element has
    // its whole size.
    let size = match (bounds, matched) {
        (Some([_, _, w, h]), Some(e)) => Some([w.max(e.rect[2]), h.max(e.rect[3])]),
        (None, Some(e)) => Some([e.rect[2], e.rect[3]]),
        (bounds, None) => bounds.map(|[_, _, w, h]| [w, h]),
    };

    let push_node = |out: &mut Vec<Violation>, rule: &str, overflow_pt: f32, detail: String| {
        if let Some(e) = matched {
            out.push(violation_for(rule, e, overflow_pt, detail));
        } else {
            let disp = match (key, name_str) {
                (Some(k), Some(t)) => format!("{k} {t:?}"),
                (Some(k), None) => k.to_owned(),
                (None, Some(t)) => format!("{a11y_path} {t:?}"),
                (None, None) => a11y_path.to_owned(),
            };
            out.push(Violation {
                rule: rule.to_owned(),
                element_key: key.map(str::to_owned),
                key: disp,
                path: a11y_path.to_owned(),
                text: name_str.map(str::to_owned),
                overflow_pt,
                detail,
            });
        }
    };

    let transient = matched.is_some_and(|e| e.exiting || e.moving || e.revealing || e.opacity <= 0.01);
    if !is_root && !transient {
        // 13. Enabled interactive controls in AccessKit must expose a non-empty accessible name.
        if !disabled
            && matches!(
                role,
                "button" | "default-button" | "check-box" | "radio-button" | "combo-box" | "tab" | "link" | "slider" | "switch"
            )
            && name_str.is_none_or(|s| s.trim().is_empty())
        {
            push_node(out, "a11y-unnamed-control", 0.0, format!("enabled {role:?} control has an empty accessible name"));
        }

        // 14. Single-line-height inputs (`<= 32 pt`) must not expose `multiline-text-input`.
        if role == "multiline-text-input"
            && let Some([bw, bh]) = size
            && bw > 0.5
            && bh > 0.5
            && bh <= 32.0
        {
            push_node(
                out,
                "a11y-input-role",
                0.0,
                format!("input height {bh:.1}pt (<= 32pt) is exposed as \"multiline-text-input\""),
            );
        }

        // 15. Enabled interactive controls must have at least a 12x12 pt hit target.
        if !disabled
            && matches!(
                role,
                "button"
                    | "default-button"
                    | "check-box"
                    | "radio-button"
                    | "switch"
                    | "combo-box"
                    | "tab"
                    | "link"
                    | "menu-item"
                    | "menu-item-check-box"
                    | "menu-item-radio"
                    | "slider"
                    | "spin-button"
                    | "text-input"
                    | "multiline-text-input"
                    | "search-input"
                    | "password-input"
            )
            && let Some([bw, bh]) = size
            && bw > 0.1
            && bh > 0.1
            && (bw < 11.95 || bh < 11.95)
        {
            let short = (12.0 - bw.min(bh)).max(0.1);
            push_node(
                out,
                "tiny-hit-target",
                short,
                format!("{role:?} target is {bw:.1}x{bh:.1}pt (smaller than 12x12pt)"),
            );
        }
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for (i, child) in children.iter().enumerate() {
            let next_path = match child.get("key").and_then(Value::as_str) {
                Some(k) => format!("{a11y_path}/{k}"),
                None => format!("{a11y_path}/#{i}"),
            };
            walk_a11y_node(walk, child, false, disabled, &next_path, out);
        }
    }
}

struct PaintCtx<'a> {
    drawn: &'a Drawn,
    disabled_paths: &'a [String],
}

fn intersect_clip(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

fn same_px_box(a: [f32; 4], b: [f32; 4]) -> bool {
    (a[0] - b[0]).abs() <= 0.5
        && (a[1] - b[1]).abs() <= 0.5
        && (a[2] - b[2]).abs() <= 0.5
        && (a[3] - b[3]).abs() <= 0.5
}

fn is_border_inst(inst: &Instance, layer_op: f32) -> Option<[f32; 4]> {
    let kind = inst.params[1];
    let bw = inst.params[0];
    if bw < 0.5 {
        return None;
    }
    if (kind - KIND_RECT).abs() < 0.01 {
        if inst.border[3] * layer_op <= 0.05 {
            return None;
        }
        let sides = if inst.uv != [0.0; 4] && inst.uv[2] >= 0.0 { inst.uv } else { [bw; 4] };
        Some(sides)
    } else if (kind - KIND_GRADIENT).abs() < 0.01 {
        if inst.border[3].max(inst.uv[3]) * layer_op <= 0.05 {
            return None;
        }
        Some([bw; 4])
    } else {
        None
    }
}

/// Drawn `[x0, y0, x1, y1]` in device pixels for a child primitive that could paint over `b_rect`.
fn child_drawn_bounds(inst: &Instance, layer_op: f32, b_rect: [f32; 4]) -> Option<[f32; 4]> {
    let kind = inst.params[1];
    let [rx, ry, rw, rh] = inst.rect;
    if rw <= 0.25 || rh <= 0.25 {
        return None;
    }
    if (kind - KIND_RECT).abs() < 0.01 {
        if inst.uv[2] < 0.0 || inst.fill[3] * layer_op <= 0.05 || same_px_box(inst.rect, b_rect) {
            return None;
        }
        Some([rx, ry, rx + rw, ry + rh])
    } else if (kind - KIND_GRADIENT).abs() < 0.01 {
        let fill_a = if inst.params[0] > 0.0 { inst.fill[3] } else { inst.fill[3].max(inst.uv[3]) };
        if fill_a * layer_op <= 0.05 || same_px_box(inst.rect, b_rect) {
            return None;
        }
        Some([rx, ry, rx + rw, ry + rh])
    } else if (kind - KIND_IMAGE).abs() < 0.01 {
        if inst.fill[3] * layer_op <= 0.05 {
            return None;
        }
        Some([rx, ry, rx + rw, ry + rh])
    } else if (kind - KIND_GLYPH).abs() < 0.01 {
        if inst.fill[3] * layer_op <= 0.05 {
            return None;
        }
        if inst.uv[2] > 0.0 {
            let t = rw / inst.uv[2];
            Some([rx + t, ry + t, rx + rw - t, ry + rh - t])
        } else {
            Some([rx, ry, rx + rw, ry + rh])
        }
    } else {
        None
    }
}

/// A premultiplied instance colour unpremultiplied, in the space the pipeline blends in: sRGB-encoded
/// under sRGB blending, linear light otherwise. Its alpha takes the layer's opacity.
fn unpremul(pm: [f32; 4], layer_op: f32) -> ([f32; 3], f32) {
    let raw_a = pm[3].clamp(0.0, 1.0);
    if raw_a <= 1e-4 {
        return ([0.0; 3], 0.0);
    }
    let inv = 1.0 / raw_a;
    ([(pm[0] * inv).clamp(0.0, 1.0), (pm[1] * inv).clamp(0.0, 1.0), (pm[2] * inv).clamp(0.0, 1.0)], (raw_a * layer_op).clamp(0.0, 1.0))
}

/// A colour in the pipeline's blending space (see [`unpremul`]) in linear light.
fn to_linear(c: [f32; 3], srgb: bool) -> [f32; 3] {
    if srgb { c.map(rune::color::srgb_decode) } else { c }
}

/// A linear colour in the pipeline's blending space.
fn to_blend_space(c: [f32; 3], srgb: bool) -> [f32; 3] {
    if srgb { c.map(rune::color::srgb_encode) } else { c }
}

/// [`unpremul`] in linear light, as an element's colour is.
fn unpremul_linear(pm: [f32; 4], layer_op: f32, srgb: bool) -> ([f32; 3], f32) {
    let (c, a) = unpremul(pm, layer_op);
    (to_linear(c, srgb), a)
}

fn inside_rounded_px(px: f32, py: f32, rect: [f32; 4], radii: [f32; 4]) -> bool {
    let [rx, ry, rw, rh] = rect;
    if px < rx || px > rx + rw || py < ry || py > ry + rh {
        return false;
    }
    let (lx, ly) = (px - rx, py - ry);
    let (hx, hy) = (rw * 0.5, rh * 0.5);
    let r_raw = match (lx < hx, ly < hy) {
        (true, true) => radii[0],
        (false, true) => radii[1],
        (false, false) => radii[2],
        (true, false) => radii[3],
    };
    let r = r_raw.abs().min(hx).min(hy);
    if r <= 0.5 {
        return true;
    }
    let dx = (lx - r).min(0.0) + (lx - (rw - r)).max(0.0);
    let dy = (ly - r).min(0.0) + (ly - (rh - r)).max(0.0);
    dx * dx + dy * dy <= (r + 0.5) * (r + 0.5)
}

/// The rules for what Rune drew of `els`. `disabled_paths` are those of [`lint_a11y`].
pub(super) fn lint_drawn(drawn: &Drawn, els: &[ElementInfo], disabled_paths: &[String], out: &mut Vec<Violation>) {
    let ctx = &PaintCtx { drawn, disabled_paths };
    let instances = drawn.instances.as_slice();
    let scale = drawn.scale;

    let eff = clips_and_opacities(instances);

    let by_path: HashMap<&str, usize> = els.iter().enumerate().map(|(i, e)| (e.path.as_str(), i)).collect();
    let parent_of = |e: &ElementInfo| -> Option<&ElementInfo> {
        let mut p = e.path.as_str();
        while let Some((head, _)) = p.rsplit_once('/') {
            if let Some(&i) = by_path.get(head) {
                return Some(&els[i]);
            }
            p = head;
        }
        None
    };
    let layers: Vec<&str> = els
        .iter()
        .map(|e| {
            let mut cur = e;
            loop {
                if cur.raised || is_layer_root(cur) {
                    return cur.path.as_str();
                }
                let Some(a) = parent_of(cur) else { return "" };
                cur = a;
            }
        })
        .collect();

    // 12. Border overpaint: clipped content painted after a clipped ancestor's border that intrudes
    // into a side where the content clip sits flush with the outer border edge instead of inset.
    let mut overpaint_by_el: HashMap<usize, (f32, String)> = HashMap::new();
    for (bi, b) in instances.iter().enumerate() {
        let Some([bt, br, bb, bl]) = is_border_inst(b, eff[bi].1) else { continue };
        let [bx, by, bw_px, bh_px] = b.rect;
        let (bx1, by1) = (bx + bw_px, by + bh_px);
        let b_pt = [bx / scale, by / scale, bw_px / scale, bh_px / scale];
        let Some(b_idx) = (0..els.len())
            .filter(|&i| {
                let e = &els[i];
                candidate(e)
                    && (e.rect[0] - b_pt[0]).abs() <= 0.75
                    && (e.rect[1] - b_pt[1]).abs() <= 0.75
                    && (e.rect[2] - b_pt[2]).abs() <= 0.75
                    && (e.rect[3] - b_pt[3]).abs() <= 0.75
                    && (e.clips || els.iter().any(|d| !d.exiting && d.clips && is_ancestor_path(&e.path, &d.path)))
            })
            .max_by_key(|&i| {
                let e = &els[i];
                (
                    (!e.scroll_axes[0] && !e.scroll_axes[1]) as u8,
                    e.key.is_some() as u8,
                    (e.clips || e.inset.iter().any(|&v| v > 0.0)) as u8,
                    std::cmp::Reverse(e.path.len()),
                )
            })
        else {
            continue;
        };
        let b_layer = layers[b_idx];
        let other_layer_clips: Vec<[f32; 4]> = (0..els.len())
            .filter(|&j| layers[j] != b_layer && !els[j].exiting && els[j].clips)
            .map(|j| {
                let r = els[j].rect;
                [r[0] * scale, r[1] * scale, (r[0] + r[2]) * scale, (r[1] + r[3]) * scale]
            })
            .collect();

        for ci in bi + 1..instances.len() {
            let Some(c_drawn) = child_drawn_bounds(&instances[ci], eff[ci].1, b.rect) else { continue };
            let c_clip = eff[ci].0;
            if c_clip[0] < bx - 0.5 || c_clip[1] < by - 0.5 || c_clip[2] > bx1 + 0.5 || c_clip[3] > by1 + 0.5 {
                continue;
            }
            if other_layer_clips.iter().any(|oc| same_px_box(*oc, c_clip)) {
                continue;
            }
            let vis = intersect_clip(c_drawn, c_clip);
            let (vw, vh) = (vis[2] - vis[0], vis[3] - vis[1]);
            if vw <= 0.25 || vh <= 0.25 {
                continue;
            }
            let mut intr = 0.0_f32;
            let mut side_name = "";
            for (edge, w_side, flush, depth) in [
                ("top", bt, (c_clip[1] - by).abs() < bt - 0.1, (by + bt - vis[1]).min(bt).min(vh)),
                ("bottom", bb, (by1 - c_clip[3]).abs() < bb - 0.1, (vis[3] - (by1 - bb)).min(bb).min(vh)),
                ("left", bl, (c_clip[0] - bx).abs() < bl - 0.1, (bx + bl - vis[0]).min(bl).min(vw)),
                ("right", br, (bx1 - c_clip[2]).abs() < br - 0.1, (vis[2] - (bx1 - br)).min(br).min(vw)),
            ] {
                if w_side >= 0.5 && flush && depth > 0.25 && depth > intr {
                    intr = depth;
                    side_name = edge;
                }
            }
            if intr <= 0.25 {
                continue;
            }
            let redrawn_after = (ci + 1..instances.len()).any(|k| {
                is_border_inst(&instances[k], eff[k].1).is_some() && same_px_box(instances[k].rect, b.rect)
            });
            if redrawn_after {
                continue;
            }
            let over_pt = (intr / scale).max(0.1);
            let replace = overpaint_by_el.get(&b_idx).is_none_or(|(prev, _)| over_pt > *prev);
            if replace {
                overpaint_by_el.insert(
                    b_idx,
                    (
                        over_pt,
                        format!(
                            "clipped child paints {intr:.1}px ({over_pt:.2}pt) into {side_name} border without inset clip"
                        ),
                    ),
                );
            }
        }
    }
    let mut overpaint_sorted: Vec<(usize, (f32, String))> = overpaint_by_el.into_iter().collect();
    overpaint_sorted.sort_by_key(|(idx, _)| *idx);
    for (b_idx, (over_pt, detail)) in overpaint_sorted {
        out.push(violation_for("border-overpaint", &els[b_idx], over_pt, detail));
    }

    // 16 & 17. Icon bitmap stretch (`icon-raster-mismatch`) and crisp icon sub-pixel origin (`icon-pixel-grid`).
    let match_icon_el = |pt_rect: [f32; 4]| -> Option<&ElementInfo> {
        if let Some(exact) = els
            .iter()
            .filter(|e| {
                !e.exiting
                    && !e.virtual_extent
                    && (e.rect[0] - pt_rect[0]).abs() <= 1.0
                    && (e.rect[1] - pt_rect[1]).abs() <= 1.0
                    && (e.rect[2] - pt_rect[2]).abs() <= 1.0
                    && (e.rect[3] - pt_rect[3]).abs() <= 1.0
            })
            .max_by_key(|e| (matches!(e.role, "icon" | "image" | "img") as u8, e.key.is_some() as u8, e.path.len()))
        {
            return Some(exact);
        }
        let (cx, cy) = (pt_rect[0] + pt_rect[2] * 0.5, pt_rect[1] + pt_rect[3] * 0.5);
        els.iter()
            .filter(|e| {
                !e.exiting
                    && !e.virtual_extent
                    && e.rect[2] > 0.5
                    && e.rect[3] > 0.5
                    && cx >= e.rect[0] - 0.5
                    && cx <= e.rect[0] + e.rect[2] + 0.5
                    && cy >= e.rect[1] - 0.5
                    && cy <= e.rect[1] + e.rect[3] + 0.5
            })
            .min_by(|a, b| {
                let a_icon = matches!(a.role, "icon" | "image" | "img");
                let b_icon = matches!(b.role, "icon" | "image" | "img");
                b_icon.cmp(&a_icon).then_with(|| (a.rect[2] * a.rect[3]).total_cmp(&(b.rect[2] * b.rect[3])))
            })
    };

    for (idx, inst) in instances.iter().enumerate() {
        let (clip, layer_op) = eff[idx];
        if layer_op <= 0.05 || inst.fill[3] * layer_op <= 0.05 {
            continue;
        }
        let kind = inst.params[1];
        if (kind - KIND_IMAGE).abs() < 0.01 {
            let [rx, ry, rw, rh] = inst.rect;
            let [_, _, uw, uh] = inst.uv;
            if rw <= 0.5 || rh <= 0.5 || uw <= 0.5 || uh <= 0.5 {
                continue;
            }
            let vis = intersect_clip([rx, ry, rx + rw, ry + rh], clip);
            if vis[2] - vis[0] <= 0.5 || vis[3] - vis[1] <= 0.5 {
                continue;
            }
            let matched = match_icon_el([rx / scale, ry / scale, rw / scale, rh / scale]);
            if matched.is_some_and(|e| e.exiting || e.moving || e.revealing || e.opacity <= 0.01) {
                continue;
            }
            let push_inst = |out: &mut Vec<Violation>, rule: &str, over_pt: f32, detail: String| {
                if let Some(e) = matched {
                    out.push(violation_for(rule, e, over_pt, detail));
                } else {
                    let p = format!("#instance/{idx}");
                    out.push(Violation {
                        rule: rule.to_owned(),
                        element_key: None,
                        key: p.clone(),
                        path: p,
                        text: None,
                        overflow_pt: over_pt,
                        detail,
                    });
                }
            };
            let stretch = (rw / uw).max(rh / uh);
            if stretch > 1.25 + 1e-3 {
                let over_pt = (rw - uw).max(rh - uh).max(0.1) / scale;
                push_inst(
                    out,
                    "icon-raster-mismatch",
                    over_pt,
                    format!("bitmap {uw:.0}x{uh:.0} texels stretched {stretch:.2}x into {rw:.0}x{rh:.0}px"),
                );
            } else if (rw - uw).abs() <= 0.5 && (rh - uh).abs() <= 0.5 {
                let fract_px = (rx - rx.round()).abs().max((ry - ry.round()).abs());
                if fract_px > 0.2 {
                    push_inst(
                        out,
                        "icon-pixel-grid",
                        (fract_px / scale).max(0.05),
                        format!("1:1 icon pixel origin [{rx:.2}, {ry:.2}] is {fract_px:.2}px off the pixel grid"),
                    );
                }
            }
        } else if (kind - KIND_GLYPH).abs() < 0.01 && inst.uv[2] > 0.0 && inst.params[0].abs() < 1e-4 {
            let px = inst.uv[2] - 2.0;
            let t = inst.rect[2] / inst.uv[2];
            let drawn = inst.rect[2] - 2.0 * t;
            let pos = [inst.rect[0] + t, inst.rect[1] + t];
            let vis = intersect_clip([pos[0], pos[1], pos[0] + drawn, pos[1] + drawn], clip);
            if px <= 0.5 || drawn <= 0.5 || vis[2] - vis[0] <= 0.5 || vis[3] - vis[1] <= 0.5 {
                continue;
            }
            if (drawn - px).abs() <= 0.1 {
                let fract_px = (pos[0] - pos[0].round()).abs().max((pos[1] - pos[1].round()).abs());
                if fract_px > 0.2 {
                    let matched = match_icon_el([pos[0] / scale, pos[1] / scale, drawn / scale, drawn / scale]);
                    if matched.is_some_and(|e| e.exiting || e.moving || e.revealing || e.opacity <= 0.01) {
                        continue;
                    }
                    let over_pt = (fract_px / scale).max(0.05);
                    let detail = format!(
                        "1:1 vector icon origin [{:.2}, {:.2}] is {fract_px:.2}px off the pixel grid",
                        pos[0], pos[1]
                    );
                    if let Some(e) = matched {
                        out.push(violation_for("icon-pixel-grid", e, over_pt, detail));
                    } else {
                        let p = format!("#instance/{idx}");
                        out.push(Violation {
                            rule: "icon-pixel-grid".into(),
                            element_key: None,
                            key: p.clone(),
                            path: p,
                            text: None,
                            overflow_pt: over_pt,
                            detail,
                        });
                    }
                }
            }
        }
    }

    // 18. Text that is nearly invisible.
    for TextContrast { element, ratio, text, background } in text_contrasts(ctx, els, &eff, false) {
        if ratio < 1.9 {
            out.push(violation_for("invisible-text-contrast", element, 0.0, format!("contrast {ratio:.2}:1 (< 1.9:1) between text {} and background {}", text.hex(), background.hex())));
        }
    }
}

/// The contrast of each enabled text in the frame (`els` are its elements), translucent text too.
pub(super) fn contrasts<'a>(tree: Tree<'_>, els: &'a [ElementInfo]) -> Vec<TextContrast<'a>> {
    let Some(drawn) = tree.drawn() else { return Vec::new() };
    let disabled_paths = lint_a11y(&tree.accessibility(els), els, &mut Vec::new());
    text_contrasts(&PaintCtx { drawn: &drawn, disabled_paths: &disabled_paths }, els, &clips_and_opacities(&drawn.instances), true)
}

/// The clip and the opacity that each instance is drawn with, with those of the layers around it.
fn clips_and_opacities(instances: &[Instance]) -> Vec<([f32; 4], f32)> {
    const NO_CLIP: [f32; 4] = [-1e6, -1e6, 1e6, 1e6];
    let mut stack: Vec<([f32; 4], f32)> = Vec::new();
    let mut eff: Vec<([f32; 4], f32)> = Vec::with_capacity(instances.len());
    for inst in instances {
        let (top_clip, top_op) = stack.last().copied().unwrap_or((NO_CLIP, 1.0));
        let kind = inst.params[1];
        if (kind - KIND_LAYER).abs() < 0.01 {
            let lc = intersect_clip(top_clip, inst.clip);
            let lo = (top_op * inst.fill[3].clamp(0.0, 1.0)).clamp(0.0, 1.0);
            eff.push((lc, lo));
            stack.push((lc, lo));
        } else if (kind - KIND_LAYER_END).abs() < 0.01 {
            eff.push((top_clip, top_op));
            stack.pop();
        } else {
            eff.push((intersect_clip(top_clip, inst.clip), top_op));
        }
    }
    eff
}

/// A text and what is behind it.
pub(super) struct TextContrast<'a> {
    pub element: &'a ElementInfo,
    /// The WCAG 2 contrast ratio, from 1 to 21.
    pub ratio: f32,
    pub text: rune::Color,
    pub background: rune::Color,
}

/// What an instance puts on a point.
enum Paint {
    Nothing,
    /// A colour in the pipeline's blending space, and its alpha.
    Color([f32; 3], f32),
    /// An image or an effect.
    Unknown,
}

fn paint_at(inst: &Instance, (px, py): (f32, f32), clip: [f32; 4], opacity: f32) -> Paint {
    if px < clip[0] || px > clip[2] || py < clip[1] || py > clip[3] || !inside_rounded_px(px, py, inst.rect, inst.radii) {
        return Paint::Nothing;
    }
    let kind = inst.params[1];
    let is = |k: f32| (kind - k).abs() < 0.01;
    if is(KIND_LAYER) || is(KIND_LAYER_END) || is(KIND_RECT) && inst.uv[2] < 0.0 {
        Paint::Nothing
    } else if is(KIND_RECT) {
        let (src, a) = unpremul(inst.fill, opacity);
        Paint::Color(src, a)
    } else if is(KIND_GRADIENT) {
        let pm = if inst.params[0] > 0.0 {
            inst.fill
        } else {
            let t = ((py - inst.rect[1]) / inst.rect[3].max(1.0)).clamp(0.0, 1.0);
            std::array::from_fn(|i| inst.fill[i] + (inst.uv[i] - inst.fill[i]) * t)
        };
        let (src, a) = unpremul(pm, opacity);
        Paint::Color(src, a)
    } else if is(KIND_IMAGE) || is(KIND_RADIAL) || is(KIND_BACKDROP_BLUR) || is(KIND_EFFECT) {
        Paint::Unknown
    } else {
        Paint::Nothing
    }
}

/// The colour of a point in the window or in a layer, which the pipeline draws on its own and then puts on what is below it
/// with the layer's opacity.
#[derive(Clone, Copy)]
struct Layer { opacity: f32, premul: [f32; 4], known: bool }

impl Layer {
    fn put(&mut self, src: [f32; 3], a: f32) { self.put_layer(Self { opacity: 1.0, premul: [src[0] * a, src[1] * a, src[2] * a, a], known: true }) }

    fn put_layer(&mut self, above: Self) {
        let a = above.premul[3] * above.opacity;
        self.known = above.known && (self.known || a >= 0.995);
        self.premul = std::array::from_fn(|i| above.premul[i] * above.opacity + self.premul[i] * (1.0 - a));
    }
}

/// The colours of a point with a text on it and without, where `text` is the instance of its glyph; none over an image or an effect.
fn text_and_background(ctx: &PaintCtx<'_>, eff: &[([f32; 4], f32)], text: usize, at: (f32, f32), (color, alpha): ([f32; 3], f32)) -> Option<([f32; 3], [f32; 3])> {
    let [r, g, b, a] = ctx.drawn.clear;
    let mut layers = vec![Layer { opacity: 1.0, premul: [r, g, b, 1.0], known: a >= 0.95 }];
    for (inst, (clip, _)) in ctx.drawn.instances[..text].iter().zip(eff) {
        let kind = inst.params[1];
        if (kind - KIND_LAYER).abs() < 0.01 {
            layers.push(Layer { opacity: inst.fill[3].clamp(0.0, 1.0), premul: [0.0; 4], known: true });
        } else if (kind - KIND_LAYER_END).abs() < 0.01 && layers.len() > 1 {
            if let (Some(layer), Some(below)) = (layers.pop(), layers.last_mut()) { below.put_layer(layer) }
        } else if let Some(top) = layers.last_mut() {
            match paint_at(inst, at, *clip, 1.0) {
                Paint::Nothing => {}
                Paint::Color(src, a) => top.put(src, a),
                Paint::Unknown => top.known = false,
            }
        }
    }
    let shown = |mut layers: Vec<Layer>| {
        while layers.len() > 1 {
            if let (Some(layer), Some(below)) = (layers.pop(), layers.last_mut()) { below.put_layer(layer) }
        }
        layers.first().filter(|l| l.known).map(|l| [l.premul[0], l.premul[1], l.premul[2]])
    };
    let background = shown(layers.clone())?;
    if let Some(top) = layers.last_mut() { top.put(color, alpha) }
    Some((shown(layers)?, background))
}

/// The contrast of each enabled text that shows, where the background is known: not over an image or an effect. The linter
/// leaves out `translucent` text, and takes the opacity of a layer as that of each thing in it.
fn text_contrasts<'a>(ctx: &PaintCtx<'_>, els: &'a [ElementInfo], eff: &[([f32; 4], f32)], translucent: bool) -> Vec<TextContrast<'a>> {
    // Text with less opacity counts as hidden.
    let least = if translucent { 0.05 } else { 0.85 };
    let (instances, scale) = (ctx.drawn.instances.as_slice(), ctx.drawn.scale);
    let mut found = Vec::new();
    // The layers are composited as the pipeline blends them, in sRGB under sRGB blending and in
    // linear light otherwise (#489), and the luminance is taken in linear light. The clear colour is in the blending space already.
    let clear_base = if ctx.drawn.clear[3] >= 0.95 {
        let [r, g, b, _] = ctx.drawn.clear;
        Some([r, g, b])
    } else {
        None
    };

    for e in els {
        if !candidate(e) || !has_visible_area(e) || e.inert || e.opacity <= least || e.role != "text" {
            continue;
        }
        if !e.text.as_deref().is_some_and(|t| t.chars().any(|c| !c.is_whitespace())) {
            continue;
        }
        if ctx.disabled_paths.iter().any(|dp| e.path == *dp || is_ancestor_path(dp, &e.path)) {
            continue;
        }
        let Some(tc) = e.text_color.filter(|c| c.a > least) else { continue };
        let [vx, vy, vw, vh] = e.visible;
        let (vx0, vy0, vx1, vy1) = (vx * scale, vy * scale, (vx + vw) * scale, (vy + vh) * scale);
        let Some((gi, g_inst)) = instances.iter().enumerate().find(|&(gi, inst)| {
            if (inst.params[1] - KIND_GLYPH).abs() >= 0.01 || inst.uv[2] != 0.0 || eff[gi].1 <= least {
                return false;
            }
            let (gx, gy) = (inst.rect[0] + inst.rect[2] * 0.5, inst.rect[1] + inst.rect[3] * 0.5);
            if gx < vx0 - 2.0 || gx > vx1 + 2.0 || gy < vy0 - 2.0 || gy > vy1 + 2.0 {
                return false;
            }
            let (glin, ga) = unpremul_linear(inst.fill, eff[gi].1, ctx.drawn.srgb);
            ga > least - 0.05
                && (glin[0] - tc.r).abs() <= 0.06
                && (glin[1] - tc.g).abs() <= 0.06
                && (glin[2] - tc.b).abs() <= 0.06
        }) else {
            continue;
        };

        let gx_mid = g_inst.rect[0] + g_inst.rect[2] * 0.5;
        let px = if vx1 - vx0 > 4.0 { gx_mid.clamp(vx0 + 2.0, vx1 - 2.0) } else { (vx0 + vx1) * 0.5 };
        let py = (vy0 + vy1) * 0.5;

        let text = to_blend_space([tc.r, tc.g, tc.b], ctx.drawn.srgb);
        let (fg, bg, alpha) = if translucent {
            // The glyph's alpha has the opacity of the elements around it, too.
            let alpha = unpremul(g_inst.fill, 1.0).1;
            let Some((fg, bg)) = text_and_background(ctx, eff, gi, (px, py), (text, alpha)) else { continue };
            (fg, bg, alpha * eff[gi].1)
        } else {
            let mut bg = clear_base.unwrap_or([0.0; 3]);
            let mut bg_known = clear_base.is_some();
            for (inst, &(clip, layer_op)) in instances[..gi].iter().zip(eff) {
                if layer_op <= 0.005 {
                    continue;
                }
                match paint_at(inst, (px, py), clip, layer_op) {
                    Paint::Nothing => {}
                    Paint::Color(src, a) if a >= 0.995 => {
                        bg = src;
                        bg_known = true;
                    }
                    Paint::Color(src, a) => {
                        if a > 1e-3 && bg_known {
                            bg = std::array::from_fn(|i| src[i] * a + bg[i] * (1.0 - a));
                        }
                    }
                    Paint::Unknown => bg_known = false,
                }
            }
            if !bg_known {
                continue;
            }
            (std::array::from_fn(|i| text[i] * tc.a + bg[i] * (1.0 - tc.a)), bg, tc.a)
        };
        let (fg, bg) = (to_linear(fg, ctx.drawn.srgb), to_linear(bg, ctx.drawn.srgb));
        let lum = |c: [f32; 3]| (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).clamp(0.0, 1.0);
        let (l_fg, l_bg) = (lum(fg), lum(bg));
        let ratio = (l_fg.max(l_bg) + 0.05) / (l_fg.min(l_bg) + 0.05);
        found.push(TextContrast { element: e, ratio, text: rune::Color { a: alpha, ..tc }, background: rune::Color { r: bg[0], g: bg[1], b: bg[2], a: 1.0 } });
    }
    found
}

fn covers_rect(cover: [f32; 4], target: [f32; 4]) -> bool {
    cover[0] <= target[0] + 0.5
        && cover[1] <= target[1] + 0.5
        && cover[0] + cover[2] >= target[0] + target[2] - 0.5
        && cover[1] + cover[3] >= target[1] + target[3] - 0.5
}

/// Whether text `e` has elements set in its lines (`El::inline`): children of its own, which the
/// runtime's synthetic link and mark spans are not.
fn has_inline_children(els: &[ElementInfo], e: &ElementInfo) -> bool {
    e.text.is_some() && els.iter().any(|d| is_ancestor_path(&e.path, &d.path) && !is_inline_span(&d.path))
}

/// `inline`: the text has elements set in its lines, the last of which may follow its last space.
fn text_hygiene_issue(t: &str, is_code: bool, inline: bool) -> Option<&'static str> {
    if t.contains('\u{FFFD}') {
        return Some("contains U+FFFD replacement character");
    }
    if t.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Some("contains control character");
    }
    if !is_code && (t.contains("{:?}") || t.contains("{:#?}") || t.contains("{}")) {
        return Some("contains unformatted format placeholder");
    }
    if !is_code && !inline && t.lines().any(|l| l.ends_with(' ') || l.ends_with('\t')) {
        return Some("contains trailing whitespace");
    }
    None
}

/// Synthetic inline sub-spans (`#link-0`, `#mark-0`) appended by `Runtime::elements()` under a
/// host text node: they sit inside that text's own box and are not separate sibling controls.
fn is_inline_span(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|s| s.starts_with("#link-") || s.starts_with("#mark-"))
}

fn is_ancestor_path(anc: &str, desc: &str) -> bool {
    desc.strip_prefix(anc).is_some_and(|rest| rest.starts_with('/'))
}

// What the rules know about Ruwel's components: the next two functions, and the rule `stale-image`. All the rest reads only what
// Rune has for each element, so it works with any Rune tree (#410).

/// The element around a popup that Ruwel draws in the window: `ruwel::popup::layer_key`.
fn is_layer_root(e: &ElementInfo) -> bool {
    e.key.as_deref().is_some_and(|k| k.ends_with("__layer"))
        || e.path.rsplit('/').next().is_some_and(|s| s.ends_with("__layer"))
}

/// Whether the user typed what this shows, in the speed search of a list or tree (#494). It is no text field for Rune.
fn in_speed_search(e: &ElementInfo) -> bool {
    e.path.split('/').any(|s| super::derived_keys::has_suffix(s, super::derived_keys::SEARCH_INPUT))
}

fn is_interactive_control(e: &ElementInfo) -> bool {
    matches!(
        e.role,
        "button"
            | "toggle"
            | "swatch"
            | "sidebar-toggle"
            | "checkbox"
            | "switch"
            | "radio"
            | "segment"
            | "combobox"
            | "textbox"
            | "searchbox"
            | "slider"
            | "spinbutton"
            | "tab"
            | "link"
            | "menuitem"
            | "menuitemcheckbox"
            | "menuitemradio"
            | "option"
            | "treeitem"
    ) || (e.focusable && !e.scroll_axes[0] && !e.scroll_axes[1])
}

fn is_control_or_graphic(e: &ElementInfo, parent: Option<&ElementInfo>) -> bool {
    is_interactive_control(e)
        || matches!(
            e.role,
            "listitem"
                | "icon"
                | "image"
                | "img"
                | "separator"
                | "progressbar"
                | "meter"
                | "tooltip"
                | "dialog"
                | "alertdialog"
                | "menu"
        )
        || (e.key.is_some() && parent.is_some_and(is_layer_root))
}

fn candidate(e: &ElementInfo) -> bool {
    !e.exiting
        && !e.virtual_extent
        && !e.moving
        && !e.revealing
        && !is_inline_span(&e.path)
        && e.opacity > 0.01
        && e.rect[2] > 0.5
        && e.rect[3] > 0.5
}

fn has_visible_area(e: &ElementInfo) -> bool {
    e.visible[2] > 0.0 && e.visible[3] > 0.0
}

/// Laid-out `[width, height]` of `e`'s text in window points.
///
/// Uses [`ElementInfo::text_size`] from `Runtime::elements()`, falling back to
/// [`rune::text::measure`] with [`ElementInfo::text_style`] when a test builds a synthetic stub.
/// `e` with its `inset` and `text_size` at the scale it draws at.
fn drawn_metrics(mut e: ElementInfo) -> ElementInfo {
    let k = e.scale;
    e.inset = e.inset.map(|v| v * k);
    e.text_size = e.text_size.map(|[w, h]| [w * k, h * k]);
    e
}

pub fn laid_out_text_size(e: &ElementInfo) -> [f32; 2] {
    if let Some(sz) = e.text_size {
        return sz;
    }
    let Some(t) = e.text.as_deref() else { return [0.0, 0.0] };
    let inner_w = (e.rect[2] - e.inset[0] - e.inset[2]).max(0.0);
    let style = e.text_style.as_ref().map_or(TextStyle::new(13.0, 400.0), |s| {
        let family = if s.family.as_deref().is_some_and(|f| f.contains("Mono")) { rune::Family::Mono } else { rune::Family::Sans };
        TextStyle { family, line_height: s.line_height, tracking: s.tracking, ..TextStyle::new(s.size, s.weight) }
    });
    let (tw, th) = rune::text::measure(t, &[], style, e.wrap.then_some(inner_w));
    [tw * e.scale, th * e.scale]
}

/// The element's key (or last path segment), with its nearest keyed ancestor for context,
/// plus its first 48 characters of text.
pub fn name(e: &ElementInfo) -> String {
    let segs: Vec<&str> = e.path.split('/').collect();
    let last = segs.last().copied().unwrap_or("");
    let anc = segs[..segs.len().saturating_sub(1)].iter().rev().find(|s| !s.starts_with('#'));
    let base = match (e.key.as_deref(), anc) {
        (Some(k), _) => k.to_string(),
        (None, Some(a)) => format!("{a}/…/{last}"),
        (None, None) => last.to_string(),
    };
    match &e.text {
        Some(t) => format!("{base} {:?}", t.chars().take(48).collect::<String>()),
        None => base,
    }
}

/// A glob match where `*` matches any run of characters, including none. No other wildcards.
pub fn glob(pat: &str, s: &str) -> bool {
    match pat.split_once('*') {
        None => pat == s,
        Some((pre, rest)) => {
            let Some(tail) = s.strip_prefix(pre) else { return false };
            (0..=tail.len()).any(|i| tail.is_char_boundary(i) && glob(rest, &tail[i..]))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Fixture lint file (`out/rune/<fixture>/lint.json`)
// ---------------------------------------------------------------------------------------------

/// Encodes one fixture's per-frame violations as JSON for `out/rune/<fixture>/lint.json`.
pub fn frames_to_json(frames: &[(String, Vec<Violation>)]) -> Value {
    let mut map = Map::new();
    for (scene, vs) in frames {
        map.insert(scene.clone(), Value::Array(vs.iter().map(Violation::to_json).collect()));
    }
    json!({ "frames": map })
}

/// Decodes one fixture's `lint.json` into `scene -> violations`.
pub fn frames_from_json(v: &Value) -> Result<HashMap<String, Vec<Violation>>, String> {
    let frames = v
        .as_object()
        .and_then(|o| o.get("frames"))
        .and_then(Value::as_object)
        .ok_or("lint.json must have a \"frames\" object")?;
    let mut out = HashMap::with_capacity(frames.len());
    for (scene, arr) in frames {
        let list = arr.as_array().ok_or_else(|| format!("frame {scene:?} must be an array"))?;
        let vs: Result<Vec<Violation>, String> = list.iter().map(Violation::from_json).collect();
        out.insert(scene.clone(), vs?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Allowed findings (`parity/allowed_lint.json`)
// ---------------------------------------------------------------------------------------------

/// Which test suite owns and checks an allowance entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Fixture,
    Showcase,
    /// An app's own tests, through the `ruwel-test` crate, with a file of the app's.
    App,
}

impl Scope {
    pub fn name(self) -> &'static str {
        match self {
            Scope::Fixture => "fixture",
            Scope::Showcase => "showcase",
            Scope::App => "app",
        }
    }

    fn parse(s: &str) -> Option<Scope> {
        match s {
            "fixture" => Some(Scope::Fixture),
            "showcase" => Some(Scope::Showcase),
            "app" => Some(Scope::App),
            _ => None,
        }
    }
}

/// Which violation(s) an allowance entry covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintTarget {
    /// Exact fixture name when `scope == Scope::Fixture`; otherwise `None`.
    pub fixture: Option<String>,
    /// Scene or showcase frame pattern (`*` glob allowed). An app's entry has none, and gets `*`.
    pub scene: String,
    /// Element path pattern (`*` glob allowed), when constrained by path.
    pub path: Option<String>,
    /// Display-key pattern (`*` glob allowed), when constrained by key.
    pub key: Option<String>,
}

impl LintTarget {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(fx) = &self.fixture {
            m.insert("fixture".into(), json!(fx));
        }
        m.insert("scene".into(), json!(self.scene));
        if let Some(p) = &self.path {
            m.insert("path".into(), json!(p));
        }
        if let Some(k) = &self.key {
            m.insert("key".into(), json!(k));
        }
        Value::Object(m)
    }

    fn matches(&self, fixture: Option<&str>, scene: &str, v: &Violation) -> bool {
        if self.fixture.as_deref() != fixture {
            return false;
        }
        if !glob(&self.scene, scene) {
            return false;
        }
        if let Some(p) = &self.path && !glob(p, &v.path) {
            return false;
        }
        if let Some(k) = &self.key && !glob(k, &v.key) {
            return false;
        }
        true
    }
}

/// One entry in `parity/allowed_lint.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct AllowEntry {
    pub id: String,
    pub scope: Scope,
    pub rule: String,
    pub target: LintTarget,
    pub max_overflow_pt: Option<f64>,
    pub reason: String,
    pub owner: String,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_allowances(path: &std::path::Path) -> Result<Vec<AllowEntry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: cannot read: {e}", path.display()))?;
    parse_allowances(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn only_keys(o: &Map<String, Value>, allowed: &[&str], ctx: &str) -> Result<(), String> {
    match o.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(k) if allowed.is_empty() => Err(format!("{ctx}: unknown key {k:?} (expected an empty object {{}})")),
        Some(k) => Err(format!("{ctx}: unknown key {k:?} (expected one of: {})", allowed.join(", "))),
        None => Ok(()),
    }
}

fn req_str(o: &Map<String, Value>, key: &str, ctx: &str) -> Result<String, String> {
    match o.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(Value::String(_)) => Err(format!("{ctx}: {key:?} is empty")),
        Some(_) => Err(format!("{ctx}: {key:?} must be a string")),
        None => Err(format!("{ctx}: {key:?} is missing")),
    }
}

fn opt_str(o: &Map<String, Value>, key: &str, ctx: &str) -> Result<Option<String>, String> {
    match o.get(key) {
        None => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.clone())),
        Some(Value::String(_)) => Err(format!("{ctx}: {key:?} is empty")),
        Some(_) => Err(format!("{ctx}: {key:?} must be a string")),
    }
}

/// Parses and validates `parity/allowed_lint.json`.
pub fn parse_allowances(text: &str) -> Result<Vec<AllowEntry>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let top = v.as_object().ok_or("the top level must be an object with \"version\" and \"entries\"")?;
    only_keys(top, &["$comment", "version", "entries"], "the top level")?;
    if top.get("version") != Some(&json!(1)) {
        return Err("\"version\" must be 1".into());
    }
    let list = match top.get("entries") {
        Some(Value::Array(a)) => a,
        Some(_) => return Err("\"entries\" must be an array".into()),
        None => return Err("\"entries\" is missing".into()),
    };
    let mut out: Vec<AllowEntry> = Vec::with_capacity(list.len());
    for (i, raw) in list.iter().enumerate() {
        let ctx = format!("entry {}", i + 1);
        let o = raw.as_object().ok_or(format!("{ctx}: must be an object"))?;
        let id = req_str(o, "id", &ctx)?;
        if !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(format!("{ctx}: \"id\" {id:?} must use only a-z, 0-9 and '-'"));
        }
        if out.iter().any(|x| x.id == id) {
            return Err(format!("id {id:?} is used twice"));
        }
        let ctx = format!("entry {} ({id})", i + 1);
        only_keys(o, &["id", "scope", "rule", "target", "allow", "reason", "owner"], &ctx)?;
        let scope_s = req_str(o, "scope", &ctx)?;
        let scope = Scope::parse(&scope_s).ok_or(format!("{ctx}: \"scope\" {scope_s:?} must be \"fixture\", \"showcase\" or \"app\""))?;
        let rule = req_str(o, "rule", &ctx)?;
        if !RULES.contains(&rule.as_str()) {
            return Err(format!("{ctx}: \"rule\" {rule:?} must be one of: {}", RULES.join(", ")));
        }
        let t_ctx = format!("{ctx}, target");
        let t = o.get("target").and_then(Value::as_object).ok_or(format!("{t_ctx}: must be an object"))?;
        let fixture = match scope {
            Scope::Fixture => {
                only_keys(t, &["fixture", "scene", "path", "key"], &t_ctx)?;
                let fx = req_str(t, "fixture", &t_ctx)?;
                if fx.contains('*') {
                    return Err(format!("{t_ctx}: \"fixture\" {fx:?} must name one fixture without '*'"));
                }
                Some(fx)
            }
            Scope::Showcase => {
                only_keys(t, &["scene", "path", "key"], &t_ctx)?;
                None
            }
            Scope::App => {
                only_keys(t, &["path", "key"], &t_ctx)?;
                None
            }
        };
        let scene = if scope == Scope::App { "*".to_owned() } else { req_str(t, "scene", &t_ctx)? };
        let path = opt_str(t, "path", &t_ctx)?;
        let key = opt_str(t, "key", &t_ctx)?;
        if path.is_none() && key.is_none() {
            return Err(format!("{t_ctx}: must specify \"path\", \"key\" or both"));
        }
        let target = LintTarget { fixture, scene, path, key };
        if let Some(other) = out.iter().find(|x| x.scope == scope && x.rule == rule && x.target == target) {
            return Err(format!("{ctx}: same rule and target as entry {:?}; merge them", other.id));
        }

        let a_ctx = format!("{ctx}, allow");
        let a = o.get("allow").and_then(Value::as_object).ok_or(format!("{a_ctx}: must be an object"))?;
        let max_overflow_pt = if BOOLEAN_RULES.contains(&rule.as_str()) {
            only_keys(a, &[], &a_ctx)?;
            None
        } else {
            only_keys(a, &["max_overflow_pt"], &a_ctx)?;
            Some(
                a.get("max_overflow_pt")
                    .and_then(Value::as_f64)
                    .filter(|&x| x > 0.0)
                    .ok_or(format!("{a_ctx}: \"max_overflow_pt\" must be a number > 0"))?,
            )
        };

        let reason = req_str(o, "reason", &ctx)?;
        if reason.contains('\n') {
            return Err(format!("{ctx}: \"reason\" must be one line"));
        }
        let owner = req_str(o, "owner", &ctx)?;
        let owner_ok = match owner.split_once('#') {
            Some((repo, n)) => {
                !n.is_empty()
                    && n.chars().all(|c| c.is_ascii_digit())
                    && (repo.is_empty() || repo.split('/').count() == 2 && repo.split('/').all(|p| !p.is_empty()))
            }
            None => false,
        };
        // An app may track its issues anywhere, so its owner is any text.
        if !owner_ok && scope != Scope::App {
            return Err(format!("{ctx}: \"owner\" {owner:?} must be an issue reference such as \"#2\" or \"anomalyco/rune#107\""));
        }
        out.push(AllowEntry { id, scope, rule, target, max_overflow_pt, reason, owner });
    }
    Ok(out)
}

/// The share of a limit that an allowance may leave unused. An entry whose largest measured value
/// is under `limit * (1 - LOOSE_SHARE)` is loose and fails, so a limit comes down after a fix and
/// cannot hide a new divergence under it. The same share applies to `max` in
/// the files of `parity/allowed/` and to `max_overflow_pt` here. docs/PARITY_HARNESS.md explains
/// the value.
pub const LOOSE_SHARE: f64 = 0.2;

/// Whether a limit is loose for `measured`, the largest value among the checks that its entry
/// covers: under `limit * (1 - LOOSE_SHARE)`. A limit of 0 is never loose.
pub fn is_loose(limit: f64, measured: f64) -> bool {
    limit > 0.0 && measured < limit * (1.0 - LOOSE_SHARE)
}

/// The status of an applied entry whose limit is loose.
pub fn loose_status(key: &str, limit: f64, measured: f64) -> String {
    format!(
        "loose: measured {measured} under limit {limit} (less than {}% of it); lower {key} to the measured value",
        ((1.0 - LOOSE_SHARE) * 100.0).round()
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Applied,
    Insufficient,
}

/// The result of judging one [`Violation`] against [`LintLedger`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintVerdict {
    pub ok: bool,
    pub allowed_by: Option<String>,
}

/// Judges violations for one [`Scope`] against `parity/allowed_lint.json` and checks that every
/// entry in that scope applied without being exceeded.
pub struct LintLedger {
    entries: Vec<AllowEntry>,
    /// Each use: how the entry was used, where, and the violation's overflow in points.
    uses: Vec<Vec<(Use, String, f64)>>,
}

impl LintLedger {
    pub fn new(all: &[AllowEntry], scope: Scope) -> Self {
        let entries: Vec<AllowEntry> = all.iter().filter(|e| e.scope == scope).cloned().collect();
        let uses = vec![Vec::new(); entries.len()];
        Self { entries, uses }
    }

    pub fn judge(&mut self, fixture: Option<&str>, scene: &str, v: &Violation) -> LintVerdict {
        let Some(i) = self.entries.iter().position(|e| e.rule == v.rule && e.target.matches(fixture, scene, v)) else {
            return LintVerdict { ok: false, allowed_by: None };
        };
        let e = &self.entries[i];
        let where_ = match fixture {
            Some(fx) => format!("{fx}/{scene} {}", v.path),
            None => format!("{scene} {}", v.path),
        };
        let fits = match e.max_overflow_pt {
            Some(max_pt) => (v.overflow_pt as f64) <= max_pt,
            None => true,
        };
        let overflow = v.overflow_pt as f64;
        if fits {
            self.uses[i].push((Use::Applied, where_, overflow));
            LintVerdict { ok: true, allowed_by: Some(e.id.clone()) }
        } else {
            self.uses[i].push((Use::Insufficient, where_, overflow));
            LintVerdict { ok: false, allowed_by: None }
        }
    }

    /// One report item per entry in this ledger's scope. Only an entry that applied, was never
    /// exceeded and is not loose has `"ok": true`. `measured_overflow_pt` is the largest overflow
    /// among the violations the entry covered.
    pub fn report(&self) -> Vec<Value> {
        self.entries
            .iter()
            .zip(&self.uses)
            .map(|(e, uses)| {
                let has = |u: Use| uses.iter().any(|(x, ..)| *x == u);
                let measured = uses.iter().map(|(.., o)| *o).reduce(f64::max);
                let (ok, status) = if has(Use::Insufficient) {
                    (false, "insufficient: a matching violation exceeded max_overflow_pt; inspect it and fix or update the allowance".to_string())
                } else if has(Use::Applied) {
                    match (e.max_overflow_pt, measured) {
                        (Some(max_pt), Some(m)) if is_loose(max_pt, m) => (false, loose_status("max_overflow_pt", max_pt, m)),
                        _ => (true, "applied".to_string()),
                    }
                } else {
                    (false, "stale: matched no violation in this run; remove it or fix its target".to_string())
                };
                let mut at: Vec<&str> = uses.iter().map(|(_, t, _)| t.as_str()).collect();
                at.dedup();
                let allow = match e.max_overflow_pt {
                    Some(max_pt) => json!({ "max_overflow_pt": max_pt }),
                    None => json!({}),
                };
                json!({
                    "id": e.id,
                    "scope": e.scope.name(),
                    "rule": e.rule,
                    "target": e.target.to_json(),
                    "allow": allow,
                    "reason": e.reason,
                    "owner": e.owner,
                    "ok": ok,
                    "status": status,
                    "measured_overflow_pt": if e.max_overflow_pt.is_some() { json!(measured) } else { Value::Null },
                    "at": at,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Color, Cx, El, Env, ScrollSpec, col, el, row, text};

    const VIEW: (f32, f32) = (320.0, 200.0);

    fn run_view(view: fn(&(), &mut Cx<()>) -> El, size: (f32, f32)) -> Vec<Violation> {
        let mut rt = crate::ruwel::fonts::runtime((), view, size, Env::new(false, 2.0));
        rt.frame(0.0);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        lint(&rt.elements(), size)
    }

    fn count_rule(vs: &[Violation], rule: &str) -> usize {
        vs.iter().filter(|v| v.rule == rule).count()
    }

    // 0. ElementInfo patch contract ---------------------------------------------------------------

    #[test]
    fn element_info_stub_and_fields_match_runtime_elements() {
        let mut rt = rune::Runtime::new((), |_: &(), _: &mut Cx<()>| -> El { el().key("send") }, (100.0, 100.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let real = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("send")).unwrap();
        let stub = ElementInfo { rect: real.rect, target: real.target, visible: real.visible, path: real.path.clone(), ..ElementInfo::stub("send") };
        assert_eq!(format!("{stub:?}"), format!("{real:?}"));
    }

    // 1. text-overflow ----------------------------------------------------------------------------

    #[test]
    fn text_overflow_flags_unwrapped_line_and_passes_when_wrapped() {
        const MSG: &str = "Open windows close, and anything not saved in this session may be lost.";
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().key("card").w(160.0).child(text(MSG).key("body")))
        }
        fn fixed(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().key("card").w(160.0).child(text(MSG).key("body").wrap()))
        }
        let bad = run_view(broken, VIEW);
        assert!(count_rule(&bad, "text-overflow") > 0, "expected text-overflow on unwrapped card copy, got {bad:?}");
        assert_eq!(bad[0].element_key.as_deref(), Some("body"));
        assert_eq!(count_rule(&run_view(fixed, VIEW), "text-overflow"), 0);
    }

    #[test]
    fn text_overflow_catches_222pt_body_label_across_narrow_boxes_rows_and_short_heights() {
        // Inter 13 pt label whose laid-out width at 2x scale is ~222 pt and height is 15.5 pt.
        const LABEL: &str = "Open files stay visible in the sidebar.";
        let run_once = |view: fn(&(), &mut Cx<()>) -> El| run_view(view, (400.0, 200.0));

        // Measure the exact laid-out width and height through Runtime::elements() at 2x scale.
        fn probe(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().items_start().child(text(LABEL).key("lbl").font(body).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content))
        }
        let mut rt = crate::ruwel::fonts::runtime((), probe, (400.0, 200.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let lbl = els.iter().find(|e| e.key.as_deref() == Some("lbl")).expect("probe label");
        let [tw, th] = lbl.text_size.expect("Runtime::elements() populates text_size");
        assert!((219.0..=225.0).contains(&tw), "expected ~222pt Inter 13pt label, got {tw}pt");
        assert!((15.0..=16.0).contains(&th), "expected ~15.5pt Inter 13pt height, got {th}pt");

        // Cases 1-4: lone ~222 pt label in 189 pt, 160 pt, 150 pt and 60 pt boxes, both stretched
        // (`col().w(w)`) and left-aligned (`col().w(w).items_start()`), reports true point excess.
        fn box_189(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(189.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
        }
        fn box_160(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(160.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
        }
        fn box_150(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(150.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
        }
        fn box_60(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(60.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
        }
        fn box_189_start(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(189.0).items_start().child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
        }
        for (box_w, view) in [
            (189.0_f32, box_189 as fn(&(), &mut Cx<()>) -> El),
            (160.0, box_160),
            (150.0, box_150),
            (60.0, box_60),
            (189.0, box_189_start),
        ] {
            let vs = run_once(view);
            let v = vs.iter().find(|v| v.rule == "text-overflow" && v.element_key.as_deref() == Some("lbl"))
                .unwrap_or_else(|| panic!("expected text-overflow in {box_w}pt box, got {vs:?}"));
            let expected = tw - box_w;
            assert!(
                (v.overflow_pt - expected).abs() <= 0.5,
                "box {box_w}pt: expected overflow_pt ~{expected:.1}pt, got {:.2}pt ({v:?})",
                v.overflow_pt
            );
        }

        // Case 5: ~222 pt label in a row next to a 40 pt control, 15% too narrow (223 pt row).
        // Caught both when the label refuses to shrink (pushing its neighbour out) and when it
        // shrinks without `.truncate()`; clean when `.truncate()` is set.
        fn row_unshrunk(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(
                row().w(223.0)
                    .child(text(LABEL).key("lbl").font(body).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content))
                    .child(el().key("chip").w(40.0).h(16.0).fill(Color::WHITE)),
            )
        }
        fn row_shrunk_no_truncate(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(
                row().w(223.0)
                    .child(text(LABEL).key("lbl").font(body).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).grow(1.0).min_w(0.0))
                    .child(el().key("chip").w(40.0).h(16.0).fill(Color::WHITE)),
            )
        }
        fn row_truncated(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(
                row().w(223.0)
                    .child(text(LABEL).key("lbl").font(body).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).truncate().grow(1.0).min_w(0.0))
                    .child(el().key("chip").w(40.0).h(16.0).fill(Color::WHITE)),
            )
        }
        for (tag, view) in [("unshrunk", row_unshrunk as fn(&(), &mut Cx<()>) -> El), ("shrunk", row_shrunk_no_truncate)] {
            let vs = run_once(view);
            let v = vs.iter().find(|v| v.rule == "text-overflow" && v.element_key.as_deref() == Some("lbl"))
                .unwrap_or_else(|| panic!("expected text-overflow on {tag} row label, got {vs:?}"));
            let expected = (tw + 40.0) - 223.0;
            assert!(
                (v.overflow_pt - expected).abs() <= 0.5,
                "{tag} row: expected overflow_pt ~{expected:.1}pt, got {:.2}pt ({v:?})",
                v.overflow_pt
            );
        }
        assert_eq!(run_once(row_truncated), Vec::new(), "truncated row label must pass cleanly");

        // Case 6: label in a 6 pt tall unclipped box (fixed on the text or on its parent).
        fn short_self(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().items_start().child(text(LABEL).key("lbl").font(body).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).h(6.0))
        }
        fn short_parent(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(col().h(6.0).items_start().child(text(LABEL).key("lbl").font(body).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
        }
        for (tag, view) in [("self h(6)", short_self as fn(&(), &mut Cx<()>) -> El), ("parent h(6)", short_parent)] {
            let vs = run_once(view);
            let v = vs.iter().find(|v| v.rule == "text-overflow" && v.element_key.as_deref() == Some("lbl"))
                .unwrap_or_else(|| panic!("expected vertical text-overflow on {tag}, got {vs:?}"));
            let expected = th - 6.0;
            assert!(
                (v.overflow_pt - expected).abs() <= 0.5,
                "{tag}: expected vertical overflow_pt ~{expected:.1}pt, got {:.2}pt ({v:?})",
                v.overflow_pt
            );
        }
    }

    #[test]
    fn text_overflow_ignores_body_text_stretched_to_row_height_but_catches_h1_at_same_height() {
        fn body_stretched(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(row().h(24.0).pl(8.0).pr(8.0).child(text("Three").font(body).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)))
        }
        fn h1_narrow(_: &(), _: &mut Cx<()>) -> El {
            let h1 = crate::ruwel::Theme::light().typography.h1_text_style.to_rune();
            col().child(row().w(90.0).h(24.0).child(text("Heading copy").key("h1").font(h1).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).grow(1.0).min_w(0.0)))
        }
        assert_eq!(count_rule(&run_view(body_stretched, VIEW), "text-overflow"), 0);
        let vs = run_view(h1_narrow, VIEW);
        assert!(vs.iter().any(|v| v.rule == "text-overflow" && v.element_key.as_deref() == Some("h1")), "expected H1 overflow in 90pt box, got {vs:?}");
    }

    // 2. clip -------------------------------------------------------------------------------------

    #[test]
    fn clip_flags_sliced_text_at_rest_and_passes_when_container_fits() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                col().key("pill").w(160.0).h(10.0).clip_rounded(4.0)
                    .child(text("Clipped status").key("status").h(20.0)),
            )
        }
        fn fixed(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                col().key("pill").w(160.0).h(24.0).clip_rounded(4.0)
                    .child(text("Clipped status").key("status").h(20.0)),
            )
        }
        let bad = run_view(broken, VIEW);
        assert!(count_rule(&bad, "clip") > 0, "expected clip when 20pt text sits in a 10pt non-scrolling clipped box, got {bad:?}");
        assert_eq!(count_rule(&run_view(fixed, VIEW), "clip"), 0);
    }

    /// An animated section cuts its content on purpose while it moves (#694), and is reported like
    /// any other clip when it cuts it at rest, as one given less than its content's height does.
    #[test]
    fn clip_skips_an_animated_section_only_while_it_moves() {
        use crate::ruwel::{AnimatedSectionState, animated_section};
        fn section(state: &AnimatedSectionState, height: f32) -> El {
            col().children(animated_section(state, "section", 2.0, height, col().key("content").child(text("Write verbose logs").key("label").h(24.0))))
        }
        fn part_way(open: bool) -> AnimatedSectionState {
            let mut st = AnimatedSectionState::new(!open);
            st.set(open);
            for i in 0..8 { st.poll(f64::from(i) * 0.016); }
            assert!(st.shown() > 0.1 && st.shown() < 0.9, "part way: {}", st.shown());
            st
        }
        fn opening(_: &(), _: &mut Cx<()>) -> El { section(&part_way(true), 24.0) }
        fn closing(_: &(), _: &mut Cx<()>) -> El { section(&part_way(false), 24.0) }
        fn open(_: &(), _: &mut Cx<()>) -> El { section(&AnimatedSectionState::new(true), 24.0) }
        fn cut_at_rest(_: &(), _: &mut Cx<()>) -> El { section(&AnimatedSectionState::new(true), 10.0) }
        for (tag, view) in [("opening", opening as fn(&(), &mut Cx<()>) -> El), ("closing", closing), ("open", open)] {
            assert_eq!(run_view(view, VIEW), Vec::new(), "{tag}");
        }
        assert!(count_rule(&run_view(cut_at_rest, VIEW), "clip") > 0, "a section at rest shorter than its content must trigger clip");
    }

    #[test]
    fn clip_exempts_scroll_axes_at_rest_and_catches_perpendicular_or_nested_clips() {
        fn vscroll_peek(_: &(), _: &mut Cx<()>) -> El {
            let mut rows = col();
            for i in 0..6 {
                rows = rows.child(text(format!("Row {i}")).h(18.0));
            }
            col().child(col().key("vlist").w(120.0).h(60.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
        }
        fn hscroll_peek(_: &(), _: &mut Cx<()>) -> El {
            let mut cols = row().gap(8.0);
            for i in 0..6 {
                cols = cols.child(text(format!("Column {i}")));
            }
            col().child(row().key("hlist").w(140.0).h(28.0).scroll_x().child(cols))
        }
        fn vscroll_horizontal_cut(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                col().key("vlist").w(60.0).h(60.0).items_start().scroll(ScrollSpec { stick_bottom: false })
                    .child(text("Wide row clipped sideways").key("wide")),
            )
        }
        fn nested_non_scrolling_clip_inside_vscroll(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                col().key("vlist").w(160.0).h(80.0).scroll(ScrollSpec { stick_bottom: false })
                    .child(col().key("pill").w(140.0).h(8.0).clip_rounded(4.0).child(text("Sliced badge").key("badge").h(18.0))),
            )
        }
        fn flush_rounded_frame_around_vscroll(_: &(), _: &mut Cx<()>) -> El {
            let mut rows = col();
            for i in 0..8 {
                rows = rows.child(text(format!("Month {i}")).h(18.0));
            }
            col().child(
                col().w(160.0).clip_rounded(8.0)
                    .child(col().w_full().h(60.0).scroll(ScrollSpec { stick_bottom: false }).child(rows)),
            )
        }
        fn shorter_outer_clip_around_vscroll(_: &(), _: &mut Cx<()>) -> El {
            let mut rows = col();
            for i in 0..8 {
                rows = rows.child(text(format!("Month {i}")).h(18.0));
            }
            col().child(
                col().w(160.0).h(48.0).clip_rounded(8.0)
                    .child(col().w_full().h(80.0).scroll(ScrollSpec { stick_bottom: false }).child(rows)),
            )
        }
        assert_eq!(count_rule(&run_view(vscroll_peek, VIEW), "clip"), 0, "vertical scroll peek at rest must not trigger clip");
        assert_eq!(count_rule(&run_view(hscroll_peek, VIEW), "clip"), 0, "horizontal scroll peek at rest must not trigger clip");
        assert_eq!(count_rule(&run_view(flush_rounded_frame_around_vscroll, VIEW), "clip"), 0, "rounded popup frame flush around scroll viewport must not trigger clip");
        assert!(count_rule(&run_view(vscroll_horizontal_cut, VIEW), "clip") > 0, "vertical scroll cutting horizontally must trigger clip");
        assert!(count_rule(&run_view(nested_non_scrolling_clip_inside_vscroll, VIEW), "clip") > 0, "non-scrolling clip inside scroll pane must trigger clip");
        assert!(count_rule(&run_view(shorter_outer_clip_around_vscroll, VIEW), "clip") > 0, "outer clip shorter than inner scroll viewport must trigger clip");
    }

    #[test]
    fn clip_ignores_scrolled_container() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            let mut rows = col();
            for i in 0..10 {
                rows = rows.child(text(format!("Row {i}")).h(24.0));
            }
            col().child(col().key("list").w(120.0).h(60.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
        }
        let mut rt = crate::ruwel::fonts::runtime((), view, VIEW, Env::new(false, 2.0));
        rt.frame(0.0);
        rt.pointer_move(40.0, 30.0);
        rt.wheel_xy(40.0, 30.0, 0.0, -30.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let vs = lint(&rt.elements(), VIEW);
        assert_eq!(count_rule(&vs, "clip"), 0, "content clipped along a scroll viewport's axis must not trigger clip: {vs:?}");
    }

    // 3. escape -----------------------------------------------------------------------------------

    #[test]
    fn escape_flags_wide_child_leaving_parent_and_passes_when_parent_fits() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().key("card").w(100.0).h(40.0).child(el().key("bar").w(180.0).h(16.0).fill(Color::WHITE)))
        }
        fn fixed(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().key("card").w(180.0).h(40.0).child(el().key("bar").w(180.0).h(16.0).fill(Color::WHITE)))
        }
        let bad = run_view(broken, VIEW);
        assert!(count_rule(&bad, "escape") > 0, "expected escape when 180pt filled bar sits in 100pt unclipped card, got {bad:?}");
        assert_eq!(count_rule(&run_view(fixed, VIEW), "escape"), 0);
    }

    // 4. offscreen --------------------------------------------------------------------------------

    #[test]
    fn offscreen_flags_control_past_window_edge_and_passes_when_window_fits() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            row().gap(16.0).pl(16.0).pt(16.0).child(el().w(240.0).h(28.0)).child(
                el().key("close").role("button").w(80.0).h(28.0).fill(Color::WHITE),
            )
        }
        let narrow = run_view(view, (300.0, 120.0));
        assert!(count_rule(&narrow, "offscreen") > 0, "expected offscreen at 300pt window width, got {narrow:?}");
        let wide = run_view(view, (400.0, 120.0));
        assert_eq!(count_rule(&wide, "offscreen"), 0);
    }

    /// A native popup is a window of its own (`ruwel::popup`): it may lie past the window's edge,
    /// and its text past every element of the window around it, without a finding. The same panel
    /// outside a native popup is offscreen.
    #[test]
    fn a_native_popup_past_the_windows_edge_is_not_offscreen() {
        fn panel(native: bool) -> El {
            let body = el().key("tip").role("button").h(28.0).fill(Color::WHITE)
                .child(rune::text("A tooltip wider than the window it belongs to").key("tip_text"));
            let root = if native { el().native_popup("tip") } else { el() };
            el().w_full().h_full().child(root.absolute(150.0, 100.0).child(body))
        }
        fn native(_: &(), _: &mut Cx<()>) -> El { panel(true) }
        fn in_window(_: &(), _: &mut Cx<()>) -> El { panel(false) }
        let vs = run_view(native, (200.0, 120.0));
        assert!(vs.iter().all(|v| !matches!(v.rule.as_str(), "offscreen" | "escape" | "text-overflow")), "{vs:?}");
        assert!(count_rule(&run_view(in_window, (200.0, 120.0)), "offscreen") > 0);
    }

    // 5. text-overlap -----------------------------------------------------------------------------

    #[test]
    fn text_overlap_flags_colliding_sibling_texts_and_passes_when_separated() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                el().key("slot")
                    .w(160.0)
                    .h(24.0)
                    .child(text("Field label").key("a").absolute(0.0, 0.0))
                    .child(text("Selected value").key("b").absolute(12.0, 0.0)),
            )
        }
        fn fixed(_: &(), _: &mut Cx<()>) -> El {
            col().child(row().key("slot").gap(8.0).child(text("Field label").key("a")).child(text("Selected value").key("b")))
        }
        let bad = run_view(broken, VIEW);
        assert!(count_rule(&bad, "text-overlap") > 0, "expected text-overlap on colliding absolute texts, got {bad:?}");
        assert_eq!(count_rule(&run_view(fixed, VIEW), "text-overlap"), 0);
    }

    /// A text set in another's lines (`El::inline`) lies inside it by design, and a space before an
    /// element set at the end of a text is not trailing. A text alone that ends in a space still is.
    #[test]
    fn texts_set_in_a_texts_lines_neither_overlap_it_nor_make_its_space_trailing() {
        fn inline(_: &(), _: &mut Cx<()>) -> El {
            col().child(rune::rich("Run or read the guide ", vec![]).key("para").w(300.0)
                .inline(4, rune::InlineBox::new(60.0, 16.0).align(rune::InlineAlign::TextCenter), el().child(text("code").key("code")))
                .inline(22, rune::InlineBox::new(13.0, 13.0).align(rune::InlineAlign::TextCenter), el().key("arrow")))
        }
        fn trailing(_: &(), _: &mut Cx<()>) -> El { col().child(text("Run ").key("para")) }
        let v = run_view(inline, VIEW);
        assert_eq!((count_rule(&v, "text-overlap"), count_rule(&v, "text-hygiene")), (0, 0), "{v:?}");
        assert_eq!(count_rule(&run_view(trailing, VIEW), "text-hygiene"), 1);
    }

    // Inline span filtering & allowances ----------------------------------------------------------

    #[test]
    fn inline_mark_spans_are_ignored() {
        assert!(is_inline_span("root/item/#mark-0"));
        assert!(is_inline_span("root/banner/#link-0"));
        assert!(!is_inline_span("root/item/#0"));
    }

    #[test]
    fn glob_matches() {
        assert!(glob("tab-*", "tab-settings"));
        assert!(glob("*", "x"));
        assert!(glob("*", ""));
        assert!(glob("a*c*e", "abcde"));
        assert!(glob("row-*/*", "row-3/…/#2 \"Name\""));
        assert!(!glob("a*z", "abc"));
        assert!(!glob("abc", "abcd"));
    }

    #[test]
    fn ledger_tracks_applied_stale_and_insufficient_entries() {
        let src = r##"{
            "version": 1,
            "entries": [
                {
                    "id": "sliders-zero-cap-overhang",
                    "scope": "fixture",
                    "rule": "escape",
                    "target": { "fixture": "sliders", "scene": "real_sl_*", "key": "sl_fill" },
                    "allow": { "max_overflow_pt": 2.0 },
                    "reason": "Slider cap overhangs left edge by 2 pt at value 0.",
                    "owner": "#278"
                },
                {
                    "id": "unused-entry",
                    "scope": "fixture",
                    "rule": "escape",
                    "target": { "fixture": "buttons", "scene": "normal", "key": "ok" },
                    "allow": { "max_overflow_pt": 4.0 },
                    "reason": "Stale test entry.",
                    "owner": "#278"
                }
            ]
        }"##;
        let entries = parse_allowances(src).unwrap();
        let mut ledger = LintLedger::new(&entries, Scope::Fixture);
        let v_ok = Violation {
            rule: "escape".into(),
            element_key: Some("sl_fill".into()),
            key: "sl_fill".into(),
            path: "#0/#0/#0/#1/sl_fill".into(),
            text: None,
            overflow_pt: 2.0,
            detail: "2.0pt outside parent".into(),
        };
        let verdict = ledger.judge(Some("sliders"), "real_sl_home", &v_ok);
        assert!(verdict.ok);
        assert_eq!(verdict.allowed_by.as_deref(), Some("sliders-zero-cap-overhang"));

        let rep = ledger.report();
        assert_eq!(rep[0]["ok"], json!(true));
        assert_eq!(rep[0]["status"], json!("applied"));
        assert_eq!(rep[1]["ok"], json!(false));
        assert!(rep[1]["status"].as_str().unwrap().starts_with("stale:"));

        // Exceeding max_overflow_pt fails both the violation and the ledger report.
        let mut ledger2 = LintLedger::new(&entries, Scope::Fixture);
        let v_too_big = Violation { overflow_pt: 3.0, ..v_ok };
        assert!(!ledger2.judge(Some("sliders"), "real_sl_home", &v_too_big).ok);
        let rep2 = ledger2.report();
        assert_eq!(rep2[0]["ok"], json!(false));
        assert!(rep2[0]["status"].as_str().unwrap().starts_with("insufficient:"));
    }

    /// An entry whose largest covered overflow is under 80% of `max_overflow_pt` is loose and
    /// fails; at 80% or more it applies. Only violations of the entry's own rule count.
    #[test]
    fn ledger_fails_a_loose_limit() {
        let src = r##"{"version":1,"entries":[{"id":"cap","scope":"fixture","rule":"escape",
            "target":{"fixture":"sliders","scene":"*","key":"sl_fill"},"allow":{"max_overflow_pt":2.0},"reason":"r","owner":"#365"}]}"##;
        let entries = parse_allowances(src).unwrap();
        let v = |rule: &str, overflow_pt: f32| Violation {
            rule: rule.into(),
            element_key: Some("sl_fill".into()),
            key: "sl_fill".into(),
            path: "#0/sl_fill".into(),
            text: None,
            overflow_pt,
            detail: String::new(),
        };
        let report = |vs: &[Violation]| {
            let mut ledger = LintLedger::new(&entries, Scope::Fixture);
            for x in vs {
                ledger.judge(Some("sliders"), "normal", x);
            }
            ledger.report().remove(0)
        };
        // 1.5 of 2.0 is 75%: loose, with the measured value and the limit in the status.
        let r = report(&[v("escape", 1.5), v("escape", 0.5)]);
        assert_eq!(r["ok"], json!(false), "{r}");
        assert_eq!(r["status"].as_str().unwrap().split(';').next().unwrap(), "loose: measured 1.5 under limit 2 (less than 80% of it)");
        assert_eq!(r["measured_overflow_pt"], json!(1.5));
        // The largest covered value counts: 1.6 is 80%, so the entry fits.
        let r = report(&[v("escape", 0.5), v("escape", 1.6)]);
        assert_eq!((r["ok"].clone(), r["status"].clone()), (json!(true), json!("applied")), "{r}");
        // A violation of another rule on the same element is not the entry's, so it neither
        // applies the entry nor counts towards its measured value.
        let r = report(&[v("escape", 1.5), v("clip", 2.0)]);
        assert!(r["status"].as_str().unwrap().starts_with("loose:"), "{r}");
        // An insufficient entry still fails as insufficient.
        let r = report(&[v("escape", 3.0)]);
        assert!(r["status"].as_str().unwrap().starts_with("insufficient:"), "{r}");
        // A limit of 0 is never loose, and nothing measured is stale, not loose.
        assert!(!is_loose(0.0, 0.0));
        assert!(report(&[])["status"].as_str().unwrap().starts_with("stale:"));
    }

    #[test]
    fn parser_rejects_bad_owner_reason_and_wildcard_fixture() {
        let bad_owner = r#"{"version":1,"entries":[{"id":"a","scope":"fixture","rule":"clip","target":{"fixture":"x","scene":"normal","key":"k"},"allow":{"max_overflow_pt":2},"reason":"ok","owner":"278"}]}"#;
        assert!(parse_allowances(bad_owner).is_err());
        let wild_fx = r##"{"version":1,"entries":[{"id":"a","scope":"fixture","rule":"clip","target":{"fixture":"scroll_*","scene":"normal","key":"k"},"allow":{"max_overflow_pt":2},"reason":"ok","owner":"#278"}]}"##;
        assert!(parse_allowances(wild_fx).is_err());
        let empty_reason = r##"{"version":1,"entries":[{"id":"a","scope":"showcase","rule":"clip","target":{"scene":"*","key":"k"},"allow":{"max_overflow_pt":2},"reason":"   ","owner":"#278"}]}"##;
        assert!(parse_allowances(empty_reason).is_err());
    }

    // #310: six geometric blind spots in the five tree rules -------------------------------------

    #[test]
    fn clip_catches_completely_clipped_elements_on_both_edges_while_skipping_scrolled_out_rows() {
        fn right_cut(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                row().key("pill").w(100.0).h(24.0).clip_rounded(4.0)
                    .child(el().w(110.0).h(24.0))
                    .child(text("Hidden").key("lbl").w(40.0).h(20.0)),
            )
        }
        fn left_cut(_: &(), _: &mut Cx<()>) -> El {
            col().pl(100.0).child(
                el().key("pill").w(50.0).h(24.0).clip_rounded(4.0)
                    .child(text("Left").key("lbl").w(40.0).h(20.0).absolute(-60.0, 0.0)),
            )
        }
        fn scrolled_list(_: &(), _: &mut Cx<()>) -> El {
            let mut rows = col();
            for i in 0..12 {
                rows = rows.child(text(format!("Row {i}")).key(format!("r{i}")).h(24.0));
            }
            col().child(col().key("vlist").w(140.0).h(60.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
        }

        let r_vs = run_view(right_cut, VIEW);
        let r_clip = r_vs.iter().find(|v| v.rule == "clip" && v.element_key.as_deref() == Some("lbl"))
            .unwrap_or_else(|| panic!("expected clip on 100% right-clipped label, got {r_vs:?}"));
        assert!((r_clip.overflow_pt - 40.0).abs() <= 0.5, "expected 40pt cut, got {r_clip:?}");
        assert_eq!(count_rule(&r_vs, "text-overflow"), 0, "completely clipped label should report clip once: {r_vs:?}");

        let l_vs = run_view(left_cut, VIEW);
        let l_clip = l_vs.iter().find(|v| v.rule == "clip" && v.element_key.as_deref() == Some("lbl"))
            .unwrap_or_else(|| panic!("expected clip on 100% left-clipped label, got {l_vs:?}"));
        assert!((l_clip.overflow_pt - 40.0).abs() <= 0.5, "left 100% cut clamps to element width (40pt), got {l_clip:?}");

        assert_eq!(run_view(scrolled_list, VIEW), Vec::new(), "rows scrolled out of a scroll viewport must stay clean");
    }

    #[test]
    fn clip_and_offscreen_catch_chopped_controls_and_window_edge_clips_without_false_positives() {
        fn chopped_button(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                row().w(50.0).h(28.0).clip_rounded(4.0)
                    .child(el().key("save").role("button").w(90.0).h(28.0).fill(Color::WHITE)),
            )
        }
        fn interior_clip_hides_offscreen_child(_: &(), _: &mut Cx<()>) -> El {
            col().pl(20.0).child(
                el().key("pill").w(100.0).h(28.0).clip_rounded(4.0)
                    .child(el().key("far_right").role("button").w(40.0).h(28.0).fill(Color::WHITE).absolute(320.0, 0.0))
                    .child(el().key("far_left").role("button").w(40.0).h(28.0).fill(Color::WHITE).absolute(-100.0, 0.0)),
            )
        }
        fn root_clip_masks_offscreen(_: &(), _: &mut Cx<()>) -> El {
            row().w(320.0).h(200.0).clip_rounded(0.0)
                .child(el().w(280.0).h(28.0))
                .child(el().key("edge_btn").role("button").w(80.0).h(28.0).fill(Color::WHITE))
        }
        fn negative_in_root_clip(_: &(), _: &mut Cx<()>) -> El {
            el().w(320.0).h(200.0).clip_rounded(0.0)
                .child(el().key("left_btn").role("button").w(60.0).h(28.0).fill(Color::WHITE).absolute(-80.0, 10.0))
        }

        let pill_vs = run_view(chopped_button, VIEW);
        assert!(pill_vs.iter().any(|v| v.rule == "clip" && v.element_key.as_deref() == Some("save")), "expected clip on chopped button: {pill_vs:?}");
        assert_eq!(count_rule(&pill_vs, "offscreen"), 0, "interior clip must not double-report offscreen: {pill_vs:?}");

        let hidden_vs = run_view(interior_clip_hides_offscreen_child, VIEW);
        for key in ["far_right", "far_left"] {
            let c = hidden_vs.iter().find(|v| v.rule == "clip" && v.element_key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("expected clip on {key}, got {hidden_vs:?}"));
            assert!((c.overflow_pt - 40.0).abs() <= 0.5, "expected 40pt clip on {key}, got {c:?}");
        }
        assert_eq!(count_rule(&hidden_vs, "offscreen"), 0, "interior clip at x=20..120 masking x=340..380 or x=-80..-40 must not report offscreen: {hidden_vs:?}");

        let root_vs = run_view(root_clip_masks_offscreen, VIEW);
        let right_off = root_vs.iter().find(|v| v.rule == "offscreen" && v.element_key.as_deref() == Some("edge_btn"))
            .unwrap_or_else(|| panic!("expected offscreen despite full-window clip_rounded, got {root_vs:?}"));
        assert!((right_off.overflow_pt - 40.0).abs() <= 0.5, "expected 40pt offscreen, got {right_off:?}");

        let left_vs = run_view(negative_in_root_clip, VIEW);
        let left_off = left_vs.iter().find(|v| v.rule == "offscreen" && v.element_key.as_deref() == Some("left_btn"))
            .unwrap_or_else(|| panic!("expected offscreen on negative-x button inside root clip, got {left_vs:?}"));
        assert!((left_off.overflow_pt - 80.0).abs() <= 0.5, "expected 80pt offscreen, got {left_off:?}");
    }

    #[test]
    fn text_overlap_catches_cousins_and_half_covers_while_exempting_popups_raised_and_full_covers() {
        fn cousin_collision(_: &(), _: &mut Cx<()>) -> El {
            el().w(200.0).h(30.0)
                .child(row().absolute(0.0, 0.0).child(text("Field label").key("a")))
                .child(row().absolute(12.0, 0.0).child(text("Selected value").key("b")))
        }
        fn half_cover_collision(_: &(), _: &mut Cx<()>) -> El {
            el().w(200.0).h(30.0)
                .child(row().absolute(0.0, 0.0).child(text("Field label here").key("a")))
                .child(row().absolute(40.0, 0.0).fill(Color::WHITE).child(text("Badge").key("b")))
        }
        fn full_opaque_cover(_: &(), _: &mut Cx<()>) -> El {
            el().w(200.0).h(30.0)
                .child(row().absolute(10.0, 4.0).child(text("Underneath").key("a")))
                .child(row().absolute(0.0, 0.0).w(180.0).h(28.0).fill(Color::WHITE).child(text("Overlay card").key("b")))
        }
        fn raised_and_popup_layers(_: &(), _: &mut Cx<()>) -> El {
            el().w(200.0).h(60.0)
                .child(row().absolute(0.0, 0.0).child(text("Base row").key("base")))
                .child(row().absolute(0.0, 0.0).raise().child(text("Raised search").key("raised")))
                .child(
                    el().key("menu__layer").role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .child(row().key("menu").absolute(0.0, 0.0).child(text("Menu item").key("item"))),
                )
        }
        fn cousins_inside_same_popup_collide(_: &(), _: &mut Cx<()>) -> El {
            el().w(200.0).h(60.0).child(
                el().key("menu__layer").role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .child(
                        el().key("menu").w(180.0).h(30.0)
                            .child(row().absolute(0.0, 0.0).child(text("Item label").key("a")))
                            .child(row().absolute(16.0, 0.0).child(text("Shortcut").key("b"))),
                    ),
            )
        }

        assert_eq!(count_rule(&run_view(cousin_collision, VIEW), "text-overlap"), 1, "cousin labels in same layer must report text-overlap");
        assert_eq!(count_rule(&run_view(half_cover_collision, VIEW), "text-overlap"), 1, "partial cover slicing an earlier label must report text-overlap");
        assert_eq!(count_rule(&run_view(full_opaque_cover, VIEW), "text-overlap"), 0, "opaque surface covering all of earlier label must not report text-overlap");
        assert_eq!(count_rule(&run_view(raised_and_popup_layers, VIEW), "text-overlap"), 0, "raised and __layer popups over base text must not report text-overlap");
        assert_eq!(count_rule(&run_view(cousins_inside_same_popup_collide, VIEW), "text-overlap"), 1, "colliding cousin labels inside the same popup must report text-overlap");
    }

    #[test]
    fn unkeyed_icons_are_checked_by_lint_and_fill_area_crops_stay_clean_without_a11y_drift() {
        use crate::ruwel::{IconLayer, IconLayout, IconScale, IconShape, IconUnit, Icons};
        use std::sync::Arc;

        // 1. Unkeyed icon escaping a narrow box or chopped by a fixed clip is caught; AccessKit omits it.
        let mut rt = crate::ruwel::fonts::runtime(
            Icons::new(Arc::new(|| {})).blocking(),
            |ic: &Icons, _: &mut Cx<Icons>| {
                col().gap(8.0)
                    .child(col().key("narrow").w(8.0).h(16.0).child(ic.icon("expui/general/settings.svg", false, 16.0, 2.0)))
                    .child(col().key("chop").w(8.0).h(16.0).clip_rounded(2.0).child(ic.icon("expui/general/settings.svg", false, 16.0, 2.0)))
            },
            VIEW,
            Env::new(false, 2.0),
        );
        rt.frame(0.0);
        let vs = lint(&rt.elements(), VIEW);
        assert_eq!(count_rule(&vs, "escape"), 1, "unkeyed icon escaping 8pt parent must trigger escape: {vs:?}");
        assert_eq!(count_rule(&vs, "clip"), 1, "unkeyed icon chopped by 8pt clip_rounded must trigger clip: {vs:?}");
        let a11y = rt.accessibility_value();
        assert!(!a11y.to_string().contains("\"image\""), "unkeyed unlabelled icons must not appear in AccessKit JSON: {a11y}");

        // 2. FillArea cover crop inside a composite icon passes cleanly, while a layer a negative margin puts outside its icon fails clip.
        let mut rt2 = crate::ruwel::fonts::runtime(
            Icons::new(Arc::new(|| {})).blocking(),
            |ic: &Icons, _: &mut Cx<Icons>| {
                let fill = IconLayout::new().scale(IconScale::FillArea { width: IconUnit::Dp(24.0), height: IconUnit::Dp(20.0), relative: true });
                let plain = IconLayout::new();
                let outside = plain.margin(IconUnit::Dp(0.0), IconUnit::Dp(0.0), IconUnit::Dp(-16.0), IconUnit::Dp(0.0));
                row().gap(12.0)
                    .child(ic.icon_laid_out("expui/general/settings.svg", false, &fill, None, 2.0).key("fill").role("image").label("fill"))
                    .child(ic.icon_layered(&[IconLayer::shape([0xDB, 0x3B, 0x4B, 0xFF], IconShape::circle(IconUnit::Dp(4.0)), plain)], false, None, 2.0))
                    .child(ic.icon_layered(&[IconLayer::row(plain, vec![
                        IconLayer::image("expui/general/settings.svg", plain),
                        IconLayer::image("expui/nodes/class.svg", outside),
                    ])], false, None, 2.0).key("outside").role("image").label("outside"))
            },
            VIEW,
            Env::new(false, 2.0),
        );
        rt2.frame(0.0);
        let vs2 = lint(&rt2.elements(), VIEW);
        assert_eq!(vs2.len(), 1, "expected only the row's 100%-clipped second child to fail, got {vs2:?}");
        assert_eq!(vs2[0].rule, "clip");
        assert!(vs2[0].key.starts_with("outside/"), "expected the child of the row, got {vs2:?}");
    }

    #[test]
    fn offscreen_catches_separators_progress_bars_focusable_groups_and_popup_panels() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            el().w(320.0).h(200.0)
                .child(el().key("sep").role("separator").w(40.0).h(2.0).fill(Color::WHITE).absolute(300.0, 10.0))
                .child(el().key("prog").role("progressbar").w(60.0).h(4.0).fill(Color::WHITE).absolute(290.0, 24.0))
                .child(el().key("mitem").role("group").focusable(true).w(80.0).h(24.0).absolute(280.0, 40.0))
                .child(
                    el().key("pop__layer").role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden())
                        .child(el().key("pop").w(100.0).h(40.0).fill(Color::WHITE).absolute(260.0, 80.0)),
                )
        }
        let vs = run_view(view, VIEW);
        for key in ["sep", "prog", "mitem", "pop"] {
            assert!(
                vs.iter().any(|v| v.rule == "offscreen" && v.element_key.as_deref() == Some(key)),
                "expected offscreen on {key}, got {vs:?}"
            );
        }
        assert_eq!(count_rule(&vs, "offscreen"), 4, "unkeyed popup catcher must not trigger offscreen: {vs:?}");
    }

    #[test]
    fn escape_walks_past_unstyled_wrappers_and_stops_at_raised_or_hscroll_ancestors() {
        fn wrapped_escape(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                col().key("card").w(100.0).h(40.0)
                    .child(row().w(180.0).child(el().key("bar").w(180.0).h(16.0).fill(Color::WHITE))),
            )
        }
        fn raised_and_hscroll_clean(_: &(), _: &mut Cx<()>) -> El {
            col().gap(8.0)
                .child(
                    col().key("narrow_list").w(80.0).h(30.0)
                        .child(el().key("popup").w(140.0).h(24.0).raise().child(el().key("field").w(140.0).h(24.0).fill(Color::WHITE))),
                )
                .child(
                    row().w(100.0).h(24.0).scroll_x()
                        .child(row().gap(8.0).child(el().w(80.0).h(20.0).fill(Color::WHITE)).child(el().w(80.0).h(20.0).fill(Color::WHITE))),
                )
        }

        let bad = run_view(wrapped_escape, VIEW);
        let esc = bad.iter().find(|v| v.rule == "escape" && v.element_key.as_deref() == Some("bar"))
            .unwrap_or_else(|| panic!("expected escape past fixed-width grandparent card, got {bad:?}"));
        assert!((esc.overflow_pt - 80.0).abs() <= 0.5, "expected 80pt overhang past 100pt card, got {esc:?}");
        assert!(esc.detail.contains("\"card\""), "expected card named as escaped ancestor, got {esc:?}");

        assert_eq!(run_view(raised_and_hscroll_clean, VIEW), Vec::new(), "raised overlays and horizontal scroll strips must not trigger escape");
    }

    // #313: structural ElementInfo rules and boolean allowances -----------------------------------

    #[test]
    fn boolean_allowances_validate_empty_allow_and_track_applied_or_stale() {
        let valid = r##"{
            "version": 1,
            "entries": [
                {
                    "id": "dup-ok",
                    "scope": "fixture",
                    "rule": "duplicate-key",
                    "target": { "fixture": "buttons", "scene": "normal", "key": "save" },
                    "allow": {},
                    "reason": "Temporary duplicate key test allowance.",
                    "owner": "#313"
                },
                {
                    "id": "hygiene-stale",
                    "scope": "showcase",
                    "rule": "text-hygiene",
                    "target": { "scene": "*", "key": "lbl*" },
                    "allow": {},
                    "reason": "Stale boolean allowance.",
                    "owner": "#313"
                }
            ]
        }"##;
        let entries = parse_allowances(valid).expect("empty allow object must parse on boolean rules");
        assert_eq!(entries[0].max_overflow_pt, None);

        let mut fx_ledger = LintLedger::new(&entries, Scope::Fixture);
        let v = Violation {
            rule: "duplicate-key".into(),
            element_key: Some("save".into()),
            key: "save".into(),
            path: "#0/#1/save".into(),
            text: None,
            overflow_pt: 0.0,
            detail: "shares El::key \"save\" with \"#0/#0/save\"".into(),
        };
        let verdict = fx_ledger.judge(Some("buttons"), "normal", &v);
        assert!(verdict.ok);
        assert_eq!(verdict.allowed_by.as_deref(), Some("dup-ok"));
        let rep = fx_ledger.report();
        assert_eq!(rep[0]["ok"], json!(true));
        assert_eq!(rep[0]["allow"], json!({}));

        let sc_rep = LintLedger::new(&entries, Scope::Showcase).report();
        assert_eq!(sc_rep[0]["ok"], json!(false));
        assert!(sc_rep[0]["status"].as_str().unwrap().starts_with("stale:"));

        let max_on_bool = r##"{"version":1,"entries":[{"id":"a","scope":"fixture","rule":"duplicate-key","target":{"fixture":"x","scene":"normal","key":"k"},"allow":{"max_overflow_pt":1},"reason":"bad","owner":"#313"}]}"##;
        assert!(parse_allowances(max_on_bool).is_err(), "boolean rule must reject max_overflow_pt");
        let empty_on_geom = r##"{"version":1,"entries":[{"id":"a","scope":"fixture","rule":"control-overlap","target":{"fixture":"x","scene":"normal","key":"k"},"allow":{},"reason":"bad","owner":"#313"}]}"##;
        assert!(parse_allowances(empty_on_geom).is_err(), "geometric rule must reject empty allow object");
    }

    /// An app's entry names no scene, and its owner is any text. The harness judges none of them, so its own file
    /// has none.
    #[test]
    fn an_apps_entry_needs_no_scene_and_no_github_issue() {
        let entry = |scope: &str, target: &str| format!(
            r##"{{"version":1,"entries":[{{"id":"a","scope":"{scope}","rule":"clip","target":{target},"allow":{{"max_overflow_pt":2}},"reason":"r","owner":"APP-12"}}]}}"##
        );
        let entries = parse_allowances(&entry("app", r#"{"key":"save*"}"#)).unwrap();
        let v = |key: &str| Violation { rule: "clip".into(), element_key: Some(key.into()), key: key.into(), path: "#0".into(), text: None, overflow_pt: 1.9, detail: String::new() };
        let mut ledger = LintLedger::new(&entries, Scope::App);
        assert!(ledger.judge(None, "", &v("save_all")).ok && !ledger.judge(None, "", &v("open")).ok);
        assert!(parse_allowances(&entry("app", r#"{"key":"save","scene":"*"}"#)).is_err());
        assert!(parse_allowances(&entry("showcase", r#"{"key":"save","scene":"*"}"#)).unwrap_err().contains("owner"));
        let own = load_allowances(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/allowed_lint.json"))).unwrap();
        assert!(own.iter().all(|e| e.scope != Scope::App));
    }

    #[test]
    fn duplicate_key_catches_mounted_collisions_including_zero_size_and_skips_exiting() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            col().gap(8.0)
                .child(
                    row().gap(8.0)
                        .child(el().key("save").role("button").w(60.0).h(24.0).fill(Color::WHITE))
                        .child(el().key("save").role("button").w(60.0).h(24.0).fill(Color::WHITE))
                        .child(el().key("probe").w(0.0).h(0.0).opacity(0.0)),
                )
                .child(row().child(el().key("probe").w(40.0).h(20.0)))
        }
        fn clean(_: &(), _: &mut Cx<()>) -> El {
            row().gap(8.0)
                .child(el().key("save").role("button").w(60.0).h(24.0).fill(Color::WHITE))
                .child(el().key("cancel").role("button").w(60.0).h(24.0).fill(Color::WHITE))
        }
        let vs = run_view(broken, VIEW);
        assert_eq!(count_rule(&vs, "duplicate-key"), 2, "expected duplicate-key on sibling save and cousin probe: {vs:?}");
        assert!(vs.iter().filter(|v| v.rule == "duplicate-key").all(|v| v.overflow_pt == 0.0));
        assert_eq!(run_view(clean, VIEW), Vec::new());

        let mut exiting_pair = vec![
            ElementInfo { path: "#0/save".into(), rect: [0.0, 0.0, 60.0, 24.0], visible: [0.0, 0.0, 60.0, 24.0], ..ElementInfo::stub("save") },
            ElementInfo { path: "#1/save".into(), exiting: true, rect: [70.0, 0.0, 60.0, 24.0], visible: [70.0, 0.0, 60.0, 24.0], ..ElementInfo::stub("save") },
        ];
        assert_eq!(count_rule(&lint(&exiting_pair, VIEW), "duplicate-key"), 0, "exiting duplicate must not fail");
        exiting_pair[1].exiting = false;
        assert_eq!(count_rule(&lint(&exiting_pair, VIEW), "duplicate-key"), 1);
    }

    #[test]
    fn control_overlap_catches_colliding_controls_and_exempts_ancestors_popups_and_focus_backing() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            el().w(200.0).h(40.0)
                .child(el().key("ok").role("button").w(80.0).h(28.0).fill(Color::WHITE).absolute(10.0, 4.0))
                .child(el().key("apply").role("button").w(80.0).h(28.0).fill(Color::WHITE).absolute(50.0, 4.0))
        }
        fn clean(_: &(), _: &mut Cx<()>) -> El {
            col().gap(8.0)
                .child(
                    row().key("tab_a").role("tab").w(120.0).h(32.0).px(8.0).center_y()
                        .child(el().grow(1.0))
                        .child(el().key("tab_a_close").role("button").w(16.0).h(16.0).fill(Color::WHITE)),
                )
                .child(
                    col().h(32.0).w(200.0)
                        .child(el().key("strip").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).focusable(true))
                        .child(row().h(32.0).gap(4.0).child(el().key("t1").role("tab").w(60.0).h(32.0)).child(el().key("t2").role("tab").w(60.0).h(32.0))),
                )
                .child(
                    el().key("menu__layer").role("presentation").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .child(el().key("item").role("menuitem").w(90.0).h(24.0).fill(Color::WHITE).absolute(8.0, 8.0)),
                )
        }
        let vs = run_view(broken, VIEW);
        let hit = vs.iter().find(|v| v.rule == "control-overlap" && v.element_key.as_deref() == Some("ok"))
            .unwrap_or_else(|| panic!("expected control-overlap on colliding buttons, got {vs:?}"));
        assert!((hit.overflow_pt - 28.0).abs() <= 0.5, "expected 40x28 overlap -> 28pt min axis, got {hit:?}");
        assert_eq!(run_view(clean, VIEW), Vec::new(), "nested close buttons, focus-backing strips, and popup layers must pass");
    }

    #[test]
    fn focus_occluded_catches_inert_invisible_zero_clipped_covered_and_modal_focus() {
        let base = ElementInfo {
            path: "#0/btn".into(),
            role: "button",
            focusable: true,
            focused: true,
            rect: [20.0, 20.0, 80.0, 28.0],
            visible: [20.0, 20.0, 80.0, 28.0],
            ..ElementInfo::stub("btn")
        };
        assert_eq!(count_rule(&lint(&[ElementInfo { inert: true, ..base.clone() }], VIEW), "focus-occluded"), 1);
        assert_eq!(count_rule(&lint(&[ElementInfo { opacity: 0.0, ..base.clone() }], VIEW), "focus-occluded"), 1);
        assert_eq!(count_rule(&lint(&[ElementInfo { visible: [20.0, 20.0, 0.0, 28.0], ..base.clone() }], VIEW), "focus-occluded"), 1);
        assert_eq!(
            count_rule(&lint(&[ElementInfo { visible: [20.0, 20.0, 0.0, 28.0], scrolled: [0.0, 40.0], ..base.clone() }], VIEW), "focus-occluded"),
            0,
            "scrolled-out focused control must not trigger focus-occluded"
        );

        let same_layer_cover = ElementInfo {
            path: "#1/card".into(),
            fill: Color::WHITE,
            rect: [10.0, 10.0, 120.0, 50.0],
            visible: [10.0, 10.0, 120.0, 50.0],
            ..ElementInfo::stub("card")
        };
        assert_eq!(count_rule(&lint(&[base.clone(), same_layer_cover], VIEW), "focus-occluded"), 1);

        let popup_layer = ElementInfo {
            path: "#1/menu__layer".into(),
            role: "presentation",
            rect: [0.0, 0.0, 320.0, 200.0],
            visible: [0.0, 0.0, 320.0, 200.0],
            ..ElementInfo::stub("menu__layer")
        };
        let popup_panel = ElementInfo {
            path: "#1/menu__layer/panel".into(),
            fill: Color::WHITE,
            rect: [10.0, 10.0, 120.0, 50.0],
            visible: [10.0, 10.0, 120.0, 50.0],
            ..ElementInfo::stub("panel")
        };
        assert_eq!(
            count_rule(&lint(&[base.clone(), popup_layer, popup_panel], VIEW), "focus-occluded"),
            0,
            "non-modal popup over its focused opener must stay clean"
        );

        let modal = ElementInfo {
            path: "#1/modal__layer/dlg".into(),
            role: "dialog",
            fill: Color::WHITE,
            rect: [40.0, 40.0, 200.0, 100.0],
            visible: [40.0, 40.0, 200.0, 100.0],
            ..ElementInfo::stub("dlg")
        };
        assert_eq!(count_rule(&lint(&[base, modal.clone()], VIEW), "focus-occluded"), 1, "focus left behind an open dialog must fail");
        let inside_modal = ElementInfo {
            path: "#1/modal__layer/dlg/ok".into(),
            role: "button",
            focusable: true,
            focused: true,
            rect: [60.0, 80.0, 60.0, 28.0],
            visible: [60.0, 80.0, 60.0, 28.0],
            ..ElementInfo::stub("ok")
        };
        assert_eq!(count_rule(&lint(&[modal, inside_modal], VIEW), "focus-occluded"), 0);
    }

    #[test]
    fn caret_clipped_catches_caret_past_box_clip_or_window_and_passes_when_visible() {
        let ok_field = ElementInfo {
            path: "#0/input".into(),
            role: "textbox",
            focusable: true,
            focused: true,
            rect: [16.0, 16.0, 120.0, 28.0],
            visible: [16.0, 16.0, 120.0, 28.0],
            caret: Some([134.5, 21.0, 1.5, 17.0]),
            ..ElementInfo::stub("input")
        };
        assert_eq!(count_rule(&lint(std::slice::from_ref(&ok_field), VIEW), "caret-clipped"), 0, "1.5pt caret at right edge of box must pass");

        let past_box = ElementInfo { caret: Some([150.0, 21.0, 1.5, 17.0]), ..ok_field.clone() };
        let vs_box = lint(&[past_box], VIEW);
        assert!(
            vs_box.iter().any(|v| v.rule == "caret-clipped" && (v.overflow_pt - 15.5).abs() <= 0.5),
            "expected caret-clipped past input rect, got {vs_box:?}"
        );

        let past_clip = ElementInfo { visible: [16.0, 16.0, 60.0, 28.0], ..ok_field.clone() };
        let vs_clip = lint(&[past_clip], VIEW);
        assert!(
            vs_clip.iter().any(|v| v.rule == "caret-clipped" && (v.overflow_pt - 60.0).abs() <= 0.5),
            "expected caret-clipped past fixed visible clip, got {vs_clip:?}"
        );

        let past_window = ElementInfo {
            rect: [260.0, 16.0, 120.0, 28.0],
            visible: [260.0, 16.0, 120.0, 28.0],
            caret: Some([340.0, 21.0, 1.5, 17.0]),
            ..ok_field
        };
        let vs_win = lint(&[past_window], VIEW);
        assert!(
            vs_win.iter().any(|v| v.rule == "caret-clipped" && (v.overflow_pt - 21.5).abs() <= 0.5),
            "expected caret-clipped past viewport edge, got {vs_win:?}"
        );
    }

    #[test]
    fn unnecessary_ellipsis_catches_truncated_label_with_unused_space_and_exempts_full_rows_and_clamps() {
        const LONG: &str = "Open files stay visible in the sidebar while editors switch tabs.";
        fn trailing_slack(_: &(), _: &mut Cx<()>) -> El {
            col().child(row().key("bar").w(260.0).child(text(LONG).key("lbl").w(80.0).single_line().truncate()))
        }
        fn spacer_slack(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                row().key("combo").w(260.0).h(28.0).center_y()
                    .child(row().w(80.0).child(text(LONG).key("lbl").single_line().truncate()))
                    .child(el().grow(1.0))
                    .child(el().w(24.0).h(16.0).fill(Color::WHITE)),
            )
        }
        fn between_slack(_: &(), _: &mut Cx<()>) -> El {
            col().child(
                row().key("hdr").w(260.0).justify_between().center_y()
                    .child(text(LONG).key("lbl").w(80.0).single_line().truncate())
                    .child(el().w(24.0).h(16.0).fill(Color::WHITE)),
            )
        }
        fn clean_combo_and_clamp(_: &(), _: &mut Cx<()>) -> El {
            col().gap(8.0)
                .child(
                    row().w(200.0).h(28.0).center_y()
                        .child(row().shrink().min_w(0.0).child(text(LONG).single_line().truncate()))
                        .child(el().grow(1.0))
                        .child(el().w(24.0).h(16.0).fill(Color::WHITE)),
                )
                .child(col().w(120.0).child(text(LONG).max_lines(2)))
        }

        for (tag, view) in [
            ("trailing", trailing_slack as fn(&(), &mut Cx<()>) -> El),
            ("spacer", spacer_slack),
            ("between", between_slack),
        ] {
            let vs = run_view(view, VIEW);
            let hit = vs.iter().find(|v| v.rule == "unnecessary-ellipsis" && v.element_key.as_deref() == Some("lbl"))
                .unwrap_or_else(|| panic!("expected unnecessary-ellipsis on {tag}, got {vs:?}"));
            assert!(hit.overflow_pt > 140.0, "{tag}: expected >140pt unused space, got {hit:?}");
        }
        assert_eq!(run_view(clean_combo_and_clamp, VIEW), Vec::new(), "properly shrinking combo row and max_lines(2) clamp must pass");
    }

    #[test]
    fn text_hygiene_catches_bad_glyphs_placeholders_and_trailing_space_while_exempting_inputs_and_code() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            col().gap(4.0)
                .child(text("Broken \u{FFFD} glyph").key("repl"))
                .child(text("Items: {}").key("fmt"))
                .child(text("Debug {:?}").key("dbg"))
                .child(text("Bell\u{0007}char").key("ctrl"))
                .child(text("Trailing ").key("trail"))
                .child(row().key("team_search").child(text("Results: {}").key("results")))
        }
        fn clean(_: &(), _: &mut Cx<()>) -> El {
            let edit = rune::TextEdit::new("user trailing {} ");
            col().gap(4.0)
                .child(text("Save changes").key("ok"))
                .child(text("fn main() { println!(\"{:?} \", 1); }").role("code").key("snippet"))
                .child(rune::text_input(&edit, rune::TextStyle::new(13.0, 400.0)).w(180.0))
                .child(row().key(crate::ruwel::derived_keys::speed_search_input("ss")).child(text("a ").key("ss_q")))
        }
        let vs = run_view(broken, VIEW);
        for key in ["repl", "fmt", "dbg", "ctrl", "trail", "results"] {
            assert!(
                vs.iter().any(|v| v.rule == "text-hygiene" && v.element_key.as_deref() == Some(key)),
                "expected text-hygiene on {key}, got {vs:?}"
            );
        }
        assert_eq!(run_view(clean, VIEW), Vec::new(), "clean copy, code snippets, text inputs, and speed search queries must pass");
    }

    // #314: lint_runtime checks over instances and the accessibility tree -------------------------

    fn c(s: &str) -> Color {
        rune::color::hex(s).expect("valid test hex colour")
    }

    fn test_pixels(w: u32, h: u32) -> rune::Pixels {
        let p = rune::Pixels::new();
        p.set(w, h, vec![0x35; (w * h * 4) as usize]);
        p
    }

    fn run_runtime(view: fn(&(), &mut Cx<()>) -> El, size: (f32, f32)) -> Vec<Violation> {
        let mut rt = crate::ruwel::fonts::runtime((), view, size, Env::new(false, 2.0));
        rt.frame(0.0);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        lint_runtime(&rt, size)
    }

    #[test]
    fn border_overpaint_catches_flush_clipped_child_and_passes_when_inset_or_redrawn_after() {
        fn flush_scroll(_: &(), _: &mut Cx<()>) -> El {
            let mut rows = col().w_full();
            for i in 0..6 {
                rows = rows.child(row().w_full().h(20.0).fill(c("#3574F0")).child(text(format!("Item {i}")).color(Color::WHITE)));
            }
            col().fill(Color::WHITE).padding(16.0).child(
                col().key("popup").w(160.0).h(64.0)
                    .fill(Color::WHITE)
                    .border(1.0, c("#C9CCD6"))
                    .clip_rounded(6.0)
                    .child(col().w_full().h_full().scroll(ScrollSpec { stick_bottom: false }).child(rows)),
            )
        }
        fn nested_layer_flush(_: &(), _: &mut Cx<()>) -> El {
            col().fill(Color::WHITE).padding(16.0).child(
                col().key("outer").w(160.0).h(48.0)
                    .fill(Color::WHITE)
                    .border(1.0, c("#C9CCD6"))
                    .clip_rounded(8.0)
                    .child(
                        col().w_full().h_full().clip_rounded(4.0)
                            .child(el().w_full().h(20.0).fill(c("#3574F0"))),
                    ),
            )
        }
        fn inset_and_redrawn_clean(_: &(), _: &mut Cx<()>) -> El {
            let mut rows = col().w_full();
            for i in 0..6 {
                rows = rows.child(row().w_full().h(20.0).fill(c("#3574F0")).child(text(format!("Item {i}")).color(Color::WHITE)));
            }
            col().fill(Color::WHITE).padding(16.0).gap(8.0)
                .child(
                    col().key("inset_popup").w(160.0).h(64.0)
                        .fill(Color::WHITE)
                        .border(1.0, c("#C9CCD6"))
                        .clip_rounded(6.0)
                        .padding(1.0)
                        .child(col().w_full().h_full().clip_rounded(5.0).scroll(ScrollSpec { stick_bottom: false }).child(rows)),
                )
                .child(
                    el().key("redrawn").w(160.0).h(36.0)
                        .fill(Color::WHITE)
                        .border(1.0, c("#C9CCD6"))
                        .clip_rounded(6.0)
                        .child(el().w_full().h(16.0).fill(c("#3574F0")))
                        .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(6.0).border(1.0, c("#C9CCD6"))),
                )
        }

        let vs = run_runtime(flush_scroll, VIEW);
        // Rune clips a rounded, bordered element's content to the inside of its border, so the
        // flush clip this rule was written for no longer happens: nothing overpaints.
        assert!(
            !vs.iter().any(|v| v.rule == "border-overpaint" && v.element_key.as_deref() == Some("popup")),
            "Rune clips the scroll content inside the border: {vs:?}"
        );

        let vs_layer = run_runtime(nested_layer_flush, VIEW);
        assert!(
            !vs_layer.iter().any(|v| v.rule == "border-overpaint" && v.element_key.as_deref() == Some("outer")),
            "Rune clips the nested content inside the border too: {vs_layer:?}"
        );

        assert_eq!(run_runtime(inset_and_redrawn_clean, VIEW), Vec::new(), "1pt inset scroll clip and redrawn overlay border must pass");
    }

    #[test]
    fn a11y_rules_catch_unnamed_controls_single_line_multiline_inputs_and_tiny_targets() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            let edit = rune::TextEdit::new("hello");
            col().fill(Color::WHITE).padding(12.0).gap(6.0)
                .child(el().key("unnamed_btn").role("button").w(28.0).h(28.0).fill(c("#DFE1E5")).on_press(|_: &mut ()| {}))
                .child(el().key("unnamed_slider").role("slider").focusable(true).w(120.0).h(20.0).fill(c("#DFE1E5")))
                .child(el().key("unnamed_switch").role("switch").checked(true).focusable(true).w(32.0).h(22.0).fill(c("#DFE1E5")).on_press(|_: &mut ()| {}))
                .child(el().key("tiny_btn").role("button").label("Close").w(8.0).h(8.0).fill(c("#DFE1E5")).on_press(|_: &mut ()| {}))
                .child(rune::text_input(&edit, rune::TextStyle::new(13.0, 400.0)).key("short_multi").w(160.0).h(24.0).color(Color::BLACK))
        }
        fn clean(_: &(), _: &mut Cx<()>) -> El {
            let single = rune::TextEdit::new("hello");
            let area = rune::TextEdit::new("line 1\nline 2");
            col().w_full().h_full().fill(Color::WHITE).role("none").on_press(|_: &mut ()| {}).padding(12.0).gap(6.0)
                .child(el().key("named_btn").role("button").label("Save").w(64.0).h(28.0).fill(c("#DFE1E5")).on_press(|_: &mut ()| {}))
                .child(rune::row().gap(6.0)
                    .child(el().key("named_slider").role("slider").label("Volume").focusable(true).w(120.0).h(20.0).fill(c("#DFE1E5")))
                    .child(el().key("named_switch").role("switch").label("Wi-Fi").checked(true).focusable(true).w(32.0).h(22.0).fill(c("#DFE1E5")).on_press(|_: &mut ()| {})))
                .child(el().key("disabled_unnamed").role("button").disabled(true).w(6.0).h(6.0).fill(c("#DFE1E5")))
                .child(rune::text_input(&single, rune::TextStyle::new(13.0, 400.0)).single_line().key("single_ok").w(160.0).h(24.0).color(Color::BLACK))
                .child(rune::text_input(&area, rune::TextStyle::new(13.0, 400.0)).key("area_ok").w(160.0).h(64.0).color(Color::BLACK))
        }

        let vs = run_runtime(broken, VIEW);
        assert!(
            vs.iter().any(|v| v.rule == "a11y-unnamed-control" && v.element_key.as_deref() == Some("unnamed_btn") && v.overflow_pt == 0.0),
            "expected a11y-unnamed-control on unnamed_btn, got {vs:?}"
        );
        // Sliders and switches too (#562).
        for key in ["unnamed_slider", "unnamed_switch"] {
            assert!(
                vs.iter().any(|v| v.rule == "a11y-unnamed-control" && v.element_key.as_deref() == Some(key)),
                "expected a11y-unnamed-control on {key}, got {vs:?}"
            );
        }
        assert!(
            vs.iter().any(|v| v.rule == "tiny-hit-target" && v.element_key.as_deref() == Some("tiny_btn") && (v.overflow_pt - 4.0).abs() <= 0.2),
            "expected tiny-hit-target (~4pt short) on 8x8 tiny_btn, got {vs:?}"
        );
        assert!(
            vs.iter().any(|v| v.rule == "a11y-input-role" && v.element_key.as_deref() == Some("short_multi") && v.overflow_pt == 0.0),
            "expected a11y-input-role on 24pt non-single-line text_input, got {vs:?}"
        );

        assert_eq!(run_runtime(clean, VIEW), Vec::new(), "named controls, disabled controls, single_line inputs, and >=64pt text areas must pass");
    }

    /// A button at the edge of a scroll viewport has only its part in view in the accessibility tree, and one out of view has no
    /// size there. The rules take the whole button.
    #[test]
    fn a_scrolled_button_is_as_large_as_the_whole_button() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            let button = |name: &'static str, h: f32| el().role("button").label(name).w(40.0).h(h).fill(c("#DFE1E5")).on_press(|_: &mut ()| {});
            col().fill(Color::WHITE).padding(12.0).child(col().key("rows").size(60.0, 34.0).scroll(ScrollSpec { stick_bottom: false }).a11y_clip()
                .children([button("whole", 28.0).key("whole"), button("cut", 28.0), button("keyed", 28.0).key("keyed"), button("tiny", 8.0).key("tiny")]))
        }
        let tiny: Vec<_> = run_runtime(view, VIEW).into_iter().filter(|v| v.rule == "tiny-hit-target").map(|v| v.key).collect();
        assert_eq!(tiny.len(), 1, "{tiny:?}");
        assert!(tiny[0].starts_with("tiny"), "{tiny:?}");
    }

    #[test]
    fn icon_rules_catch_upscaled_bitmaps_and_fractional_pixel_origins_while_passing_crisp_2x_assets() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            static LOW_RES: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
            static CRISP: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
            let low_res = LOW_RES.get_or_init(|| test_pixels(16, 16));
            let crisp = CRISP.get_or_init(|| test_pixels(32, 32));
            el().w_full().h_full().fill(Color::WHITE)
                .child(el().key("upscaled").role("icon").w(16.0).h(16.0).pixels(low_res).absolute(8.0, 8.0))
                .child(el().key("half_px").role("icon").w(16.0).h(16.0).pixel_snap(false).pixels(crisp).absolute(32.25, 8.0))
        }
        fn clean(_: &(), _: &mut Cx<()>) -> El {
            static CRISP: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
            let crisp = CRISP.get_or_init(|| test_pixels(32, 32));
            el().w_full().h_full().fill(Color::WHITE)
                .child(el().key("aligned").role("icon").w(16.0).h(16.0).pixels(crisp).absolute(8.0, 8.0))
        }

        let vs = run_runtime(broken, VIEW);
        let stretch = vs.iter().find(|v| v.rule == "icon-raster-mismatch" && v.element_key.as_deref() == Some("upscaled"))
            .unwrap_or_else(|| panic!("expected icon-raster-mismatch on 16px bitmap drawn at 32px, got {vs:?}"));
        assert!((stretch.overflow_pt - 8.0).abs() <= 0.1, "expected 8pt mismatch at 2x, got {stretch:?}");

        let grid = vs.iter().find(|v| v.rule == "icon-pixel-grid" && v.element_key.as_deref() == Some("half_px"))
            .unwrap_or_else(|| panic!("expected icon-pixel-grid on x=32.25pt (64.5px at 2x), got {vs:?}"));
        assert!((grid.overflow_pt - 0.25).abs() <= 0.05, "expected 0.25pt (0.5px) grid offset, got {grid:?}");

        assert_eq!(run_runtime(clean, VIEW), Vec::new(), "32x32 bitmap at whole-pixel 2x origin must pass");
    }

    #[test]
    fn invisible_text_contrast_catches_dark_on_dark_and_light_on_light_in_linear_and_srgb_modes() {
        fn broken(_: &(), _: &mut Cx<()>) -> El {
            col().w_full().h_full().fill(Color::WHITE).padding(12.0).gap(8.0)
                .child(row().w(160.0).h(28.0).px(8.0).center_y().fill(c("#2B2D30")).child(text("Dark on dark").key("dod").color(c("#222428"))))
                .child(row().w(160.0).h(28.0).px(8.0).center_y().fill(Color::WHITE).child(text("Light on light").key("lol").color(c("#F2F3F5"))))
        }
        fn clean(_: &(), _: &mut Cx<()>) -> El {
            let dark = crate::ruwel::Theme::dark();
            col().w_full().h_full().fill(dark.global_colors.panel_background).padding(12.0).gap(8.0)
                .child(text("Secondary info token").key("info").font(dark.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(dark.global_colors.text.info))
                .child(
                    row().key("dis_btn").role("button").label("Disabled").disabled(true).w(120.0).h(28.0).px(8.0).center_y()
                        .fill(c("#2B2D30"))
                        .child(text("Disabled").color(c("#35373B"))),
                )
                .child(
                    row().w(140.0).h(28.0).px(8.0).center_y().fill(Color::WHITE)
                        .child(text("Readable").key("pill").color(Color::BLACK)),
                )
        }

        for srgb in [false, true] {
            let mut rt_bad = crate::ruwel::fonts::runtime((), broken, VIEW, Env::new(false, 2.0));
            rt_bad.set_srgb_blend(srgb);
            rt_bad.frame(0.0);
            let vs = lint_runtime(&rt_bad, VIEW);
            for key in ["dod", "lol"] {
                assert!(
                    vs.iter().any(|v| v.rule == "invisible-text-contrast" && v.element_key.as_deref() == Some(key) && v.overflow_pt == 0.0),
                    "srgb={srgb}: expected invisible-text-contrast on {key}, got {vs:?}"
                );
            }

            let mut rt_ok = crate::ruwel::fonts::runtime((), clean, VIEW, Env::new(true, 2.0));
            rt_ok.set_srgb_blend(srgb);
            rt_ok.frame(0.0);
            assert_eq!(lint_runtime(&rt_ok, VIEW), Vec::new(), "srgb={srgb}: Int UI info token and disabled controls must pass");
        }
    }

    /// A translucent layer is composited as the pipeline blends it (#489): #747474 text on a 6% white
    /// layer over #2B2D30 is 2.46:1 blended in sRGB, as the screen draws it, and 1.67:1 blended in
    /// linear light, as a linear runtime draws it. Only the linear runtime flags it.
    #[test]
    fn invisible_text_contrast_blends_translucent_layers_as_the_pipeline_does() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            col().w_full().h_full().fill(c("#2B2D30")).padding(12.0)
                .child(row().w(160.0).h(28.0).px(8.0).center_y().fill(Color { a: 0.06, ..Color::WHITE })
                    .child(text("On a tint").key("tint").color(c("#747474"))))
        }
        for (srgb, flagged) in [(true, false), (false, true)] {
            let mut rt = crate::ruwel::fonts::runtime((), view, VIEW, Env::new(true, 2.0));
            rt.set_srgb_blend(srgb);
            rt.frame(0.0);
            let vs = lint_runtime(&rt, VIEW);
            let hit = vs.iter().any(|v| v.rule == "invisible-text-contrast" && v.element_key.as_deref() == Some("tint"));
            assert_eq!(hit, flagged, "srgb={srgb}: {vs:?}");
        }
    }

    #[test]
    fn hover_stability_catches_box_shifts_and_ignores_popups_and_hover_ornaments() {
        fn shift_view(hovered: &bool, _: &mut Cx<bool>) -> El {
            let pad = if *hovered { 10.0 } else { 8.0 };
            col().w_full().h_full().padding(12.0).gap(8.0)
                .child(row().key("btn").role("button").label("Save").px(pad).h(28.0).center_y().child(text("Save")))
                .child(row().key("neighbor").h(24.0).child(text("Below")))
        }
        let mut rt_rest = crate::ruwel::fonts::runtime(false, shift_view, VIEW, Env::new(false, 2.0));
        rt_rest.frame(0.0);
        let mut rt_hov = crate::ruwel::fonts::runtime(true, shift_view, VIEW, Env::new(false, 2.0));
        rt_hov.frame(0.0);
        let vs = lint_hover_stability(&rt_rest.elements(), &rt_hov.elements());
        assert!(
            vs.iter().any(|v| v.rule == "hover-shift" && (v.overflow_pt - 2.0).abs() <= 0.1),
            "2 pt hover padding change must trigger hover-shift, got {vs:?}"
        );

        fn ornament_and_popup_view(hovered: &bool, _: &mut Cx<bool>) -> El {
            let mut link_row = row().key("ext_lnk").role("button").label("Docs").center_y().gap(4.0).child(text("Docs"));
            if *hovered {
                link_row = link_row.child(el().pin(Some(0.0), Some(14.0), Some(20.0), None).h(1.0).fill(Color::BLACK));
            }
            link_row = link_row.child(el().size(16.0, 16.0).role("image"));
            let mut root = col().w_full().h_full().padding(12.0).child(link_row);
            if *hovered {
                root = root.child(
                    col().key("tip__layer").absolute(20.0, 44.0).w(120.0).h(28.0).fill(Color::WHITE).child(text("Tooltip")),
                );
            }
            root
        }
        let mut ok_rest = crate::ruwel::fonts::runtime(false, ornament_and_popup_view, VIEW, Env::new(false, 2.0));
        ok_rest.frame(0.0);
        let mut ok_hov = crate::ruwel::fonts::runtime(true, ornament_and_popup_view, VIEW, Env::new(false, 2.0));
        ok_hov.frame(0.0);
        assert_eq!(
            lint_hover_stability(&ok_rest.elements(), &ok_hov.elements()),
            Vec::new(),
            "pinned hover underline and popup layer opening on hover must pass"
        );
    }

    /// An indeterminate progress bar's strip slides in a loop, so it is somewhere else in each frame,
    /// hovered or not: the hover check skips looping elements (#564).
    #[test]
    fn hover_stability_skips_elements_that_loop() {
        fn view(_: &(), cx: &mut Cx<()>) -> El {
            let t = crate::ruwel::Theme::light();
            col().w_full().h_full().padding(12.0)
                .child(crate::ruwel::indeterminate_horizontal_progress_bar(&t, 200.0, cx.env().scale))
        }
        let mut rest = crate::ruwel::fonts::runtime((), view, VIEW, Env::new(false, 2.0));
        rest.frame(0.0);
        let mut later = crate::ruwel::fonts::runtime((), view, VIEW, Env::new(false, 2.0));
        later.frame(0.0);
        later.frame(0.4);
        assert_eq!(lint_hover_stability(&rest.elements(), &later.elements()), Vec::new());
    }
}
