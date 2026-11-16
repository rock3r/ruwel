//! Layout linter for Rune element trees: finds common UI bugs with no oracle and no pixels (#278).
//!
//! Checks a settled frame's [`ElementInfo`] list against five geometric rules:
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
//!    stuck sticky or an opaque fill painted between them covers the earlier text.
//!
//! Known cases where a fixture or showcase page trips a rule because of an upstream Jewel bug live
//! in `parity/allowed_lint.json`, judged through [`LintLedger`] with the same rules as
//! `parity/allowed_differences.json`: every entry needs a one-line reason and an open owner issue
//! tracking a fix, and stale or exceeded entries fail.

use rune::{ElementInfo, TextStyle};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Tolerance in points for box comparisons (sub-pixel rounding, 1 pt borders).
pub const TOL: f32 = 1.5;

/// Every rule name [`lint`] can report.
pub const RULES: &[&str] = &["text-overflow", "clip", "escape", "offscreen", "text-overlap"];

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
    let present = |e: &ElementInfo| -> bool {
        if !candidate(e) {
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

    // Present children by parent path, used to measure horizontal span when a non-truncating text
    // refuses to shrink and pushes neighbouring controls past the row's width.
    let mut kids: HashMap<&str, Vec<&ElementInfo>> = HashMap::new();
    for e in els.iter().filter(|e| present(e)) {
        if let Some(p) = parent_of(e) {
            kids.entry(p.path.as_str()).or_default().push(e);
        }
    }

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

    let mut texts_by_layer: HashMap<&str, Vec<(usize, &ElementInfo)>> = HashMap::new();
    for (idx, e) in els.iter().enumerate().filter(|(_, e)| present(e)) {
        let is_text = e.role == "text" && e.text.as_deref().is_some_and(|t| !t.trim().is_empty());
        let p = parent_of(e);
        let check_control = is_control_or_graphic(e, p);
        let [x, y, w, h] = e.rect;
        let [vx, vy, vw, vh] = e.visible;

        // 4. Offscreen: check bounds on axes not clipped by a scroll viewport or an interior clip.
        let off = unmasked_axis_excess(e, 0, viewport.0).max(unmasked_axis_excess(e, 1, viewport.1));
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
                if a.stuck.abs() > 0.01 || b.stuck.abs() > 0.01 {
                    continue;
                }
                let ow = (a.visible[0] + a.visible[2]).min(b.visible[0] + b.visible[2]) - a.visible[0].max(b.visible[0]);
                let oh = (a.visible[1] + a.visible[3]).min(b.visible[1] + b.visible[3]) - a.visible[1].max(b.visible[1]);
                if ow <= 2.0 || oh <= 2.0 {
                    continue;
                }
                let [ax, ay, aw, ah] = a.visible;
                let occluded = (idx_a + 1..=idx_b).any(|k| {
                    layers[k] == *layer
                        && candidate(&els[k])
                        && els[k].opacity > 0.9
                        && els[k].fill.a >= 0.9
                        && !is_ancestor_path(&els[k].path, &a.path)
                        && els[k].visible[0] <= ax + 0.5
                        && els[k].visible[1] <= ay + 0.5
                        && els[k].visible[0] + els[k].visible[2] >= ax + aw - 0.5
                        && els[k].visible[1] + els[k].visible[3] >= ay + ah - 0.5
                });
                if !occluded {
                    push("text-overlap", a, ow.min(oh), format!("overlaps {:?} by {ow:.1}x{oh:.1}pt", name(b)));
                }
            }
        }
    }
    out
}

/// Synthetic inline sub-spans (`#link-0`, `#mark-0`) appended by `Runtime::elements()` under a
/// host text node: they sit inside that text's own box and are not separate sibling controls.
fn is_inline_span(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|s| s.starts_with("#link-") || s.starts_with("#mark-"))
}

fn is_ancestor_path(anc: &str, desc: &str) -> bool {
    desc.strip_prefix(anc).is_some_and(|rest| rest.starts_with('/'))
}

