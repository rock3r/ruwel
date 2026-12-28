//! What the Layout Inspector knows about a frame, as data: the rows of the property sheet, queries, JSON, and the changes since an
//! earlier frame. The panel draws the same rows. See `docs/LAYOUT_INSPECTOR.md`.
use super::super::ComponentState;
use super::super::layout_lint::Violation;
use super::{InspectorSnapshot, NodeRecord, choose_border_winner, choose_winner, format_color, is_error_rule};
use rune::Color;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::panic::Location;

/// The name of the row that `Inspector::show_memo_in_sheet` hides.
pub(super) const MEMO: &str = "Memo";

/// A part of the property sheet, such as "Layout".
#[derive(Clone, Debug, PartialEq)]
pub struct Section { pub id: &'static str, pub title: &'static str, pub details: Vec<Detail> }

/// One row of the property sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail { pub name: String, pub value: DetailValue, also: &'static str }

#[derive(Clone, Debug, PartialEq)]
pub enum DetailValue {
    Text(String),
    /// A key, which the panel shortens in the middle.
    Code(String),
    /// A path or a place in the code. The panel shows `short`, and a click copies `full`.
    Path { full: String, short: Option<String>, key: String },
    /// Each state, and whether it is on.
    Flags(Vec<(&'static str, bool)>),
    Color(Color),
}

impl std::fmt::Display for DetailValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(text) | Self::Code(text) | Self::Path { full: text, .. } => f.write_str(text),
            Self::Flags(flags) => f.write_str(&flags.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect::<Vec<_>>().join(", ")),
            Self::Color(color) => f.write_str(&format_color(*color)),
        }
    }
}

impl Detail {
    fn new(name: &str, value: DetailValue) -> Self { Self { name: name.to_owned(), value, also: "" } }
    fn text(name: &str, value: &str) -> Self { Self::new(name, DetailValue::Text(value.to_owned())) }
    fn code(name: &str, value: &str) -> Self { Self::new(name, DetailValue::Code(value.to_owned())) }
    fn color(name: &str, value: Color) -> Self { Self::new(name, DetailValue::Color(value)) }
    fn path(name: &str, full: &str, short: Option<String>, key: String) -> Self { Self::new(name, DetailValue::Path { full: full.to_owned(), short, key }) }
    fn flags(st: ComponentState) -> Self {
        let mut flags = vec![
            ("Enabled", st.enabled), ("Focused", st.focused), ("Hovered", st.hovered), ("Pressed", st.pressed), ("Active", st.active),
            ("Selected", st.selected),
        ];
        if st.indeterminate { flags.push(("Indeterminate", true)) }
        Self::new("State", DetailValue::Flags(flags)).also("enabled focused hovered pressed active selected indeterminate")
    }
    /// Other words that find this row.
    fn also(mut self, words: &'static str) -> Self { self.also = words; self }

    /// Whether the filter of the panel finds this row. `query` is in small letters.
    pub(super) fn matches(&self, query: &str) -> bool {
        let has = |text: &str| text.to_ascii_lowercase().contains(query);
        query.is_empty() || has(&self.name) || has(self.also) || (!matches!(self.value, DetailValue::Flags(_)) && has(&self.value.to_string()))
    }
}

/// What to look for in a snapshot. Each part that is set must fit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    /// The whole key of the element.
    pub key: Option<String>,
    /// The whole role, such as `button`.
    pub role: Option<String>,
    /// A part of the text or of the accessible name. Capital letters don't matter.
    pub text: Option<String>,
    /// What the filter of the panel takes, such as `:lint`, `:focused` or a part of a name.
    pub filter: Option<String>,
}

impl Query {
    pub fn key(key: impl Into<String>) -> Self { Self { key: Some(key.into()), ..Self::default() } }
    pub fn role(role: impl Into<String>) -> Self { Self { role: Some(role.into()), ..Self::default() } }
    pub fn text(text: impl Into<String>) -> Self { Self { text: Some(text.into()), ..Self::default() } }
    pub fn filter(filter: impl Into<String>) -> Self { Self { filter: Some(filter.into()), ..Self::default() } }

