//! The accessibility check of `ruwel-test` (#410): what a window gives to people who use a screen reader or a keyboard,
//! or who need a good contrast. `docs/testing-apps.md` has the rules.
use super::layout_lint::{A11yNode, Violation, a11y_nodes, contrasts, violation_for};
use rune::{A11yAuditOptions, A11yAuditRule, A11yIssue, Color, ElementInfo, Key, KeyEvent, Mods, Runtime};
use rune_host::runtime::RuntimeCore;

/// Colours of Jewel's own components that have less contrast than the rule asks for. Ruwel draws what Jewel draws, so an
/// app can't do anything about them. The values are fixed: a change in a theme needs a new look at its contrast.
pub struct KnownContrast {
    /// Which text has these colours.
    pub what: &'static str,
    pub text: &'static str,
    pub background: &'static str,
    pub ratio: f32,
}

const fn known(what: &'static str, text: &'static str, background: &'static str, ratio: f32) -> KnownContrast {
    KnownContrast { what, text, background, ratio }
}

/// The showcase's tests check that each of these is still there, and that there are no others.
pub const KNOWN_CONTRASTS: &[KnownContrast] = &[
    known("info text on a popup or a notification, dark", "#6f737a", "#393b40", 2.35),
    known("info text on a panel, dark", "#6f737a", "#2b2d30", 2.90),
    known("error text on a panel, dark", "#db5c5c", "#2b2d30", 3.75),
    known("link in a notification, dark", "#6b9bfa", "#393b40", 4.11),
    known("Skip and the step of a Got It tooltip, light", "#99bbff", "#375fad", 3.21),
    known("Skip and the step of a Got It tooltip, dark", "#818594", "#27282e", 4.00),
    known("shortcut in a menu, light", "#a8adbd", "#ffffff", 2.24),
    known("info text on an empty image, light", "#818594", "#ebecf0", 3.11),
    known("info text on a panel, light", "#818594", "#f7f8fa", 3.46),
    known("info text on a popup or a dialog, light", "#818594", "#ffffff", 3.67),
    known("badge for old features", "#6c707e", "#e6e7eb", 4.01),
    known("error text on a panel, light", "#db3b4b", "#f7f8fa", 4.17),
    known("default button and blue badge", "#ffffff", "#3574f0", 4.28),
    known("green badge", "#ffffff", "#208a3c", 4.41),
];

/// The problems in the frame that is on screen. To check the keyboard it presses Tab until the focus comes round, so the
/// focus can be elsewhere afterwards.
pub fn audit<S: 'static>(rt: &mut Runtime<S>) -> Vec<Violation> {
    // A popup that takes the focus keeps the keyboard until it closes, so what is behind it waits.
    const POPUP: &str = "#!rune.native_popup";
    let mut found = audit_core(rt.core());
    // At the window's end the focus goes away, as to the rest of a web page, instead of back to the first control. So a
    // window with one control isn't the same as one whose control keeps Tab.
    let has_dialog = has_dialog(rt.core());
    rt.core_mut().set_preserve_host_focus(true);
    found.extend(tab_order(rt, has_dialog, |rt| rt.elements(), |rt, key| { rt.key(key); rt.frame(1.0 / 60.0); }, |path| path.rfind(POPUP).map(|at| &path[..at])));
    rt.core_mut().set_preserve_host_focus(false);
    found
}

/// The rules of [`audit`] that don't need the keyboard, for one tree: a window, or a popup that Rune's own host shows.
pub fn audit_core(rt: &RuntimeCore) -> Vec<Violation> {
    let els = rt.elements();
    let nodes = a11y_nodes(rt, &els);
    let mut found = names(rt, &nodes);
    found.extend(nodes.iter().filter(|node| node.pressable && node.role == "group")
        .map(|node| problem("pressable-group", Some(node), "group", "it can be pressed, but a screen reader calls it a group: give it a role, such as \"button\"".into())));
    found.extend(low_contrasts(rt, &els).into_iter().filter(|(_, known)| known.is_none()).map(|(problem, _)| problem));
    found
}