fn is_layer_root(e: &ElementInfo) -> bool {
    e.key.as_deref().is_some_and(|k| k.ends_with("__layer"))
        || e.path.rsplit('/').next().is_some_and(|s| s.ends_with("__layer"))
}

fn is_control_or_graphic(e: &ElementInfo, parent: Option<&ElementInfo>) -> bool {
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
            | "listitem"
            | "treeitem"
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
    ) || (e.focusable && !e.scroll_axes[0] && !e.scroll_axes[1])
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
pub fn laid_out_text_size(e: &ElementInfo) -> [f32; 2] {
    if let Some(sz) = e.text_size {
        return sz;
    }
    let Some(t) = e.text.as_deref() else { return [0.0, 0.0] };
    let inner_w = (e.rect[2] - e.inset[0] - e.inset[2]).max(0.0);
    let style = e.text_style.unwrap_or(TextStyle::new(13.0, 400.0));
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
}

impl Scope {
    pub fn name(self) -> &'static str {
        match self {
            Scope::Fixture => "fixture",
            Scope::Showcase => "showcase",
        }
    }

    fn parse(s: &str) -> Option<Scope> {
        match s {
            "fixture" => Some(Scope::Fixture),
            "showcase" => Some(Scope::Showcase),
            _ => None,
        }
    }
}