    pub fn matches(&self, node: &NodeRecord) -> bool {
        let info = &node.info;
        let has = |all: &Option<String>, part: &str| all.as_ref().is_some_and(|all| all.to_lowercase().contains(part));
        self.key.as_ref().is_none_or(|key| info.key.as_ref() == Some(key))
            && self.role.as_ref().is_none_or(|role| info.role == role)
            && self.text.as_ref().is_none_or(|text| { let text = text.to_lowercase(); has(&info.text, &text) || has(&info.label, &text) })
            && self.filter.as_ref().is_none_or(|filter| node_matches_query(node, filter))
    }
}

/// What is different in a newer snapshot. Each is the path of an element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes { pub added: Vec<String>, pub removed: Vec<String>, pub changed: Vec<String> }

impl Changes {
    pub fn is_empty(&self) -> bool { self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty() }
    pub fn to_json(&self) -> Value { json!({ "added": self.added, "removed": self.removed, "changed": self.changed }) }
}

impl InspectorSnapshot {
    /// The elements that fit, in the order of the tree.
    pub fn query(&self, query: &Query) -> Vec<&NodeRecord> { self.nodes.iter().filter(|node| query.matches(node)).collect() }

    /// The rows of the property sheet for this element. The panel draws these. It leaves out the counters of `memo_pure` when the user
    /// turned them off.
    pub fn details(&self, node: &NodeRecord) -> Vec<Section> {
        let all = [
            ("layout", "Layout", layout(self, node)), ("state", "State", state(self, node)), ("paint", "Paint", paint(self, node)),
            ("text", "Text", text(self, node)), ("a11y", "Accessibility", accessibility(node)),
        ];
        all.into_iter().filter(|(_, _, details)| !details.is_empty()).map(|(id, title, details)| Section { id, title, details }).collect()
    }

    /// The whole frame: its summary, and each element in short. The children come after their parent, with a larger `depth`.
    pub fn to_json(&self) -> Value {
        let s = &self.summary;
        json!({
            "frame": s.frame_seq,
            "viewport": [number(s.viewport.0), number(s.viewport.1)],
            "scale": number(s.scale),
            "window_active": s.window_active,
            "focused": s.focused_key,
            "hovered": s.hovered_key,
            "pressed": s.pressed_key,
            "popup": s.active_popup,
            "lint": { "errors": s.lint_error_count, "warnings": s.lint_warning_count },
            "elements": self.nodes.iter().map(|node| self.short_json(node)).collect::<Vec<_>>(),
        })
    }

    /// One element in short, as in [`to_json`](Self::to_json).
    pub fn short_json(&self, node: &NodeRecord) -> Value {
        let e = &node.info;
        let mut map = Map::from_iter([("path".to_owned(), json!(e.path)), ("depth".to_owned(), json!(node.depth)), ("rect".to_owned(), numbers(&e.rect))]);
        let mut add = |name: &str, value: Value| if !value.is_null() { map.insert(name.to_owned(), value); };
        add("key", json!(e.key));
        add("component", json!(node.meta.as_ref().map(|meta| meta.component)));
        add("role", json!((!matches!(e.role, "" | "none" | "group")).then_some(e.role)));
        add("label", json!(e.label));
        add("text", json!(e.text));
        add("lint", json!((!node.lints.is_empty()).then_some(node.lints.len())));
        Value::Object(map)
    }

    /// All that the inspector knows about one element. `sections` has the texts of the panel, and the rest has the values.
    pub fn node_json(&self, node: &NodeRecord) -> Value {
        let mut json = self.values_json(node);
        json["sections"] = self.details(node).iter().map(|section| json!({
            "id": section.id, "title": section.title,
            "rows": section.details.iter().map(|row| json!({ "name": row.name, "value": row.value.to_string() })).collect::<Vec<_>>(),
        })).collect();
        json
    }

