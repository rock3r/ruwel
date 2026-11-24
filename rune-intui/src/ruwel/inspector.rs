//! Reactive Layout Inspector for Ruwel (`Ctrl+Alt+Click` or `F12` / `Ctrl+Shift+I`).
//!
//! See `docs/LAYOUT_INSPECTOR.md` for the user and architecture guide. Styled as an Int UI tool
//! window using Ruwel's own components, theme tokens, and New UI icons:
//! - **IntelliJ Platform UI Inspector**: `Ctrl+Alt+Click` entry that consumes the click without
//!   activating controls or closing open popups, bottom ancestor breadcrumbs collapsing anonymous
//!   layout boxes, call-site source location (`#[track_caller]`), resolved [`ComponentState`] flags
//!   and colour rule winners, and inline accessibility/layout problem rows.
//! - **Jetpack Compose Layout Inspector**: live reactive updates on every drawn frame while open,
//!   filter toggle for layout-only nodes, single scrolling property sheet with collapsible
//!   [`group_header`] sections, and live [`memo_pure`](super::memo_pure) rebuild vs. skipped-commit
//!   counters.
//! - **Chrome DevTools**: neutral concentric Box Model diagram with an accent-outlined content box,
//!   distinct hover vs. selection viewport overlay with parent-bounded dashed guides and a
//!   `TooltipStyle` tag, instant search/property filter (`:lint`, `:focused`, `:hovered`,
//!   `:clipped`, `:memo`), and right, bottom, or separate OS window view modes.

use super::icons::{Embedded, IconHints, IconKey};
use super::search_text_field::{SearchKeys, SearchTextField};
use super::layout_lint::{self, Violation};
use super::{
    ComponentState, DividerLook, HasIx, Icons, Ix, Orientation, Panes, SplitKeys, Theme,
    divider_with, group_header, horizontal_split_layout, icon_action_button,
    toggleable_icon_action_button, vertical_split_layout, view_pass,
};
use rune::render::{KIND_GLYPH, KIND_IMAGE, KIND_LAYER, KIND_RECT};
use rune::{
    App as RuneApp, AppHandle, AppSpec, Chord, Color, Cursor, Cx, Drag, El, ElementInfo, Key, KeyEvent,
    Mods, Phase, PointerButton, PointerEvent, PointerPress, Runtime, ScrollSpec, Shadow, TextEdit,
    Tx, WindowHandle, WindowOptions, WindowSpec, col, el, row, spacer, text,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::Location;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const WORKSPACE_KEY: &str = "__insp_workspace";
const STAGE_KEY: &str = "__insp_stage";
const STAGE_PREFIX: &str = "__insp_workspace/__insp_stage/";
const OVERLAY_KEY: &str = "__insp_overlay";
/// The selection box in the viewport overlay.
const OVERLAY_SEL_KEY: &str = "__insp_overlay_sel";
const HUD_TAG_KEY: &str = "__insp_hud_tag";
const VEIL_KEY: &str = "__insp_veil";
const DIVIDER_KEY: &str = "__insp_divider";
const PANEL_KEY: &str = "__insp_panel";
const FILTER_KEY: &str = "__insp_filter";
const TREE_SCROLL_KEY: &str = "__insp_tree_scroll";
const PROP_SCROLL_KEY: &str = "__insp_prop_scroll";
const VSPLIT_KEY: &str = "__insp_vsplit";
const VSPLIT_HANDLE_KEY: &str = "__insp_vsplit_handle";
const HSPLIT_KEY: &str = "__insp_hsplit";
const HSPLIT_HANDLE_KEY: &str = "__insp_hsplit_handle";
const WINDOW_KEY: &str = "ruwel_inspector_window";

const ICON_LOCATE: IconKey = IconKey::intellij("general/locate.svg", "expui/general/locate.svg");
const ICON_REFRESH_AUTO: IconKey =
    IconKey::intellij("actions/refresh.svg", "expui/general/refreshAuto.svg");
const ICON_FILTER: IconKey = IconKey::intellij("general/filter.svg", "expui/general/filter.svg");
const ICON_MORE: IconKey = IconKey::intellij("actions/more.svg", "expui/general/moreVertical.svg");
const ICON_HIDE: IconKey =
    IconKey::intellij("general/hideToolWindow.svg", "expui/general/hide.svg");
const ICON_WARNING_PATH: &str = "expui/status/warning.svg";
const ICON_ERROR_PATH: &str = "expui/status/error.svg";

/// Whether an element path belongs to the inspector's own chrome rather than the app under test.
fn is_inspector_chrome_path(path: &str) -> bool {
    path == WORKSPACE_KEY
        || path == "__insp_workspace/__insp_stage"
        || path.split('/').any(|seg| {
            matches!(seg, OVERLAY_KEY | VEIL_KEY | DIVIDER_KEY | PANEL_KEY)
                || (seg.starts_with("__insp_") && seg != WORKSPACE_KEY && seg != STAGE_KEY)
        })
}

/// Canonicalizes an element path by stripping the docked stage wrapper prefix when present.
fn canonical_path(path: &str) -> String {
    path.strip_prefix(STAGE_PREFIX).unwrap_or(path).to_owned()
}

/// Deterministic element key for a tree row so `Tx::scroll_center_in_instant` can reveal it.
pub(crate) fn tree_row_key(path: &str) -> String {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    format!("__insp_row_{:016x}", h.finish())
}

// ---------------------------------------------------------------------------
// Enablement / gating
// ---------------------------------------------------------------------------

/// Set by [`enable_in_release`]. An app that ships the inspector in a release build calls it once.
static APP_OPT_IN: AtomicBool = AtomicBool::new(false);

/// Makes the Layout Inspector available in release builds.
///
/// Call this once at start-up, before [`attach`] or the first [`Inspector::default`]. Without this
/// call (or the `inspector` Cargo feature), a release build has no inspector, and neither the
/// `--inspector` flag nor `RUWEL_INSPECTOR=1` can turn it on. Debug builds do not need it.
pub fn enable_in_release() {
    APP_OPT_IN.store(true, Ordering::Relaxed);
}

/// Decides whether the Layout Inspector is on. This is a pure function, so tests can cover every
/// input.
///
/// - `is_debug`: the build is a debug build (`cfg!(debug_assertions)`).
/// - `feature_on`: the `inspector` Cargo feature is enabled.
/// - `app_opt_in`: the app called [`enable_in_release`].
/// - `cli_flag`: `--inspector` or `--inspect` is on the command line.
/// - `env_value`: the value of `RUWEL_INSPECTOR`, if it is set.
///
/// A debug build always has the inspector available. A release build has it available only when
/// `feature_on || app_opt_in`. When the inspector is not available, the flag and the variable do
/// nothing. When it is available, the flag turns it on, `RUWEL_INSPECTOR=0` turns it off, and
/// `RUWEL_INSPECTOR=1` turns it on. With none of these, it is on.
pub fn inspector_enabled(
    is_debug: bool,
    feature_on: bool,
    app_opt_in: bool,
    cli_flag: bool,
    env_value: Option<&str>,
) -> bool {
    let available = is_debug || feature_on || app_opt_in;
    if !available {
        return false;
    }
    if cli_flag {
        return true;
    }
    if let Some(v) = env_value {
        let v = v.trim();
        if v == "0" || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("off") {
            return false;
        }
        // "1", "true", "on" and any unknown value keep the default, which is on.
    }
    true
}

/// Returns true when the Layout Inspector should be offered in this process.
///
/// Reads the build kind, the `inspector` feature, the app's [`enable_in_release`] call, the
/// command line and `RUWEL_INSPECTOR`, and passes them to [`inspector_enabled`].
pub fn enabled_by_default() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    let (cli_flag, env_value) = (
        rune::extra_args()
            .iter()
            .any(|a| a == "--inspector" || a == "--inspect" || a.starts_with("--inspect=")),
        std::env::var("RUWEL_INSPECTOR").ok(),
    );
    #[cfg(target_arch = "wasm32")]
    let (cli_flag, env_value): (bool, Option<String>) = (false, None);
    inspector_enabled(
        cfg!(debug_assertions),
        cfg!(feature = "inspector"),
        APP_OPT_IN.load(Ordering::Relaxed),
        cli_flag,
        env_value.as_deref(),
    )
}

/// Reads `--inspector` / `--inspect <key>` from extra CLI flags so a window or snapshot can launch
/// with the inspector already open on a target control.
pub fn cli_launch_request() -> (bool, Option<String>) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args = rune::extra_args();
        let mut open = false;
        let mut target = None;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--inspector" => open = true,
                "--inspect" => {
                    open = true;
                    if let Some(next) = args.get(i + 1)
                        && !next.starts_with("--")
                    {
                        target = Some(next.clone());
                        i += 1;
                    }
                }
                s if s.starts_with("--inspect=") => {
                    open = true;
                    let v = s.trim_start_matches("--inspect=");
                    if !v.is_empty() {
                        target = Some(v.to_owned());
                    }
                }
                _ => {}
            }
            i += 1;
        }
        (open, target)
    }
    #[cfg(target_arch = "wasm32")]
    {
        (false, None)
    }
}

// ---------------------------------------------------------------------------
// Thread-local component & memo metadata pass collector
// ---------------------------------------------------------------------------

/// Debug metadata recorded by a Ruwel component during a tracked view pass.
#[derive(Clone, Debug, PartialEq)]
pub struct InspectMeta {
    pub component: &'static str,
    pub caller: Option<&'static Location<'static>>,
    pub state: Option<ComponentState>,
    pub popup_scope: Option<super::UiKey>,
    pub props: Vec<(&'static str, String)>,
}

/// Cumulative [`memo_pure`](super::memo_pure) cache statistics for a memo id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoStats {
    pub rebuilds: u32,
    pub skipped: u32,
    pub caller: Option<&'static Location<'static>>,
}

struct MemoVisit {
    path: String,
    rebuilt: bool,
    caller: &'static Location<'static>,
}

type ScopedMetaKey = (Option<String>, String);

#[derive(Default)]
struct PassCollector {
    by_key: HashMap<ScopedMetaKey, InspectMeta>,
    memos: Vec<MemoVisit>,
    open_memos: Vec<String>,
}

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static PICKING_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static COLLECTOR: RefCell<PassCollector> = RefCell::new(PassCollector::default());
    static INSP_ICONS: Icons =
        Icons::with_sources(Arc::new(|| {}), vec![Box::new(Embedded)]).blocking();
}

fn with_icons<R>(f: impl FnOnce(&Icons) -> R) -> R {
    INSP_ICONS.with(f)
}

/// True while an inspected view pass is recording component metadata on this thread.
#[inline]
pub(crate) fn is_tracking() -> bool {
    TRACKING.get()
}

/// True while the inspector's pick-veil is mounted on this thread, so popup outside-press observers
/// (`popup_layer`) ignore `Ctrl+Alt+Click` presses instead of closing the popup being inspected.
pub(crate) fn is_picking_active() -> bool {
    PICKING_ACTIVE.get()
}

/// Sets what [`is_picking_active`] reads, for a test without an inspected window.
#[cfg(test)]
pub(crate) fn set_picking_active_for_test(picking: bool) { PICKING_ACTIVE.set(picking) }

/// Records component metadata for `key` when an inspected view pass is running. Zero-cost (`Cell`
/// read; `props` is not called) when the inspector is idle or disabled.
#[inline]
pub fn record_component(
    key: &str,
    component: &'static str,
    caller: &'static Location<'static>,
    state: Option<ComponentState>,
    props: impl FnOnce() -> Vec<(&'static str, String)>,
) {
    if !TRACKING.get() {
        return;
    }
    let popup_scope = super::interaction::current_popup_scope();
    let built_props = props();
    COLLECTOR.with_borrow_mut(|c| {
        let memo_scope = c.open_memos.last().cloned();
        c.by_key.insert(
            (memo_scope, key.to_owned()),
            InspectMeta {
                component,
                caller: Some(caller),
                state,
                popup_scope,
                props: built_props,
            },
        );
    });
}

/// Records that [`memo_pure`](super::memo_pure) visited `id` during a tracked view pass. Returns
/// the index in the pass buffer so [`enter_memo_render`] can mark a cache miss if the render fn runs.
#[inline]
pub(crate) fn note_memo_visit(id: &str, caller: &'static Location<'static>) -> Option<usize> {
    if !TRACKING.get() {
        return None;
    }
    COLLECTOR.with_borrow_mut(|c| {
        let path = match c.open_memos.last() {
            Some(parent) => format!("{parent}/{id}"),
            None => id.to_owned(),
        };
        let idx = c.memos.len();
        c.memos.push(MemoVisit { path, rebuilt: false, caller });
        Some(idx)
    })
}

pub(crate) struct MemoRenderGuard(bool);

impl Drop for MemoRenderGuard {
    fn drop(&mut self) {
        if self.0 {
            COLLECTOR.with_borrow_mut(|c| {
                c.open_memos.pop();
            });
        }
    }
}

/// Marks the memo visit at `slot` as rebuilt (cache miss) and scopes nested component metadata
/// and child memos under this memo's path until the returned guard drops.
#[inline]
pub(crate) fn enter_memo_render(slot: Option<usize>) -> MemoRenderGuard {
    let Some(i) = slot else {
        return MemoRenderGuard(false);
    };
    let pushed = COLLECTOR.with_borrow_mut(|c| {
        if let Some(entry) = c.memos.get_mut(i) {
            entry.rebuilt = true;
            let path = entry.path.clone();
            c.open_memos.push(path);
            true
        } else {
            false
        }
    });
    MemoRenderGuard(pushed)
}

/// Runs `build` while collecting component and memo metadata for `bridge`.
fn run_tracked_pass<R>(
    active: bool,
    picking: bool,
    bridge: &InspectorBridge,
    build: impl FnOnce() -> R,
) -> R {
    PICKING_ACTIVE.set(picking);
    if !active {
        return build();
    }
    struct Guard(bool);
    impl Drop for Guard {
        fn drop(&mut self) {
            TRACKING.set(self.0);
            COLLECTOR.with_borrow_mut(|c| {
                c.open_memos.clear();
            });
        }
    }
    COLLECTOR.with_borrow_mut(|c| {
        c.by_key.clear();
        c.memos.clear();
        c.open_memos.clear();
    });
    let _g = Guard(TRACKING.replace(true));
    let out = build();
    let (by_key, memos) = COLLECTOR
        .with_borrow_mut(|c| (std::mem::take(&mut c.by_key), std::mem::take(&mut c.memos)));
    bridge.record_pass(by_key, memos);
    out
}

// ---------------------------------------------------------------------------
// Snapshot & Node model
// ---------------------------------------------------------------------------

/// High-level summary of one captured frame.
#[derive(Clone, Debug, Default)]
pub struct FrameSummary {
    pub frame_seq: u64,
    pub viewport: (f32, f32),
    pub scale: f32,
    pub total_nodes: usize,
    pub component_nodes: usize,
    pub instances_total: usize,
    pub instances_rect: usize,
    pub instances_glyph: usize,
    pub instances_image: usize,
    pub instances_layer: usize,
    pub lint_count: usize,
    pub lint_error_count: usize,
    pub lint_warning_count: usize,
    pub focused_key: Option<String>,
    pub hovered_key: Option<String>,
    pub pressed_key: Option<String>,
    pub active_popup: Option<String>,
    pub window_active: bool,
}

/// One element in an [`InspectorSnapshot`], enriched with Ruwel metadata, state, memo stats and lints.
#[derive(Clone, Debug)]
pub struct NodeRecord {
    pub index: usize,
    pub info: ElementInfo,
    pub depth: usize,
    pub children: Vec<usize>,
    pub subtree_size: usize,
    pub meta: Option<InspectMeta>,
    pub ix_state: Option<ComponentState>,
    pub memo: Option<MemoStats>,
    pub lints: Vec<Violation>,
    pub subtree_lint_count: usize,
    pub is_component: bool,
}

impl NodeRecord {
    /// Short display title for tree rows, breadcrumbs, and viewport tags.
    pub fn display_title(&self) -> String {
        if let Some(m) = &self.meta {
            m.component.to_owned()
        } else if !self.info.role.is_empty() && self.info.role != "group" && self.info.role != "none" {
            self.info.role.to_owned()
        } else if self.info.text.is_some() {
            "text".to_owned()
        } else {
            "box".to_owned()
        }
    }

    /// Best [`ComponentState`] available for this node (explicit component metadata first, else `Ix`).
    pub fn effective_state(&self) -> Option<ComponentState> {
        self.meta.as_ref().and_then(|m| m.state).or(self.ix_state)
    }

    /// Inner content `[x, y, w, h]` after subtracting `inset` (`[left, top, right, bottom]`).
    pub fn content_rect(&self) -> [f32; 4] {
        let [x, y, w, h] = self.info.rect;
        let [l, t, r, b] = self.info.inset;
        [x + l, y + t, (w - l - r).max(0.0), (h - t - b).max(0.0)]
    }

    /// True when ancestor clips cut any edge of `rect` by more than 0.5 pt.
    pub fn is_clipped(&self) -> bool {
        let [rx, ry, rw, rh] = self.info.rect;
        let [vx, vy, vw, vh] = self.info.visible;
        rw > 0.5
            && rh > 0.5
            && ((vx - rx).abs() > 0.5
                || (vy - ry).abs() > 0.5
                || (rw - vw) > 0.5
                || (rh - vh) > 0.5)
    }
}

/// Complete immutable snapshot of an inspected Ruwel frame.
#[derive(Clone, Debug, Default)]
pub struct InspectorSnapshot {
    pub summary: FrameSummary,
    pub nodes: Vec<NodeRecord>,
    pub by_path: HashMap<String, usize>,
    pub by_key: HashMap<String, usize>,
    pub violations: Vec<Violation>,
    pub digest: u64,
}

impl InspectorSnapshot {
    /// Captures a snapshot from `rt`, stripping the inspector's own UI if mounted.
    pub fn capture<S: HasIx>(rt: &Runtime<S>) -> Self {
        let mut bridge = InspectorBridge::default();
        bridge.capture(rt)
    }

    /// Looks up a node by canonical path, falling back to key if `path_or_key` matches a key.
    pub fn find(&self, path_or_key: &str) -> Option<&NodeRecord> {
        self.by_path
            .get(path_or_key)
            .or_else(|| self.by_key.get(path_or_key))
            .and_then(|&i| self.nodes.get(i))
    }

    /// Ancestor chain from outermost root down to `path` (inclusive).
    pub fn ancestors(&self, path: &str) -> Vec<usize> {
        let Some(&start) = self.by_path.get(path) else {
            return Vec::new();
        };
        let mut chain = vec![start];
        let mut cur = self.nodes[start].info.parent;
        while let Some(p) = cur {
            chain.push(p);
            cur = self.nodes[p].info.parent;
        }
        chain.reverse();
        chain
    }

    /// Paint-order hit test at `(x, y)` in window points over the inspected app's elements.
    pub fn pick_at(&self, x: f32, y: f32, prefer_component: bool) -> Option<&NodeRecord> {
        let mut best: Option<(bool, usize)> = None;
        for (i, n) in self.nodes.iter().enumerate() {
            let e = &n.info;
            if e.exiting || e.virtual_extent {
                continue;
            }
            let [vx, vy, vw, vh] = e.visible;
            if vw <= 0.0 || vh <= 0.0 || x < vx || y < vy || x > vx + vw || y > vy + vh {
                continue;
            }
            let invisible_wrapper = e.fill.a <= 0.001
                && e.text.is_none()
                && e.key.is_none()
                && matches!(e.role, "" | "group" | "none" | "presentation");
            let popup_scrim = e.key.as_deref().is_some_and(|k| k.ends_with("__layer"));
            if invisible_wrapper || popup_scrim {
                continue;
            }
            let raised = self.is_in_raised_pass(i);
            match best {
                None => best = Some((raised, i)),
                Some((prev_raised, _)) if raised && !prev_raised => best = Some((true, i)),
                Some((prev_raised, _)) if raised == prev_raised => best = Some((raised, i)),
                _ => {}
            }
        }
        let mut idx = best?.1;
        if prefer_component && !self.nodes[idx].is_component {
            let mut cur = self.nodes[idx].info.parent;
            while let Some(p) = cur {
                if self.nodes[p].is_component {
                    idx = p;
                    break;
                }
                cur = self.nodes[p].info.parent;
            }
        }
        self.nodes.get(idx)
    }

    fn is_in_raised_pass(&self, mut idx: usize) -> bool {
        loop {
            if self.nodes[idx].info.raised {
                return true;
            }
            match self.nodes[idx].info.parent {
                Some(p) => idx = p,
                None => return false,
            }
        }
    }
}

/// Which branch of [`ComponentState::choose`] (fill/content rule) won for `st`.
pub fn choose_winner(st: ComponentState) -> &'static str {
    if !st.enabled {
        "Disabled"
    } else if st.pressed {
        "Pressed"
    } else if st.hovered {
        "Hovered"
    } else if st.focused {
        "Focused"
    } else if st.active {
        "Active"
    } else {
        "Normal"
    }
}

/// Which branch of [`ComponentState::choose_border`] (button border rule) won for `st`.
pub fn choose_border_winner(st: ComponentState) -> &'static str {
    if !st.enabled {
        "Disabled"
    } else if st.focused {
        "Focused"
    } else if st.pressed {
        "Pressed"
    } else if st.hovered {
        "Hovered"
    } else {
        "Normal"
    }
}

/// Formats a [`Color`] as `#RRGGBB` when opaque or `#RRGGBBAA` when translucent.
pub fn format_color(c: Color) -> String {
    let h = c.hex();
    let a = (c.a.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 255 {
        h[..7].to_uppercase()
    } else {
        format!("{}{a:02X}", h[..7].to_uppercase())
    }
}

// ---------------------------------------------------------------------------
// Shared reactive bridge between main Runtime, docked UI, and secondary window
// ---------------------------------------------------------------------------

#[derive(Default)]
struct BridgeInner {
    frame_seq: u64,
    last_digest: u64,
    snapshot: Arc<InspectorSnapshot>,
    memo_totals: HashMap<String, MemoStats>,
    last_meta: HashMap<ScopedMetaKey, InspectMeta>,
}

/// Shared state linking the inspected runtime's `on_frame_drawn` hook to the docked or windowed UI.
#[derive(Clone, Default)]
pub struct InspectorBridge {
    inner: Arc<Mutex<BridgeInner>>,
}

impl std::fmt::Debug for InspectorBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InspectorBridge").finish()
    }
}

impl InspectorBridge {
    pub fn snapshot(&self) -> Arc<InspectorSnapshot> {
        self.inner.lock().expect("inspector bridge lock").snapshot.clone()
    }

    fn record_pass(
        &self,
        by_key: HashMap<ScopedMetaKey, InspectMeta>,
        memos: Vec<MemoVisit>,
    ) {
        let mut guard = self.inner.lock().expect("inspector bridge lock");
        let mut reused_paths: Vec<String> = Vec::new();
        for v in memos {
            let entry = guard.memo_totals.entry(v.path.clone()).or_default();
            entry.caller = Some(v.caller);
            if v.rebuilt {
                entry.rebuilds = entry.rebuilds.saturating_add(1);
            } else {
                entry.skipped = entry.skipped.saturating_add(1);
                reused_paths.push(v.path);
            }
        }
        guard.last_meta.retain(|(scope, _), _| {
            scope.as_deref().is_some_and(|s| {
                reused_paths.iter().any(|m| {
                    s == m
                        || (s.len() > m.len()
                            && s.starts_with(m.as_str())
                            && s.as_bytes()[m.len()] == b'/')
                })
            })
        });
        for (k, v) in by_key {
            guard.last_meta.insert(k, v);
        }
    }

    fn absorb(&self, other: &InspectorBridge) {
        if Arc::ptr_eq(&self.inner, &other.inner) {
            return;
        }
        let src = other.inner.lock().expect("inspector bridge lock");
        let mut dst = self.inner.lock().expect("inspector bridge lock");
        for (k, v) in &src.last_meta {
            dst.last_meta.insert(k.clone(), v.clone());
        }
        for (k, v) in &src.memo_totals {
            dst.memo_totals.insert(k.clone(), *v);
        }
    }

    /// Captures a new [`InspectorSnapshot`] from `rt`. Always publishes the latest snapshot (so
    /// cumulative memo counters stay fresh) and returns `Some(snapshot)` only when the inspected
    /// app's tree, state, metadata, or lints changed since the previous capture.
    pub fn capture_if_changed<S: HasIx>(
        &self,
        rt: &Runtime<S>,
        paused: bool,
    ) -> Option<Arc<InspectorSnapshot>> {
        let mut guard = self.inner.lock().expect("inspector bridge lock");
        if paused && guard.frame_seq > 0 {
            return None;
        }
        let snap = build_snapshot(rt, &mut guard);
        let changed = snap.digest != guard.last_digest || guard.frame_seq <= 1;
        guard.last_digest = snap.digest;
        let arc = Arc::new(snap);
        guard.snapshot = arc.clone();
        changed.then_some(arc)
    }

    /// Unconditionally captures and stores a fresh [`InspectorSnapshot`] from `rt`.
    pub fn capture<S: HasIx>(&mut self, rt: &Runtime<S>) -> InspectorSnapshot {
        let mut guard = self.inner.lock().expect("inspector bridge lock");
        let snap = build_snapshot(rt, &mut guard);
        guard.last_digest = snap.digest;
        guard.snapshot = Arc::new(snap.clone());
        snap
    }
}