/// Which violation(s) an allowance entry covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintTarget {
    /// Exact fixture name when `scope == Scope::Fixture`; `None` for `Scope::Showcase`.
    pub fixture: Option<String>,
    /// Scene or showcase frame pattern (`*` glob allowed).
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
    pub max_overflow_pt: f64,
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
        let scope = Scope::parse(&scope_s).ok_or(format!("{ctx}: \"scope\" {scope_s:?} must be \"fixture\" or \"showcase\""))?;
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
        };
        let scene = req_str(t, "scene", &t_ctx)?;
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
        only_keys(a, &["max_overflow_pt"], &a_ctx)?;
        let max_overflow_pt = a
            .get("max_overflow_pt")
            .and_then(Value::as_f64)
            .filter(|&x| x > 0.0)
            .ok_or(format!("{a_ctx}: \"max_overflow_pt\" must be a number > 0"))?;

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
        if !owner_ok {
            return Err(format!("{ctx}: \"owner\" {owner:?} must be an issue reference such as \"#2\" or \"anomalyco/rune#107\""));
        }
        out.push(AllowEntry { id, scope, rule, target, max_overflow_pt, reason, owner });
    }
    Ok(out)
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
    uses: Vec<Vec<(Use, String)>>,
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
        if (v.overflow_pt as f64) <= e.max_overflow_pt {
            self.uses[i].push((Use::Applied, where_));
            LintVerdict { ok: true, allowed_by: Some(e.id.clone()) }
        } else {
            self.uses[i].push((Use::Insufficient, where_));
            LintVerdict { ok: false, allowed_by: None }
        }
    }

    /// One report item per entry in this ledger's scope. Only an entry that applied and was never
    /// exceeded has `"ok": true`.
    pub fn report(&self) -> Vec<Value> {
        self.entries
            .iter()
            .zip(&self.uses)
            .map(|(e, uses)| {
                let has = |u: Use| uses.iter().any(|(x, _)| *x == u);
                let (ok, status) = if has(Use::Insufficient) {
                    (false, "insufficient: a matching violation exceeded max_overflow_pt; inspect it and fix or update the allowance")
                } else if has(Use::Applied) {
                    (true, "applied")
                } else {
                    (false, "stale: matched no violation in this run; remove it or fix its target")
                };
                let mut at: Vec<&str> = uses.iter().map(|(_, t)| t.as_str()).collect();
                at.dedup();
                json!({
                    "id": e.id,
                    "scope": e.scope.name(),
                    "rule": e.rule,
                    "target": e.target.to_json(),
                    "allow": { "max_overflow_pt": e.max_overflow_pt },
                    "reason": e.reason,
                    "owner": e.owner,
                    "ok": ok,
                    "status": status,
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
            col().items_start().child(text(LABEL).key("lbl").font(body).rounded_lines())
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
            col().child(col().w(189.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines()))
        }
        fn box_160(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(160.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines()))
        }
        fn box_150(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(150.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines()))
        }
        fn box_60(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(60.0).child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines()))
        }
        fn box_189_start(_: &(), _: &mut Cx<()>) -> El {
            col().child(col().w(189.0).items_start().child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines()))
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
                    .child(text(LABEL).key("lbl").font(body).rounded_lines())
                    .child(el().key("chip").w(40.0).h(16.0).fill(Color::WHITE)),
            )
        }
        fn row_shrunk_no_truncate(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(
                row().w(223.0)
                    .child(text(LABEL).key("lbl").font(body).rounded_lines().grow(1.0).min_w(0.0))
                    .child(el().key("chip").w(40.0).h(16.0).fill(Color::WHITE)),
            )
        }
        fn row_truncated(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(
                row().w(223.0)
                    .child(text(LABEL).key("lbl").font(body).rounded_lines().truncate().grow(1.0).min_w(0.0))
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
            col().items_start().child(text(LABEL).key("lbl").font(body).rounded_lines().h(6.0))
        }
        fn short_parent(_: &(), _: &mut Cx<()>) -> El {
            let body = crate::ruwel::Theme::light().body();
            col().child(col().h(6.0).items_start().child(text(LABEL).key("lbl").font(body).rounded_lines()))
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
            col().child(row().h(24.0).pl(8.0).pr(8.0).child(text("Three").font(body).rounded_lines()))
        }
        fn h1_narrow(_: &(), _: &mut Cx<()>) -> El {
            let h1 = crate::ruwel::Theme::light().typography.h1_text_style.to_rune();
            col().child(row().w(90.0).h(24.0).child(text("Heading copy").key("h1").font(h1).rounded_lines().grow(1.0).min_w(0.0)))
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
        let a11y = rt.accessibility_json();
        assert!(!a11y.to_string().contains("\"image\""), "unkeyed unlabelled icons must not appear in AccessKit JSON: {a11y}");

        // 2. FillArea cover crop inside a composite icon passes cleanly, while a 100%-cut scaled_row layer fails clip.
        let mut rt2 = crate::ruwel::fonts::runtime(
            Icons::new(Arc::new(|| {})).blocking(),
            |ic: &Icons, _: &mut Cx<Icons>| {
                let fill = IconLayout::new().scale(IconScale::FillArea { width: IconUnit::Dp(24.0), height: IconUnit::Dp(20.0), relative: true });
                let half = IconLayout::new().scale(IconScale::Factor(0.5));
                let plain = IconLayout::new();
                row().gap(12.0)
                    .child(ic.icon_laid_out("expui/general/settings.svg", false, &fill, None, 2.0).key("fill").role("image").label("fill"))
                    .child(ic.icon_layered(&[IconLayer::shape([0xDB, 0x3B, 0x4B, 0xFF], IconShape::circle(IconUnit::Dp(4.0)), plain)], false, None, 2.0))
                    .child(ic.icon_layered(&[IconLayer::row(half, vec![
                        IconLayer::image("expui/general/settings.svg", plain),
                        IconLayer::image("expui/nodes/class.svg", plain),
                    ])], false, None, 2.0).key("scaled").role("image").label("scaled"))
            },
            VIEW,
            Env::new(false, 2.0),
        );
        rt2.frame(0.0);
        let vs2 = lint(&rt2.elements(), VIEW);
        assert_eq!(vs2.len(), 1, "expected only scaled_row's 100%-clipped second child to fail, got {vs2:?}");
        assert_eq!(vs2[0].rule, "clip");
        assert!(vs2[0].key.starts_with("scaled/"), "expected scaled_row child, got {vs2:?}");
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
}