    /// [`node_json`](Self::node_json) without the texts of the panel, which look at all elements. What the digest of a snapshot has
    /// must be here too, so that [`changes_since`](Self::changes_since) finds each change that [`InspectorBridge::changed`](super::InspectorBridge::changed) tells.
    fn values_json(&self, node: &NodeRecord) -> Value {
        let e = &node.info;
        let path = |i: usize| self.nodes[i].info.path.as_str();
        let place = |at: Option<&Location<'_>>| at.map(|at| json!({ "file": at.file(), "line": at.line(), "column": at.column() }));
        let meta = node.meta.as_ref();
        json!({
            "path": e.path,
            "key": e.key,
            "title": node.display_title(),
            "component": meta.map(|meta| meta.component),
            "source": place(meta.and_then(|meta| meta.caller)),
            "popup_scope": meta.and_then(|meta| meta.popup_scope.as_deref()),
            "under_pointer": e.hover > 0.0,
            "parent": e.parent.map(path),
            "children": node.children.iter().map(|&i| path(i)).collect::<Vec<_>>(),
            "layout": {
                "rect": numbers(&e.rect), "visible": numbers(&e.visible), "content": numbers(&node.content_rect()), "inset": numbers(&e.inset),
                "target": numbers(&e.target), "scale": number(e.scale), "clips": e.clips, "clipped": node.is_clipped(), "raised": e.raised,
                "scrolls": e.scroll_axes, "scrolled": numbers(&e.scrolled), "scrolling": e.scrolling,
            },
            "state": node.effective_state().map(|st| json!({
                "enabled": st.enabled, "focused": st.focused, "hovered": st.hovered, "pressed": st.pressed, "active": st.active,
                "selected": st.selected, "indeterminate": st.indeterminate, "fill_rule": choose_winner(st), "border_rule": choose_border_winner(st),
            })),
            "props": meta.map(|meta| meta.props.iter().map(|(name, value)| ((*name).to_owned(), json!(value))).collect::<Map<_, _>>()),
            "memo": node.memo.map(|memo| json!({ "rebuilt": memo.rebuilds, "skipped": memo.skipped, "source": place(memo.caller) })),
            "paint": { "fill": format_color(e.fill), "radius": number(e.radius), "opacity": number(e.opacity), "blur": number(e.blur) },
            "text": e.text.as_ref().map(|text| json!({
                "content": text, "color": e.text_color.map(format_color),
                "family": e.text_style.as_ref().and_then(|style| style.family.as_deref()),
                "size": e.text_style.as_ref().map(|style| number(style.size)),
                "line_height": e.text_style.as_ref().map(|style| number(style.line_height)),
                "weight": e.text_style.as_ref().map(|style| number(style.weight)),
                "shaped": e.text_size.map(|size| numbers(&size)), "wraps": e.wrap, "ellipsis": e.truncate, "cut": e.text_cut,
            })),
            "caret": e.caret.map(|caret| numbers(&caret)),
            "accessibility": {
                "role": e.role, "label": e.label, "help": e.help, "focusable": e.focusable, "focused": e.focused, "focus_visible": e.focus_visible,
                "selected": e.item_selected, "expanded": e.expanded, "disabled": e.inert, "level": e.level,
            },
            "lint": node.lints.iter().map(lint_json).collect::<Vec<_>>(),
        })
    }

    /// What is different here, compared with an earlier snapshot. An element is changed when any of its own data in
    /// [`node_json`](Self::node_json) is, but the counters of `memo_pure` don't count.
    pub fn changes_since(&self, before: &Self) -> Changes {
        let paths = |snap: &Self| snap.by_path.keys().cloned().collect::<BTreeSet<_>>();
        let (old, new) = (paths(before), paths(self));
        let own = |snap: &Self, path: &String| {
            let mut json = snap.values_json(&snap.nodes[snap.by_path[path]]);
            if let Some(memo) = json["memo"].as_object_mut() { memo.retain(|name, _| name == "source") }
            json
        };
        Changes {
            added: new.difference(&old).cloned().collect(), removed: old.difference(&new).cloned().collect(),
            changed: new.intersection(&old).filter(|path| own(self, path) != own(before, path)).cloned().collect(),
        }
    }
}