/// Rune's rules about names. The others are off: `docs/testing-apps.md` says why.
fn names(rt: &RuntimeCore, nodes: &[A11yNode<'_>]) -> Vec<Violation> {
    let rules = A11yAuditOptions::new().disable(A11yAuditRule::FocusRoleMismatch).disable(A11yAuditRule::SmallTarget)
        .disable(A11yAuditRule::DuplicateSiblingName);
    // Rune names no place for an element without a key. It reports them in the order of the tree, so each problem is of the
    // next node of that role without a key that has it: no name, or the name that the detail starts with.
    // A text field's key is not the input's own, so Rune has none for it (`field_keys`).
    let of_a_field = |node: &A11yNode<'_>| super::field_keys::is_input(&node.role) && node.element.is_some_and(|e| e.role != "textbox");
    let mut unkeyed = nodes.iter().filter(|node| node.key.is_none() || of_a_field(node)).collect::<Vec<_>>();
    let has = |node: &A11yNode<'_>, issue: &A11yIssue| {
        let name = node.name.as_deref().unwrap_or_default();
        if issue.rule == A11yAuditRule::LabelInNameMismatch { issue.detail.starts_with(&format!("label {name:?} ")) } else { name.trim().is_empty() }
    };
    rt.a11y_audit_with(&rules).into_iter().map(|issue| {
        let node = match &issue.key {
            Some(key) => nodes.iter().find(|node| node.key.as_ref() == Some(key)),
            None => unkeyed.iter().position(|node| node.role == issue.role && has(node, &issue)).map(|at| unkeyed.remove(at)),
        };
        problem(&issue.rule.to_string(), node, &issue.role, issue.detail)
    }).collect()
}

fn problem(rule: &str, node: Option<&A11yNode<'_>>, role: &str, detail: String) -> Violation {
    if let Some(element) = node.and_then(|node| node.element) { return violation_for(rule, element, 0.0, detail) }
    let key = node.and_then(|node| node.key.clone());
    Violation { rule: rule.to_owned(), key: key.clone().unwrap_or_else(|| role.to_owned()), element_key: key, path: String::new(), text: None, overflow_pt: 0.0, detail }
}

/// WCAG 2.2, 1.4.3 (AA): 4.5:1, and 3:1 for large text, which is 24 pixels, or 18.66 pixels in bold. With each text that
/// has less, the entry of [`KNOWN_CONTRASTS`] for its colours. `els` are the elements of the frame.
pub fn low_contrasts(rt: &RuntimeCore, els: &[ElementInfo]) -> Vec<(Violation, Option<&'static KnownContrast>)> {
    let hex = |c: Color| { let hex = c.hex(); hex.strip_suffix("ff").map_or(hex.clone(), str::to_owned) };
    contrasts(rt, els).into_iter().filter_map(|it| {
        let large = it.element.text_style.as_ref().is_some_and(|style| style.size >= 24.0 || style.size >= 18.66 && style.weight >= 700.0);
        let least = if large { 3.0 } else { 4.5 };
        if it.ratio >= least { return None }
        let (text, background) = (hex(it.text), hex(it.background));
        let detail = format!("the contrast is {:.2}:1, less than {least}:1, for text {text} on {background}", it.ratio);
        Some((violation_for("low-text-contrast", it.element, 0.0, detail), KNOWN_CONTRASTS.iter().find(|k| k.text == text && k.background == background)))
    }).collect()
}