fn build_snapshot<S: HasIx>(rt: &Runtime<S>, bridge: &mut BridgeInner) -> InspectorSnapshot {
    let raw_els = rt.elements();
    let stage_viewport = raw_els
        .iter()
        .find(|e| e.path == "__insp_workspace/__insp_stage")
        .map_or(rt.viewport, |e| (e.rect[2].max(1.0), e.rect[3].max(1.0)));

    let mut old_to_new: Vec<Option<usize>> = vec![None; raw_els.len()];
    let mut clean_els: Vec<ElementInfo> = Vec::with_capacity(raw_els.len());
    for (old_idx, mut e) in raw_els.into_iter().enumerate() {
        if is_inspector_chrome_path(&e.path) {
            continue;
        }
        if let Some(p) = e.parent
            && old_to_new[p].is_none()
            && e.path.contains("__insp_")
            && !e.path.starts_with(STAGE_PREFIX)
        {
            continue;
        }
        e.path = canonical_path(&e.path);
        e.parent = e.parent.and_then(|p| old_to_new[p]);
        let new_idx = clean_els.len();
        old_to_new[old_idx] = Some(new_idx);
        clean_els.push(e);
    }

    let mut violations = layout_lint::lint(&clean_els, stage_viewport);
    for mut v in layout_lint::lint_runtime(rt, rt.viewport) {
        if is_inspector_chrome_path(&v.path) || v.key.starts_with("__insp_") {
            continue;
        }
        let runtime_only = matches!(
            v.rule.as_str(),
            "border-overpaint"
                | "a11y-unnamed-control"
                | "a11y-input-role"
                | "tiny-hit-target"
                | "icon-raster-mismatch"
                | "icon-pixel-grid"
                | "invisible-text-contrast"
        );
        if runtime_only {
            v.path = canonical_path(&v.path);
            violations.push(v);
        }
    }

    let mut lints_by_path: HashMap<String, Vec<Violation>> = HashMap::new();
    let mut lints_by_key: HashMap<String, Vec<Violation>> = HashMap::new();
    for v in &violations {
        if !v.path.is_empty() {
            lints_by_path.entry(v.path.clone()).or_default().push(v.clone());
        } else if let Some(k) = &v.element_key {
            lints_by_key.entry(k.clone()).or_default().push(v.clone());
        }
    }

    let ix: &Ix = rt.state.ix();
    let mut nodes: Vec<NodeRecord> = Vec::with_capacity(clean_els.len());
    let mut by_path = HashMap::with_capacity(clean_els.len());
    let mut by_key = HashMap::new();
    let mut active_memo_scope: Vec<Option<String>> = Vec::with_capacity(clean_els.len());
    let mut mounted_scoped_keys: HashSet<ScopedMetaKey> = HashSet::new();

    for (i, info) in clean_els.into_iter().enumerate() {
        let depth = info.parent.map_or(0, |p| nodes[p].depth + 1);
        let parent_scope = info.parent.and_then(|p| active_memo_scope[p].as_deref());
        let key_str = info.key.as_deref();
        let (memo, node_scope) = if let Some(k) = key_str {
            let candidate = match parent_scope {
                Some(ps) => format!("{ps}/{k}"),
                None => k.to_owned(),
            };
            if let Some(&stats) = bridge.memo_totals.get(&candidate) {
                (Some(stats), Some(candidate))
            } else {
                (None, parent_scope.map(str::to_owned))
            }
        } else {
            (None, parent_scope.map(str::to_owned))
        };
        let meta = key_str.and_then(|k| {
            let sk = (node_scope.clone(), k.to_owned());
            let found = bridge.last_meta.get(&sk).cloned();
            mounted_scoped_keys.insert(sk);
            found
        });
        active_memo_scope.push(node_scope);
        let ix_state = key_str.map(|k| synthesize_ix_state(ix, k, &info));

        let mut lints = lints_by_path.remove(&info.path).unwrap_or_default();
        if let Some(k) = key_str
            && let Some(extra) = lints_by_key.remove(k)
        {
            lints.extend(extra);
        }

        let semantic_role = !matches!(info.role, "" | "group" | "none" | "presentation");
        let is_component = meta.is_some()
            || memo.is_some()
            || info.focusable
            || (info.key.is_some() && (semantic_role || info.text.is_some()));

        by_path.insert(info.path.clone(), i);
        if let Some(k) = &info.key {
            by_key.entry(k.clone()).or_insert(i);
        }
        nodes.push(NodeRecord {
            index: i,
            info,
            depth,
            children: Vec::new(),
            subtree_size: 1,
            meta,
            ix_state,
            memo,
            lints,
            subtree_lint_count: 0,
            is_component,
        });
    }
    bridge.last_meta.retain(|sk, _| mounted_scoped_keys.contains(sk));

    for i in 0..nodes.len() {
        if let Some(p) = nodes[i].info.parent {
            nodes[p].children.push(i);
        }
    }
    for i in (0..nodes.len()).rev() {
        let own_lints = nodes[i].lints.len();
        let (sub_size, sub_lints) = nodes[i]
            .children
            .iter()
            .fold((1usize, own_lints), |(sz, ln), &c| {
                (sz + nodes[c].subtree_size, ln + nodes[c].subtree_lint_count)
            });
        nodes[i].subtree_size = sub_size;
        nodes[i].subtree_lint_count = sub_lints;
    }

    let (mut rects, mut glyphs, mut images, mut layers) = (0usize, 0usize, 0usize, 0usize);
    for inst in &rt.instances {
        match inst.params[1] as u32 {
            x if x == KIND_RECT as u32 => rects += 1,
            x if x == KIND_GLYPH as u32 => glyphs += 1,
            x if x == KIND_IMAGE as u32 => images += 1,
            x if x == KIND_LAYER as u32 => layers += 1,
            _ => {}
        }
    }

    fn app_ix_key(k: Option<&str>) -> Option<&str> {
        k.filter(|s| !s.starts_with("__insp_"))
    }

    // Stable digest of the inspected app's tree, component metadata, state, paint, text, a11y,
    // and lints (excluding inspector chrome keys and cumulative memo counters so docked redraws
    // settle in one frame).
    let mut hasher = DefaultHasher::new();
    stage_viewport.0.to_bits().hash(&mut hasher);
    stage_viewport.1.to_bits().hash(&mut hasher);
    rt.env.scale.to_bits().hash(&mut hasher);
    app_ix_key(ix.hovered.as_deref()).hash(&mut hasher);
    app_ix_key(ix.pressed.as_deref()).hash(&mut hasher);
    app_ix_key(ix.focused.as_deref()).hash(&mut hasher);
    app_ix_key(ix.popup.as_deref()).hash(&mut hasher);
    ix.window_active.hash(&mut hasher);
    violations.len().hash(&mut hasher);
    for v in &violations {
        (
            v.rule.as_str(),
            v.path.as_str(),
            v.element_key.as_deref(),
            v.detail.as_str(),
            (v.overflow_pt * 8.0).round().to_bits(),
        )
            .hash(&mut hasher);
    }
    for n in &nodes {
        let e = &n.info;
        (
            e.path.as_str(),
            e.key.as_deref(),
            e.role,
            e.text.as_deref(),
            e.label.as_deref(),
            e.help.as_deref(),
        )
            .hash(&mut hasher);
        for v in e.rect {
            (v * 8.0).round().to_bits().hash(&mut hasher);
        }
        for v in e.visible {
            (v * 8.0).round().to_bits().hash(&mut hasher);
        }
        for v in e.inset {
            (v * 8.0).round().to_bits().hash(&mut hasher);
        }
        for v in e.target {
            (v * 8.0).round().to_bits().hash(&mut hasher);
        }
        for v in e.scrolled {
            (v * 8.0).round().to_bits().hash(&mut hasher);
        }
        (e.scale * 100.0).round().to_bits().hash(&mut hasher);
        (e.clips, e.raised, e.scroll_axes, e.scrolling).hash(&mut hasher);
        format_color(e.fill).hash(&mut hasher);
        (e.radius * 10.0).round().to_bits().hash(&mut hasher);
        (e.opacity * 255.0).round().to_bits().hash(&mut hasher);
        (e.blur * 10.0).round().to_bits().hash(&mut hasher);
        e.text_color.map(format_color).hash(&mut hasher);
        if let Some(ts) = &e.text_style {
            (
                (ts.size * 10.0).round().to_bits(),
                (ts.line_height * 10.0).round().to_bits(),
                ts.weight.round() as u16,
            )
                .hash(&mut hasher);
            match ts.family {
                rune::Family::Sans => 0u8.hash(&mut hasher),
                rune::Family::Mono => 1u8.hash(&mut hasher),
                rune::Family::SystemMono => 2u8.hash(&mut hasher),
                rune::Family::Named(f) => {
                    3u8.hash(&mut hasher);
                    f.hash(&mut hasher);
                }
            }
        } else {
            None::<u8>.hash(&mut hasher);
        }
        e.text_size
            .map(|[tw, th]| [(tw * 8.0).round().to_bits(), (th * 8.0).round().to_bits()])
            .hash(&mut hasher);
        (e.wrap, e.truncate, e.text_cut).hash(&mut hasher);
        e.caret
            .map(|c| c.map(|v| (v * 8.0).round().to_bits()))
            .hash(&mut hasher);
        (
            e.focusable,
            e.focused,
            e.focus_visible,
            e.item_selected,
            e.expanded,
            e.inert,
            e.level,
            e.hover > 0.0,
        )
            .hash(&mut hasher);
        if let Some(st) = n.ix_state {
            (
                st.enabled,
                st.focused,
                st.hovered,
                st.pressed,
                st.active,
                st.selected,
                st.indeterminate,
            )
                .hash(&mut hasher);
        }
        if let Some(m) = &n.meta {
            m.component.hash(&mut hasher);
            m.popup_scope.hash(&mut hasher);
            m.caller
                .map(|l| (l.file(), l.line(), l.column()))
                .hash(&mut hasher);
            if let Some(st) = m.state {
                (
                    st.enabled,
                    st.focused,
                    st.hovered,
                    st.pressed,
                    st.active,
                    st.selected,
                    st.indeterminate,
                )
                    .hash(&mut hasher);
            }
            m.props.hash(&mut hasher);
        }
        n.memo
            .and_then(|m| m.caller)
            .map(|l| (l.file(), l.line(), l.column()))
            .hash(&mut hasher);
    }
    let digest = hasher.finish();

    bridge.frame_seq = bridge.frame_seq.wrapping_add(1);
    let component_nodes = nodes.iter().filter(|n| n.is_component).count();
    let lint_error_count = violations.iter().filter(|v| is_error_rule(&v.rule)).count();
    let lint_warning_count = violations.len().saturating_sub(lint_error_count);
    let summary = FrameSummary {
        frame_seq: bridge.frame_seq,
        viewport: stage_viewport,
        scale: rt.env.scale,
        total_nodes: nodes.len(),
        component_nodes,
        instances_total: rt.instances.len(),
        instances_rect: rects,
        instances_glyph: glyphs,
        instances_image: images,
        instances_layer: layers,
        lint_count: violations.len(),
        lint_error_count,
        lint_warning_count,
        focused_key: app_ix_key(ix.focused.as_deref()).map(str::to_owned),
        hovered_key: app_ix_key(ix.hovered.as_deref()).map(str::to_owned),
        pressed_key: app_ix_key(ix.pressed.as_deref()).map(str::to_owned),
        active_popup: app_ix_key(ix.popup.as_deref()).map(str::to_owned),
        window_active: ix.window_active,
    };

    InspectorSnapshot { summary, nodes, by_path, by_key, violations, digest }
}

fn synthesize_ix_state(ix: &Ix, key: &str, info: &ElementInfo) -> ComponentState {
    let enabled = !info.inert;
    let hovered = ix.hovered.as_deref() == Some(key) && ix.press_left.as_deref() != Some(key);
    let pressed = ix.pressed.as_deref() == Some(key);
    let focused = info.focused
        || ix.focused.as_deref() == Some(key)
        || ((ix.popup.is_some() || ix.focused_in.is_some()) && ix.focused_behind.as_deref() == Some(key));
    let active = ix.tracks_activation && ix.window_active;
    ComponentState {
        enabled,
        focused,
        hovered,
        pressed,
        active,
        selected: info.item_selected,
        indeterminate: false,
    }
}

// ---------------------------------------------------------------------------
// Inspector UI State & Trait
// ---------------------------------------------------------------------------

/// Where the inspector tool window renders when open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockMode {
    #[default]
    Right,
    Bottom,
    Window,
}

/// Whether the tree shows condensed Ruwel/semantic components or every Rune layout box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TreeFilterMode {
    #[default]
    Components,
    AllNodes,
}

/// Commands forwarded from a detached inspector window back to the main inspected app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteCmd {
    SetPick(bool),
    SetPaused(bool),
    SetShowOverlay(bool),
    SetShowMemo(bool),
    SetTreeMode(TreeFilterMode),
    SetDock(DockMode),
    Select(Option<String>),
    Hover(Option<String>),
    Close,
}

type ErasedKeyHandler =
    Arc<dyn Fn(&mut dyn std::any::Any, &KeyEvent, &mut Tx) -> bool + Send + Sync>;

/// The inspector's shortcuts (#553), which an app can remap or turn off: an empty list, or
/// `click_pick: None`, turns that shortcut off. Each chord is a `rune::Chord`, as
/// `Chord::parse("mod+alt+i")` writes it (`mod` is ⌘ on macOS and Ctrl elsewhere).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectorShortcuts {
    /// Open or close the inspector. By default `F12`, `Ctrl+Shift+I`, and `Cmd+Option+I`
    /// (`Ctrl+Alt+I` off macOS).
    pub toggle: Vec<Chord>,
    /// Start or stop picking an element, while the inspector is open: it does nothing while the
    /// inspector is closed. By default `Ctrl+Shift+C` and `Cmd+Shift+C`.
    pub pick: Vec<Chord>,
    /// The modifiers that, held, make a click pick the element under the pointer and open the
    /// inspector on it. By default `Ctrl+Alt` (`Control+Option` on macOS).
    pub click_pick: Option<Mods>,
}

impl Default for InspectorShortcuts {
    fn default() -> Self {
        let chords = |specs: &[&str]| specs.iter().map(|s| Chord::parse(s).expect("a valid chord")).collect();
        InspectorShortcuts {
            toggle: chords(&["f12", "ctrl+shift+i", "mod+alt+i"]),
            pick: chords(&["ctrl+shift+c", "mod+shift+c"]),
            click_pick: Some(Mods { ctrl: true, alt: true, ..Mods::default() }),
        }
    }
}

impl InspectorShortcuts {
    /// Whether `mods` hold every modifier of the click-pick shortcut, when it is on.
    fn click_picks(&self, mods: Mods) -> bool {
        self.click_pick.is_some_and(|m| (!m.ctrl || mods.ctrl) && (!m.alt || mods.alt) && (!m.shift || mods.shift) && (!m.cmd || mods.cmd))
    }
}

/// State of the Layout Inspector embedded in an app's state struct (`HasInspector`).
pub struct Inspector {
    pub enabled: bool,
    pub open: bool,
    pub dock: DockMode,
    pub dock_size: f32,
    pub split_fraction: f32,
    pub tree_mode: TreeFilterMode,
    pub pick_mode: bool,
    pub ctrl_alt_held: bool,
    pub paused: bool,
    pub show_overlay: bool,
    pub show_memo_in_sheet: bool,
    pub more_open: bool,
    pub hovered_path: Option<String>,
    pub selected_path: Option<String>,
    pub pending_reveal: Option<String>,
    pub copied_value: Option<String>,
    pub filter: TextEdit,
    pub collapsed: HashSet<String>,
    pub collapsed_groups: HashSet<&'static str>,
    pub bridge: InspectorBridge,
    /// The shortcuts the inspector takes (#553).
    pub shortcuts: InspectorShortcuts,
    window_opener: Option<Arc<dyn Fn() + Send + Sync>>,
    window_closer: Option<Arc<dyn Fn() + Send + Sync>>,
    remote_sync: Option<Arc<dyn Fn(RemoteCmd) + Send + Sync>>,
    chained_on_key: Option<ErasedKeyHandler>,
}

impl std::fmt::Debug for Inspector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inspector")
            .field("enabled", &self.enabled)
            .field("open", &self.open)
            .field("dock", &self.dock)
            .field("pick_mode", &self.pick_mode)
            .field("ctrl_alt_held", &self.ctrl_alt_held)
            .field("selected_path", &self.selected_path)
            .finish()
    }
}

impl Default for Inspector {
    fn default() -> Self {
        let enabled = enabled_by_default();
        let (cli_open, cli_target) = if enabled { cli_launch_request() } else { (false, None) };
        Inspector {
            enabled,
            open: cli_open,
            dock: DockMode::Right,
            dock_size: 400.0,
            split_fraction: 0.36,
            tree_mode: TreeFilterMode::Components,
            pick_mode: false,
            ctrl_alt_held: false,
            paused: false,
            show_overlay: true,
            show_memo_in_sheet: true,
            more_open: false,
            hovered_path: None,
            pending_reveal: cli_target.clone(),
            selected_path: cli_target,
            copied_value: None,
            filter: TextEdit::new(""),
            collapsed: HashSet::new(),
            collapsed_groups: HashSet::new(),
            bridge: InspectorBridge::default(),
            shortcuts: InspectorShortcuts::default(),
            window_opener: None,
            window_closer: None,
            remote_sync: None,
            chained_on_key: None,
        }
    }
}

impl Inspector {
    /// Creates an enabled inspector regardless of environment variables (for tests and spikes).
    pub fn enabled() -> Self {
        Self { enabled: true, ..Self::default() }
    }

    /// True while pointer clicks in the app viewport should pick an element instead of activating it.
    pub fn is_picking(&self) -> bool {
        self.enabled && (self.ctrl_alt_held || self.pick_mode)
    }

    fn emit_remote(&self, cmd: RemoteCmd) {
        if let Some(sync) = &self.remote_sync {
            sync(cmd);
        }
    }

    /// Updates whether `Ctrl+Alt` (`Control+Option` on macOS) is currently held.
    pub fn set_ctrl_alt(&mut self, held: bool, tx: &mut Tx) {
        if !self.enabled || self.ctrl_alt_held == held {
            return;
        }
        tx.instant();
        self.ctrl_alt_held = held;
        if !held && !self.pick_mode {
            self.hovered_path = None;
        }
    }

    /// Selects a node by path or key, expanding collapsed ancestors and queuing a tree scroll reveal.
    pub fn select(&mut self, path_or_key: &str) {
        let snap = self.bridge.snapshot();
        let resolved = if let Some(node) = snap.find(path_or_key) {
            let target = node.info.path.clone();
            for anc in snap.ancestors(&target) {
                self.collapsed.remove(&snap.nodes[anc].info.path);
            }
            target
        } else {
            path_or_key.to_owned()
        };
        self.pending_reveal = Some(resolved.clone());
        self.selected_path = Some(resolved.clone());
        self.copied_value = None;
        self.emit_remote(RemoteCmd::Select(Some(resolved)));
    }

    /// Selects a node and immediately scrolls it to the vertical centre of the tree when mounted.
    pub fn select_and_reveal(&mut self, path_or_key: &str, tx: &mut Tx) {
        self.select(path_or_key);
        if let Some(p) = &self.selected_path {
            tx.scroll_center_in_instant(TREE_SCROLL_KEY, tree_row_key(p));
        }
    }

    /// Picks the element at `(window_x, window_y)`, selects it, opens the inspector, and reveals it.
    pub fn pick_point(&mut self, window_x: f32, window_y: f32) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let snap = self.bridge.snapshot();
        let prefer_comp = self.tree_mode == TreeFilterMode::Components;
        let hit = snap.pick_at(window_x, window_y, prefer_comp).map(|n| n.info.path.clone());
        if let Some(path) = &hit {
            for anc in snap.ancestors(path) {
                self.collapsed.remove(&snap.nodes[anc].info.path);
            }
            self.selected_path = Some(path.clone());
            self.pending_reveal = Some(path.clone());
        }
        self.open = true;
        self.pick_mode = false;
        self.hovered_path = None;
        self.copied_value = None;
        if self.dock == DockMode::Window
            && let Some(open_win) = &self.window_opener
        {
            open_win();
        }
        hit
    }

    /// Updates the hovered preview path at `(window_x, window_y)` while picking.
    pub fn hover_point(&mut self, window_x: f32, window_y: f32) {
        if !self.enabled {
            return;
        }
        let snap = self.bridge.snapshot();
        let prefer_comp = self.tree_mode == TreeFilterMode::Components;
        self.hovered_path =
            snap.pick_at(window_x, window_y, prefer_comp).map(|n| n.info.path.clone());
    }

    /// Resolves the currently selected [`NodeRecord`] in `snap`, falling back to the first component.
    pub fn resolve_selected<'a>(&self, snap: &'a InspectorSnapshot) -> Option<&'a NodeRecord> {
        if let Some(sel) = &self.selected_path
            && let Some(n) = snap.find(sel)
        {
            return Some(n);
        }
        snap.nodes.iter().find(|n| n.is_component).or_else(|| snap.nodes.first())
    }

    /// The main app's side of closing the detached window with the OS close button. It does what
    /// Hide and `RemoteCmd::Close` do: picking stops, so the pick veil does not stay over the app
    /// and take the next click. The inspector docks right again the next time it opens.
    fn detached_window_closed(&mut self) {
        if self.dock == DockMode::Window {
            self.open = false;
            self.dock = DockMode::Right;
        }
        self.pick_mode = false;
        self.hovered_path = None;
    }

    /// The detached window's own state before the window opens again. Hide and the close button
    /// clear `open`, and Dock Bottom changed `dock`, so without this F12 in the reopened window
    /// would toggle `open` instead of hiding it, and the panel would use the docked layout.
    fn prepare_detached_reopen(&mut self) {
        self.open = true;
        self.dock = DockMode::Window;
    }

    fn apply_remote_cmd(&mut self, cmd: RemoteCmd) {
        match cmd {
            RemoteCmd::SetPick(on) => {
                self.pick_mode = on;
                if !on {
                    self.hovered_path = None;
                }
            }
            RemoteCmd::SetPaused(p) => self.paused = p,
            RemoteCmd::SetShowOverlay(on) => self.show_overlay = on,
            RemoteCmd::SetShowMemo(on) => self.show_memo_in_sheet = on,
            RemoteCmd::SetTreeMode(m) => self.tree_mode = m,
            RemoteCmd::SetDock(d) => {
                self.dock = d;
                self.open = true;
                if d != DockMode::Window
                    && let Some(close) = &self.window_closer
                {
                    close();
                }
            }
            RemoteCmd::Select(sel) => {
                if let Some(p) = &sel {
                    let snap = self.bridge.snapshot();
                    for anc in snap.ancestors(p) {
                        self.collapsed.remove(&snap.nodes[anc].info.path);
                    }
                    self.pending_reveal = Some(p.clone());
                }
                self.selected_path = sel;
            }
            RemoteCmd::Hover(hov) => self.hovered_path = hov,
            RemoteCmd::Close => {
                self.open = false;
                self.pick_mode = false;
                self.hovered_path = None;
                if let Some(close) = &self.window_closer {
                    close();
                }
            }
        }
    }
}

/// Implemented by Ruwel app states that embed an [`Inspector`].
pub trait HasInspector: HasIx {
    fn inspector(&self) -> &Inspector;
    fn inspector_mut(&mut self) -> &mut Inspector;
}

// ---------------------------------------------------------------------------
// Secondary Window State (`DockMode::Window`)
// ---------------------------------------------------------------------------

struct InspectorWindowApp<S: HasInspector> {
    ix: Ix,
    dark: bool,
    local: Inspector,
    main_handle: AppHandle<S>,
}

impl<S: HasInspector> HasIx for InspectorWindowApp<S> {
    fn ix(&self) -> &Ix {
        &self.ix
    }
    fn ix_mut(&mut self) -> &mut Ix {
        &mut self.ix
    }
}

impl<S: HasInspector> HasInspector for InspectorWindowApp<S> {
    fn inspector(&self) -> &Inspector {
        &self.local
    }
    fn inspector_mut(&mut self) -> &mut Inspector {
        &mut self.local
    }
}

fn inspector_window_view<S: HasInspector>(
    s: &InspectorWindowApp<S>,
    cx: &mut Cx<InspectorWindowApp<S>>,
) -> El {
    let t = if s.dark { Theme::dark() } else { Theme::light() };
    view_pass(|| {
        col()
            .w_full()
            .h_full()
            .fill(t.global_colors.panel_background)
            .child(render_panel(s, cx, &t, true))
    })
}

// ---------------------------------------------------------------------------
// App-level wiring (`attach`) & Headless/Test Helpers
// ---------------------------------------------------------------------------

static ATTACHED_ON_KEY: std::sync::LazyLock<Mutex<HashMap<std::any::TypeId, ErasedKeyHandler>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

fn chain_spec_on_key<S: HasInspector>(spec: &mut AppSpec<S>) -> Option<ErasedKeyHandler> {
    let prev = spec.on_key.take();
    let erased = prev.map(|f| -> ErasedKeyHandler {
        Arc::new(move |any, ev, tx| {
            let s = any.downcast_mut::<S>().expect("inspector state type");
            f(s, ev, tx)
        })
    });
    let mut map = ATTACHED_ON_KEY.lock().expect("attached on_key lock");
    let tid = std::any::TypeId::of::<S>();
    match &erased {
        Some(h) => {
            map.insert(tid, h.clone());
        }
        None => {
            map.remove(&tid);
        }
    }
    spec.on_key = Some(dispatch_window_key::<S>);
    erased
}

fn dispatch_window_key<S: HasInspector>(s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if handle_window_key(s, ev, tx) {
        return true;
    }
    if let Some(f) = s.inspector().chained_on_key.clone() {
        return f(s, ev, tx);
    }
    let fallback = ATTACHED_ON_KEY
        .lock()
        .expect("attached on_key lock")
        .get(&std::any::TypeId::of::<S>())
        .cloned();
    if let Some(f) = fallback {
        return f(s, ev, tx);
    }
    false
}