fn lint_json(v: &Violation) -> Value {
    let mut json = v.to_json();
    json["message"] = json!(human_lint_message(v));
    json["severity"] = json!(if is_error_rule(&v.rule) { "error" } else { "warning" });
    json
}

/// With at most two places after the point, so that a number has no noise such as 12.300000190734863.
fn number(v: f32) -> Value { json!((f64::from(v) * 100.0).round() / 100.0) }
fn numbers(all: &[f32]) -> Value { all.iter().map(|&v| number(v)).collect() }

fn layout(snap: &InspectorSnapshot, node: &NodeRecord) -> Vec<Detail> {
    let e = &node.info;
    let [x, y, w, h] = e.rect;
    let [_, _, cw, ch] = node.content_rect();
    let scale = snap.summary.scale;
    let mut rows = Vec::new();

    rows.push(Detail::text("Position", &format!("{}, {}", fmt_num(x), fmt_num(y))));
    rows.push(Detail::text("Size", &format!("{} × {}", fmt_num(w), fmt_num(h))));
    if (cw - w).abs() > 0.05 || (ch - h).abs() > 0.05 {
        rows.push(Detail::text("Content", &format!("{} × {}", fmt_num(cw), fmt_num(ch))));
    }
    if node.is_clipped() {
        rows.push(Detail::text("Visible",
            &format!(
                "{}, {} · {} × {} (clipped)",
                fmt_num(e.visible[0]),
                fmt_num(e.visible[1]),
                fmt_num(e.visible[2]),
                fmt_num(e.visible[3])
            ),
        ));
    }
    if (e.target[2] - w).abs() > 0.5 || (e.target[3] - h).abs() > 0.5 {
        rows.push(Detail::text("Hit target",
            &format!("{} × {}", fmt_num(e.target[2]), fmt_num(e.target[3])),
        ));
    }
    rows.push(Detail::text("Device pixels",
        &format!(
            "{} × {} at {}×",
            fmt_num((w * scale).round()),
            fmt_num((h * scale).round()),
            fmt_num(scale)
        ),
    ));

    // Only list true layout behaviours; omit false booleans entirely.
    let mut behaviours = Vec::new();
    if e.clips {
        behaviours.push("Clips children");
    }
    if e.raised {
        behaviours.push("Popup layer");
    }
    match e.scroll_axes {
        [true, true] => behaviours.push("Scrolls both axes"),
        [true, false] => behaviours.push("Scrolls horizontally"),
        [false, true] => behaviours.push("Scrolls vertically"),
        [false, false] => {}
    }
    if (e.scale - 1.0).abs() > 0.01 {
        rows.push(Detail::text("Transform scale", &fmt_num(e.scale)));
    }
    if !behaviours.is_empty() {
        rows.push(Detail::text("Behavior", &behaviours.join(", ")));
    }
    if e.scrolled[0].abs() > 0.5 || e.scrolled[1].abs() > 0.5 || e.scrolling {
        rows.push(Detail::text("Scroll offset",
            &format!("{}, {}", fmt_num(e.scrolled[0]), fmt_num(e.scrolled[1])),
        ));
    }

    rows.push(Detail::text("Hierarchy",
        &format_hierarchy(node.children.len(), node.subtree_size.saturating_sub(1)),
    ));
    rows.push(Detail::path("Path", &e.path, None, "__insp_copy_path".into()));
    rows
}