/// WCAG 2.2, 2.1.1 and 2.1.2 (A): Tab gets to each control, and leaves it. Shift+Tab counts too: a text area types a tab, and
/// Shift+Tab leaves it. `has_dialog` is that of the window's tree, `elements` are those on screen, `press` presses a key, and
/// `popup` gives what the path of an element in a popup begins with.
pub fn tab_order<W>(window: &mut W, has_dialog: bool, elements: fn(&W) -> Vec<ElementInfo>, press: fn(&mut W, KeyEvent), popup: fn(&str) -> Option<&str>) -> Vec<Violation> {
    let els = &elements(window);
    let takes_focus = |e: &&ElementInfo| e.focusable && !e.disabled && !e.inert && !e.exiting && !e.virtual_extent && e.rect[2] > 0.0 && e.rect[3] > 0.0;
    let popup = els.iter().filter(takes_focus).filter_map(|e| popup(&e.path)).next_back();
    let controls: Vec<&ElementInfo> = els.iter().filter(takes_focus).filter(|e| popup.is_none_or(|popup| e.path.starts_with(popup)))
        // The arrows move in a menu.
        .filter(|e| !e.role.starts_with("menuitem")).collect();
    if controls.is_empty() { return Vec::new() }

    let forward = round(window, elements, press, Mods::NONE);
    let back = round(window, elements, press, Mods { shift: true, ..Mods::NONE });
    // In a popup or a dialog, Tab always goes round.
    let goes_round = popup.is_some() || has_dialog;
    let mut found = Vec::new();
    // Where Tab ends up, when it doesn't get back to where it began, or stays on the first control.
    if let Some(start) = forward.1.filter(|&start| start > 0 || forward.0.len() == 1 && !forward.2 && !back.2 && !goes_round)
        && back.0.iter().all(|e| forward.0[start..].iter().any(|f| id(f) == id(e))) {
        found.push(violation_for("focus-trap", &forward.0[start], 0.0, "neither Tab nor Shift+Tab gets out of here".into()));
    }
    let reached = |e: &ElementInfo| forward.0.iter().chain(&back.0).any(|r| id(r) == id(e));
    // The arrows go from one row, tab or choice to the next, so Tab needs to get to only one of them.
    let list = |e: &ElementInfo| matches!(e.role, "listitem" | "option" | "treeitem" | "tab" | "radio" | "segment")
        .then(|| e.path.rsplit_once('/').map(|(list, _)| list.to_owned())).flatten();
    let reached_lists: Vec<String> = controls.iter().filter(|e| reached(e)).filter_map(|e| list(e)).collect();
    let waits = |e: &ElementInfo| list(e).is_some_and(|list| reached_lists.contains(&list));
    found.extend(controls.into_iter().filter(|e| !reached(e) && !waits(e)).map(|e| violation_for("unreachable-control", e, 0.0, "Tab doesn't get here".into())));
    found
}

/// Whether a screen reader gets a dialog in this tree: Tab goes round in it.
pub fn has_dialog(rt: &RuntimeCore) -> bool {
    a11y_nodes(rt, &rt.elements()).iter().any(|node| matches!(node.role.as_str(), "dialog" | "alertdialog"))
}

fn id(e: &ElementInfo) -> &str { e.key.as_deref().unwrap_or(&e.path) }

/// What gets the focus, in turn, until something gets it again: that is at the second value. The third says whether the focus
/// got to the end of the window.
fn round<W>(window: &mut W, elements: fn(&W) -> Vec<ElementInfo>, press: fn(&mut W, KeyEvent), mods: Mods) -> (Vec<ElementInfo>, Option<usize>, bool) {
    let mut order: Vec<ElementInfo> = Vec::new();
    // The focus may leave the controls once, at the end of the window.
    let mut outside = false;
    loop {
        press(window, KeyEvent { key: Key::Tab, mods });
        match elements(window).into_iter().find(|e| e.focused && !e.exiting) {
            Some(now) => match order.iter().position(|e| id(e) == id(&now)) {
                Some(again) => return (order, Some(again), outside),
                None => order.push(now),
            },
            None if outside => return (order, None, true),
            None => outside = true,
        }
    }
}