/// Wires keyboard shortcuts (`F12`, `Ctrl+Shift+I`, `Ctrl+Shift+C`, `Escape`), `Ctrl+Alt` modifier
/// tracking, reactive `on_frame_drawn` snapshots, and an optional undocked OS window onto `app`.
pub fn attach<S: HasInspector>(mut spec: AppSpec<S>, is_dark: fn(&S) -> bool) -> RuneApp<S> {
    if !enabled_by_default() {
        return crate::ruwel::fonts::app(spec);
    }
    let init_chained_key = chain_spec_on_key(&mut spec);
    let mut app = crate::ruwel::fonts::app(spec);
    let main_handle = app.handle();
    let bridge = InspectorBridge::default();

    #[cfg(not(target_arch = "wasm32"))]
    let register_window = !std::env::args().any(|a| {
        matches!(
            a.as_str(),
            "--snap" | "--tree" | "--scene" | "--list-scenes" | "--snap-on-patch" | "--video" | "--html"
        ) || a.starts_with("--snap=")
            || a.starts_with("--scene=")
            || a.starts_with("--snap-on-patch=")
    });
    #[cfg(target_arch = "wasm32")]
    let register_window = false;

    let mut win_app_opt: Option<AppHandle<InspectorWindowApp<S>>> = None;
    let mut opener_opt: Option<Arc<dyn Fn() + Send + Sync>> = None;
    let mut closer_opt: Option<Arc<dyn Fn() + Send + Sync>> = None;

    if register_window {
        let win_bridge = bridge.clone();
        let win_main = main_handle.clone();
        let sync_main = main_handle.clone();
        let remote_sync: Arc<dyn Fn(RemoteCmd) + Send + Sync> = Arc::new(move |cmd| {
            sync_main.update(move |s, tx| {
                tx.instant();
                s.inspector_mut().apply_remote_cmd(cmd);
            });
        });

        let win_spec_inner = AppSpec::<InspectorWindowApp<S>> {
            min_size: Some((420.0, 360.0)),
            fonts: super::fonts::JEWEL_FONTS,
            families: super::fonts::FAMILIES,
            on_key: Some(handle_window_key::<InspectorWindowApp<S>>),
            ..AppSpec::new(
                "Inspector",
                (520.0, 640.0),
                || unreachable!("initialized via WindowSpec::state"),
                inspector_window_view::<S>,
            )
        };
        let win_self_slot: Arc<std::sync::OnceLock<AppHandle<InspectorWindowApp<S>>>> =
            Arc::new(std::sync::OnceLock::new());
        let win_frame_slot = win_self_slot.clone();
        let win_frame_bridge = win_bridge.clone();
        let win_app = crate::ruwel::fonts::app(win_spec_inner)
            .windowless()
            .on_close(|w, _| {
                w.local.open = false;
                w.main_handle.update(|s, tx| {
                    tx.instant();
                    s.inspector_mut().detached_window_closed();
                });
            })
            .on_frame_drawn(move |wrt: &Runtime<InspectorWindowApp<S>>| {
                let snap = win_frame_bridge.snapshot();
                if let Some(step) = plan_pending_reveal(&wrt.state.local, &snap, &wrt.elements())
                    && let Some(win_self) = win_frame_slot.get()
                {
                    win_self.update(move |w, tx| {
                        tx.instant();
                        apply_reveal_step(&mut w.local, &snap, step, tx);
                    });
                }
            });
        let win_spec = WindowSpec::from_app(WINDOW_KEY, win_app).options(WindowOptions {
            visible: false,
            min_size: Some((420.0, 360.0)),
            ..WindowOptions::default()
        });
        let (win_app_handle, win_handle): (AppHandle<InspectorWindowApp<S>>, WindowHandle) =
            app.window(win_spec.state({
                let mut local = Inspector::enabled();
                local.open = true;
                local.dock = DockMode::Window;
                local.bridge = win_bridge;
                local.remote_sync = Some(remote_sync);
                InspectorWindowApp {
                    ix: Ix::tracking_activation(),
                    dark: false,
                    local,
                    main_handle: win_main,
                }
            }));
        let _ = win_self_slot.set(win_app_handle.clone());

        let open_win_app = win_app_handle.clone();
        let close_win_handle = win_handle;
        opener_opt = Some(Arc::new(move || {
            // The window is reused: Hide, F12 or the OS close button left its state closed.
            open_win_app.update(|w, tx| {
                tx.instant();
                w.local.prepare_detached_reopen();
            });
            open_win_app.open();
        }));
        closer_opt = Some(Arc::new(move || close_win_handle.close()));
        win_app_opt = Some(win_app_handle);
    }

    let init_bridge = bridge;
    let init_opener = opener_opt;
    let init_closer = closer_opt;
    let seeded = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let was_active = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let last_win_ui: Arc<Mutex<Option<DetachedUiSync>>> = Arc::new(Mutex::new(None));

    let frame_main = main_handle;
    let frame_win = win_app_opt;
    app = app
        .on_modifiers(|s: &mut S, mods: Mods, tx: &mut Tx| {
            let held = s.inspector().shortcuts.click_picks(mods);
            s.inspector_mut().set_ctrl_alt(held, tx);
        })
        .on_frame_drawn(move |rt: &Runtime<S>| {
            if !rt.state.inspector().enabled {
                return;
            }
            if !seeded.swap(true, std::sync::atomic::Ordering::Relaxed) {
                init_bridge.absorb(&rt.state.inspector().bridge);
                let b = init_bridge.clone();
                let o = init_opener.clone();
                let c = init_closer.clone();
                let ck = init_chained_key.clone();
                frame_main.update(move |s, tx| {
                    tx.instant();
                    let insp = s.inspector_mut();
                    insp.bridge = b;
                    insp.window_opener = o;
                    insp.window_closer = c;
                    insp.chained_on_key = ck;
                });
            }

            // Skip tree cloning and layout linting completely while the inspector is idle.
            let insp = rt.state.inspector();
            if !insp.open && !insp.is_picking() {
                was_active.store(false, std::sync::atomic::Ordering::Relaxed);
                *last_win_ui.lock().expect("detached ui sync lock") = None;
                return;
            }
            let just_activated = !was_active.swap(true, std::sync::atomic::Ordering::Relaxed);

            let effective_paused = insp.paused && !insp.is_picking() && !just_activated;
            let snap_changed = init_bridge
                .capture_if_changed(rt, effective_paused)
                .is_some();
            let snap_now = init_bridge.snapshot();

            if insp.open {
                match insp.dock {
                    DockMode::Right | DockMode::Bottom => {
                        *last_win_ui.lock().expect("detached ui sync lock") = None;
                        let reveal_step = plan_pending_reveal(insp, &snap_now, &rt.elements());
                        if main_redraws_after_capture(snap_changed, reveal_step.is_some()) {
                            frame_main.update(move |s, tx| {
                                tx.instant();
                                if let Some(step) = reveal_step {
                                    apply_reveal_step(s.inspector_mut(), &snap_now, step, tx);
                                }
                            });
                        }
                    }
                    DockMode::Window => {
                        // The tree scrolls in the inspector window, so the main window
                        // only prepares a reveal (it expands the ancestors).
                        let prepare = match plan_pending_reveal(insp, &snap_now, &[]) {
                            Some(step @ RevealStep::Prepare { .. }) => Some(step),
                            _ => None,
                        };
                        if main_redraws_after_capture(snap_changed, prepare.is_some()) {
                            let snap_for_main = snap_now.clone();
                            frame_main.update(move |s, tx| {
                                tx.instant();
                                if let Some(step) = prepare {
                                    apply_reveal_step(s.inspector_mut(), &snap_for_main, step, tx);
                                }
                            });
                        }
                        let ui = DetachedUiSync::from_main(insp, is_dark(&rt.state));
                        let prev_ui = {
                            let mut guard = last_win_ui.lock().expect("detached ui sync lock");
                            if guard.as_ref() != Some(&ui) {
                                let prev = guard.clone();
                                *guard = Some(ui.clone());
                                Some(prev)
                            } else {
                                None
                            }
                        };
                        if (snap_changed || prev_ui.is_some())
                            && let Some(win) = &frame_win
                        {
                            win.update(move |w, tx| {
                                tx.instant();
                                if let Some(prev) = prev_ui {
                                    apply_detached_ui_sync(
                                        &mut w.local,
                                        &mut w.dark,
                                        prev.as_ref(),
                                        ui,
                                        Some(tx),
                                    );
                                }
                            });
                        }
                    }
                }
            }
        });
    app
}

/// Whether the main window must render again after its `on_frame_drawn` captured a snapshot.
///
/// `wrap` draws the viewport overlay (the outline and the guides) from the bridge snapshot, and
/// it runs before the capture. So when the capture changed the snapshot, the overlay on screen
/// shows the previous bounds until the main window renders again. This holds in every dock mode:
/// a detached inspector still draws its overlay in the main window.
fn main_redraws_after_capture(snap_changed: bool, reveal_pending: bool) -> bool {
    snap_changed || reveal_pending
}

#[derive(Clone, Debug, PartialEq)]
enum ScrollTarget {
    KeyTo(String, f32),
    OffsetY(f32),
    CenterRow(String),
}

#[derive(Clone, Debug, PartialEq)]
enum RevealStep {
    Prepare {
        raw: String,
        canonical: String,
    },
    Scroll {
        raw: String,
        canonical: String,
        target: ScrollTarget,
    },
}

fn plan_pending_reveal(
    insp: &Inspector,
    snap: &InspectorSnapshot,
    elements: &[ElementInfo],
) -> Option<RevealStep> {
    let raw = insp.pending_reveal.as_deref()?;
    let node = snap.find(raw)?;
    let canonical = node.info.path.clone();
    let ancestors = snap.ancestors(&canonical);
    let has_collapsed_anc = ancestors
        .iter()
        .any(|&anc| insp.collapsed.contains(&snap.nodes[anc].info.path));
    let row_key = tree_row_key(&canonical);
    let sel_el = if !has_collapsed_anc {
        elements
            .iter()
            .find(|e| e.key.as_deref() == Some(row_key.as_str()) && e.rect[3] > 0.0)
    } else {
        None
    };
    if let Some(sel_el) = sel_el {
        let vp_idx_and_el = elements
            .iter()
            .enumerate()
            .find(|(_, e)| e.key.as_deref() == Some(TREE_SCROLL_KEY));
        let viewport_h = vp_idx_and_el.map(|(_, e)| e.rect[3]).unwrap_or(0.0);
        let list_el = vp_idx_and_el.and_then(|(vp_i, _)| {
            elements.iter().find(|e| e.parent == Some(vp_i) && e.rect[3] > 0.0)
        });

        let mut target = ScrollTarget::CenterRow(row_key);
        if viewport_h > 0.0 {
            let sel_bottom = (sel_el.rect[1] - sel_el.stuck) + sel_el.rect[3];
            let row_h = sel_el.rect[3].max(1.0);
            let mut stuck_above = 0.0f32;
            let mut sticky_slots_used = 0usize;
            for &anc_idx in &ancestors {
                if anc_idx == node.index {
                    continue;
                }
                let anc_node = &snap.nodes[anc_idx];
                let is_unnamed_root =
                    anc_idx == 0 && anc_node.info.key.is_none() && anc_node.meta.is_none();
                if is_unnamed_root {
                    continue;
                }
                let anc_row_key = tree_row_key(&anc_node.info.path);
                let Some(anc_el) = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(anc_row_key.as_str()) && e.rect[3] > 0.0)
                else {
                    continue;
                };
                let anc_top = anc_el.rect[1] - anc_el.stuck;
                let top_offset = stuck_above;
                if anc_top <= sel_bottom
                    && top_offset + (sel_bottom - anc_top) + 4.0 <= viewport_h
                {
                    if let Some(list) = list_el {
                        let want_y = (anc_top - list.rect[1] - top_offset).max(0.0);
                        let max_y = (list.rect[3] - viewport_h).max(0.0);
                        if want_y > max_y + 0.5 {
                            let aligned_y = if max_y > 4.0 {
                                4.0 + ((max_y - 4.0) / row_h).floor() * row_h
                            } else {
                                0.0
                            };
                            let sel_bottom_in_list = sel_bottom - list.rect[1];
                            if sel_bottom_in_list - aligned_y <= viewport_h + 0.5 {
                                target = ScrollTarget::OffsetY(aligned_y);
                            } else {
                                target = ScrollTarget::KeyTo(anc_row_key, top_offset);
                            }
                        } else {
                            target = ScrollTarget::KeyTo(anc_row_key, top_offset);
                        }
                    } else {
                        target = ScrollTarget::KeyTo(anc_row_key, top_offset);
                    }
                    break;
                }
                if sticky_slots_used < 2 {
                    stuck_above += anc_el.rect[3];
                    sticky_slots_used += 1;
                }
            }
        }
        return Some(RevealStep::Scroll {
            raw: raw.to_owned(),
            canonical,
            target,
        });
    }
    let needs_canonical_sel = insp.selected_path.as_deref() == Some(raw) && raw != canonical;
    if has_collapsed_anc || raw != canonical || needs_canonical_sel {
        return Some(RevealStep::Prepare {
            raw: raw.to_owned(),
            canonical,
        });
    }
    None
}