fn state(snap: &InspectorSnapshot, node: &NodeRecord) -> Vec<Detail> {
    let mut rows = Vec::new();
    rows.push(Detail::text("Component", &node.display_title()));
    if let Some(k) = &node.info.key {
        rows.push(Detail::code("Key", &format!("#{k}")));
    }

    if let Some(meta) = &node.meta {
        if let Some(loc) = meta.caller {
            let full = format!("{}:{}:{}", loc.file(), loc.line(), loc.column());
            let short = short_location(loc);
            rows.push(Detail::path("Source", &full, Some(short), "__insp_copy_src".into()));
        }
        if let Some(pop) = &meta.popup_scope {
            rows.push(Detail::code("Popup scope", pop));
        }
    } else if let Some(m) = node.memo
        && let Some(loc) = m.caller
    {
        let full = format!("{}:{}:{}", loc.file(), loc.line(), loc.column());
        let short = short_location(loc);
        rows.push(Detail::path("Memo source", &full, Some(short), "__insp_copy_msrc".into()));
    }

    if let Some(st) = node.effective_state() {
        rows.push(Detail::flags(st));
        rows.push(Detail::text("Fill rule", choose_winner(st)));
        rows.push(Detail::text("Border rule", choose_border_winner(st)));
    }

    if let Some(meta) = &node.meta {
        for (idx, (k, v)) in meta.props.iter().enumerate() {
            let nice_k = humanize_prop_name(k);
            let clean_v = v.trim_matches('"');
            let is_path_like = k.contains("asset") || k.contains("path") || clean_v.contains('/');
            let row = if is_path_like { Detail::path(&nice_k, clean_v, None, format!("__insp_copy_prop_{idx}")) } else { Detail::text(&nice_k, clean_v) };
            rows.push(row.also(k));
        }
    }

    // Memo counters: node's own memo first, else nearest ancestor memo, or summary if active.
    let memo_info = node.memo.map(|m| (None, m)).or_else(|| {
        snap.ancestors(&node.info.path)
            .into_iter()
            .rev()
            .find_map(|idx| snap.nodes[idx].memo.map(|m| (snap.nodes[idx].info.key.as_deref(), m)))
    });
    if let Some((anc_key, m)) = memo_info {
        let total = m.rebuilds + m.skipped;
        let pct = if total > 0 { (m.skipped as f32 / total as f32 * 100.0).round() as u32 } else { 0 };
        let val = match anc_key {
            Some(ak) => format!("{} rebuilt, {} skipped ({pct}% cached in #{ak})", m.rebuilds, m.skipped),
            None => format!("{} rebuilt, {} skipped ({pct}% cached)", m.rebuilds, m.skipped),
        };
        rows.push(Detail::text(MEMO, &val).also("memo_pure commits"));
    }

    if let Some(pop) = &snap.summary.active_popup {
        rows.push(Detail::code("Open popup", pop));
    }
    rows
}

fn paint(snap: &InspectorSnapshot, node: &NodeRecord) -> Vec<Detail> {
    let e = &node.info;
    let mut rows = Vec::new();

    if e.fill.a > 0.001 {
        rows.push(Detail::color("Fill", e.fill));
    }
    if e.radius > 0.01 {
        rows.push(Detail::text("Corner radius", &format!("{} pt", fmt_num(e.radius))));
    }
    if (e.opacity - 1.0).abs() > 0.005 {
        rows.push(Detail::text("Opacity", &fmt_num(e.opacity)));
    }
    if e.blur > 0.01 {
        rows.push(Detail::text("Blur", &format!("{} pt", fmt_num(e.blur))));
    }

    // Surface painted fills from composite children when the outer wrapper itself is transparent.
    let prefix = format!("{}/", e.path);
    let mut seen_fills = 0usize;
    for cn in &snap.nodes {
        if seen_fills >= 3 {
            break;
        }
        if cn.info.path.starts_with(&prefix) && cn.info.fill.a > 0.001 && cn.info.text.is_none() {
            let label = match &cn.info.key {
                Some(k) => format!("#{k} fill"),
                None if seen_fills == 0 && e.fill.a <= 0.001 => "Surface fill".to_owned(),
                None => format!("Layer {} fill", seen_fills + 1),
            };
            rows.push(Detail::color(&label, cn.info.fill));
            seen_fills += 1;
        }
    }

    if rows.is_empty() {
        rows.push(Detail::text("Fill", "Transparent"));
    }
    rows
}

fn text(snap: &InspectorSnapshot, node: &NodeRecord) -> Vec<Detail> {
    // Show node's own text, or the primary text child of a composite control (e.g. a Button or MenuItem).
    let prefix = format!("{}/", node.info.path);
    let text_source: Option<&NodeRecord> = if node.info.text.is_some() {
        Some(node)
    } else {
        snap.nodes
            .iter()
            .find(|n| n.info.path.starts_with(&prefix) && n.info.text.as_ref().is_some_and(|s| !s.is_empty()))
    };

    let Some(tn) = text_source else {
        return Vec::new();
    };
    let e = &tn.info;
    let mut rows = Vec::new();

    if let Some(txt) = &e.text
        && !txt.is_empty()
    {
        rows.push(Detail::text("Content", txt));
    }
    if let Some(tc) = e.text_color {
        rows.push(Detail::color("Color", tc));
    }
    if let Some(ts) = &e.text_style {
        // The family Rune shaped the text in, after the family list's fallbacks.
        let fam = ts.family.as_deref().unwrap_or("Inter");
        let weight = match ts.weight.round() as u16 {
            400 => "Regular".to_owned(),
            500 => "Medium".to_owned(),
            600 => "SemiBold".to_owned(),
            700 => "Bold".to_owned(),
            w => format!("w{w}"),
        };
        rows.push(Detail::text("Font",
            &format!("{fam} {}, {weight} · line {}", fmt_num(ts.size), fmt_num(ts.line_height)),
        ));
    }
    if let Some([tw, th]) = e.text_size {
        rows.push(Detail::text("Shaped size", &format!("{} × {} pt", fmt_num(tw), fmt_num(th))));
    }

    let mut flow = Vec::new();
    if e.wrap {
        flow.push("Wraps");
    } else {
        flow.push("Single line");
    }
    if e.truncate {
        flow.push(if e.text_cut { "Ellipsized (cut)" } else { "Ellipsis enabled" });
    }
    rows.push(Detail::text("Wrapping", &flow.join(", ")));

    if let Some(c) = e.caret {
        rows.push(Detail::text("Caret",
            &format!("{}, {} · {} × {} pt", fmt_num(c[0]), fmt_num(c[1]), fmt_num(c[2]), fmt_num(c[3])),
        ));
    }
    rows
}

fn accessibility(node: &NodeRecord) -> Vec<Detail> {
    let e = &node.info;
    let mut rows = Vec::new();

    if !e.role.is_empty() && e.role != "none" {
        rows.push(Detail::text("Role", e.role));
    }
    if let Some(lbl) = &e.label
        && !lbl.is_empty()
    {
        rows.push(Detail::text("Label", lbl));
    }
    if let Some(help) = &e.help
        && !help.is_empty()
    {
        rows.push(Detail::text("Tooltip", help));
    }

    let mut traits = Vec::new();
    if e.focusable {
        traits.push("Focusable");
    }
    if e.focused {
        traits.push("Focused");
    }
    if e.focus_visible {
        traits.push("Focus ring");
    }
    if e.item_selected {
        traits.push("Selected");
    }
    if let Some(exp) = e.expanded {
        traits.push(if exp { "Expanded" } else { "Collapsed" });
    }
    if e.inert {
        traits.push("Disabled");
    }
    if !traits.is_empty() {
        rows.push(Detail::text("Traits", &traits.join(", ")));
    }
    if let Some(lvl) = e.level {
        rows.push(Detail::text("Heading level", &lvl.to_string()));
    }
    rows
}

pub(super) fn fmt_num(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 0.05 {
        format!("{}", r.round() as i32)
    } else {
        format!("{r:.1}")
    }
}

fn format_hierarchy(direct_children: usize, descendants: usize) -> String {
    if direct_children == 0 {
        return "Leaf".to_owned();
    }
    let ch = if direct_children == 1 {
        "1 child".to_owned()
    } else {
        format!("{direct_children} children")
    };
    if descendants <= direct_children {
        ch
    } else {
        format!("{ch}, {descendants} descendants")
    }
}