fn apply_reveal_step(
    insp: &mut Inspector,
    snap: &InspectorSnapshot,
    step: RevealStep,
    tx: &mut Tx,
) {
    match step {
        RevealStep::Prepare { raw, canonical } => {
            if insp.pending_reveal.as_deref() != Some(raw.as_str()) {
                return;
            }
            for anc in snap.ancestors(&canonical) {
                insp.collapsed.remove(&snap.nodes[anc].info.path);
            }
            if insp.selected_path.as_deref() == Some(raw.as_str()) {
                insp.selected_path = Some(canonical.clone());
            }
            insp.pending_reveal = Some(canonical);
        }
        RevealStep::Scroll {
            raw,
            canonical,
            target,
        } => {
            if insp.pending_reveal.as_deref() != Some(raw.as_str())
                && insp.pending_reveal.as_deref() != Some(canonical.as_str())
            {
                return;
            }
            for anc in snap.ancestors(&canonical) {
                insp.collapsed.remove(&snap.nodes[anc].info.path);
            }
            if insp.selected_path.as_deref() == Some(raw.as_str()) {
                insp.selected_path = Some(canonical);
            }
            insp.pending_reveal = None;
            match target {
                ScrollTarget::KeyTo(anc_key, at) => tx.scroll_key_to(anc_key, at),
                ScrollTarget::OffsetY(y) => tx.scroll_to_y(TREE_SCROLL_KEY, y),
                ScrollTarget::CenterRow(row_key) => {
                    tx.scroll_center_in_instant(TREE_SCROLL_KEY, row_key);
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DetachedUiSync {
    dark: bool,
    selected_path: Option<String>,
    hovered_path: Option<String>,
    pick_mode: bool,
    paused: bool,
    show_overlay: bool,
    tree_mode: TreeFilterMode,
    show_memo_in_sheet: bool,
    /// The app's shortcuts, so the detached inspector window takes the same keys (#553).
    shortcuts: InspectorShortcuts,
}

impl DetachedUiSync {
    fn from_main(insp: &Inspector, dark: bool) -> Self {
        Self {
            dark,
            selected_path: insp.selected_path.clone(),
            hovered_path: insp.hovered_path.clone(),
            pick_mode: insp.pick_mode,
            paused: insp.paused,
            show_overlay: insp.show_overlay,
            tree_mode: insp.tree_mode,
            show_memo_in_sheet: insp.show_memo_in_sheet,
            shortcuts: insp.shortcuts.clone(),
        }
    }
}

fn apply_detached_ui_sync(
    local: &mut Inspector,
    local_dark: &mut bool,
    prev: Option<&DetachedUiSync>,
    ui: DetachedUiSync,
    tx: Option<&mut Tx>,
) {
    *local_dark = ui.dark;
    if prev.is_none_or(|p| p.selected_path != ui.selected_path) {
        if let Some(ref raw) = ui.selected_path {
            let snap = local.bridge.snapshot();
            let resolved = if let Some(node) = snap.find(raw) {
                let target = node.info.path.clone();
                for anc in snap.ancestors(&target) {
                    local.collapsed.remove(&snap.nodes[anc].info.path);
                }
                target
            } else {
                raw.clone()
            };
            if local.selected_path.as_deref() != Some(resolved.as_str()) || prev.is_none() {
                local.pending_reveal = Some(resolved.clone());
                if let Some(tx) = tx {
                    tx.scroll_center_in_instant(TREE_SCROLL_KEY, tree_row_key(&resolved));
                }
            }
            local.selected_path = Some(resolved);
        } else {
            local.selected_path = None;
            local.pending_reveal = None;
        }
    }
    if prev.is_none_or(|p| p.hovered_path != ui.hovered_path) {
        local.hovered_path = ui.hovered_path;
    }
    if prev.is_none_or(|p| p.pick_mode != ui.pick_mode) {
        local.pick_mode = ui.pick_mode;
    }
    if prev.is_none_or(|p| p.paused != ui.paused) {
        local.paused = ui.paused;
    }
    if prev.is_none_or(|p| p.show_overlay != ui.show_overlay) {
        local.show_overlay = ui.show_overlay;
    }
    if prev.is_none_or(|p| p.tree_mode != ui.tree_mode) {
        local.tree_mode = ui.tree_mode;
    }
    if prev.is_none_or(|p| p.show_memo_in_sheet != ui.show_memo_in_sheet) {
        local.show_memo_in_sheet = ui.show_memo_in_sheet;
    }
    if prev.is_none_or(|p| p.shortcuts != ui.shortcuts) {
        local.shortcuts = ui.shortcuts;
    }
}

/// Handles window-level inspector keyboard shortcuts (`F12`, `Ctrl+Shift+I` / `Cmd+Option+I`,
/// `Ctrl+Shift+C` / `Cmd+Shift+C`, and `Escape` while picking or with the options menu open).
pub fn handle_window_key<S: HasInspector>(s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !s.inspector().enabled {
        return false;
    }
    let hits = |chords: &[Chord]| chords.iter().any(|c| c.matches(ev));
    if hits(&s.inspector().shortcuts.toggle) {
        tx.instant();
        let insp = s.inspector_mut();
        insp.open = !insp.open;
        insp.more_open = false;
        if !insp.open {
            insp.pick_mode = false;
            insp.hovered_path = None;
            if let Some(close) = &insp.window_closer {
                close();
            }
            insp.emit_remote(RemoteCmd::Close);
        } else if insp.dock == DockMode::Window
            && let Some(open) = &insp.window_opener
        {
            open();
        }
        return true;
    }
    // Picking is the open inspector's: a closed one leaves the key to the app (#553).
    if s.inspector().open && hits(&s.inspector().shortcuts.pick) {
        tx.instant();
        let insp = s.inspector_mut();
        let next = !insp.pick_mode;
        insp.pick_mode = next;
        if !next {
            insp.hovered_path = None;
        }
        insp.emit_remote(RemoteCmd::SetPick(next));
        return true;
    }
    take_escape(s, ev, tx)
}

/// Escape cancels pick mode and closes the More menu, and is taken only while one of them is on.
/// `wrap` runs it as a window key handler (`El::on_window_key`, rune-ruwel-input.patch), before a
/// key layer, a modal's Escape and the focused control, so a modal of the inspected app stays open
/// while Escape cancels the inspector's own mode first (#560), as an outside click does (#506).
fn take_escape<S: HasInspector>(s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let insp = s.inspector();
    if ev.key != Key::Escape || !insp.enabled || !(insp.pick_mode || insp.more_open) {
        return false;
    }
    tx.instant();
    let insp = s.inspector_mut();
    insp.more_open = false;
    if insp.pick_mode {
        insp.pick_mode = false;
        insp.hovered_path = None;
        insp.emit_remote(RemoteCmd::SetPick(false));
    }
    true
}

/// Synchronizes `rt`'s [`InspectorBridge`] snapshot and settles split-layout / tree auto-scroll in
/// headless or unit-test runs where native `App::on_frame_drawn` is not running.
pub fn sync_runtime<S: HasInspector>(rt: &mut Runtime<S>) -> Arc<InspectorSnapshot> {
    let paused = rt.state.inspector().paused;
    let _ = rt.state.inspector().bridge.capture_if_changed(rt, paused);
    if rt.state.inspector().open {
        for _ in 0..3 {
            let snap = rt.state.inspector().bridge.snapshot();
            let step = plan_pending_reveal(rt.state.inspector(), &snap, &rt.elements());
            rt.update(move |s, tx| {
                tx.instant();
                if let Some(step) = step {
                    apply_reveal_step(s.inspector_mut(), &snap, step, tx);
                }
            });
            rt.frame(1.0 / 60.0);
        }
        let paused = rt.state.inspector().paused;
        let _ = rt.state.inspector().bridge.capture_if_changed(rt, paused);
    }
    rt.state.inspector().bridge.snapshot()
}

/// Simulates holding `Ctrl+Alt` and moving the pointer to `(x, y)` in a headless [`Runtime`].
pub fn ctrl_alt_hover<S: HasInspector>(rt: &mut Runtime<S>, x: f32, y: f32) {
    let _ = sync_runtime(rt);
    rt.update(|s, tx| s.inspector_mut().set_ctrl_alt(true, tx));
    rt.frame(1.0 / 60.0);
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    let _ = sync_runtime(rt);
}

/// Simulates `Ctrl+Alt+Click` at `(x, y)` in a headless [`Runtime`] (primary button on
/// Linux/Windows/Web, or `PointerButton::Secondary` when `macos_ctrl_click` is true).
pub fn ctrl_alt_click_with<S: HasInspector>(
    rt: &mut Runtime<S>,
    x: f32,
    y: f32,
    macos_ctrl_click: bool,
) {
    ctrl_alt_hover(rt, x, y);
    if macos_ctrl_click {
        rt.button_down(x, y, PointerButton::Secondary);
        rt.button_up(x, y, PointerButton::Secondary);
    } else {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| s.inspector_mut().set_ctrl_alt(false, tx));
    rt.frame(1.0 / 60.0);
    let _ = sync_runtime(rt);
}

/// Simulates `Ctrl+Alt+Click` at `(x, y)` in a headless [`Runtime`].
pub fn ctrl_alt_click<S: HasInspector>(rt: &mut Runtime<S>, x: f32, y: f32) {
    ctrl_alt_click_with(rt, x, y, false);
}

// ---------------------------------------------------------------------------
// View wrapper, 1-pt Dock Splitter, Pick Veil, and Viewport Overlay
// ---------------------------------------------------------------------------

/// Wraps an app's root view with the Layout Inspector.
///
/// When the inspector is closed and not picking, returns `build(s, cx)` untouched with zero extra
/// layout nodes or handlers, preserving exact tree and pixel parity.
pub fn wrap<S: HasInspector>(
    s: &S,
    cx: &mut Cx<S>,
    t: &Theme,
    build: impl FnOnce(&S, &mut Cx<S>) -> El,
) -> El {
    let insp = s.inspector();
    let active = insp.enabled && (insp.open || insp.is_picking());
    let picking = insp.is_picking();
    let app_root = run_tracked_pass(active, picking, &insp.bridge, || build(s, cx));
    if !active {
        return app_root;
    }

    let snap = insp.bridge.snapshot();
    let sel_node = if insp.open && insp.show_overlay && !picking {
        insp.resolve_selected(&snap)
    } else {
        None
    };
    let hov_node = insp
        .hovered_path
        .as_deref()
        .and_then(|p| snap.find(p))
        .filter(|h| sel_node.is_none_or(|sn| sn.info.path != h.info.path));
    let lint_mode = insp.filter.text.trim() == ":lint";

    let docked = insp.open && insp.dock != DockMode::Window;
    if !docked {
        let mut stage = col()
            .key(WORKSPACE_KEY)
            .w_full()
            .h_full()
            .fill(t.global_colors.panel_background)
            .child(col().key(STAGE_KEY).w_full().h_full().child(app_root));
        if sel_node.is_some() || hov_node.is_some() {
            stage = stage.child(render_viewport_overlay(
                cx,
                t,
                &snap,
                sel_node,
                hov_node,
                lint_mode,
            ));
        }
        if picking {
            stage = stage.child(render_pick_veil::<S>());
        }
        return stage.on_window_key(take_escape::<S>);
    }

    let mut stage = col()
        .key(STAGE_KEY)
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .w_full()
        .child(app_root);
    if sel_node.is_some() || hov_node.is_some() {
        stage = stage.child(render_viewport_overlay(
            cx,
            t,
            &snap,
            sel_node,
            hov_node,
            lint_mode,
        ));
    }
    if picking {
        stage = stage.child(render_pick_veil::<S>());
    }

    let panel_size = insp.dock_size.clamp(300.0, 680.0);
    let panel = render_panel(s, cx, t, false);

    let workspace = match insp.dock {
        DockMode::Right => row()
            .key(WORKSPACE_KEY)
            .w_full()
            .h_full()
            .fill(t.global_colors.panel_background)
            .child(stage)
            .child(render_dock_divider::<S>(t, true))
            .child(col().w(panel_size).h_full().min_h(0.0).child(panel)),
        DockMode::Bottom => col()
            .key(WORKSPACE_KEY)
            .w_full()
            .h_full()
            .fill(t.global_colors.panel_background)
            .child(stage)
            .child(render_dock_divider::<S>(t, false))
            .child(col().w_full().h(panel_size.clamp(220.0, 480.0)).min_w(0.0).child(panel)),
        DockMode::Window => unreachable!(),
    };
    workspace.on_window_key(take_escape::<S>)
}

/// Strictly 1-pt separator line in `t.divider.color` with an 8-pt invisible drag hit area pinned
/// over it so there is never a multi-pixel gap between the app surface and the tool window.
fn render_dock_divider<S: HasInspector>(t: &Theme, vertical: bool) -> El {
    let thickness = t.divider.metrics.thickness;
    let handle = el()
        .a11y_hidden()
        .raise()
        .preserve_focus_on_press(true)
        .cursor(if vertical { Cursor::ResizeColumn } else { Cursor::ResizeRow })
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            if d.phase == Phase::Down {
                d.data = s.inspector().dock_size;
            } else if d.phase == Phase::Move {
                let delta = if vertical { -d.dx } else { -d.dy };
                s.inspector_mut().dock_size = (d.data + delta).clamp(300.0, 680.0);
            }
        });
    if vertical {
        el().key(DIVIDER_KEY)
            .a11y_hidden()
            .w(thickness)
            .h_full()
            .fill(t.divider.color)
            .child(handle.pin(Some(-3.5), Some(0.0), None, Some(0.0)).w(8.0))
    } else {
        el().key(DIVIDER_KEY)
            .a11y_hidden()
            .h(thickness)
            .w_full()
            .fill(t.divider.color)
            .child(handle.pin(Some(0.0), Some(-3.5), Some(0.0), None).h(8.0))
    }
}

/// Transparent full-stage veil mounted only while `Ctrl+Alt` or Pick Mode is active.
fn render_pick_veil<S: HasInspector>() -> El {
    el().key(VEIL_KEY)
        .raise()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .a11y_hidden()
        .keeps_text_selection()
        .preserve_focus_on_press(true)
        .cursor(Cursor::Crosshair)
        .pointer_buttons([PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle])
        .on_pointer_move_local(|s: &mut S, p: PointerEvent, tx: &mut Tx| {
            tx.instant();
            s.inspector_mut().hover_point(p.window_x, p.window_y);
        })
        .on_drag(|s: &mut S, d: &mut Drag, tx: &mut Tx| {
            if d.phase == Phase::Down {
                tx.instant();
                let [wx, wy] = d.window_point();
                if let Some(path) = s.inspector_mut().pick_point(wx, wy) {
                    tx.scroll_center_in_instant(TREE_SCROLL_KEY, tree_row_key(&path));
                }
            }
        })
        .on_secondary_press(|s: &mut S, p: PointerPress, tx: &mut Tx| {
            tx.instant();
            if let Some(path) = s.inspector_mut().pick_point(p.x, p.y) {
                tx.scroll_center_in_instant(TREE_SCROLL_KEY, tree_row_key(&path));
            }
        })
}

/// Resolves `[x0, y0, x1, y1]` bounds of the enclosing parent container where alignment guide lines
/// stop, so guides never run across unrelated toolbars or sidebars.
fn guide_container_bounds(
    snap: &InspectorSnapshot,
    node: &NodeRecord,
    viewport: (f32, f32),
) -> [f32; 4] {
    let [_, _, w, h] = node.info.rect;
    let mut first_larger: Option<[f32; 4]> = None;
    let mut chosen: Option<[f32; 4]> = None;
    for anc_idx in snap.ancestors(&node.info.path).into_iter().rev() {
        let anc = &snap.nodes[anc_idx];
        let [ax, ay, aw, ah] = anc.info.rect;
        if aw > 0.0 && ah > 0.0 {
            if first_larger.is_none() && (aw > w + 1.0 || ah > h + 1.0) {
                first_larger = Some([ax, ay, ax + aw, ay + ah]);
            }
            if anc.depth > 0 && aw > w + 1.5 && ah > h + 1.5 {
                chosen = Some([ax, ay, ax + aw, ay + ah]);
                break;
            }
        }
    }
    let [x0, y0, x1, y1] = chosen
        .or(first_larger)
        .unwrap_or([0.0, 0.0, viewport.0.max(0.0), viewport.1.max(0.0)]);
    let vw = viewport.0.max(0.0);
    let vh = viewport.1.max(0.0);
    [
        x0.clamp(0.0, vw),
        y0.clamp(0.0, vh),
        x1.clamp(0.0, vw),
        y1.clamp(0.0, vh),
    ]
}

fn h_dashed_guide(x0: f32, x1: f32, y: f32, color: Color) -> Option<El> {
    if x1 - x0 < 2.0 {
        return None;
    }
    let mut g = el().inert().a11y_hidden();
    let mut pos = x0;
    while pos < x1 {
        let len = (x1 - pos).min(3.0);
        if len >= 1.0 {
            g = g.child(el().absolute(pos, y).w(len).h(1.0).fill(color).inert());
        }
        pos += 6.0;
    }
    Some(g)
}

fn v_dashed_guide(x: f32, y0: f32, y1: f32, color: Color) -> Option<El> {
    if y1 - y0 < 2.0 {
        return None;
    }
    let mut g = el().inert().a11y_hidden();
    let mut pos = y0;
    while pos < y1 {
        let len = (y1 - pos).min(3.0);
        if len >= 1.0 {
            g = g.child(el().absolute(x, pos).w(1.0).h(len).fill(color).inert());
        }
        pos += 6.0;
    }
    Some(g)
}

/// Viewport highlight overlay:
/// - **Hover**: 1-pt selection-blue outline only (no fill, no guides).
/// - **Selection**: 1-pt outline + 10% selection-blue fill + quiet 1-pt dashed guides at 28%
///   opacity stopped at the enclosing parent container's bounds (red guides only in `:lint` mode on
///   an element that has a lint problem).
/// - **Floating tag**: styled as a Ruwel tooltip (`t.tooltip`), UI font, `DefaultButton #ok · 72 × 28`,
///   placed 4 pt above (or 4 pt below when near the top) and clamped inside the window so it never
///   covers the element itself.
fn render_viewport_overlay<S>(
    cx: &Cx<S>,
    t: &Theme,
    snap: &InspectorSnapshot,
    sel_node: Option<&NodeRecord>,
    hov_node: Option<&NodeRecord>,
    lint_mode: bool,
) -> El {
    let viewport = snap.summary.viewport;
    let sel_blue = t.global_colors.outlines.focused;
    let err_red = t.global_colors.outlines.error;

    let mut layer = el()
        .key(OVERLAY_KEY)
        .raise()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .a11y_hidden();

    // 1. Selected element: 10% fill + 1-pt outline + parent-bounded dashed guides outside [x, y, w, h].
    if let Some(node) = sel_node {
        let [x, y, w, h] = node.info.rect;
        if w > 0.0 && h > 0.0 {
            let use_red = lint_mode && !node.lints.is_empty();
            let line_col = if use_red { err_red } else { sel_blue };
            let guide_col = line_col.alpha(0.28);
            let [gx0, gy0, gx1, gy1] = guide_container_bounds(snap, node, viewport);
            let bottom_y = (y + h - 1.0).max(0.0);
            let right_x = (x + w - 1.0).max(0.0);
            for seg in [
                h_dashed_guide(gx0, x, y, guide_col),
                h_dashed_guide(x + w, gx1, y, guide_col),
                h_dashed_guide(gx0, x, bottom_y, guide_col),
                h_dashed_guide(x + w, gx1, bottom_y, guide_col),
                v_dashed_guide(x, gy0, y, guide_col),
                v_dashed_guide(x, y + h, gy1, guide_col),
                v_dashed_guide(right_x, gy0, y, guide_col),
                v_dashed_guide(right_x, y + h, gy1, guide_col),
            ]
            .into_iter()
            .flatten()
            {
                layer = layer.child(seg);
            }
            layer = layer.child(
                el().key(OVERLAY_SEL_KEY)
                    .absolute(x, y)
                    .size(w, h)
                    .fill(line_col.alpha(0.10))
                    .border(1.0, line_col)
                    .inert(),
            );
        }
    }

    // 2. Hovered element (during pick or tree row hover): 1-pt selection-blue outline only.
    if let Some(node) = hov_node {
        let [x, y, w, h] = node.info.rect;
        if w > 0.0 && h > 0.0 {
            layer = layer.child(el().absolute(x, y).size(w, h).border(1.0, sel_blue).inert());
        }
    }

    // 3. Tooltip-styled floating tag on the active target (`hov_node` if hovering, else `sel_node`).
    let Some(tag_node) = hov_node.or(sel_node) else {
        return layer;
    };
    let [x, y, w, h] = tag_node.info.rect;
    if w <= 0.0 || h <= 0.0 {
        return layer;
    }

    let (tm, tc) = (&t.tooltip.metrics, &t.tooltip.colors);
    let scale = cx.env().scale;
    let blur = (0.57735 * tm.shadow_size * scale + 0.5) / scale * 2.0;
    let corner = tm.corner_size.resolve(0.0, 0.0);

    let (tag_w, tag_h) = cx.layout_size(HUD_TAG_KEY).map_or((180.0, 24.0), |sz| (sz[0], sz[1]));
    let margin = 4.0;
    let above_y = y - tag_h - 4.0;
    let below_y = y + h + 4.0;
    let hud_y = if above_y >= margin {
        above_y
    } else if below_y + tag_h <= viewport.1 - margin {
        below_y
    } else if viewport.1 - (y + h) >= y {
        below_y.min((viewport.1 - tag_h - margin).max(margin))
    } else {
        margin
    };
    let hud_x = x.clamp(margin, (viewport.0 - tag_w - margin).max(margin));

    let dims = format!("· {} × {}", fmt_num(w), fmt_num(h));
    let muted_key = t.palette.gray(8);

    let mut tag_row = row()
        .key(HUD_TAG_KEY)
        .absolute(hud_x, hud_y)
        .px(8.0)
        .py(3.0)
        .gap(4.0)
        .radius(corner)
        .fill(tc.background)
        .border(tm.border_width, tc.border)
        .shadow(tm.shadow_size / 2.0, blur, tc.shadow)
        .center_y()
        .inert()
        .child(text(tag_node.display_title()).font(t.body()).rounded_lines().trim_lines().single_line().color(tc.content));

    if let Some(k) = &tag_node.info.key {
        tag_row = tag_row.child(
            text(format!("#{k}")).font(t.body()).rounded_lines().trim_lines().single_line().color(muted_key),
        );
    }
    tag_row = tag_row.child(text(dims).font(t.body()).rounded_lines().trim_lines().single_line().color(tc.content));

    layer.child(tag_row)
}

// ---------------------------------------------------------------------------
// Int UI Tool Window Panel (Header, Search Row, Split Tree & Sheet, Breadcrumbs)
// ---------------------------------------------------------------------------

fn panel_separator(t: &Theme, key: &'static str) -> El {
    divider_with(
        t,
        Orientation::Horizontal,
        DividerLook {
            color: Some(t.global_colors.borders.normal),
            ..Default::default()
        },
    )
    .key(key)
    .w_full()
}

fn render_panel<S: HasInspector>(s: &S, cx: &Cx<S>, t: &Theme, in_own_window: bool) -> El {
    let insp = s.inspector();
    let snap = insp.bridge.snapshot();
    let selected = insp.resolve_selected(&snap);
    let scale = cx.env().scale;
    let panel_bg = t.global_colors.panel_background;
    let panel_w = cx.layout_size(PANEL_KEY).map(|sz| sz[0]).unwrap_or_else(|| match insp.dock {
        DockMode::Right => insp.dock_size,
        DockMode::Bottom => snap.summary.viewport.0,
        DockMode::Window => 520.0,
    });

    let header = render_header(s, t, &snap, scale);
    let filter_bar = render_filter_bar(s, t, scale);
    let tree_pane = render_tree_pane::<S>(s, t, &snap, selected, scale);
    let prop_sheet = render_property_sheet::<S>(s, t, &snap, selected, scale);
    let breadcrumbs = render_breadcrumbs::<S>(t, &snap, selected, panel_w);

    let horizontal_split = insp.dock == DockMode::Bottom;
    let split = if horizontal_split {
        horizontal_split_layout(
            cx,
            t,
            scale,
            SplitKeys {
                container: HSPLIT_KEY,
                handle: HSPLIT_HANDLE_KEY,
                label: "Resize component tree and properties",
            },
            insp.split_fraction,
            |s: &mut S, f| s.inspector_mut().split_fraction = f,
            Panes {
                first: tree_pane,
                second: prop_sheet,
                first_min: Some(200.0),
                second_min: Some(260.0),
            },
        )
        .grow(1.0)
        .w_full()
        .min_h(0.0)
    } else {
        vertical_split_layout(
            cx,
            t,
            scale,
            SplitKeys {
                container: VSPLIT_KEY,
                handle: VSPLIT_HANDLE_KEY,
                label: "Resize component tree and properties",
            },
            insp.split_fraction,
            |s: &mut S, f| s.inspector_mut().split_fraction = f,
            Panes {
                first: tree_pane,
                second: prop_sheet,
                first_min: Some(120.0),
                second_min: Some(160.0),
            },
        )
        .grow(1.0)
        .w_full()
        .min_h(0.0)
    };

    let mut root = col()
        .key(PANEL_KEY)
        .w_full()
        .h_full()
        .fill(panel_bg)
        .child(header)
        .child(panel_separator(t, "__insp_header_sep"))
        .child(filter_bar)
        .child(panel_separator(t, "__insp_filter_sep"))
        .child(split)
        .child(panel_separator(t, "__insp_crumb_sep"))
        .child(breadcrumbs);

    if insp.more_open {
        root = root.child(render_more_menu::<S>(s, t, scale, in_own_window));
    }
    root
}

fn render_header<S: HasInspector>(s: &S, t: &Theme, snap: &InspectorSnapshot, scale: f32) -> El {
    let insp = s.inspector();
    let picking = insp.is_picking();
    let lint_count = snap.summary.lint_count;
    let err_count = snap.summary.lint_error_count;
    let warn_count = snap.summary.lint_warning_count;

    let mut bar = row()
        .w_full()
        .h(36.0)
        .pl(12.0)
        .pr(6.0)
        .gap(2.0)
        .center_y()
        .child(text("Inspector").font(t.body()).rounded_lines().trim_lines().single_line().color(t.content_color))
        .child(spacer());

    // IntelliJ inspection status widget: highest severity first ("! 1  ⚠ 1"), hidden completely at 0.
    if lint_count > 0 {
        let hints = IconHints::int_ui(t.is_dark);
        let st = s.ix().state("__insp_btn_lint_filter", true);
        let mut status_btn = row()
            .key("__insp_btn_lint_filter")
            .role("button")
            .label("Filter problems")
            .h(24.0)
            .px(6.0)
            .mr(2.0)
            .gap(8.0)
            .radius(t.icon_button.metrics.corner_size)
            .center_y()
            .cursor(Cursor::Pointer);
        if err_count > 0 {
            let err_icon = with_icons(|icons| icons.icon_themed(ICON_ERROR_PATH, &hints, 16.0, scale))
                .size(16.0, 16.0)
                .role("image");
            status_btn = status_btn.child(
                row()
                    .key("__insp_lint_errors")
                    .gap(4.0)
                    .center_y()
                    .child(err_icon)
                    .child(
                        text(err_count.to_string())
                            .font(t.body())
                            .rounded_lines().trim_lines()
                            .single_line()
                            .color(t.global_colors.text.info),
                    ),
            );
        }
        if warn_count > 0 {
            let warn_icon =
                with_icons(|icons| icons.icon_themed(ICON_WARNING_PATH, &hints, 16.0, scale))
                    .size(16.0, 16.0)
                    .role("image");
            status_btn = status_btn.child(
                row()
                    .key("__insp_lint_warnings")
                    .gap(4.0)
                    .center_y()
                    .child(warn_icon)
                    .child(
                        text(warn_count.to_string())
                            .font(t.body())
                            .rounded_lines().trim_lines()
                            .single_line()
                            .color(t.global_colors.text.info),
                    ),
            );
        }
        if let Some(bg) = t.icon_button.colors.background_for(st) {
            status_btn = status_btn.fill(bg);
        }
        let status_btn = super::interactive::<S>(status_btn, "__insp_btn_lint_filter", true)
            .on_press_tx(|s: &mut S, tx| {
                tx.instant();
                let i = s.inspector_mut();
                i.filter = TextEdit::new(if i.filter.text.trim() == ":lint" { "" } else { ":lint" });
            });
        bar = bar.child(status_btn);
    }

    let (pick_btn, live_btn, more_btn, hide_btn) = with_icons(|icons| {
        let pick_btn = toggleable_icon_action_button(
            s,
            t,
            icons,
            scale,
            "__insp_btn_pick",
            "Select Element in Window",
            ICON_LOCATE,
            picking,
            true,
            |s: &mut S| {
                let i = s.inspector_mut();
                let next = !i.pick_mode;
                i.pick_mode = next;
                if !next {
                    i.hovered_path = None;
                }
                i.emit_remote(RemoteCmd::SetPick(next));
            },
        );

        let live_btn = toggleable_icon_action_button(
            s,
            t,
            icons,
            scale,
            "__insp_btn_live",
            "Live Updates",
            ICON_REFRESH_AUTO,
            !insp.paused,
            true,
            |s: &mut S| {
                let i = s.inspector_mut();
                let next_paused = !i.paused;
                i.paused = next_paused;
                i.emit_remote(RemoteCmd::SetPaused(next_paused));
            },
        );

        let more_btn = toggleable_icon_action_button(
            s,
            t,
            icons,
            scale,
            "__insp_btn_more",
            "Options",
            ICON_MORE,
            insp.more_open,
            true,
            |s: &mut S| {
                let i = s.inspector_mut();
                i.more_open = !i.more_open;
            },
        );

        let hide_btn = icon_action_button(
            s,
            t,
            icons,
            scale,
            "__insp_btn_close",
            "Hide",
            ICON_HIDE,
            true,
            |s: &mut S| {
                let i = s.inspector_mut();
                i.open = false;
                i.more_open = false;
                i.pick_mode = false;
                i.hovered_path = None;
                if let Some(close) = &i.window_closer {
                    close();
                }
                i.emit_remote(RemoteCmd::Close);
            },
        );
        (pick_btn, live_btn, more_btn, hide_btn)
    });

    bar.child(pick_btn).child(live_btn).child(more_btn).child(hide_btn)
}

fn render_more_menu<S: HasInspector>(s: &S, t: &Theme, scale: f32, in_own_window: bool) -> El {
    let insp = s.inspector();
    let (mc, mm) = (&t.menu.colors, &t.menu.metrics);
    let blur = (0.57735 * mm.shadow_size * scale + 0.5) / scale * 2.0;

    let mut menu_box = col()
        .key("__insp_more_menu")
        .w(212.0)
        .pl(mm.content_padding.start)
        .pr(mm.content_padding.end)
        .pt(mm.content_padding.top)
        .pb(mm.content_padding.bottom)
        .radius(mm.corner_size)
        .fill(mc.background)
        .border(mm.border_width, mc.border)
        .shadow(mm.shadow_size / 2.0, blur, mc.shadow)
        .child(more_menu_item::<S>(
            s,
            t,
            "__insp_opt_guides",
            "Show Layout Guides",
            insp.show_overlay,
            |s| {
                let i = s.inspector_mut();
                let next = !i.show_overlay;
                i.show_overlay = next;
                i.more_open = false;
                i.emit_remote(RemoteCmd::SetShowOverlay(next));
            },
        ))
        .child(more_menu_item::<S>(
            s,
            t,
            "__insp_opt_all_nodes",
            "Show Layout-Only Nodes",
            insp.tree_mode == TreeFilterMode::AllNodes,
            |s| {
                let i = s.inspector_mut();
                let next = if i.tree_mode == TreeFilterMode::AllNodes {
                    TreeFilterMode::Components
                } else {
                    TreeFilterMode::AllNodes
                };
                i.tree_mode = next;
                i.more_open = false;
                i.emit_remote(RemoteCmd::SetTreeMode(next));
            },
        ))
        .child(more_menu_item::<S>(
            s,
            t,
            "__insp_opt_memo",
            "Show Memo Counters",
            insp.show_memo_in_sheet,
            |s| {
                let i = s.inspector_mut();
                let next = !i.show_memo_in_sheet;
                i.show_memo_in_sheet = next;
                i.more_open = false;
                i.emit_remote(RemoteCmd::SetShowMemo(next));
            },
        ))
        .child(
            row()
                .w_full()
                .pl(mm.item_metrics.separator_padding.start)
                .pr(mm.item_metrics.separator_padding.end)
                .pt(mm.item_metrics.separator_padding.top)
                .pb(mm.item_metrics.separator_padding.bottom)
                .child(el().w_full().h(mm.item_metrics.separator_thickness).fill(mc.item_colors.separator)),
        )
        .child(more_menu_item::<S>(
            s,
            t,
            "__insp_dock_r",
            "Dock Right",
            insp.dock == DockMode::Right && !in_own_window,
            |s| {
                let i = s.inspector_mut();
                i.dock = DockMode::Right;
                i.more_open = false;
                i.emit_remote(RemoteCmd::SetDock(DockMode::Right));
            },
        ))
        .child(more_menu_item::<S>(
            s,
            t,
            "__insp_dock_b",
            "Dock Bottom",
            insp.dock == DockMode::Bottom && !in_own_window,
            |s| {
                let i = s.inspector_mut();
                i.dock = DockMode::Bottom;
                i.more_open = false;
                i.emit_remote(RemoteCmd::SetDock(DockMode::Bottom));
            },
        ));

    if insp.window_opener.is_some() || in_own_window {
        menu_box = menu_box.child(more_menu_item::<S>(
            s,
            t,
            "__insp_dock_w",
            "Window",
            insp.dock == DockMode::Window || in_own_window,
            |s| {
                let i = s.inspector_mut();
                i.dock = DockMode::Window;
                i.more_open = false;
                if let Some(open) = &i.window_opener {
                    open();
                }
                i.emit_remote(RemoteCmd::SetDock(DockMode::Window));
            },
        ));
    }

    el().key("__insp_more_scrim")
        .raise()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_press_tx(|s: &mut S, tx| {
            tx.instant();
            s.inspector_mut().more_open = false;
        })
        .child(el().pin(None, Some(34.0), Some(8.0), None).child(menu_box))
}

fn more_menu_item<S: HasInspector>(
    s: &S,
    t: &Theme,
    key: &'static str,
    label: &'static str,
    checked: bool,
    on_click: fn(&mut S),
) -> El {
    let (ic, im) = (&t.menu.colors.item_colors, &t.menu.metrics.item_metrics);
    let st = s.ix().state(key, true);
    let bg = if st.hovered || st.focused { ic.background_hovered } else { ic.background };
    let fg = if st.hovered || st.focused { ic.content_hovered } else { ic.content };

    let inner = row()
        .w_full()
        .min_h(im.min_height)
        .pl(im.content_padding.start)
        .pr(im.content_padding.end)
        .pt(im.content_padding.top)
        .pb(im.content_padding.bottom)
        .gap(8.0)
        .radius(im.selection_corner_size)
        .fill(bg)
        .center_y()
        .cursor(Cursor::Pointer)
        .child(
            row()
                .w(12.0)
                .center()
                .child(text(if checked { "✓" } else { "" }).font(t.body()).rounded_lines().trim_lines().color(fg)),
        )
        .child(text(label).font(t.body()).rounded_lines().trim_lines().single_line().color(fg));

    let item = row()
        .key(key)
        .role("menuitem")
        .label(label)
        .w_full()
        .pl(im.outer_padding.start)
        .pr(im.outer_padding.end)
        .child(inner);
    super::interactive::<S>(item, key, true).on_press_tx(move |s: &mut S, tx| {
        tx.instant();
        on_click(s);
    })
}

/// Ruwel's search field ([`super::search_text_field::SearchTextField`], decorated, with Jewel's
/// clear button) followed by a single `Filter` icon toggle for showing layout-only nodes.
fn render_filter_bar<S: HasInspector>(s: &S, t: &Theme, scale: f32) -> El {
    let insp = s.inspector();
    let keys = SearchKeys { field: FILTER_KEY, clear: "__insp_filter.clear", history: "__insp_filter.search_history" };
    // The field takes the width the toggle leaves, however narrow the panel is.
    let search_box = with_icons(|icons| SearchTextField::new(keys).placeholder("Filter").decorated(true)
        .on_edit(|s: &mut S| &mut s.inspector_mut().filter)
        .view(s, t, icons, scale, &insp.filter))
        .grow(1.0).min_w(0.0);

    let filter_toggle = with_icons(|icons| {
        toggleable_icon_action_button(
            s,
            t,
            icons,
            scale,
            "__insp_mode_all",
            "Show Layout-Only Nodes",
            ICON_FILTER,
            insp.tree_mode == TreeFilterMode::AllNodes,
            true,
            |s: &mut S| {
                let i = s.inspector_mut();
                let next = if i.tree_mode == TreeFilterMode::AllNodes {
                    TreeFilterMode::Components
                } else {
                    TreeFilterMode::AllNodes
                };
                i.tree_mode = next;
                i.emit_remote(RemoteCmd::SetTreeMode(next));
            },
        )
    });

    row().w_full().px(8.0).py(6.0).gap(4.0).center_y().child(search_box).child(filter_toggle)
}

// ---------------------------------------------------------------------------
// Component Tree (`t.lazy_tree` styling, leaf-aware chevrons, auto-scroll)
// ---------------------------------------------------------------------------

fn node_matches_query(node: &NodeRecord, q: &str) -> bool {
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

struct VisibleTreeNode {
    idx: usize,
    children: Vec<VisibleTreeNode>,
}

fn collect_visible_forest(
    snap: &InspectorSnapshot,
    idx: usize,
    comp_only: bool,
    filtering: bool,
    query: &str,
    sel_path: Option<&str>,
) -> Vec<VisibleTreeNode> {
    let node = &snap.nodes[idx];
    let is_selected = sel_path == Some(node.info.path.as_str());
    let mut child_forest = Vec::new();
    for &c in &node.children {
        child_forest.extend(collect_visible_forest(snap, c, comp_only, filtering, query, sel_path));
    }
    let is_named_container = !child_forest.is_empty()
        && node
            .info
            .key
            .as_deref()
            .is_some_and(|k| !k.contains("__"));
    let show_self = if filtering {
        node_matches_query(node, query)
    } else if comp_only {
        node.is_component || is_named_container || !node.lints.is_empty() || is_selected || idx == 0
    } else {
        true
    };
    if show_self {
        vec![VisibleTreeNode { idx, children: child_forest }]
    } else {
        child_forest
    }
}

fn flatten_visible_forest(
    nodes: &[VisibleTreeNode],
    snap: &InspectorSnapshot,
    collapsed: &HashSet<String>,
    filtering: bool,
    depth: usize,
    out: &mut Vec<(usize, usize, bool)>,
) {
    for vn in nodes {
        let has_visible_children = !vn.children.is_empty();
        let path = &snap.nodes[vn.idx].info.path;
        let is_collapsed = !filtering && collapsed.contains(path);
        out.push((vn.idx, depth, has_visible_children));
        if has_visible_children && !is_collapsed {
            flatten_visible_forest(&vn.children, snap, collapsed, filtering, depth + 1, out);
        }
    }
}

fn is_error_rule(rule: &str) -> bool {
    matches!(
        rule,
        "a11y-unnamed-control"
            | "a11y-input-role"
            | "duplicate-key"
            | "control-overlap"
            | "focus-occluded"
            | "invisible-text-contrast"
    )
}

struct TreeRenderCtx<'a> {
    t: &'a Theme,
    snap: &'a InspectorSnapshot,
    sel_path: Option<&'a str>,
    hov_path: Option<&'a str>,
    collapsed: &'a HashSet<String>,
    tree_filtering: bool,
    visible_rows: &'a [(usize, usize, bool)],
    chevron_right: El,
    chevron_down: El,
    scale: f32,
    row_h: f32,
}

fn render_visible_branch<S: HasInspector>(
    rc: &TreeRenderCtx<'_>,
    vn: &VisibleTreeNode,
    depth: usize,
    sticky_slot: usize,
    flat_pos: &mut usize,
) -> El {
    let pos = *flat_pos;
    *flat_pos += 1;

    let t = rc.t;
    let snap = rc.snap;
    let (tc, tm) = (&t.lazy_tree.colors, &t.lazy_tree.metrics);
    let lm = &tm.simple_list_item_metrics;
    let hints = IconHints::int_ui(t.is_dark);

    let node = &snap.nodes[vn.idx];
    let idx = vn.idx;
    let has_children = !vn.children.is_empty();
    let is_sel = rc.sel_path == Some(node.info.path.as_str());
    let prev_sel = pos
        .checked_sub(1)
        .and_then(|p| rc.visible_rows.get(p))
        .is_some_and(|&(pi, _, _)| rc.sel_path == Some(snap.nodes[pi].info.path.as_str()));
    let next_sel = rc
        .visible_rows
        .get(pos + 1)
        .is_some_and(|&(ni, _, _)| rc.sel_path == Some(snap.nodes[ni].info.path.as_str()));
    let is_hov = rc.hov_path == Some(node.info.path.as_str());
    let is_collapsed = !rc.tree_filtering && rc.collapsed.contains(&node.info.path);

    let toggle_path = node.info.path.clone();
    let row_key = tree_row_key(&node.info.path);
    let keep_key = row_key.clone();
    let indent_pt = lm.inner_padding.start + (depth.min(12) as f32) * 16.0;

    let mut inner = row()
        .w_full()
        .h(rc.row_h)
        .pl(indent_pt)
        .pr(lm.inner_padding.end + 2.0)
        .pt(lm.inner_padding.top)
        .pb(lm.inner_padding.bottom)
        .gap(4.0)
        .center_y()
        .cursor(Cursor::Pointer);

    // Only nodes that actually have visible children get a chevron; leaves have none.
    if has_children && !rc.tree_filtering {
        let chev = if is_collapsed { rc.chevron_right.clone() } else { rc.chevron_down.clone() };
        inner = inner.child(
            row()
                .key(format!("__insp_tw_{idx}"))
                .size(16.0, 16.0)
                .center()
                .cursor(Cursor::Pointer)
                .child(chev)
                .on_press_tx(move |s: &mut S, tx| {
                    tx.instant();
                    tx.keep_on_screen(&keep_key);
                    let col_set = &mut s.inspector_mut().collapsed;
                    if !col_set.remove(&toggle_path) {
                        col_set.insert(toggle_path.clone());
                    }
                }),
        );
    } else if depth > 0 {
        inner = inner.child(el().size(16.0, 16.0));
    }

    let content_fg = tc.content_for(is_sel, true).unwrap_or(t.content_color);
    inner = inner.child(
        text(node.display_title())
            .font(t.body())
            .rounded_lines().trim_lines()
            .single_line()
            .color(content_fg),
    );

    if let Some(k) = &node.info.key {
        inner = inner.child(
            text(format!("#{k}"))
                .font(t.body())
                .rounded_lines().trim_lines()
                .single_line()
                .truncate()
                .shrink()
                .color(t.global_colors.text.info),
        );
    }

    inner = inner.child(spacer());

    // Trailing lint icon: the only colour in the tree apart from selection.
    let show_lint = !node.lints.is_empty() || (is_collapsed && node.subtree_lint_count > 0);
    if show_lint {
        let has_err = node.lints.iter().any(|v| is_error_rule(&v.rule));
        let icon_path = if has_err { ICON_ERROR_PATH } else { ICON_WARNING_PATH };
        let lint_icon = with_icons(|icons| icons.icon_themed(icon_path, &hints, 16.0, rc.scale))
            .size(16.0, 16.0)
            .role("image");
        inner = inner.child(lint_icon);
    }

    if let Some(bg) = tc.background_for(is_sel, true) {
        let h = tm.element_min_height - lm.outer_padding.top - lm.outer_padding.bottom;
        let rad = lm.selection_background_corner_size.resolve(h, h);
        let top_r = if prev_sel { 0.0 } else { rad };
        let bot_r = if next_sel { 0.0 } else { rad };
        inner = inner.fill(bg).corners([top_r, top_r, bot_r, bot_r]);
    } else if is_hov
        && let Some(hov_bg) = t.icon_button.colors.background_hovered
    {
        inner = inner.fill(hov_bg).radius(2.0);
    }

    let sel_target = node.info.path.clone();
    let hov_target = node.info.path.clone();
    let mut row_el = row()
        .key(row_key)
        .w_full()
        .px(8.0)
        .child(inner)
        .on_hover_change(move |s: &mut S, entered, tx| {
            tx.instant();
            let i = s.inspector_mut();
            if entered {
                i.hovered_path = Some(hov_target.clone());
                i.emit_remote(RemoteCmd::Hover(Some(hov_target.clone())));
            } else if i.hovered_path.as_deref() == Some(hov_target.as_str()) {
                i.hovered_path = None;
                i.emit_remote(RemoteCmd::Hover(None));
            }
        })
        .on_press_tx(move |s: &mut S, tx| {
            tx.instant();
            let i = s.inspector_mut();
            i.selected_path = Some(sel_target.clone());
            i.copied_value = None;
            i.emit_remote(RemoteCmd::Select(Some(sel_target.clone())));
        });

    let expanded_branch = has_children && !is_collapsed;
    let is_unnamed_root = idx == 0 && node.info.key.is_none() && node.meta.is_none();
    let (stick_this, next_sticky_slot) =
        if expanded_branch && !rc.tree_filtering && !is_unnamed_root && sticky_slot < 2 {
            (true, sticky_slot + 1)
        } else {
            (false, sticky_slot)
        };

    if stick_this {
        let inset = (sticky_slot as f32) * rc.row_h;
        let sep = Shadow {
            y: 1.0,
            color: t.global_colors.borders.normal,
            ..Default::default()
        };
        row_el = row_el
            .fill(t.global_colors.panel_background)
            .sticky_top(inset)
            .stuck_shadow(sep);
    }

    if expanded_branch {
        let mut group = col().w_full().child(row_el);
        for child in &vn.children {
            group = group.child(render_visible_branch::<S>(
                rc,
                child,
                depth + 1,
                next_sticky_slot,
                flat_pos,
            ));
        }
        group
    } else {
        row_el
    }
}

fn render_tree_pane<S: HasInspector>(
    s: &S,
    t: &Theme,
    snap: &InspectorSnapshot,
    selected: Option<&NodeRecord>,
    scale: f32,
) -> El {
    let insp = s.inspector();
    let query = insp.filter.text.trim();
    let tree_filtering = !query.is_empty()
        && (query.starts_with(':')
            || query.starts_with('#')
            || snap.nodes.iter().any(|n| node_matches_query(n, query)));
    let sel_path = selected.map(|n| n.info.path.as_str());
    let comp_only = insp.tree_mode == TreeFilterMode::Components && !tree_filtering;

    let mut forest = Vec::new();
    for (idx, n) in snap.nodes.iter().enumerate() {
        if n.info.parent.is_none() {
            forest.extend(collect_visible_forest(snap, idx, comp_only, tree_filtering, query, sel_path));
        }
    }
    let mut visible_rows = Vec::new();
    flatten_visible_forest(&forest, snap, &insp.collapsed, tree_filtering, 0, &mut visible_rows);

    let tm = &t.lazy_tree.metrics;
    let hints = IconHints::int_ui(t.is_dark);
    let (chevron_right, chevron_down) = with_icons(|icons| {
        (
            icons
                .icon_themed(t.lazy_tree.icons.chevron_collapsed.new_ui_path, &hints, 16.0, scale)
                .size(16.0, 16.0),
            icons
                .icon_themed(t.lazy_tree.icons.chevron_expanded.new_ui_path, &hints, 16.0, scale)
                .size(16.0, 16.0),
        )
    });

    let mut list = col().w_full().pt(4.0).pb(20.0);
    if visible_rows.is_empty() {
        list = list.child(
            row().w_full().px(12.0).py(8.0).child(
                text("No matching components")
                    .font(t.body())
                    .rounded_lines().trim_lines()
                    .color(t.global_colors.text.info),
            ),
        );
    } else {
        let rc = TreeRenderCtx {
            t,
            snap,
            sel_path,
            hov_path: insp.hovered_path.as_deref(),
            collapsed: &insp.collapsed,
            tree_filtering,
            visible_rows: &visible_rows,
            chevron_right,
            chevron_down,
            scale,
            row_h: tm.element_min_height,
        };
        let mut flat_pos = 0usize;
        for vn in &forest {
            list = list.child(render_visible_branch::<S>(&rc, vn, 0, 0, &mut flat_pos));
        }
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .clip_rounded(0.0)
        .fill(t.global_colors.panel_background)
        .child(
            col()
                .key(TREE_SCROLL_KEY)
                .w_full()
                .h_full()
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(list),
        )
}

// ---------------------------------------------------------------------------
// Bottom Breadcrumbs (middle-collapsing segments + right-edge ellipsis)
// ---------------------------------------------------------------------------

struct CrumbNode<'a> {
    node: &'a NodeRecord,
    is_last: bool,
    show_key: bool,
}

enum Crumb<'a> {
    Ellipsis,
    Node(CrumbNode<'a>),
}

fn estimate_crumb_width(crumb: &Crumb<'_>) -> f32 {
    match crumb {
        Crumb::Ellipsis => 12.0,
        Crumb::Node(cn) => {
            let title_w = (cn.node.display_title().chars().count() as f32) * 7.4;
            let key_w = if cn.show_key {
                cn.node
                    .info
                    .key
                    .as_ref()
                    .map_or(0.0, |k| 3.0 + ((k.chars().count() + 1) as f32) * 7.2)
            } else {
                0.0
            };
            6.0 + title_w + key_w
        }
    }
}

fn estimate_crumbs_total_width(crumbs: &[Crumb<'_>]) -> f32 {
    let items_w: f32 = crumbs.iter().map(estimate_crumb_width).sum();
    let seps_w = (crumbs.len().saturating_sub(1) as f32) * 16.0;
    items_w + seps_w
}

fn dedup_crumb_ellipses(crumbs: &mut Vec<Crumb<'_>>) {
    let mut out: Vec<Crumb<'_>> = Vec::with_capacity(crumbs.len());
    for c in crumbs.drain(..) {
        if matches!(c, Crumb::Ellipsis) && matches!(out.last(), Some(Crumb::Ellipsis)) {
            continue;
        }
        out.push(c);
    }
    *crumbs = out;
}

fn render_breadcrumbs<S: HasInspector>(
    t: &Theme,
    snap: &InspectorSnapshot,
    selected: Option<&NodeRecord>,
    panel_w: f32,
) -> El {
    let mut bar = row()
        .key("__insp_breadcrumbs")
        .w_full()
        .h(26.0)
        .px(12.0)
        .gap(4.0)
        .center_y()
        .clip_rounded(0.0);

    let Some(sel) = selected else {
        return bar.child(
            text("Ctrl+Alt+Click an element to inspect")
                .font(t.body())
                .rounded_lines().trim_lines()
                .single_line()
                .truncate()
                .shrink()
                .color(t.global_colors.text.info),
        );
    };

    let chain = snap.ancestors(&sel.info.path);
    let mut crumbs: Vec<Crumb<'_>> = Vec::new();
    for (pos, &idx) in chain.iter().enumerate() {
        let node = &snap.nodes[idx];
        let is_last = pos + 1 == chain.len();
        let is_layer_scrim =
            node.info.key.as_deref().is_some_and(|k| k.ends_with("__layer"));
        let named = is_last
            || (!is_layer_scrim
                && (node.meta.is_some()
                    || node.info.key.is_some()
                    || !matches!(node.info.role, "" | "group" | "none" | "presentation")));
        if named {
            crumbs.push(Crumb::Node(CrumbNode {
                node,
                is_last,
                show_key: true,
            }));
        } else if !matches!(crumbs.last(), Some(Crumb::Ellipsis)) && !crumbs.is_empty() {
            crumbs.push(Crumb::Ellipsis);
        }
    }

    let avail_w = (panel_w - 24.0).max(48.0);
    while estimate_crumbs_total_width(&crumbs) > avail_w {
        let node_positions: Vec<usize> = crumbs
            .iter()
            .enumerate()
            .filter_map(|(i, c)| matches!(c, Crumb::Node(_)).then_some(i))
            .collect();
        if node_positions.len() >= 3 {
            crumbs[node_positions[1]] = Crumb::Ellipsis;
            dedup_crumb_ellipses(&mut crumbs);
        } else if node_positions.len() == 2 {
            let first_pos = node_positions[0];
            let can_drop_first_key = matches!(
                &crumbs[first_pos],
                Crumb::Node(cn)
                    if cn.show_key
                        && cn.node.info.key.is_some()
                        && cn.node.display_title() != "box"
            );
            if can_drop_first_key {
                if let Crumb::Node(cn) = &mut crumbs[first_pos] {
                    cn.show_key = false;
                }
            } else {
                crumbs[first_pos] = Crumb::Ellipsis;
                dedup_crumb_ellipses(&mut crumbs);
            }
        } else {
            break;
        }
    }

    let prefix_w: f32 = if crumbs.len() > 1 {
        let before = &crumbs[..crumbs.len() - 1];
        let items: f32 = before.iter().map(estimate_crumb_width).sum();
        items + (before.len() as f32) * 16.0
    } else {
        0.0
    };

    for (pos, crumb) in crumbs.into_iter().enumerate() {
        if pos > 0 {
            bar = bar.child(
                text("›")
                    .font(t.body())
                    .rounded_lines().trim_lines()
                    .single_line()
                    .color(t.global_colors.text.info),
            );
        }
        match crumb {
            Crumb::Ellipsis => {
                bar = bar.child(
                    text("…")
                        .font(t.body())
                        .rounded_lines().trim_lines()
                        .single_line()
                        .color(t.global_colors.text.info),
                );
            }
            Crumb::Node(cn) => {
                let node = cn.node;
                let is_last = cn.is_last;
                let path_owned = node.info.path.clone();
                let idx = node.index;
                let title = node.display_title();
                let title_col = if is_last { t.content_color } else { t.global_colors.text.info };
                let mut item = row()
                    .key(format!("__insp_crumb_{idx}"))
                    .role("button")
                    .label(title.clone())
                    .h(20.0)
                    .px(3.0)
                    .gap(3.0)
                    .radius(3.0)
                    .center_y()
                    .cursor(Cursor::Pointer);
                if is_last {
                    item = item.shrink();
                    let rem_for_last = (avail_w - prefix_w).max(24.0);
                    let title_est = 6.0 + (title.chars().count() as f32) * 7.4;
                    if let (true, Some(k)) = (cn.show_key, node.info.key.as_ref()) {
                        if title_est + 28.0 <= rem_for_last {
                            item = item
                                .child(
                                    text(title)
                                        .font(t.body())
                                        .rounded_lines().trim_lines()
                                        .single_line()
                                        .color(title_col),
                                )
                                .child(
                                    text(format!("#{k}"))
                                        .font(t.body())
                                        .rounded_lines().trim_lines()
                                        .single_line()
                                        .truncate()
                                        .shrink()
                                        .color(t.global_colors.text.info),
                                );
                        } else {
                            item = item.child(
                                text(title)
                                    .font(t.body())
                                    .rounded_lines().trim_lines()
                                    .single_line()
                                    .truncate()
                                    .shrink()
                                    .color(title_col),
                            );
                        }
                    } else {
                        item = item.child(
                            text(title)
                                .font(t.body())
                                .rounded_lines().trim_lines()
                                .single_line()
                                .truncate()
                                .shrink()
                                .color(title_col),
                        );
                    }
                } else {
                    item = item.child(
                        text(title)
                            .font(t.body())
                            .rounded_lines().trim_lines()
                            .single_line()
                            .color(title_col),
                    );
                    if cn.show_key
                        && let Some(k) = &node.info.key
                    {
                        item = item.child(
                            text(format!("#{k}"))
                                .font(t.body())
                                .rounded_lines().trim_lines()
                                .single_line()
                                .color(t.global_colors.text.info),
                        );
                    }
                }
                item = item.on_press_tx(move |s: &mut S, tx| {
                    tx.instant();
                    s.inspector_mut().select_and_reveal(&path_owned, tx);
                });
                bar = bar.child(item);
            }
        }
    }
    bar
}

// ---------------------------------------------------------------------------
// Unified Scrolling Property Sheet with Collapsible `group_header` Sections
// ---------------------------------------------------------------------------

struct PropSpec {
    label: String,
    raw_match: String,
    row_el: El,
}

fn prop_matches(spec: &PropSpec, prop_query: &str) -> bool {
    prop_query.is_empty()
        || spec.label.to_ascii_lowercase().contains(prop_query)
        || spec.raw_match.to_ascii_lowercase().contains(prop_query)
}

fn render_property_sheet<S: HasInspector>(
    s: &S,
    t: &Theme,
    snap: &InspectorSnapshot,
    selected: Option<&NodeRecord>,
    scale: f32,
) -> El {
    let Some(node) = selected else {
        return col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .fill(t.global_colors.panel_background)
            .padding(12.0)
            .child(
                text("No element selected")
                    .font(t.body())
                    .rounded_lines().trim_lines()
                    .color(t.global_colors.text.info),
            );
    };

    let insp = s.inspector();
    let raw_q = insp.filter.text.trim();
    let candidate_prop_q = if raw_q.starts_with(':') || raw_q.starts_with('#') {
        String::new()
    } else {
        raw_q.to_ascii_lowercase()
    };

    let lint_rows = build_lint_rows(insp, t, node, scale);
    let layout_rows = build_layout_rows::<S>(insp, t, snap, node);
    let state_rows = build_state_rows::<S>(insp, t, snap, node);
    let paint_rows = build_paint_rows(t, snap, node);
    let text_rows = build_text_rows(t, snap, node);
    let a11y_rows = build_a11y_rows(t, node);

    // Filter properties when the search query matches at least one property on the selected node;
    // otherwise (e.g. searching "DefaultButton") show the full sheet of the matched component.
    let any_prop_hit = !candidate_prop_q.is_empty()
        && [&layout_rows, &state_rows, &paint_rows, &text_rows, &a11y_rows]
            .into_iter()
            .flatten()
            .any(|p| prop_matches(p, &candidate_prop_q));
    let prop_q = if any_prop_hit { candidate_prop_q.as_str() } else { "" };

    let mut sheet = col().w_full().px(12.0).py(10.0).gap(12.0);

    if !lint_rows.is_empty() && prop_q.is_empty() {
        sheet = sheet.child(render_collapsible_section::<S>(
            insp,
            t,
            scale,
            "lint",
            "Lint",
            None,
            lint_rows,
        ));
    }

    let filtered_layout: Vec<El> = layout_rows
        .into_iter()
        .filter(|p| prop_matches(p, prop_q))
        .map(|p| p.row_el)
        .collect();
    if prop_q.is_empty() || !filtered_layout.is_empty() {
        let mut items = Vec::new();
        if prop_q.is_empty() {
            items.push(render_box_model_diagram(t, node));
        }
        items.extend(filtered_layout);
        sheet = sheet.child(render_collapsible_section::<S>(
            insp,
            t,
            scale,
            "layout",
            "Layout",
            None,
            items,
        ));
    }

    let filtered_state: Vec<El> = state_rows
        .into_iter()
        .filter(|p| prop_matches(p, prop_q))
        .map(|p| p.row_el)
        .collect();
    if !filtered_state.is_empty() {
        sheet = sheet.child(render_collapsible_section::<S>(
            insp,
            t,
            scale,
            "state",
            "State",
            None,
            filtered_state,
        ));
    }

    let filtered_paint: Vec<El> = paint_rows
        .into_iter()
        .filter(|p| prop_matches(p, prop_q))
        .map(|p| p.row_el)
        .collect();
    if !filtered_paint.is_empty() {
        sheet = sheet.child(render_collapsible_section::<S>(
            insp,
            t,
            scale,
            "paint",
            "Paint",
            None,
            filtered_paint,
        ));
    }

    let filtered_text: Vec<El> = text_rows
        .into_iter()
        .filter(|p| prop_matches(p, prop_q))
        .map(|p| p.row_el)
        .collect();
    if !filtered_text.is_empty() {
        sheet = sheet.child(render_collapsible_section::<S>(
            insp,
            t,
            scale,
            "text",
            "Text",
            None,
            filtered_text,
        ));
    }

    let filtered_a11y: Vec<El> = a11y_rows
        .into_iter()
        .filter(|p| prop_matches(p, prop_q))
        .map(|p| p.row_el)
        .collect();
    if !filtered_a11y.is_empty() {
        sheet = sheet.child(render_collapsible_section::<S>(
            insp,
            t,
            scale,
            "a11y",
            "Accessibility",
            None,
            filtered_a11y,
        ));
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .clip_rounded(0.0)
        .fill(t.global_colors.panel_background)
        .child(
            col()
                .key(PROP_SCROLL_KEY)
                .w_full()
                .h_full()
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(sheet),
        )
}

fn render_collapsible_section<S: HasInspector>(
    insp: &Inspector,
    t: &Theme,
    scale: f32,
    id: &'static str,
    title: &'static str,
    end: Option<El>,
    children: Vec<El>,
) -> El {
    let is_collapsed = insp.collapsed_groups.contains(id);
    let hints = IconHints::int_ui(t.is_dark);
    let chev_path = if is_collapsed {
        t.lazy_tree.icons.chevron_collapsed.new_ui_path
    } else {
        t.lazy_tree.icons.chevron_expanded.new_ui_path
    };
    let chevron =
        with_icons(|icons| icons.icon_themed(chev_path, &hints, 16.0, scale)).size(16.0, 16.0);

    let hdr = row()
        .key(format!("__insp_grp_{id}"))
        .role("button")
        .label(title)
        .w_full()
        .h(22.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .child(group_header(t, title, true, Some(chevron), end))
        .on_press_tx(move |s: &mut S, tx| {
            tx.instant();
            let set = &mut s.inspector_mut().collapsed_groups;
            if !set.remove(id) {
                set.insert(id);
            }
        });

    let mut sec = col().w_full().gap(6.0).child(hdr);
    if !is_collapsed {
        let mut body = col().w_full().gap(5.0);
        for ch in children {
            body = body.child(ch);
        }
        sec = sec.child(body);
    }
    sec
}

/// Neutral concentric Box Model diagram: 1-pt `t.divider.color` outlines for bounds and inset bands,
/// secondary-colour numbers centred in each band, and a neutral content block with only its 1-pt
/// outline in the accent colour.
fn render_box_model_diagram(t: &Theme, node: &NodeRecord) -> El {
    let [x, y, w, h] = node.info.rect;
    let [l, top, r, b] = node.info.inset;
    let [_, _, cw, ch] = node.content_rect();

    let sep = t.divider.color;
    let muted = t.global_colors.text.info;
    let sel_blue = t.global_colors.outlines.focused;

    let outer_summary = format!("{}, {} · {} × {}", fmt_num(x), fmt_num(y), fmt_num(w), fmt_num(h));
    let content_summary = format!("{} × {}", fmt_num(cw), fmt_num(ch));

    col()
        .key("__insp_box_diagram")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(4.0)
        .radius(4.0)
        .border(1.0, sep)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("bounds").font(t.body()).rounded_lines().trim_lines().color(muted))
                .child(spacer())
                .child(text(outer_summary).font(t.body()).rounded_lines().trim_lines().color(muted)),
        )
        .child(
            col()
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(4.0)
                .radius(3.0)
                .border(1.0, sep)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(text("inset").font(t.body()).rounded_lines().trim_lines().color(muted))
                        .child(spacer())
                        .child(text(fmt_num(top)).font(t.body()).rounded_lines().trim_lines().color(muted))
                        .child(spacer()),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            row()
                                .min_w(20.0)
                                .center()
                                .child(text(fmt_num(l)).font(t.body()).rounded_lines().trim_lines().color(muted)),
                        )
                        .child(
                            row()
                                .grow(1.0)
                                .h(28.0)
                                .radius(3.0)
                                .border(1.0, sel_blue)
                                .center()
                                .child(
                                    text(content_summary)
                                        .font(t.body())
                                        .rounded_lines().trim_lines()
                                        .single_line()
                                        .color(t.content_color),
                                ),
                        )
                        .child(
                            row()
                                .min_w(20.0)
                                .center()
                                .child(text(fmt_num(r)).font(t.body()).rounded_lines().trim_lines().color(muted)),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center()
                        .child(text(fmt_num(b)).font(t.body()).rounded_lines().trim_lines().color(muted)),
                ),
        )
}

fn build_lint_rows(_insp: &Inspector, t: &Theme, node: &NodeRecord, scale: f32) -> Vec<El> {
    let hints = IconHints::int_ui(t.is_dark);
    node.lints
        .iter()
        .map(|v| {
            let icon_path = if is_error_rule(&v.rule) { ICON_ERROR_PATH } else { ICON_WARNING_PATH };
            let icon = with_icons(|icons| icons.icon_themed(icon_path, &hints, 16.0, scale))
                .size(16.0, 16.0)
                .role("image");
            let msg = human_lint_message(v);
            row()
                .w_full()
                .gap(8.0)
                .items_start()
                .child(row().pt(1.0).child(icon))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(msg)
                                .font(t.body())
                                .rounded_lines().trim_lines()
                                .color(t.content_color)
                                .wrap()
                                .w_full(),
                        )
                        .child(
                            text(v.rule.clone())
                                .font(code_font(t))
                                .rounded_lines().trim_lines()
                                .single_line()
                                .color(t.global_colors.text.info),
                        ),
                )
        })
        .collect()
}

fn build_layout_rows<S: HasInspector>(
    insp: &Inspector,
    t: &Theme,
    snap: &InspectorSnapshot,
    node: &NodeRecord,
) -> Vec<PropSpec> {
    let e = &node.info;
    let [x, y, w, h] = e.rect;
    let [_, _, cw, ch] = node.content_rect();
    let scale = snap.summary.scale;
    let mut rows = Vec::new();

    rows.push(plain_prop(t, "Position", &format!("{}, {}", fmt_num(x), fmt_num(y))));
    rows.push(plain_prop(t, "Size", &format!("{} × {}", fmt_num(w), fmt_num(h))));
    if (cw - w).abs() > 0.05 || (ch - h).abs() > 0.05 {
        rows.push(plain_prop(t, "Content", &format!("{} × {}", fmt_num(cw), fmt_num(ch))));
    }
    if node.is_clipped() {
        rows.push(plain_prop(
            t,
            "Visible",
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
        rows.push(plain_prop(
            t,
            "Hit target",
            &format!("{} × {}", fmt_num(e.target[2]), fmt_num(e.target[3])),
        ));
    }
    rows.push(plain_prop(
        t,
        "Device pixels",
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
        rows.push(plain_prop(t, "Transform scale", &fmt_num(e.scale)));
    }
    if !behaviours.is_empty() {
        rows.push(plain_prop(t, "Behavior", &behaviours.join(", ")));
    }
    if e.scrolled[0].abs() > 0.5 || e.scrolled[1].abs() > 0.5 || e.scrolling {
        rows.push(plain_prop(
            t,
            "Scroll offset",
            &format!("{}, {}", fmt_num(e.scrolled[0]), fmt_num(e.scrolled[1])),
        ));
    }

    rows.push(plain_prop(
        t,
        "Hierarchy",
        &format_hierarchy(node.children.len(), node.subtree_size.saturating_sub(1)),
    ));
    rows.push(copyable_code_prop::<S>(insp, t, "Path", &e.path, "__insp_copy_path"));
    rows
}

fn build_state_rows<S: HasInspector>(
    insp: &Inspector,
    t: &Theme,
    snap: &InspectorSnapshot,
    node: &NodeRecord,
) -> Vec<PropSpec> {
    let mut rows = Vec::new();
    rows.push(plain_prop(t, "Component", &node.display_title()));
    if let Some(k) = &node.info.key {
        rows.push(code_prop(t, "Key", &format!("#{k}")));
    }

    if let Some(meta) = &node.meta {
        if let Some(loc) = meta.caller {
            let full = format!("{}:{}:{}", loc.file(), loc.line(), loc.column());
            let short = short_location(loc);
            rows.push(copyable_custom_prop::<S>(insp, t, "Source", &short, &full, "__insp_copy_src"));
        }
        if let Some(pop) = &meta.popup_scope {
            rows.push(code_prop(t, "Popup scope", pop));
        }
    } else if let Some(m) = node.memo
        && let Some(loc) = m.caller
    {
        let full = format!("{}:{}:{}", loc.file(), loc.line(), loc.column());
        let short = short_location(loc);
        rows.push(copyable_custom_prop::<S>(insp, t, "Memo source", &short, &full, "__insp_copy_msrc"));
    }

    if let Some(st) = node.effective_state() {
        rows.push(state_flags_prop(t, st));
        rows.push(plain_prop(t, "Fill rule", choose_winner(st)));
        rows.push(plain_prop(t, "Border rule", choose_border_winner(st)));
    }

    if let Some(meta) = &node.meta {
        for (idx, (k, v)) in meta.props.iter().enumerate() {
            let nice_k = humanize_prop_name(k);
            let clean_v = v.trim_matches('"');
            let is_path_like = k.contains("asset") || k.contains("path") || clean_v.contains('/');
            if is_path_like {
                let copy_key = format!("__insp_copy_prop_{idx}");
                let mut spec = copyable_code_prop_dyn::<S>(insp, t, &nice_k, clean_v, copy_key);
                spec.raw_match.push(' ');
                spec.raw_match.push_str(k);
                rows.push(spec);
            } else {
                let mut spec = plain_prop(t, &nice_k, clean_v);
                spec.raw_match.push(' ');
                spec.raw_match.push_str(k);
                rows.push(spec);
            }
        }
    }

    // Memo counters: node's own memo first, else nearest ancestor memo, or summary if active.
    let memo_info = node.memo.map(|m| (None, m)).or_else(|| {
        snap.ancestors(&node.info.path)
            .into_iter()
            .rev()
            .find_map(|idx| snap.nodes[idx].memo.map(|m| (snap.nodes[idx].info.key.as_deref(), m)))
    });
    if insp.show_memo_in_sheet
        && let Some((anc_key, m)) = memo_info
    {
        let total = m.rebuilds + m.skipped;
        let pct = if total > 0 { (m.skipped as f32 / total as f32 * 100.0).round() as u32 } else { 0 };
        let val = match anc_key {
            Some(ak) => format!("{} rebuilt, {} skipped ({pct}% cached in #{ak})", m.rebuilds, m.skipped),
            None => format!("{} rebuilt, {} skipped ({pct}% cached)", m.rebuilds, m.skipped),
        };
        let mut spec = plain_prop(t, "Memo", &val);
        spec.raw_match.push_str(" memo_pure commits");
        rows.push(spec);
    }

    if let Some(pop) = &snap.summary.active_popup {
        rows.push(code_prop(t, "Open popup", pop));
    }
    rows
}

fn build_paint_rows(t: &Theme, snap: &InspectorSnapshot, node: &NodeRecord) -> Vec<PropSpec> {
    let e = &node.info;
    let mut rows = Vec::new();

    if e.fill.a > 0.001 {
        rows.push(color_prop(t, "Fill", e.fill));
    }
    if e.radius > 0.01 {
        rows.push(plain_prop(t, "Corner radius", &format!("{} pt", fmt_num(e.radius))));
    }
    if (e.opacity - 1.0).abs() > 0.005 {
        rows.push(plain_prop(t, "Opacity", &fmt_num(e.opacity)));
    }
    if e.blur > 0.01 {
        rows.push(plain_prop(t, "Blur", &format!("{} pt", fmt_num(e.blur))));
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
            rows.push(color_prop(t, &label, cn.info.fill));
            seen_fills += 1;
        }
    }

    if rows.is_empty() {
        rows.push(plain_prop(t, "Fill", "Transparent"));
    }
    rows
}

fn build_text_rows(t: &Theme, snap: &InspectorSnapshot, node: &NodeRecord) -> Vec<PropSpec> {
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
        rows.push(plain_prop(t, "Content", txt));
    }
    if let Some(tc) = e.text_color {
        rows.push(color_prop(t, "Color", tc));
    }
    if let Some(ts) = &e.text_style {
        let fam = match ts.family {
            rune::Family::Sans => "Inter",
            rune::Family::Mono | rune::Family::SystemMono => "JetBrains Mono",
            rune::Family::Named(n) => n,
        };
        let weight = match ts.weight.round() as u16 {
            400 => "Regular".to_owned(),
            500 => "Medium".to_owned(),
            600 => "SemiBold".to_owned(),
            700 => "Bold".to_owned(),
            w => format!("w{w}"),
        };
        rows.push(plain_prop(
            t,
            "Font",
            &format!("{fam} {}, {weight} · line {}", fmt_num(ts.size), fmt_num(ts.line_height)),
        ));
    }
    if let Some([tw, th]) = e.text_size {
        rows.push(plain_prop(t, "Shaped size", &format!("{} × {} pt", fmt_num(tw), fmt_num(th))));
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
    rows.push(plain_prop(t, "Wrapping", &flow.join(", ")));

    if let Some(c) = e.caret {
        rows.push(plain_prop(
            t,
            "Caret",
            &format!("{}, {} · {} × {} pt", fmt_num(c[0]), fmt_num(c[1]), fmt_num(c[2]), fmt_num(c[3])),
        ));
    }
    rows
}

fn build_a11y_rows(t: &Theme, node: &NodeRecord) -> Vec<PropSpec> {
    let e = &node.info;
    let mut rows = Vec::new();

    if !e.role.is_empty() && e.role != "none" {
        rows.push(plain_prop(t, "Role", e.role));
    }
    if let Some(lbl) = &e.label
        && !lbl.is_empty()
    {
        rows.push(plain_prop(t, "Label", lbl));
    }
    if let Some(help) = &e.help
        && !help.is_empty()
    {
        rows.push(plain_prop(t, "Tooltip", help));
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
        rows.push(plain_prop(t, "Traits", &traits.join(", ")));
    }
    if let Some(lvl) = e.level {
        rows.push(plain_prop(t, "Heading level", &lvl.to_string()));
    }
    rows
}

// ---------------------------------------------------------------------------
// Property Sheet Row Helpers & Human Formatting
// ---------------------------------------------------------------------------

const LABEL_COL_W: f32 = 96.0;

fn code_font(t: &Theme) -> rune::TextStyle {
    let mut ts = t.body();
    ts.family = rune::Family::Mono;
    ts.size = (ts.size - 1.0).max(11.0);
    ts
}

fn fmt_num(v: f32) -> String {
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

fn middle_ellipsis(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 8 {
        return s.to_owned();
    }
    let keep = max_chars - 1;
    let head = keep * 2 / 5;
    let tail = keep - head;
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{start}…{end}")
}

fn short_location(loc: &Location<'_>) -> String {
    let file = loc.file().rsplit('/').next().unwrap_or(loc.file());
    format!("{file}:{}", loc.line())
}

fn human_lint_message(v: &Violation) -> String {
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

fn label_cell(t: &Theme, k: &str) -> El {
    row().w(LABEL_COL_W).child(
        text(k.to_owned())
            .font(t.body())
            .rounded_lines().trim_lines()
            .single_line()
            .truncate()
            .color(t.global_colors.text.info),
    )
}

fn plain_prop(t: &Theme, k: &str, v: &str) -> PropSpec {
    let row_el = row()
        .w_full()
        .gap(10.0)
        .items_start()
        .child(label_cell(t, k))
        .child(
            text(v.to_owned())
                .font(t.body())
                .rounded_lines().trim_lines()
                .color(t.content_color)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        );
    PropSpec { label: k.to_owned(), raw_match: v.to_owned(), row_el }
}

fn code_prop(t: &Theme, k: &str, v: &str) -> PropSpec {
    let shown = middle_ellipsis(v, 34);
    let row_el = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(label_cell(t, k))
        .child(
            text(shown)
                .font(code_font(t))
                .rounded_lines().trim_lines()
                .single_line()
                .truncate()
                .color(t.content_color)
                .grow(1.0)
                .min_w(0.0),
        );
    PropSpec { label: k.to_owned(), raw_match: v.to_owned(), row_el }
}

fn copyable_code_prop<S: HasInspector>(
    insp: &Inspector,
    t: &Theme,
    k: &str,
    full: &str,
    btn_key: &'static str,
) -> PropSpec {
    let shown = middle_ellipsis(full, 34);
    copyable_custom_prop::<S>(insp, t, k, &shown, full, btn_key)
}

fn copyable_code_prop_dyn<S: HasInspector>(
    insp: &Inspector,
    t: &Theme,
    k: &str,
    full: &str,
    btn_key: String,
) -> PropSpec {
    let shown = middle_ellipsis(full, 34);
    let copied = insp.copied_value.as_deref() == Some(full);
    let display = if copied { format!("{shown} (Copied)") } else { shown };
    let full_owned = full.to_owned();
    let full_for_copy = full_owned.clone();

    let val_el = row()
        .key(btn_key)
        .role("button")
        .label(format!("Copy {k}: {full}"))
        .help(full.to_owned())
        .grow(1.0)
        .min_w(0.0)
        .cursor(Cursor::Pointer)
        .child(
            text(display)
                .font(code_font(t))
                .rounded_lines().trim_lines()
                .single_line()
                .truncate()
                .color(t.content_color)
                .grow(1.0)
                .min_w(0.0),
        )
        .on_press_tx(move |s: &mut S, tx| {
            tx.instant();
            tx.copy(full_for_copy.clone());
            s.inspector_mut().copied_value = Some(full_for_copy.clone());
        });

    let row_el = row().w_full().gap(10.0).center_y().child(label_cell(t, k)).child(val_el);
    PropSpec { label: k.to_owned(), raw_match: full_owned, row_el }
}

fn copyable_custom_prop<S: HasInspector>(
    insp: &Inspector,
    t: &Theme,
    k: &str,
    shown: &str,
    full: &str,
    btn_key: &'static str,
) -> PropSpec {
    copyable_code_prop_dyn::<S>(insp, t, k, full, btn_key.to_owned())
        .with_shown::<S>(insp, t, k, shown, full, btn_key)
}

impl PropSpec {
    fn with_shown<S: HasInspector>(
        mut self,
        insp: &Inspector,
        t: &Theme,
        k: &str,
        shown: &str,
        full: &str,
        btn_key: &'static str,
    ) -> Self {
        let copied = insp.copied_value.as_deref() == Some(full);
        let display = if copied { format!("{shown} (Copied)") } else { shown.to_owned() };
        let full_for_copy = full.to_owned();
        let val_el = row()
            .key(btn_key)
            .role("button")
            .label(format!("Copy {k}: {full}"))
            .help(full.to_owned())
            .grow(1.0)
            .min_w(0.0)
            .cursor(Cursor::Pointer)
            .child(
                text(display)
                    .font(code_font(t))
                    .rounded_lines().trim_lines()
                    .single_line()
                    .truncate()
                    .color(t.content_color)
                    .grow(1.0)
                    .min_w(0.0),
            )
            .on_press_tx(move |s: &mut S, tx| {
                tx.instant();
                tx.copy(full_for_copy.clone());
                s.inspector_mut().copied_value = Some(full_for_copy.clone());
            });
        self.row_el = row().w_full().gap(10.0).center_y().child(label_cell(t, k)).child(val_el);
        self
    }
}

/// Plain inline state list (`Enabled · Focused · Hovered · …`) where active flags use
/// `t.content_color` and inactive flags use `t.global_colors.text.disabled`.
fn state_flags_prop(t: &Theme, st: ComponentState) -> PropSpec {
    let mut flags: Vec<(&'static str, bool)> = vec![
        ("Enabled", st.enabled),
        ("Focused", st.focused),
        ("Hovered", st.hovered),
        ("Pressed", st.pressed),
        ("Active", st.active),
        ("Selected", st.selected),
    ];
    if st.indeterminate {
        flags.push(("Indeterminate", true));
    }

    let line1 = state_flag_line(t, &flags[..4]);
    let line2 = state_flag_line(t, &flags[4..]);

    let row_el = row()
        .w_full()
        .gap(10.0)
        .items_start()
        .child(label_cell(t, "State"))
        .child(col().grow(1.0).min_w(0.0).gap(2.0).child(line1).child(line2));
    PropSpec {
        label: "State".to_owned(),
        raw_match: "enabled focused hovered pressed active selected indeterminate".to_owned(),
        row_el,
    }
}

fn state_flag_line(t: &Theme, items: &[(&'static str, bool)]) -> El {
    let mut r = row().w_full().gap(4.0).center_y();
    for (i, &(name, on)) in items.iter().enumerate() {
        if i > 0 {
            r = r.child(
                text("·").font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.disabled),
            );
        }
        let fg = if on { t.content_color } else { t.global_colors.text.disabled };
        r = r.child(text(name).font(t.body()).rounded_lines().trim_lines().single_line().color(fg));
    }
    r
}

/// 12-pt swatch with 1-px border followed by `#RRGGBB` (`#RRGGBBAA` only when alpha < 1).
fn color_prop(t: &Theme, k: &str, c: Color) -> PropSpec {
    let hex_str = format_color(c);
    let swatch = el()
        .size(12.0, 12.0)
        .radius(2.0)
        .fill(c)
        .border(1.0, t.global_colors.borders.normal);
    let row_el = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(label_cell(t, k))
        .child(
            row()
                .gap(6.0)
                .center_y()
                .grow(1.0)
                .min_w(0.0)
                .child(swatch)
                .child(
                    text(hex_str.clone())
                        .font(code_font(t))
                        .rounded_lines().trim_lines()
                        .single_line()
                        .color(t.content_color),
                ),
        );
    PropSpec { label: k.to_owned(), raw_match: hex_str, row_el }
}

// ---------------------------------------------------------------------------
// Unit & Visual Regression Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {

    #[test]
    fn inspector_decision_covers_every_input() {
        let envs = [None, Some("0"), Some("off"), Some("false"), Some("1"), Some("on"), Some("x")];
        for is_debug in [false, true] {
            for feature_on in [false, true] {
                for app_opt_in in [false, true] {
                    for cli_flag in [false, true] {
                        for env in envs {
                            let available = is_debug || feature_on || app_opt_in;
                            let off_env = matches!(env, Some("0" | "off" | "false"));
                            let expected = available && (cli_flag || !off_env);
                            assert_eq!(
                                inspector_enabled(is_debug, feature_on, app_opt_in, cli_flag, env),
                                expected,
                                "debug={is_debug} feature={feature_on} opt_in={app_opt_in} \
                                 flag={cli_flag} env={env:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn release_without_opt_in_ignores_flag_and_variable() {
        assert!(!inspector_enabled(false, false, false, false, None));
        assert!(!inspector_enabled(false, false, false, true, None));
        assert!(!inspector_enabled(false, false, false, false, Some("1")));
        assert!(!inspector_enabled(false, false, false, true, Some("1")));
    }

    #[test]
    fn release_with_feature_or_app_opt_in_is_available() {
        assert!(inspector_enabled(false, true, false, false, None));
        assert!(inspector_enabled(false, false, true, false, None));
        assert!(!inspector_enabled(false, true, false, false, Some("0")));
        assert!(!inspector_enabled(false, false, true, false, Some("0")));
        assert!(inspector_enabled(false, false, true, true, Some("0")));
    }

    #[test]
    fn debug_build_keeps_its_behaviour() {
        assert!(inspector_enabled(true, false, false, false, None));
        assert!(!inspector_enabled(true, false, false, false, Some("0")));
        assert!(inspector_enabled(true, false, false, true, Some("0")));
        assert!(inspector_enabled(true, false, false, false, Some("1")));
    }
    use super::*;
    use crate::ruwel::popup::{self, PopupHandlers, PopupPlacement, PopupProperties};
    use crate::ruwel::{
        ButtonKind, Icons, ToggleableState, button, memo_pure, slider, text_field,
        tri_state_checkbox,
    };
    use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
    use rune::{Align, Env, Side};

    struct Demo {
        ix: Ix,
        insp: Inspector,
        dark: bool,
        clicks: u32,
        checks: [bool; 2],
        vol: f32,
        name: TextEdit,
        popup_open: bool,
        popup_clicks: u32,
        overflow_bug: bool,
        icons: Icons,
    }

    impl Default for Demo {
        fn default() -> Self {
            Demo {
                ix: Ix::tracking_activation(),
                insp: Inspector::enabled(),
                dark: false,
                clicks: 0,
                checks: [true, false],
                vol: 42.0,
                name: TextEdit::new("Ada Lovelace"),
                popup_open: false,
                popup_clicks: 0,
                overflow_bug: false,
                icons: Icons::new(Arc::new(|| {})).blocking(),
            }
        }
    }

    impl HasIx for Demo {
        fn ix(&self) -> &Ix {
            &self.ix
        }
        fn ix_mut(&mut self) -> &mut Ix {
            &mut self.ix
        }
    }

    impl HasInspector for Demo {
        fn inspector(&self) -> &Inspector {
            &self.insp
        }
        fn inspector_mut(&mut self) -> &mut Inspector {
            &mut self.insp
        }
    }

    #[derive(Hash)]
    struct MemoChipProps<'a> {
        t: &'a Theme,
        label: &'static str,
        active: bool,
    }

    fn render_memo_chip(p: &MemoChipProps<'_>) -> El {
        let bg = if p.active { p.t.palette.blue(11) } else { p.t.palette.gray(12) };
        row()
            .h(24.0)
            .px(8.0)
            .radius(4.0)
            .fill(bg)
            .center_y()
            .child(text(p.label).font(p.t.body()).rounded_lines().trim_lines().color(p.t.content_color))
    }

    fn raw_demo(s: &Demo, cx: &mut Cx<Demo>) -> El {
        let t = if s.dark { Theme::dark() } else { Theme::light() };
        let scale = cx.env().scale;
        view_pass(|| {
            let tri = match s.checks {
                [true, true] => ToggleableState::On,
                [false, false] => ToggleableState::Off,
                _ => ToggleableState::Indeterminate,
            };
            let mut body = col()
                .w_full()
                .h_full()
                .padding(20.0)
                .gap(12.0)
                .fill(t.global_colors.panel_background)
                .child(
                    row()
                        .gap(8.0)
                        .child(button(s, &t, "btn_ok", "Apply", ButtonKind::Default, true, |s| {
                            s.clicks += 1
                        }))
                        .child(button(
                            s,
                            &t,
                            "btn_open_pop",
                            "Menu",
                            ButtonKind::Outlined,
                            true,
                            |s| {
                                s.popup_open = true;
                                popup::opened(s, "demo_popup");
                            },
                        ))
                        .child(button(
                            s,
                            &t,
                            "btn_disabled",
                            "Locked",
                            ButtonKind::Outlined,
                            false,
                            |_| {},
                        )),
                )
                .child(tri_state_checkbox(
                    s,
                    &t,
                    &s.icons,
                    scale,
                    "chk_all",
                    "Sync settings",
                    tri,
                    true,
                    |s| {
                        let next = !(s.checks[0] && s.checks[1]);
                        s.checks = [next, next];
                    },
                ))
                .child(
                    slider(s, &t, "sld_vol", "Volume", s.vol, (0.0, 100.0), 0, true, |s, v| s.vol = v, |_| {})
                        .w(200.0),
                )
                .child(
                    row().w(200.0).child(text_field::<Demo>(
                        &t,
                        "tf_user",
                        &s.name,
                        "Username",
                        true,
                        |s| &mut s.name,
                    )),
                )
                .child(
                    row()
                        .gap(8.0)
                        .child(memo_pure(
                            "memo_a",
                            MemoChipProps { t: &t, label: "Memo A", active: s.clicks > 0 },
                            render_memo_chip,
                        ))
                        .child(memo_pure(
                            "memo_b",
                            MemoChipProps { t: &t, label: "Memo B", active: false },
                            render_memo_chip,
                        )),
                );

            if s.overflow_bug {
                body = body
                    .child(
                        row().key("bad_box").w(42.0).h(20.0).child(
                            text("OverflowingLabelPastItsNarrowContainer")
                                .key("bad_label")
                                .font(t.body())
                                .rounded_lines().trim_lines()
                                .color(t.content_color),
                        ),
                    )
                    .child(
                        row()
                            .key("bad_unnamed_btn")
                            .role("button")
                            .focusable(true)
                            .size(24.0, 24.0),
                    );
            }

            if s.popup_open {
                let pop = popup::popup_layer(
                    cx,
                    "demo_popup",
                    PopupProperties::FOCUSABLE,
                    PopupHandlers::dismiss(|s: &mut Demo, tx| {
                        s.popup_open = false;
                        popup::closed(s, tx);
                    }),
                    PopupPlacement::Anchored {
                        anchor: "btn_open_pop".into(),
                        side: Side::Bottom,
                        align: Align::Start,
                        gap: 2.0,
                    },
                    || {
                        col()
                            .w(130.0)
                            .padding(8.0)
                            .fill(t.palette.gray(14))
                            .border(1.0, t.global_colors.borders.normal)
                            .radius(6.0)
                            .child(button(
                                s,
                                &t,
                                "pop_item",
                                "Inspect Me",
                                ButtonKind::Outlined,
                                true,
                                |s| s.popup_clicks += 1,
                            ))
                    },
                );
                body = body.child(pop);
            }
            body
        })
    }

    fn inspected_demo(s: &Demo, cx: &mut Cx<Demo>) -> El {
        let t = if s.dark { Theme::dark() } else { Theme::light() };
        wrap(s, cx, &t, raw_demo)
    }

    fn settle<S: 'static>(rt: &mut Runtime<S>) {
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn closed_inspector_leaves_tree_and_rects_identical() {
        let mut rt_raw = crate::ruwel::fonts::runtime(
            Demo::default(),
            raw_demo,
            (800.0, 520.0),
            Env::new(false, 2.0),
        );
        let mut rt_wrapped = crate::ruwel::fonts::runtime(
            Demo::default(),
            inspected_demo,
            (800.0, 520.0),
            Env::new(false, 2.0),
        );
        settle(&mut rt_raw);
        settle(&mut rt_wrapped);

        let a = rt_raw.elements();
        let b = rt_wrapped.elements();
        assert_eq!(a.len(), b.len(), "no extra elements while closed");
        for (ea, eb) in a.iter().zip(b.iter()) {
            assert_eq!((&ea.path, &ea.key, ea.rect), (&eb.path, &eb.key, eb.rect));
        }
    }

    #[test]
    fn ctrl_alt_click_selects_button_opens_inspector_and_consumes_click() {
        let mut rt = crate::ruwel::fonts::runtime(
            Demo::default(),
            inspected_demo,
            (960.0, 560.0),
            Env::new(false, 2.0),
        );
        settle(&mut rt);

        let (bx, by) = rt.find("btn_ok").expect("btn_ok mounted");
        ctrl_alt_click(&mut rt, bx, by);
        settle(&mut rt);
        let snap = sync_runtime(&mut rt);

        assert_eq!(rt.state.clicks, 0, "Ctrl+Alt+Click must NOT activate the clicked button");
        assert!(rt.state.insp.open, "Ctrl+Alt+Click opens the inspector");

        let sel = rt.state.insp.resolve_selected(&snap).expect("selected node");
        assert_eq!(sel.info.key.as_deref(), Some("btn_ok"));
        assert!(
            rt.find("__insp_panel").is_some() && rt.find("__insp_box_diagram").is_some(),
            "docked inspector panel and concentric box model diagram are mounted"
        );

        // Picked row is visible inside the tree scroll viewport.
        let row_k = tree_row_key(&sel.info.path);
        let els = rt.elements();
        let tree_vp = els.iter().find(|e| e.key.as_deref() == Some(TREE_SCROLL_KEY)).unwrap();
        let picked_row = els.iter().find(|e| e.key.as_deref() == Some(row_k.as_str())).unwrap();
        assert!(
            picked_row.visible[3] > 12.0
                && picked_row.rect[1] >= tree_vp.rect[1] - 1.0
                && picked_row.rect[1] + picked_row.rect[3] <= tree_vp.rect[1] + tree_vp.rect[3] + 1.0,
            "picked row should be scrolled into view: row={:?}, tree={:?}",
            picked_row.rect,
            tree_vp.rect
        );

        let (bx2, by2) = rt.find("btn_ok").expect("btn_ok in docked stage");
        rt.pointer_move(bx2, by2);
        rt.pointer_down(bx2, by2);
        rt.pointer_up(bx2, by2);
        settle(&mut rt);
        let snap2 = sync_runtime(&mut rt);
        assert_eq!(rt.state.clicks, 1, "normal click still works");
        let sel2 = rt.state.insp.resolve_selected(&snap2).unwrap();
        assert!(sel2.effective_state().unwrap().focused, "focused state updates live");
    }

    #[test]
    fn ctrl_alt_click_preserves_open_popup_on_both_primary_and_macos_secondary_press() {
        let mut rt = crate::ruwel::fonts::runtime(
            Demo::default(),
            inspected_demo,
            (960.0, 560.0),
            Env::new(false, 2.0),
        );
        settle(&mut rt);

        let (ox, oy) = rt.find("btn_open_pop").unwrap();
        rt.pointer_move(ox, oy);
        rt.pointer_down(ox, oy);
        rt.pointer_up(ox, oy);
        settle(&mut rt);
        assert!(rt.state.popup_open);

        let (px, py) = rt.find("pop_item").unwrap();
        ctrl_alt_click(&mut rt, px, py);
        settle(&mut rt);
        let snap = sync_runtime(&mut rt);
        assert!(rt.state.popup_open, "popup stays open after inspecting an item inside it");
        assert_eq!(rt.state.popup_clicks, 0, "popup button was not clicked");
        assert_eq!(
            rt.state.insp.resolve_selected(&snap).unwrap().info.key.as_deref(),
            Some("pop_item")
        );

        let (bx, by) = rt.find("btn_ok").unwrap();
        ctrl_alt_click_with(&mut rt, bx, by, true);
        settle(&mut rt);
        let snap2 = sync_runtime(&mut rt);
        assert!(rt.state.popup_open, "popup stays open on macOS Ctrl+Option+Click outside popup");
        assert_eq!(
            rt.state.insp.resolve_selected(&snap2).unwrap().info.key.as_deref(),
            Some("btn_ok")
        );
    }

    #[test]
    fn component_metadata_source_location_and_memo_counters_are_captured() {
        let mut rt = crate::ruwel::fonts::runtime(
            Demo::default(),
            inspected_demo,
            (980.0, 580.0),
            Env::new(false, 2.0),
        );
        rt.state.insp.open = true;
        settle(&mut rt);
        let snap1 = sync_runtime(&mut rt);

        let btn = snap1.find("btn_ok").expect("btn_ok in snapshot");
        let meta = btn.meta.as_ref().expect("button recorded InspectMeta");
        assert_eq!(meta.component, "DefaultButton");
        assert!(
            meta.caller.expect("caller location").file().ends_with("inspector.rs"),
            "#[track_caller] points at the call site that built the button, not button.rs"
        );

        let chk = snap1.find("chk_all").expect("chk_all in snapshot");
        assert_eq!(chk.meta.as_ref().unwrap().component, "TriStateCheckbox");
        assert!(chk.effective_state().unwrap().indeterminate);

        // Changing text selection without changing text or geometry still updates the digest & snapshot.
        let tf_before = snap1.find("tf_user").unwrap().meta.as_ref().unwrap().props.clone();
        rt.update(|s, tx| {
            tx.instant();
            s.name.set_selection(0, 3);
        });
        rt.frame(1.0 / 60.0);
        let changed = rt.state.insp.bridge.capture_if_changed(&rt, false);
        assert!(changed.is_some(), "metadata-only selection change publishes a new snapshot");
        let tf_after = changed.unwrap().find("tf_user").unwrap().meta.as_ref().unwrap().props.clone();
        assert_ne!(tf_before, tf_after, "updated TextField selection range is reflected");

        let ma_before = snap1.find("memo_a").unwrap().memo.unwrap();
        let mb_before = snap1.find("memo_b").unwrap().memo.unwrap();
        rt.update(|s, tx| {
            tx.instant();
            s.clicks += 1;
        });
        rt.frame(1.0 / 60.0);
        let snap2 = sync_runtime(&mut rt);
        let ma_after = snap2.find("memo_a").unwrap().memo.unwrap();
        let mb_after = snap2.find("memo_b").unwrap().memo.unwrap();
        assert!(ma_after.rebuilds > ma_before.rebuilds, "memo_a rebuilt when its props changed");
        assert_eq!(mb_after.rebuilds, mb_before.rebuilds, "memo_b did NOT rebuild");
        assert!(mb_after.skipped > mb_before.skipped, "memo_b recorded skipped cache hits");
    }

    #[test]
    fn layout_lint_violations_and_pseudo_filters_work_live() {
        let mut demo = Demo { overflow_bug: true, ..Demo::default() };
        demo.insp.open = true;
        let mut rt =
            crate::ruwel::fonts::runtime(demo, inspected_demo, (980.0, 600.0), Env::new(false, 2.0));
        settle(&mut rt);
        let snap = sync_runtime(&mut rt);

        assert!(
            snap.summary.lint_count >= 2,
            "expected overflow + unnamed button lints, got {:?}",
            snap.violations
        );
        let bad_label = snap.find("bad_label").expect("bad_label node");
        assert!(bad_label.lints.iter().any(|v| v.rule == "text-overflow"), "{:?}", bad_label.lints);
        let bad_box = snap.find("bad_box").expect("bad_box parent");
        assert!(bad_box.subtree_lint_count >= 1, "ancestor aggregates descendant lint count");

        let bad_btn = snap.find("bad_unnamed_btn").expect("bad_unnamed_btn node");
        assert!(
            bad_btn.lints.iter().any(|v| v.rule == "a11y-unnamed-control"),
            "{:?}",
            bad_btn.lints
        );

        assert!(node_matches_query(bad_label, ":lint"));
        assert!(!node_matches_query(snap.find("btn_ok").unwrap(), ":lint"));
    }

    #[test]
    fn detached_window_controls_forward_to_inspected_app() {
        let main_insp = Arc::new(Mutex::new(Inspector::enabled()));
        let sink = main_insp.clone();
        let mut detached = Inspector::enabled();
        detached.dock = DockMode::Window;
        detached.remote_sync = Some(Arc::new(move |cmd| {
            sink.lock().unwrap().apply_remote_cmd(cmd);
        }));

        detached.emit_remote(RemoteCmd::SetPick(true));
        assert!(main_insp.lock().unwrap().pick_mode);

        detached.emit_remote(RemoteCmd::SetPaused(true));
        assert!(main_insp.lock().unwrap().paused);

        detached.emit_remote(RemoteCmd::SetShowOverlay(false));
        assert!(!main_insp.lock().unwrap().show_overlay);

        detached.select("btn_ok");
        assert_eq!(main_insp.lock().unwrap().selected_path.as_deref(), Some("btn_ok"));

        detached.emit_remote(RemoteCmd::SetDock(DockMode::Bottom));
        assert_eq!(main_insp.lock().unwrap().dock, DockMode::Bottom);

        // Main-window picks and hover changes sync into the detached state even while paused or
        // when the inspected app's tree digest has not changed.
        let mut main = Inspector::enabled();
        main.open = true;
        main.dock = DockMode::Window;
        main.paused = true;
        main.selected_path = Some("demo_root/btn_cancel".into());
        main.hovered_path = Some("demo_root/cb_all".into());
        let mut win_local = Inspector::enabled();
        let mut win_dark = false;
        apply_detached_ui_sync(
            &mut win_local,
            &mut win_dark,
            None,
            DetachedUiSync::from_main(&main, true),
            None,
        );
        assert!(win_dark);
        assert!(win_local.paused);
        assert_eq!(win_local.selected_path.as_deref(), Some("demo_root/btn_cancel"));
        assert_eq!(win_local.hovered_path.as_deref(), Some("demo_root/cb_all"));
    }

    #[test]
    fn lazy_metadata_skips_builder_when_idle_and_guides_stop_at_parent_container() {
        let called = Cell::new(false);
        record_component("idle_btn", "DefaultButton", Location::caller(), None, || {
            called.set(true);
            vec![("label", "Idle".into())]
        });
        assert!(!called.get(), "metadata closure must not run when inspector tracking is off");

        let mut demo = Demo::default();
        demo.inspector_mut().open = true;
        demo.inspector_mut().selected_path = Some("btn_ok".into());
        let mut rt =
            crate::ruwel::fonts::runtime(demo, inspected_demo, (720.0, 420.0), Env::new(false, 1.0));
        settle(&mut rt);
        let snap = sync_runtime(&mut rt);
        let ok = snap.find("btn_ok").expect("btn_ok node");
        let gb = guide_container_bounds(&snap, ok, snap.summary.viewport);
        assert!(
            gb[2] - gb[0] < snap.summary.viewport.0 || gb[3] - gb[1] < snap.summary.viewport.1,
            "guides should stop at enclosing parent container rather than full viewport: {gb:?} vs {:?}",
            snap.summary.viewport
        );
    }

    #[test]
    fn open_inspector_renders_panel_and_overlay_pixels() {
        fn render_rgba(rt: &mut Runtime<Demo>) -> Vec<u8> {
            let gpu = Gpu::headless();
            let size = (
                (rt.viewport.0 * rt.env.scale).round() as u32,
                (rt.viewport.1 * rt.env.scale).round() as u32,
            );
            let format = if rt.srgb_blend() {
                OFFSCREEN_FORMAT.remove_srgb_suffix()
            } else {
                OFFSCREEN_FORMAT
            };
            let mut renderer = Renderer::new(&gpu.device, format);
            renderer.set_srgb_blend(rt.srgb_blend());
            let target = Offscreen::with_format(&gpu.device, size.0, size.1, format);
            renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
            renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, size);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&mut enc, &target.view, rt.clear_color());
            target.copy(&mut enc);
            renderer.submit(&gpu.queue, enc);
            target.read(&gpu.device)
        }

        let mut rt = crate::ruwel::fonts::runtime(
            Demo::default(),
            inspected_demo,
            (720.0, 420.0),
            Env::new(false, 1.0),
        );
        settle(&mut rt);
        let closed_px = render_rgba(&mut rt);

        let (bx, by) = rt.find("btn_ok").unwrap();
        ctrl_alt_click(&mut rt, bx, by);
        settle(&mut rt);
        let _ = sync_runtime(&mut rt);
        let open_px = render_rgba(&mut rt);

        // Right-side docked panel pixels and stage overlay pixels both differ from the closed frame.
        let w = 720usize;
        let right_diff = (0..420usize)
            .flat_map(|y| (420..720usize).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let i = (y * w + x) * 4;
                closed_px[i..i + 4] != open_px[i..i + 4]
            })
            .count();
        let stage_diff = (0..220usize)
            .flat_map(|y| (0..320usize).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let i = (y * w + x) * 4;
                closed_px[i..i + 4] != open_px[i..i + 4]
            })
            .count();
        assert!(right_diff > 1_000, "docked inspector panel rendered pixels (diff={right_diff})");
        assert!(stage_diff > 100, "stage selection overlay & tooltip tag rendered pixels (diff={stage_diff})");
    }

    #[test]
    fn attached_on_key_chains_inspector_shortcuts_with_app_key_handler() {
        struct KeyApp {
            ix: Ix,
            insp: Inspector,
            app_keys: u32,
            app_escapes: u32,
        }
        impl Default for KeyApp {
            fn default() -> Self {
                Self {
                    ix: Ix::default(),
                    insp: Inspector::enabled(),
                    app_keys: 0,
                    app_escapes: 0,
                }
            }
        }
        impl HasIx for KeyApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        impl HasInspector for KeyApp {
            fn inspector(&self) -> &Inspector {
                &self.insp
            }
            fn inspector_mut(&mut self) -> &mut Inspector {
                &mut self.insp
            }
        }
        fn key_view(s: &KeyApp, cx: &mut Cx<KeyApp>) -> El {
            let t = Theme::light();
            wrap(s, cx, &t, |s, _| {
                col().child(button(s, &t, "k_btn", "Run", ButtonKind::Default, true, |_| {}))
            })
        }
        fn app_on_key(s: &mut KeyApp, ev: &KeyEvent, _tx: &mut Tx) -> bool {
            match &ev.key {
                Key::Text(t) if t == "x" => {
                    s.app_keys += 1;
                    true
                }
                Key::Escape => {
                    s.app_escapes += 1;
                    true
                }
                _ => false,
            }
        }

        let mut spec = AppSpec {
            on_key: Some(app_on_key),
            ..AppSpec::new("KeyApp", (640.0, 400.0), KeyApp::default, key_view)
        };
        let chained = chain_spec_on_key(&mut spec);
        assert!(chained.is_some());

        let mut rt =
            crate::ruwel::fonts::runtime(KeyApp::default(), key_view, (640.0, 400.0), Env::new(false, 1.0));
        rt.on_key = spec.on_key;
        rt.frame(0.0);

        // F12 opens the inspector even when AppSpec::on_key was already set.
        assert!(!rt.state.insp.open);
        rt.key(KeyEvent { key: Key::Function(12), mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.insp.open, "F12 opens inspector ahead of custom AppSpec::on_key");
        assert_eq!(rt.state.app_keys, 0);

        // Unhandled application keys forward cleanly to the app's original on_key handler.
        rt.key(KeyEvent { key: Key::Text("x".into()), mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.app_keys, 1, "unhandled key forwarded to custom AppSpec::on_key");

        // Ctrl+Shift+C enters pick mode, and Escape cancels pick mode without reaching app_escapes.
        rt.key(KeyEvent {
            key: Key::Text("c".into()),
            mods: Mods { ctrl: true, shift: true, ..Mods::default() },
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.insp.pick_mode, "Ctrl+Shift+C toggles pick mode");
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.insp.pick_mode, "Escape exits pick mode");
        assert_eq!(rt.state.app_escapes, 0, "Escape consumed while picking");

        // Once not picking, Escape forwards to the app's original on_key handler.
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.app_escapes, 1, "Escape forwarded when inspector is not picking");
    }

    /// With a modal of the inspected app open and a control inside it focused, Rune dismisses the
    /// modal on Escape before the window's `on_key`. The inspector's window key handler takes
    /// Escape first: it cancels pick mode, then closes the More menu, and the modal stays open until
    /// an Escape the inspector leaves (#560).
    #[test]
    fn escape_cancels_pick_mode_and_the_more_menu_before_a_modal() {
        #[derive(Default)]
        struct ModalApp {
            ix: Ix,
            insp: Inspector,
            modal: bool,
        }
        impl HasIx for ModalApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        impl HasInspector for ModalApp {
            fn inspector(&self) -> &Inspector {
                &self.insp
            }
            fn inspector_mut(&mut self) -> &mut Inspector {
                &mut self.insp
            }
        }
        fn modal_view(s: &ModalApp, cx: &mut Cx<ModalApp>) -> El {
            let t = Theme::light();
            wrap(s, cx, &t, |s, _| {
                let mut root = col().w_full().h_full();
                if s.modal {
                    root = root.child(
                        col()
                            .key("modal_dialog")
                            .size(200.0, 120.0)
                            .modal(false, |s: &mut ModalApp| s.modal = false)
                            .child(el().key("modal_ok").size(60.0, 24.0).focusable(true)),
                    );
                }
                root
            })
        }
        fn escape(rt: &mut Runtime<ModalApp>) {
            rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
            rt.frame(1.0 / 60.0);
        }

        let state = ModalApp {
            insp: Inspector { open: true, ..Inspector::enabled() },
            modal: true,
            ..ModalApp::default()
        };
        let mut rt = crate::ruwel::fonts::runtime(state, modal_view, (900.0, 500.0), Env::new(false, 1.0));
        rt.on_key = Some(dispatch_window_key::<ModalApp>);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("modal_ok", false));
        rt.frame(1.0 / 60.0);
        rt.update(|s, tx| {
            tx.instant();
            s.insp.pick_mode = true;
            s.insp.more_open = true;
        });
        rt.frame(1.0 / 60.0);

        escape(&mut rt);
        assert!(!rt.state.insp.pick_mode, "Escape cancels pick mode");
        assert!(!rt.state.insp.more_open, "the same Escape closes the More menu");
        assert!(rt.state.modal, "the modal stays open while Escape was the inspector's");

        rt.update(|s, tx| {
            tx.instant();
            s.insp.more_open = true;
        });
        rt.frame(1.0 / 60.0);
        rt.update(|_, tx| tx.focus("modal_ok", false));
        rt.frame(1.0 / 60.0);
        escape(&mut rt);
        assert!(!rt.state.insp.more_open, "Escape closes the More menu");
        assert!(rt.state.modal, "the modal stays open while the More menu took Escape");

        escape(&mut rt);
        assert!(!rt.state.modal, "an Escape the inspector leaves dismisses the modal");
        assert!(rt.state.insp.open, "the inspector stays open");
    }

    #[test]
    fn memo_cached_component_metadata_survives_partial_passes_and_initial_closed_frames() {
        #[derive(Hash)]
        struct CachedBtnProps<'a> {
            t: &'a Theme,
            label: &'static str,
        }
        // A `memo_pure` build reads nothing outside its props, so the cached button reads a fresh
        // state's `Ix`; its handlers are still the app's type, which every handler of a window
        // must be (`interactive`'s mount handler runs as the button mounts, #555).
        fn render_cached_btn(p: &CachedBtnProps<'_>) -> El {
            let fresh = MemoMetaApp::default();
            col().child(button(
                &fresh,
                p.t,
                "cached_btn",
                p.label,
                ButtonKind::Default,
                true,
                |_: &mut MemoMetaApp| {},
            ))
        }

        struct MemoMetaApp {
            ix: Ix,
            insp: Inspector,
            outer_count: u32,
            show_memo: bool,
        }
        impl Default for MemoMetaApp {
            fn default() -> Self {
                Self {
                    ix: Ix::default(),
                    insp: Inspector::enabled(),
                    outer_count: 0,
                    show_memo: true,
                }
            }
        }
        impl HasIx for MemoMetaApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        impl HasInspector for MemoMetaApp {
            fn inspector(&self) -> &Inspector {
                &self.insp
            }
            fn inspector_mut(&mut self) -> &mut Inspector {
                &mut self.insp
            }
        }
        fn memo_meta_view(s: &MemoMetaApp, cx: &mut Cx<MemoMetaApp>) -> El {
            let t = Theme::light();
            wrap(s, cx, &t, |s, _| {
                view_pass(|| {
                    let outer_label = if s.outer_count == 0 { "Outer 0" } else { "Outer N" };
                    let mut root = col().gap(8.0).child(button(
                        s,
                        &t,
                        "outer_btn",
                        outer_label,
                        ButtonKind::Outlined,
                        true,
                        |s| s.outer_count += 1,
                    ));
                    if s.show_memo {
                        root = root.child(memo_pure(
                            "cached_card",
                            CachedBtnProps { t: &t, label: "Cached OK" },
                            render_cached_btn,
                        ));
                    }
                    root
                })
            })
        }

        let mut rt = crate::ruwel::fonts::runtime(
            MemoMetaApp::default(),
            memo_meta_view,
            (640.0, 400.0),
            Env::new(false, 1.0),
        );
        // Prime memo_pure while the inspector is still closed (untracked).
        settle(&mut rt);
        assert!(!rt.state.insp.open);

        // Opening the inspector refreshes memo_pure once so cached_btn records InspectMeta.
        rt.update(|s, tx| {
            tx.instant();
            s.insp.open = true;
        });
        rt.frame(1.0 / 60.0);
        let snap1 = sync_runtime(&mut rt);
        let cached1 = snap1
            .find("cached_btn")
            .expect("cached_btn in snapshot")
            .meta
            .as_ref()
            .expect("cached_btn recorded InspectMeta on activation")
            .clone();
        assert_eq!(cached1.component, "DefaultButton");
        let memo1 = snap1.find("cached_card").unwrap().memo.unwrap();

        // Update only outer_count: outer_btn rebuilds while cached_card hits its memo cache.
        rt.update(|s, tx| {
            tx.instant();
            s.outer_count += 1;
        });
        rt.frame(1.0 / 60.0);
        let snap2 = sync_runtime(&mut rt);
        let memo2 = snap2.find("cached_card").unwrap().memo.unwrap();
        assert_eq!(memo2.rebuilds, memo1.rebuilds, "cached_card was not rebuilt");
        assert!(memo2.skipped > memo1.skipped, "cached_card took a memo cache hit");

        let cached2 = snap2
            .find("cached_btn")
            .expect("cached_btn still mounted")
            .meta
            .as_ref()
            .expect("cached_btn metadata preserved across memo cache hit");
        assert_eq!(cached2.component, "DefaultButton");
        assert_eq!(cached2.props, cached1.props);
        assert!(cached2.caller.is_some());

        let outer2 = snap2
            .find("outer_btn")
            .unwrap()
            .meta
            .as_ref()
            .expect("outer_btn metadata updated");
        assert_eq!(outer2.component, "OutlinedButton");

        // Unmounting cached_card removes cached_btn from BridgeInner::last_meta.
        rt.update(|s, tx| {
            tx.instant();
            s.show_memo = false;
        });
        rt.frame(1.0 / 60.0);
        let snap3 = sync_runtime(&mut rt);
        assert!(snap3.find("cached_btn").is_none());
        assert!(
            !rt.state
                .insp
                .bridge
                .inner
                .lock()
                .unwrap()
                .last_meta
                .keys()
                .any(|(_, k)| k == "cached_btn"),
            "unmounted memo component metadata is pruned"
        );
    }

    #[test]
    fn cli_bare_key_reveal_resolves_canonical_path_expands_ancestors_and_scrolls() {
        let mut init = Demo::default();
        init.insp.open = true;
        init.insp.selected_path = Some("btn_ok".to_owned());
        init.insp.pending_reveal = Some("btn_ok".to_owned());

        let mut rt = crate::ruwel::fonts::runtime(
            init,
            inspected_demo,
            (960.0, 560.0),
            Env::new(false, 1.0),
        );
        rt.frame(1.0 / 60.0);

        // Collapse every ancestor of btn_ok before settling to verify reveal also expands them.
        let initial_snap = InspectorSnapshot::capture(&rt);
        let canonical = initial_snap.find("btn_ok").unwrap().info.path.clone();
        assert_ne!(canonical, "btn_ok");
        let ancs: Vec<String> = initial_snap
            .ancestors(&canonical)
            .into_iter()
            .filter(|&i| initial_snap.nodes[i].info.path != canonical)
            .map(|i| initial_snap.nodes[i].info.path.clone())
            .collect();
        assert!(!ancs.is_empty());
        rt.update(|s, tx| {
            tx.instant();
            for a in &ancs {
                s.insp.collapsed.insert(a.clone());
            }
        });
        rt.frame(1.0 / 60.0);

        let snap = sync_runtime(&mut rt);
        assert_eq!(
            rt.state.insp.selected_path.as_deref(),
            Some(canonical.as_str()),
            "bare CLI key should normalize to canonical node path"
        );
        assert!(
            rt.state.insp.pending_reveal.is_none(),
            "pending_reveal must clear after mounting and centering the resolved row"
        );
        for a in &ancs {
            assert!(
                !rt.state.insp.collapsed.contains(a),
                "collapsed ancestor {a} must be expanded to mount target row"
            );
        }
        let row_k = tree_row_key(&canonical);
        let els = rt.elements();
        let tree_vp = els.iter().find(|e| e.key.as_deref() == Some(TREE_SCROLL_KEY)).unwrap();
        let row_el = els
            .iter()
            .find(|e| e.key.as_deref() == Some(row_k.as_str()))
            .expect("canonical tree row mounted");
        assert!(
            row_el.visible[3] > 12.0
                && row_el.rect[1] >= tree_vp.rect[1] - 1.0
                && row_el.rect[1] + row_el.rect[3] <= tree_vp.rect[1] + tree_vp.rect[3] + 1.0,
            "CLI-selected row should be visible inside tree viewport: snap_nodes={}",
            snap.nodes.len()
        );
    }

    /// With a detached inspector, the selection box and guides are drawn in the main window from
    /// the snapshot that the previous capture took. When the selected element moves, the capture
    /// after the frame sees the change, and the main window must render again, or the box stays
    /// at the old bounds.
    #[test]
    fn detached_inspector_redraws_the_main_overlay_when_the_selection_moves() {
        struct MoveApp {
            ix: Ix,
            insp: Inspector,
            shift: f32,
        }
        impl HasIx for MoveApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        impl HasInspector for MoveApp {
            fn inspector(&self) -> &Inspector {
                &self.insp
            }
            fn inspector_mut(&mut self) -> &mut Inspector {
                &mut self.insp
            }
        }
        fn move_view(s: &MoveApp, cx: &mut Cx<MoveApp>) -> El {
            let t = Theme::light();
            wrap(s, cx, &t, |s, _| {
                row()
                    .child(el().size(s.shift.max(1.0), 10.0))
                    .child(button(s, &t, "mover", "Move", ButtonKind::Default, true, |_| {}))
            })
        }
        fn rect_of(rt: &Runtime<MoveApp>, key: &str) -> [f32; 4] {
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("no element {key}"))
                .rect
        }

        let mut app = MoveApp { ix: Ix::default(), insp: Inspector::enabled(), shift: 0.0 };
        app.insp.open = true;
        app.insp.dock = DockMode::Window;
        app.insp.selected_path = Some("mover".into());
        let mut rt = crate::ruwel::fonts::runtime(app, move_view, (480.0, 320.0), Env::new(false, 1.0));
        settle(&mut rt);

        // The frame order of `attach`: the frame renders, then on_frame_drawn captures.
        let capture = |rt: &mut Runtime<MoveApp>| rt.state.insp.bridge.capture_if_changed(rt, false).is_some();
        let redraw = |rt: &mut Runtime<MoveApp>| {
            rt.update(|_, tx| tx.instant());
            rt.frame(1.0 / 60.0);
        };
        assert!(main_redraws_after_capture(capture(&mut rt), false));
        redraw(&mut rt);
        assert_eq!(rect_of(&rt, OVERLAY_SEL_KEY), rect_of(&rt, "mover"));

        rt.update(|s, tx| {
            tx.instant();
            s.shift = 40.0;
        });
        rt.frame(1.0 / 60.0);
        assert_ne!(
            rect_of(&rt, OVERLAY_SEL_KEY),
            rect_of(&rt, "mover"),
            "the overlay renders before the capture, so it still shows the old bounds"
        );

        let changed = capture(&mut rt);
        assert!(changed, "the capture sees the moved element");
        assert!(
            main_redraws_after_capture(changed, false),
            "a detached inspector must redraw the main window after the snapshot changes"
        );
        redraw(&mut rt);
        assert_eq!(rect_of(&rt, OVERLAY_SEL_KEY), rect_of(&rt, "mover"));
    }

    #[test]
    fn closing_the_detached_window_stops_picking_and_reopening_restores_its_state() {
        // The main app's state when the OS close button closes the window during a pick.
        let mut main = Inspector::enabled();
        main.open = true;
        main.dock = DockMode::Window;
        main.pick_mode = true;
        main.hovered_path = Some("btn_ok".into());
        assert!(main.is_picking());
        main.detached_window_closed();
        assert!(!main.open);
        assert_eq!(main.dock, DockMode::Right);
        assert!(!main.is_picking(), "no pick veil stays over the app");
        assert_eq!(main.hovered_path, None);

        // The window's own state after Hide and a Dock Bottom, then Window again.
        let mut local = Inspector::enabled();
        local.open = false;
        local.dock = DockMode::Bottom;
        local.prepare_detached_reopen();
        assert!(local.open, "F12 in the reopened window hides it");
        assert_eq!(local.dock, DockMode::Window);
    }

    #[test]
    fn detached_ui_sync_expands_collapsed_ancestors_and_queues_deferred_reveal() {
        let mut rt = crate::ruwel::fonts::runtime(
            Demo::default(),
            inspected_demo,
            (960.0, 560.0),
            Env::new(false, 1.0),
        );
        settle(&mut rt);
        let bridge = InspectorBridge::default();
        let _ = bridge.capture_if_changed(&rt, false);
        let snap = bridge.snapshot();
        let canonical = snap.find("btn_ok").unwrap().info.path.clone();

        let mut local = Inspector::enabled();
        local.open = true;
        local.dock = DockMode::Window;
        local.bridge = bridge;
        for anc in snap.ancestors(&canonical) {
            local.collapsed.insert(snap.nodes[anc].info.path.clone());
        }

        let mut local_dark = false;
        let ui = DetachedUiSync {
            dark: true,
            selected_path: Some("btn_ok".to_owned()),
            hovered_path: None,
            pick_mode: false,
            paused: false,
            show_overlay: true,
            tree_mode: TreeFilterMode::AllNodes,
            show_memo_in_sheet: true,
            shortcuts: InspectorShortcuts::default(),
        };
        apply_detached_ui_sync(&mut local, &mut local_dark, None, ui, None);

        assert!(local_dark);
        assert_eq!(local.selected_path.as_deref(), Some(canonical.as_str()));
        assert_eq!(
            local.pending_reveal.as_deref(),
            Some(canonical.as_str()),
            "detached sync must arm pending_reveal so newly mounted rows scroll on next frame"
        );
        for anc in snap.ancestors(&canonical) {
            assert!(
                !local.collapsed.contains(&snap.nodes[anc].info.path),
                "detached sync must expand collapsed ancestors"
            );
        }
    }

    #[test]
    fn snapshot_digest_tracks_plain_element_paint_and_inset_changes() {
        struct PlainPaintApp {
            ix: Ix,
            radius: f32,
            opacity: f32,
            alpha: f32,
            pad: f32,
        }
        impl Default for PlainPaintApp {
            fn default() -> Self {
                Self {
                    ix: Ix::default(),
                    radius: 4.0,
                    opacity: 1.0,
                    alpha: 1.0,
                    pad: 6.0,
                }
            }
        }
        impl HasIx for PlainPaintApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        fn plain_paint_view(s: &PlainPaintApp, _cx: &mut Cx<PlainPaintApp>) -> El {
            col().w_full().h_full().child(
                row()
                    .key("plain_box")
                    .size(120.0, 48.0)
                    .px(s.pad)
                    .py(s.pad)
                    .radius(s.radius)
                    .opacity(s.opacity)
                    .fill(Theme::light().content_color.alpha(s.alpha)),
            )
        }

        let mut rt = crate::ruwel::fonts::runtime(
            PlainPaintApp::default(),
            plain_paint_view,
            (320.0, 200.0),
            Env::new(false, 1.0),
        );
        settle(&mut rt);
        let bridge = InspectorBridge::default();
        assert!(bridge.capture_if_changed(&rt, false).is_some()); // frame_seq == 1
        assert!(bridge.capture_if_changed(&rt, false).is_none()); // steady state

        rt.update(|s, tx| {
            tx.instant();
            s.radius = 12.0;
        });
        rt.frame(1.0 / 60.0);
        assert!(
            bridge.capture_if_changed(&rt, false).is_some(),
            "corner radius change on a plain element must update snapshot digest"
        );
        assert!(bridge.capture_if_changed(&rt, false).is_none());

        rt.update(|s, tx| {
            tx.instant();
            s.opacity = 0.5;
        });
        rt.frame(1.0 / 60.0);
        assert!(
            bridge.capture_if_changed(&rt, false).is_some(),
            "opacity change on a plain element must update snapshot digest"
        );

        rt.update(|s, tx| {
            tx.instant();
            s.alpha = 0.5;
        });
        rt.frame(1.0 / 60.0);
        assert!(
            bridge.capture_if_changed(&rt, false).is_some(),
            "fill alpha change with identical RGB must update snapshot digest"
        );

        rt.update(|s, tx| {
            tx.instant();
            s.pad = 14.0;
        });
        rt.frame(1.0 / 60.0);
        assert!(
            bridge.capture_if_changed(&rt, false).is_some(),
            "padding/inset change with fixed outer size must update snapshot digest"
        );
    }

    #[test]
    fn same_memo_id_under_two_parents_keeps_distinct_scoped_memo_stats() {
        #[derive(Hash)]
        struct LeafProps {
            ver: u32,
        }
        #[derive(Hash)]
        struct BranchProps {
            outer_ver: u32,
            leaf_ver: u32,
        }
        fn render_leaf(p: &LeafProps) -> El {
            row().size(60.0, 20.0).child(text(format!("v{}", p.ver)))
        }
        fn render_left(p: &BranchProps) -> El {
            col()
                .gap(4.0)
                .child(text(format!("L{}", p.outer_ver)))
                .child(memo_pure("shared_leaf", LeafProps { ver: p.leaf_ver }, render_leaf))
        }
        fn render_right(p: &BranchProps) -> El {
            col()
                .gap(4.0)
                .child(text(format!("R{}", p.outer_ver)))
                .child(memo_pure("shared_leaf", LeafProps { ver: p.leaf_ver }, render_leaf))
        }

        struct NestedMemoApp {
            ix: Ix,
            insp: Inspector,
            left_outer: u32,
            left_leaf: u32,
            right_outer: u32,
            right_leaf: u32,
        }
        impl Default for NestedMemoApp {
            fn default() -> Self {
                let mut insp = Inspector::enabled();
                insp.open = true;
                Self {
                    ix: Ix::default(),
                    insp,
                    left_outer: 0,
                    left_leaf: 0,
                    right_outer: 0,
                    right_leaf: 0,
                }
            }
        }
        impl HasIx for NestedMemoApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        impl HasInspector for NestedMemoApp {
            fn inspector(&self) -> &Inspector {
                &self.insp
            }
            fn inspector_mut(&mut self) -> &mut Inspector {
                &mut self.insp
            }
        }
        fn nested_memo_view(s: &NestedMemoApp, cx: &mut Cx<NestedMemoApp>) -> El {
            let t = Theme::light();
            wrap(s, cx, &t, |s, _| {
                view_pass(|| {
                    row()
                        .gap(12.0)
                        .child(memo_pure(
                            "left_branch",
                            BranchProps {
                                outer_ver: s.left_outer,
                                leaf_ver: s.left_leaf,
                            },
                            render_left,
                        ))
                        .child(memo_pure(
                            "right_branch",
                            BranchProps {
                                outer_ver: s.right_outer,
                                leaf_ver: s.right_leaf,
                            },
                            render_right,
                        ))
                })
            })
        }

        let mut rt = crate::ruwel::fonts::runtime(
            NestedMemoApp::default(),
            nested_memo_view,
            (640.0, 360.0),
            Env::new(false, 1.0),
        );
        rt.frame(1.0 / 60.0);
        let snap1 = sync_runtime(&mut rt);

        let left1 = snap1
            .nodes
            .iter()
            .find(|n| n.info.key.as_deref() == Some("shared_leaf") && n.info.path.contains("left_branch"))
            .expect("left shared_leaf node")
            .memo
            .expect("left shared_leaf memo stats");
        let right1 = snap1
            .nodes
            .iter()
            .find(|n| n.info.key.as_deref() == Some("shared_leaf") && n.info.path.contains("right_branch"))
            .expect("right shared_leaf node")
            .memo
            .expect("right shared_leaf memo stats");
        assert_ne!(
            left1.caller.map(|l| l.line()),
            right1.caller.map(|l| l.line()),
            "distinct call sites under left_branch and right_branch must not overwrite each other"
        );

        // Rebuild left_branch + its shared_leaf, while rebuilding right_branch with a cached shared_leaf.
        rt.update(|s, tx| {
            tx.instant();
            s.left_outer += 1;
            s.left_leaf += 1;
            s.right_outer += 1;
        });
        rt.frame(1.0 / 60.0);
        let snap2 = sync_runtime(&mut rt);

        let left2 = snap2
            .nodes
            .iter()
            .find(|n| n.info.key.as_deref() == Some("shared_leaf") && n.info.path.contains("left_branch"))
            .unwrap()
            .memo
            .unwrap();
        let right2 = snap2
            .nodes
            .iter()
            .find(|n| n.info.key.as_deref() == Some("shared_leaf") && n.info.path.contains("right_branch"))
            .unwrap()
            .memo
            .unwrap();

        assert_eq!(
            left2.rebuilds - left1.rebuilds,
            1,
            "left_branch/shared_leaf rebuilt once"
        );
        assert_eq!(
            left2.skipped - left1.skipped,
            0,
            "left_branch/shared_leaf did not skip on leaf_ver change"
        );
        assert_eq!(
            right2.rebuilds - right1.rebuilds,
            0,
            "right_branch/shared_leaf did not rebuild when right_leaf was unchanged"
        );
        assert_eq!(
            right2.skipped - right1.skipped,
            1,
            "right_branch/shared_leaf recorded one cache hit independently of left_branch/shared_leaf"
        );
    }

    #[test]
    fn header_problem_widget_separates_errors_and_warnings_highest_severity_first() {
        let mut demo = Demo { overflow_bug: true, ..Demo::default() };
        demo.insp.open = true;
        let mut rt =
            crate::ruwel::fonts::runtime(demo, inspected_demo, (980.0, 600.0), Env::new(false, 2.0));
        settle(&mut rt);
        let snap = sync_runtime(&mut rt);
        settle(&mut rt);

        assert!(
            snap.summary.lint_error_count >= 1 && snap.summary.lint_warning_count >= 1,
            "expected at least 1 error and 1 warning, got errors={} warnings={}",
            snap.summary.lint_error_count,
            snap.summary.lint_warning_count
        );
        assert_eq!(
            snap.summary.lint_count,
            snap.summary.lint_error_count + snap.summary.lint_warning_count
        );

        let els = rt.elements();
        let err_el = els
            .iter()
            .find(|e| e.key.as_deref() == Some("__insp_lint_errors"))
            .expect("separate error count mounted in header");
        let warn_el = els
            .iter()
            .find(|e| e.key.as_deref() == Some("__insp_lint_warnings"))
            .expect("separate warning count mounted in header");
        assert!(err_el.rect[2] > 0.0 && warn_el.rect[2] > 0.0);
        assert!(
            err_el.rect[0] + err_el.rect[2] <= warn_el.rect[0],
            "highest severity (error) must precede warning in header: err={:?}, warn={:?}",
            err_el.rect,
            warn_el.rect
        );
    }

    #[test]
    fn filter_separator_spans_panel_width_and_breadcrumbs_collapse_without_clipping() {
        struct DeepCrumbApp {
            ix: Ix,
            insp: Inspector,
        }
        impl Default for DeepCrumbApp {
            fn default() -> Self {
                Self { ix: Ix::default(), insp: Inspector::enabled() }
            }
        }
        impl HasIx for DeepCrumbApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        impl HasInspector for DeepCrumbApp {
            fn inspector(&self) -> &Inspector {
                &self.insp
            }
            fn inspector_mut(&mut self) -> &mut Inspector {
                &mut self.insp
            }
        }
        fn deep_view(s: &DeepCrumbApp, cx: &mut Cx<DeepCrumbApp>) -> El {
            let t = Theme::dark();
            wrap(s, cx, &t, |s, _| {
                view_pass(|| {
                    col().key("workspace_shell").child(
                        col().key("editor_navigation_bar").child(
                            col().key("submenu_popup_container").child(button(
                                s,
                                &t,
                                "sc_edit_find_text_with_very_long_key",
                                "Find in Path...",
                                ButtonKind::Default,
                                true,
                                |_| {},
                            )),
                        ),
                    )
                })
            })
        }

        for dock_w in [400.0f32, 260.0f32] {
            let mut app = DeepCrumbApp::default();
            app.insp.open = true;
            app.insp.dock_size = dock_w;
            app.insp.selected_path = Some("sc_edit_find_text_with_very_long_key".to_owned());
            let mut rt = crate::ruwel::fonts::runtime(
                app,
                deep_view,
                (1180.0, 680.0),
                Env::new(false, 2.0),
            );
            settle(&mut rt);
            let snap = sync_runtime(&mut rt);
            settle(&mut rt);

            let sel = rt.state.insp.resolve_selected(&snap).expect("selected deep button");
            let els = rt.elements();
            let panel = els.iter().find(|e| e.key.as_deref() == Some(PANEL_KEY)).unwrap();
            let sep = els
                .iter()
                .find(|e| e.key.as_deref() == Some("__insp_filter_sep"))
                .expect("1px separator mounted under filter row");
            assert!(
                (sep.rect[3] - 1.0).abs() < 0.05 && (sep.rect[2] - panel.rect[2]).abs() < 1.0,
                "filter separator must be 1px tall across full panel width ({dock_w}): sep={:?}, panel={:?}",
                sep.rect,
                panel.rect
            );

            let bar = els.iter().find(|e| e.key.as_deref() == Some("__insp_breadcrumbs")).unwrap();
            let last_crumb_key = format!("__insp_crumb_{}", sel.index);
            let last_crumb = els
                .iter()
                .find(|e| e.key.as_deref() == Some(last_crumb_key.as_str()))
                .expect("selected node crumb mounted");
            assert!(
                last_crumb.rect[0] + last_crumb.rect[2] <= bar.rect[0] + bar.rect[2] + 0.5,
                "selected breadcrumb must fit inside breadcrumb bar without clipping ({dock_w}): crumb={:?}, bar={:?}",
                last_crumb.rect,
                bar.rect
            );
            assert!(
                els.iter().any(|e| {
                    e.path.contains("__insp_breadcrumbs") && e.text.as_deref() == Some("…")
                }),
                "middle segments collapse to '…' when path exceeds {dock_w} pt"
            );

            let crumb_lints: Vec<_> = layout_lint::lint(&els, rt.viewport)
                .into_iter()
                .chain(layout_lint::lint_runtime(&rt, rt.viewport))
                .filter(|v| v.path.contains("__insp_breadcrumbs"))
                .collect();
            assert!(
                crumb_lints.is_empty(),
                "breadcrumbs must produce zero overflow/clip lints at {dock_w} pt: {crumb_lints:?}"
            );

            assert!(
                !els.iter().any(|e| {
                    e.path.contains("__insp_grp_layout") && e.text.as_deref() == Some("pt")
                }),
                "Layout section header must not render stray trailing 'pt' text"
            );
        }
    }

    #[test]
    fn tree_preserves_named_containers_scrolls_parent_into_view_and_pins_sticky_ancestors() {
        struct TwoPaneApp {
            ix: Ix,
            insp: Inspector,
        }
        impl Default for TwoPaneApp {
            fn default() -> Self {
                Self { ix: Ix::default(), insp: Inspector::enabled() }
            }
        }
        impl HasIx for TwoPaneApp {
            fn ix(&self) -> &Ix {
                &self.ix
            }
            fn ix_mut(&mut self) -> &mut Ix {
                &mut self.ix
            }
        }
        impl HasInspector for TwoPaneApp {
            fn inspector(&self) -> &Inspector {
                &self.insp
            }
            fn inspector_mut(&mut self) -> &mut Inspector {
                &mut self.insp
            }
        }
        fn two_pane_view(s: &TwoPaneApp, cx: &mut Cx<TwoPaneApp>) -> El {
            let t = Theme::dark();
            wrap(s, cx, &t, |s, _| {
                view_pass(|| {
                    let mut nav = col().key("nav").w(140.0);
                    for i in 0..27 {
                        nav = nav.child(
                            row()
                                .key(format!("nav{i}"))
                                .role("tab")
                                .label(format!("Nav {i}"))
                                .h(24.0)
                                .child(text(format!("Nav {i}")).font(t.body()).rounded_lines().trim_lines()),
                        );
                    }
                    let mut content = col().key("content").gap(6.0);
                    content = content.child(button(
                        s,
                        &t,
                        "ok",
                        "OK",
                        ButtonKind::Default,
                        true,
                        |_| {},
                    ));
                    const EXTRA_KEYS: [&str; 24] = [
                        "extra_btn_0", "extra_btn_1", "extra_btn_2", "extra_btn_3",
                        "extra_btn_4", "extra_btn_5", "extra_btn_6", "extra_btn_7",
                        "extra_btn_8", "extra_btn_9", "extra_btn_10", "extra_btn_11",
                        "extra_btn_12", "extra_btn_13", "extra_btn_14", "extra_btn_15",
                        "extra_btn_16", "extra_btn_17", "extra_btn_18", "extra_btn_19",
                        "extra_btn_20", "extra_btn_21", "extra_btn_22", "extra_btn_23",
                    ];
                    for &ek in &EXTRA_KEYS {
                        content = content.child(button(
                            s,
                            &t,
                            ek,
                            "Action",
                            ButtonKind::Outlined,
                            true,
                            |_| {},
                        ));
                    }
                    row().w_full().h_full().child(nav).child(content)
                })
            })
        }

        let mut rt = crate::ruwel::fonts::runtime(
            TwoPaneApp::default(),
            two_pane_view,
            (1180.0, 680.0),
            Env::new(false, 2.0),
        );
        settle(&mut rt);

        let (ox, oy) = rt.find("ok").expect("ok mounted");
        ctrl_alt_click(&mut rt, ox, oy);
        settle(&mut rt);
        let snap = sync_runtime(&mut rt);
        settle(&mut rt);

        let content_node = snap.find("content").expect("content container in snapshot");
        let ok_node = snap.find("ok").expect("ok button in snapshot");
        let nav26_node = snap.find("nav26").expect("nav26 tab in snapshot");

        let els = rt.elements();
        let tree_vp = els.iter().find(|e| e.key.as_deref() == Some(TREE_SCROLL_KEY)).unwrap();
        let content_row = els
            .iter()
            .find(|e| e.key.as_deref() == Some(tree_row_key(&content_node.info.path).as_str()))
            .expect("named container box #content preserved in Components tree");
        let ok_row = els
            .iter()
            .find(|e| e.key.as_deref() == Some(tree_row_key(&ok_node.info.path).as_str()))
            .unwrap();
        let nav26_row = els
            .iter()
            .find(|e| e.key.as_deref() == Some(tree_row_key(&nav26_node.info.path).as_str()))
            .unwrap();

        assert!(
            content_row.visible[3] >= 20.0 && content_row.rect[1] < ok_row.rect[1],
            "box #content must be visible directly above DefaultButton #ok: content={:?}, ok={:?}",
            content_row.rect,
            ok_row.rect
        );
        assert_eq!(
            nav26_row.visible[3], 0.0,
            "unrelated sibling tab #nav26 must be scrolled above the viewport: nav26={:?}, vp={:?}",
            nav26_row.rect, tree_vp.rect
        );

        // Scrolling further down inside #content pins box #content as a sticky ancestor header row.
        rt.update(|_, tx| {
            tx.scroll_to_y(TREE_SCROLL_KEY, 900.0);
        });
        settle(&mut rt);
        let els_after = rt.elements();
        let tree_vp_after =
            els_after.iter().find(|e| e.key.as_deref() == Some(TREE_SCROLL_KEY)).unwrap();
        let content_after = els_after
            .iter()
            .find(|e| e.key.as_deref() == Some(tree_row_key(&content_node.info.path).as_str()))
            .unwrap();
        assert!(
            content_after.stuck > 0.0
                && (content_after.rect[1] - tree_vp_after.rect[1]).abs() < 1.5,
            "scrolled-past ancestor box #content must pin to top of tree viewport: stuck={}, row={:?}, vp={:?}",
            content_after.stuck,
            content_after.rect,
            tree_vp_after.rect
        );
    }

    /// The inspector's shortcuts (#553): the pick shortcut acts only while the inspector is open,
    /// and an app can remap or turn off each shortcut.
    mod shortcuts {
        use super::super::*;

        struct App { ix: Ix, insp: Inspector }
        impl HasIx for App {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        impl HasInspector for App {
            fn inspector(&self) -> &Inspector { &self.insp }
            fn inspector_mut(&mut self) -> &mut Inspector { &mut self.insp }
        }
        fn view(_: &App, _: &mut Cx<App>) -> El { col() }
        fn runtime(shortcuts: InspectorShortcuts) -> Runtime<App> {
            let insp = Inspector { shortcuts, ..Inspector::enabled() };
            let mut rt = Runtime::new(App { ix: Ix::default(), insp }, view, (100.0, 100.0), rune::Env::new(false, 2.0));
            rt.frame(0.0);
            rt
        }
        fn press(rt: &mut Runtime<App>, chord: &str) -> bool {
            let c = Chord::parse(chord).expect("a valid chord");
            let mods = Mods { ctrl: c.has(rune::ChordMod::Ctrl), alt: c.has(rune::ChordMod::Alt), shift: c.has(rune::ChordMod::Shift), ..Mods::default() };
            let key = match c.key() { rune::ChordKey::Char(ch) => Key::Text(ch.to_string()), rune::ChordKey::Function(n) => Key::Function(n), _ => unreachable!() };
            let ev = KeyEvent { key, mods };
            let mut took = false;
            rt.update(|s, tx| took = handle_window_key(s, &ev, tx));
            took
        }

        #[test]
        fn the_pick_shortcut_acts_only_while_the_inspector_is_open() {
            let mut rt = runtime(InspectorShortcuts::default());
            assert!(!press(&mut rt, "ctrl+shift+c"), "a closed inspector leaves the key to the app");
            assert!(!rt.state.insp.pick_mode);
            assert!(press(&mut rt, "f12"));
            assert!(rt.state.insp.open);
            assert!(press(&mut rt, "ctrl+shift+c"));
            assert!(rt.state.insp.pick_mode, "an open inspector starts picking");
            assert!(press(&mut rt, "ctrl+shift+c"));
            assert!(!rt.state.insp.pick_mode);
        }

        #[test]
        fn a_remapped_or_disabled_shortcut_acts_as_configured() {
            let shortcuts = InspectorShortcuts { toggle: vec![Chord::parse("ctrl+alt+d").unwrap()], pick: vec![], click_pick: None };
            let mut rt = runtime(shortcuts);
            assert!(!press(&mut rt, "f12"), "the default toggle is gone");
            assert!(!rt.state.insp.open);
            assert!(press(&mut rt, "ctrl+alt+d"), "the remapped toggle opens it");
            assert!(rt.state.insp.open);
            assert!(!press(&mut rt, "ctrl+shift+c"), "picking by key is off");
            assert!(!rt.state.insp.pick_mode);
            let held = Mods { ctrl: true, alt: true, ..Mods::default() };
            assert!(!rt.state.insp.shortcuts.click_picks(held), "click to pick is off");
            assert!(InspectorShortcuts::default().click_picks(held), "and on by default");
        }

        /// The detached inspector window takes the app's shortcuts too (#553): a remapped toggle and
        /// a turned-off pick reach its own inspector through the sync from the main window.
        #[test]
        fn the_detached_window_takes_the_apps_shortcuts() {
            let mut main = Inspector::enabled();
            main.shortcuts = InspectorShortcuts { toggle: vec![Chord::parse("ctrl+alt+d").unwrap()], pick: vec![], click_pick: None };
            let (mut win, mut dark) = (Inspector::enabled(), false);
            apply_detached_ui_sync(&mut win, &mut dark, None, DetachedUiSync::from_main(&main, false), None);
            let mut rt = Runtime::new(App { ix: Ix::default(), insp: win }, view, (100.0, 100.0), rune::Env::new(false, 2.0));
            rt.frame(0.0);
            assert!(!press(&mut rt, "f12"), "the default toggle is gone in the detached window");
            assert!(press(&mut rt, "ctrl+alt+d"), "the remapped toggle works there");
            assert!(!press(&mut rt, "ctrl+shift+c"), "picking by key is off there too");
        }
    }
}