fn humanize_prop_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for (i, ch) in raw.chars().enumerate() {
        if i == 0 {
            out.extend(ch.to_uppercase());
        } else if ch == '_' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

/// The file without its folder, and the line. A path of Windows has `\\`.
fn short_location(loc: &Location<'_>) -> String {
    format!("{}:{}", loc.file().rsplit(['/', '\\']).next().unwrap_or_default(), loc.line())
}

pub(super) fn human_lint_message(v: &Violation) -> String {
    let amt = v.overflow_pt.round().max(1.0) as i32;
    match v.rule.as_str() {
        "text-overflow" => {
            if v.overflow_pt > 0.0 {
                format!("The text overflows its container by {amt} pt.")
            } else {
                "The text overflows its container.".to_owned()
            }
        }
        "clip" => {
            if v.overflow_pt > 0.0 {
                format!("Clipped by an ancestor container by {amt} pt.")
            } else {
                "Clipped by a non-scrolling ancestor container.".to_owned()
            }
        }
        "escape" => format!("Extends {amt} pt horizontally outside its parent container."),
        "offscreen" => format!("Extends {amt} pt past the edge of the window."),
        "text-overlap" => "Overlaps another visible text element in the same layer.".to_owned(),
        "duplicate-key" => "Shares the same element key with another mounted node.".to_owned(),
        "control-overlap" => "Interactive bounds overlap another control.".to_owned(),
        "focus-occluded" => "Has keyboard focus while hidden, clipped, or covered.".to_owned(),
        "caret-clipped" => "The text caret extends outside the input's visible area.".to_owned(),
        "unnecessary-ellipsis" => {
            "Truncates text even though its row still has free space.".to_owned()
        }
        "text-hygiene" => "Contains unformatted placeholders, replacement characters, or trailing spaces.".to_owned(),
        "border-overpaint" => "Child content paints over the ancestor's border.".to_owned(),
        "a11y-unnamed-control" => "Interactive control has no accessible label.".to_owned(),
        "a11y-input-role" => "Single-line input is exposed as a multiline text field.".to_owned(),
        "tiny-hit-target" => "Interactive hit target is smaller than 12 × 12 pt.".to_owned(),
        "icon-raster-mismatch" => "Icon bitmap is stretched relative to its drawn size.".to_owned(),
        "icon-pixel-grid" => "Icon is not aligned to integer device pixels.".to_owned(),
        "invisible-text-contrast" => "Text has insufficient contrast against its background.".to_owned(),
        _ => v.detail.clone(),
    }
}

pub(super) fn node_matches_query(node: &NodeRecord, q: &str) -> bool {
    let q = q.trim();
    if q.is_empty() {
        return true;
    }
    match q {
        ":lint" | ":error" | ":warn" => !node.lints.is_empty(),
        ":focused" | ":focus" => node.effective_state().is_some_and(|s| s.focused) || node.info.focused,
        ":hovered" | ":hover" => {
            node.effective_state().is_some_and(|s| s.hovered) || node.info.hover > 0.0
        }
        ":clipped" | ":clip" => node.is_clipped(),
        ":memo" => node.memo.is_some(),
        _ => {
            let ql = q.to_ascii_lowercase();
            let needle = ql.strip_prefix('#').unwrap_or(&ql);
            node.info.key.as_deref().is_some_and(|k| k.to_ascii_lowercase().contains(needle))
                || node.info.role.to_ascii_lowercase().contains(&ql)
                || node.display_title().to_ascii_lowercase().contains(&ql)
                || node.info.text.as_deref().is_some_and(|t| t.to_ascii_lowercase().contains(&ql))
                || node.info.label.as_deref().is_some_and(|l| l.to_ascii_lowercase().contains(&ql))
                || node.meta.as_ref().is_some_and(|m| {
                    m.caller.is_some_and(|c| c.file().to_ascii_lowercase().contains(&ql))
                        || m.props.iter().any(|(pk, pv)| {
                            pk.to_ascii_lowercase().contains(&ql)
                                || pv.to_ascii_lowercase().contains(&ql)
                        })
                })
        }
    }
}
