//! Allowed differences: the divergences from Jewel that we know about, each with a reason and an
//! owning issue. The data lives in `parity/allowed/`: one file per fixture, `<fixture>.json`, with
//! the entries of that fixture, and `shared.json`, with the shims and the entries that no single
//! fixture owns (the token entries). docs/PARITY_HARNESS.md explains the format.
//!
//! An entry must be in the file of the fixture whose checks it covers. A behaviour entry names its
//! fixture, so `parse_in` checks that when it reads the file. A tree or pixel entry names a key, and
//! only the run knows which fixture has the key: the ledger records the fixture of every check that
//! an entry covers, and an entry in the wrong file fails as misplaced.
//!
//! The comparator turns every check into an `Observed` value and asks a `Ledger` whether it passes.
//! An entry applies only to the exact check it names, and only when that check fails without it.
//! Every entry must apply in every run: an entry that matched nothing, or that the check no longer
//! needs, fails the run, so fixed divergences are removed from the file and not kept by accident.
//! A `max` entry also fails when it is loose: its largest measured value is under 80% of the limit
//! (`layout_lint::LOOSE_SHARE`), so a limit comes down after a fix.
//!
//! Shims are allowances that live in Ruwel's source code (a constant that bends Ruwel towards
//! Jewel). The comparator cannot apply them, so it checks that each recorded shim still exists in
//! the source with the recorded value, and that every `*_SHIM` constant in the source is recorded.
use ruwel::layout_lint::{is_loose, loose_status};
use serde_json::{Map, Value, json};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check { Tree, Behaviour, Pixels, Tokens }

impl Check {
    fn parse(s: &str) -> Option<Check> {
        Some(match s { "tree" => Check::Tree, "behaviour" => Check::Behaviour, "pixels" => Check::Pixels, "tokens" => Check::Tokens, _ => return None })
    }
    pub fn name(self) -> &'static str {
        match self { Check::Tree => "tree", Check::Behaviour => "behaviour", Check::Pixels => "pixels", Check::Tokens => "tokens" }
    }
}

/// What a check looks at. Each check kind uses a fixed set of keys; build targets with the
/// constructors so that parsed entries and observed checks compare equal.
#[derive(Clone, Debug, PartialEq)]
pub struct Target { pub check: Check, pub fixture: Option<String>, pub component: Option<String>, pub scene: Option<String>, pub scenario: Option<String>, pub step: Option<u64>, pub field: String }

impl Target {
    fn new(check: Check, field: &str) -> Target { Target { check, fixture: None, component: None, scene: None, scenario: None, step: None, field: field.into() } }
    /// A field of a keyed node in the semantics tree: role, name, disabled or bounds.
    pub fn tree(component: &str, field: &str) -> Target { Target { component: Some(component.into()), ..Target::new(Check::Tree, field) } }
    /// An observed field after one step (1-based) of a scenario of one fixture. Several fixtures
    /// have scenarios with the same name (click_and_keyboard, inactive_window), so the fixture is
    /// part of the target: an entry for one fixture never covers another.
    pub fn behaviour(fixture: &str, scenario: &str, step: u64, field: &str) -> Target {
        Target { fixture: Some(fixture.into()), scenario: Some(scenario.into()), step: Some(step), ..Target::new(Check::Behaviour, field) }
    }
    /// A pixel metric (chrome_ratio, text_mean_delta, text_ink_delta, image_mean_delta or
    /// glyph_mean_delta) of one control in one scene, or its `presence` in that scene's frame.
    pub fn pixels(component: &str, scene: &str, field: &str) -> Target {
        Target { component: Some(component.into()), scene: Some(scene.into()), ..Target::new(Check::Pixels, field) }
    }
    /// A styling token of a component.
    pub fn tokens(component: &str, field: &str) -> Target { Target { component: Some(component.into()), ..Target::new(Check::Tokens, field) } }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(x) = &self.fixture { m.insert("fixture".into(), json!(x)); }
        if let Some(c) = &self.component { m.insert("component".into(), json!(c)); }
        if let Some(s) = &self.scene { m.insert("scene".into(), json!(s)); }
        if let Some(s) = &self.scenario { m.insert("scenario".into(), json!(s)); }
        if let Some(s) = self.step { m.insert("step".into(), json!(s)); }
        m.insert("field".into(), json!(self.field));
        Value::Object(m)
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.check.name())?;
        if let Some(x) = &self.fixture { write!(f, " {x}")?; }
        if let Some(s) = &self.scenario { write!(f, " {s}")?; }
        if let Some(s) = self.step { write!(f, " step {s}")?; }
        if let Some(s) = &self.scene { write!(f, " {s}")?; }
        if let Some(c) = &self.component { write!(f, " {c}")?; }
        write!(f, ".{}", self.field)
    }
}

/// What an entry allows.
#[derive(Clone, Debug, PartialEq)]
pub enum Allow {
    /// A pixel metric may go up to this value instead of the generic budget.
    Max(f64),
    /// Bounds may differ by up to this many points instead of the generic tolerance.
    TolerancePt(f64),
    /// Rune must show exactly this value. If Rune changes, the entry stops applying and the check fails.
    Rune(Value),
}

impl Allow {
    fn to_json(&self) -> Value {
        match self { Allow::Max(m) => json!({"max": m}), Allow::TolerancePt(t) => json!({"tolerance_pt": t}), Allow::Rune(v) => json!({"rune": v}) }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String, pub target: Target, pub allow: Allow, pub reason: String, pub owner: String,
    /// The fixture whose file holds the entry, or None for `shared.json`.
    pub file: Option<String>,
}

impl Entry {
    /// The file that holds the entry, from the repository root.
    pub fn path(&self) -> String { file_path(self.file.as_deref()) }
}

/// The directory of the allowed differences, from the repository root.
pub const DIR: &str = "parity/allowed";
/// The name of the file for shims and for entries that no single fixture owns.
pub const SHARED: &str = "shared";

/// The file of `fixture`, or `shared.json` for None, from the repository root.
pub fn file_path(fixture: Option<&str>) -> String { format!("{DIR}/{}.json", fixture.unwrap_or(SHARED)) }

#[derive(Clone, Debug)]
pub struct Shim { pub id: String, pub constant: String, pub file: String, pub value: f64, pub reason: String, pub owner: String }

#[derive(Clone, Debug, Default)]
pub struct Allowances { pub entries: Vec<Entry>, pub shims: Vec<Shim> }

/// Reads every file of `dir` (`parity/allowed/`): `shared.json`, which must exist, and one
/// `<fixture>.json` for each fixture with entries. Each file is checked as `parse_in` does, and the
/// merged entries must have unique ids and targets.
pub fn load_dir(dir: &std::path::Path) -> Result<Allowances, String> {
    let read = |path: &std::path::Path, fixture: Option<&str>| -> Result<Allowances, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: cannot read: {e}", path.display()))?;
        parse_in(&text, fixture).map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut out = read(&dir.join(format!("{SHARED}.json")), None)?;
    let mut files = vec![];
    for e in std::fs::read_dir(dir).map_err(|e| format!("{}: cannot read: {e}", dir.display()))? {
        let path = e.map_err(|e| format!("{}: cannot read: {e}", dir.display()))?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        if name.starts_with('.') { continue; }
        match name.strip_suffix(".json") {
            Some(SHARED) => {}
            Some(fx) if !fx.is_empty() && fx.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') => files.push((path, fx.to_string())),
            _ => return Err(format!("{}: not a fixture's file: name it <fixture>.json, with only a-z, 0-9 and '_'", path.display())),
        }
    }
    files.sort();
    for (path, fx) in files {
        for e in read(&path, Some(&fx))?.entries {
            if let Some(other) = out.entries.iter().find(|x| x.id == e.id) {
                return Err(format!("{}: id {:?} is used in {} too", path.display(), e.id, other.path()));
            }
            if let Some(other) = out.entries.iter().find(|x| x.target == e.target) {
                return Err(format!("{}: entry {:?} has the same target as entry {:?} in {} ({}); merge them",
                    path.display(), e.id, other.id, other.path(), e.target));
            }
            out.entries.push(e);
        }
    }
    Ok(out)
}

fn only_keys(o: &Map<String, Value>, allowed: &[&str], ctx: &str) -> Result<(), String> {
    match o.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(k) => Err(format!("{ctx}: unknown key {k:?} (expected one of: {})", allowed.join(", "))),
        None => Ok(()),
    }
}

fn string(o: &Map<String, Value>, key: &str, ctx: &str) -> Result<String, String> {
    match o.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(Value::String(_)) => Err(format!("{ctx}: {key:?} is empty")),
        Some(_) => Err(format!("{ctx}: {key:?} must be a string")),
        None => Err(format!("{ctx}: {key:?} is missing")),
    }
}

fn id(o: &Map<String, Value>, ctx: &str) -> Result<String, String> {
    let id = string(o, "id", ctx)?;
    if !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(format!("{ctx}: \"id\" {id:?} must use only a-z, 0-9 and '-'"));
    }
    Ok(id)
}

fn reason(o: &Map<String, Value>, ctx: &str) -> Result<String, String> {
    let r = string(o, "reason", ctx)?;
    if r.contains('\n') { return Err(format!("{ctx}: \"reason\" must be one line")); }
    Ok(r)
}

/// `#12` (an issue in this repository) or `owner/repo#12`.
fn owner(o: &Map<String, Value>, ctx: &str) -> Result<String, String> {
    let s = string(o, "owner", ctx)?;
    let ok = match s.split_once('#') {
        Some((repo, n)) => !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
            && (repo.is_empty() || repo.split('/').count() == 2 && repo.split('/').all(|p| !p.is_empty())),
        None => false,
    };
    if !ok { return Err(format!("{ctx}: \"owner\" {s:?} must be an issue reference such as \"#2\" or \"anomalyco/rune#107\"")); }
    Ok(s)
}

fn number(v: &Value, what: &str, ctx: &str) -> Result<f64, String> {
    match v.as_f64() { Some(x) if x >= 0.0 => Ok(x), _ => Err(format!("{ctx}: {what} must be a number >= 0")) }
}

/// The prefix of Jewel's own test tags, such as `Jewel.ComboBox.Popup`: Jewel puts them on every
/// component of a kind, so a key with it isn't unique across fixtures.
const JEWEL_INTERNAL: &str = "Jewel.";

/// Jewel's own test tags without that prefix, as exact keys: `SpeedSearchArea.Input`, the tag of
/// every speed search's input (jewel-ui 0.42.0, `ui/component/SpeedSearchArea.kt` 442).
const JEWEL_INTERNAL_KEYS: [&str; 1] = ["SpeedSearchArea.Input"];

/// Whether `key` is one of Jewel's own test tags, which Jewel puts on every component of a kind, so
/// it isn't unique across fixtures: a key with the `Jewel.` prefix, or one of the exact keys above.
pub fn is_jewel_internal(key: &str) -> bool { key.starts_with(JEWEL_INTERNAL) || JEWEL_INTERNAL_KEYS.contains(&key) }

/// The control a tree or pixel entry names, which must be a fixture's own key: an entry names a
/// control by its key alone, and a Jewel-internal key would cover every fixture that has it.
fn component(o: &serde_json::Map<String, Value>, ctx: &str) -> Result<String, String> {
    let key = string(o, "component", ctx)?;
    if is_jewel_internal(&key) {
        return Err(format!("{ctx}: \"component\" {key:?}: a Jewel-internal key is not unique across fixtures; name the fixture's own key"));
    }
    Ok(key)
}

fn parse_target(check: Check, t: &Value, ctx: &str) -> Result<Target, String> {
    let ctx = &format!("{ctx}, target");
    let o = t.as_object().ok_or(format!("{ctx}: must be an object"))?;
    let field = string(o, "field", ctx)?;
    let one_of = |names: &[&str]| -> Result<(), String> {
        if names.contains(&field.as_str()) { Ok(()) } else { Err(format!("{ctx}: \"field\" {field:?} is not a {} field (expected one of: {})", check.name(), names.join(", "))) }
    };
    Ok(match check {
        Check::Tree => {
            only_keys(o, &["component", "field"], ctx)?;
            // `popup_window` and `popup_rect`: a native popup open on one side only, and its window's
            // rectangle against the oracle's (`popup_frames::rect_checks`, #389).
            one_of(&["role", "name", "disabled", "bounds", "presence", "popup_window", "popup_rect"])?;
            Target::tree(&component(o, ctx)?, &field)
        }
        Check::Behaviour => {
            only_keys(o, &["fixture", "scenario", "step", "field"], ctx)?;
            let step = match o.get("step") {
                Some(v) => v.as_u64().filter(|s| *s >= 1).ok_or(format!("{ctx}: \"step\" must be a whole number from 1 (the first step)"))?,
                None => return Err(format!("{ctx}: \"step\" is missing")),
            };
            Target::behaviour(&string(o, "fixture", ctx)?, &string(o, "scenario", ctx)?, step, &field)
        }
        Check::Pixels => {
            only_keys(o, &["component", "scene", "field"], ctx)?;
            one_of(&["chrome_ratio", "text_mean_delta", "text_ink_delta", "image_mean_delta", "glyph_mean_delta", "presence"])?;
            Target::pixels(&component(o, ctx)?, &string(o, "scene", ctx)?, &field)
        }
        Check::Tokens => {
            only_keys(o, &["component", "field"], ctx)?;
            Target::tokens(&string(o, "component", ctx)?, &field)
        }
    })
}

fn parse_allow(target: &Target, a: &Value, ctx: &str) -> Result<Allow, String> {
    let ctx = &format!("{ctx}, allow");
    let o = a.as_object().ok_or(format!("{ctx}: must be an object"))?;
    let expected: &[&str] = match (target.check, target.field.as_str()) {
        // A control shown on one side only in a frame (#472): "rune": "hidden" or "shown".
        (Check::Pixels, "presence") => &["rune"],
        (Check::Pixels, _) => &["max"],
        (Check::Tree, "bounds" | "popup_rect") => &["tolerance_pt", "rune"],
        _ => &["rune"],
    };
    only_keys(o, expected, ctx)?;
    if o.len() != 1 { return Err(format!("{ctx}: must have exactly one of: {}", expected.join(", "))); }
    let (k, v) = o.iter().next().unwrap();
    Ok(match k.as_str() {
        "max" => Allow::Max(number(v, "\"max\"", ctx)?),
        "tolerance_pt" => Allow::TolerancePt(number(v, "\"tolerance_pt\"", ctx)?),
        _ => {
            if target.field == "bounds" && !v.as_array().is_some_and(|a| a.len() == 4 && a.iter().all(Value::is_number)) {
                return Err(format!("{ctx}: \"rune\" bounds must be [x, y, width, height]"));
            }
            if target.check == Check::Tree && target.field == "presence" && v != "present" && v != "absent" {
                return Err(format!("{ctx}: \"rune\" presence must be \"present\" or \"absent\""));
            }
            Allow::Rune(v.clone())
        }
    })
}

/// Parses and validates one file as `shared.json`, except that it may hold behaviour entries.
/// Errors name the entry and say what is wrong. Tests use it for small files of their own.
#[cfg(test)]
pub fn parse(text: &str) -> Result<Allowances, String> { parse_file(text, None, false) }

/// Parses and validates the file of `fixture`, or `shared.json` for None. A fixture's file holds no
/// shims and no token entries, and its behaviour entries name that fixture. `shared.json` holds no
/// behaviour entry, because a behaviour entry always names one fixture.
pub fn parse_in(text: &str, fixture: Option<&str>) -> Result<Allowances, String> { parse_file(text, fixture, true) }

fn parse_file(text: &str, fixture: Option<&str>, placed: bool) -> Result<Allowances, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let top = v.as_object().ok_or("the top level must be an object with \"version\", \"entries\" and \"shims\"")?;
    only_keys(top, &["$comment", "version", "entries", "shims"], "the top level")?;
    if top.get("version") != Some(&json!(1)) { return Err("\"version\" must be 1".into()); }
    let list = |key: &str| -> Result<Vec<Value>, String> {
        match top.get(key) { None => Ok(vec![]), Some(Value::Array(a)) => Ok(a.clone()), Some(_) => Err(format!("{key:?} must be an array")) }
    };
    let mut out = Allowances::default();
    for (i, e) in list("entries")?.iter().enumerate() {
        let ctx = format!("entry {}", i + 1);
        let o = e.as_object().ok_or(format!("{ctx}: must be an object"))?;
        let id = id(o, &ctx)?;
        let ctx = format!("entry {} ({id})", i + 1);
        only_keys(o, &["id", "check", "target", "allow", "reason", "owner"], &ctx)?;
        let check_name = string(o, "check", &ctx)?;
        let check = Check::parse(&check_name).ok_or(format!("{ctx}: \"check\" {check_name:?} must be one of: tree, behaviour, pixels, tokens"))?;
        let target = parse_target(check, o.get("target").ok_or(format!("{ctx}: \"target\" is missing"))?, &ctx)?;
        let allow = parse_allow(&target, o.get("allow").ok_or(format!("{ctx}: \"allow\" is missing"))?, &ctx)?;
        if let Some(other) = out.entries.iter().find(|x| x.target == target) {
            return Err(format!("{ctx}: same target as entry {:?} ({target}); merge them", other.id));
        }
        if placed {
            match (check, fixture, &target.fixture) {
                (Check::Tokens, Some(_), _) => return Err(format!("{ctx}: a tokens entry belongs in {}: no single fixture owns it", file_path(None))),
                (Check::Behaviour, _, Some(named)) if fixture != Some(named.as_str()) =>
                    return Err(format!("{ctx}: it names fixture {named:?}, so it belongs in {}", file_path(Some(named)))),
                _ => {}
            }
        }
        out.entries.push(Entry { id, target, allow, reason: reason(o, &ctx)?, owner: owner(o, &ctx)?, file: fixture.map(Into::into) });
    }
    if fixture.is_some() && !list("shims")?.is_empty() {
        return Err(format!("\"shims\" belong in {}", file_path(None)));
    }
    for (i, s) in list("shims")?.iter().enumerate() {
        let ctx = format!("shim {}", i + 1);
        let o = s.as_object().ok_or(format!("{ctx}: must be an object"))?;
        let id = id(o, &ctx)?;
        let ctx = format!("shim {} ({id})", i + 1);
        only_keys(o, &["id", "constant", "file", "value", "reason", "owner"], &ctx)?;
        let value = o.get("value").and_then(Value::as_f64).ok_or(format!("{ctx}: \"value\" must be a number"))?;
        out.shims.push(Shim { id, constant: string(o, "constant", &ctx)?, file: string(o, "file", &ctx)?, value,
            reason: reason(o, &ctx)?, owner: owner(o, &ctx)? });
    }
    let mut ids: Vec<&str> = out.entries.iter().map(|e| e.id.as_str()).chain(out.shims.iter().map(|s| s.id.as_str())).collect();
    ids.sort();
    if let Some(w) = ids.windows(2).find(|w| w[0] == w[1]) { return Err(format!("id {:?} is used twice", w[0])); }
    Ok(out)
}

/// One measured check, before allowances.
#[derive(Clone, Debug)]
pub enum Measure {
    /// Jewel and Rune must be equal.
    Exact { jewel: Value, rune: Value },
    /// Every bound within `tolerance` points.
    Bounds { jewel: [f64; 4], rune: [f64; 4], tolerance: f64 },
    /// `value` must not exceed `budget`.
    Metric { value: f64, budget: f64 },
}

impl Measure {
    fn passes(&self, allow: Option<&Allow>) -> bool {
        let within = |a: &[f64; 4], b: &[f64; 4], t: f64| (0..4).all(|i| (a[i] - b[i]).abs() <= t);
        match (self, allow) {
            (Measure::Exact { jewel, rune }, None) => jewel == rune,
            (Measure::Exact { rune, .. }, Some(Allow::Rune(v))) => rune == v,
            (Measure::Bounds { jewel, rune, tolerance }, None) => within(jewel, rune, *tolerance),
            (Measure::Bounds { jewel, rune, .. }, Some(Allow::TolerancePt(t))) => within(jewel, rune, *t),
            (Measure::Bounds { rune, .. }, Some(Allow::Rune(v))) => {
                let want: Vec<f64> = v.as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
                want.len() == 4 && (0..4).all(|i| (want[i] - rune[i]).abs() <= 0.01)
            }
            (Measure::Metric { value, budget }, None) => value <= budget,
            (Measure::Metric { value, .. }, Some(Allow::Max(m))) => value <= m,
            // The entry's allowance does not fit this measure, so it cannot help.
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Use { Applied, NotNeeded, Insufficient }

/// One check that an entry covered: how the entry was used, the check, its measured metric and the
/// fixture of the check (None for a token check).
#[derive(Clone, Debug)]
struct Used { use_: Use, at: String, value: Option<f64>, fixture: Option<String> }

/// The result of one check after allowances. `allowed_by` names the entry that made it pass.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict { pub ok: bool, pub allowed_by: Option<String> }

/// Applies entries to checks and remembers which entries were used, for the report.
/// Each use keeps the measured metric, for the loose check, and the fixture of the check, for the
/// misplaced check.
pub struct Ledger<'a> {
    entries: &'a [Entry], uses: Vec<Vec<Used>>, judge_loose_pixels: bool,
    fixture: Option<String>,
}

impl<'a> Ledger<'a> {
    pub fn new(entries: &'a [Entry]) -> Ledger<'a> {
        Ledger { entries, uses: vec![vec![]; entries.len()], judge_loose_pixels: true, fixture: None }
    }

    /// Sets the fixture of the checks judged from now on, or None for checks of no fixture (the
    /// tokens). An entry that covers a check of another fixture than its file's fails as misplaced.
    pub fn in_fixture(&mut self, fixture: Option<&str>) { self.fixture = fixture.map(Into::into); }

    /// Stops judging `max` entries as loose. The comparator calls it when the goldens are not
    /// on-screen captures (a `--headless` run): the limits were measured on screen, and the
    /// headless oracle's frames measure differently.
    pub fn without_loose_pixels(mut self) -> Ledger<'a> { self.judge_loose_pixels = false; self }

    pub fn judge(&mut self, target: &Target, measure: &Measure) -> Verdict {
        let alone = measure.passes(None);
        let Some(i) = self.entries.iter().position(|e| e.target == *target) else { return Verdict { ok: alone, allowed_by: None } };
        let e = &self.entries[i];
        let (use_, v) = if alone {
            (Use::NotNeeded, Verdict { ok: true, allowed_by: None })
        } else if measure.passes(Some(&e.allow)) {
            (Use::Applied, Verdict { ok: true, allowed_by: Some(e.id.clone()) })
        } else {
            (Use::Insufficient, Verdict { ok: false, allowed_by: None })
        };
        let value = match measure { Measure::Metric { value, .. } => Some(*value), _ => None };
        self.uses[i].push(Used { use_, at: target.to_string(), value, fixture: self.fixture.clone() });
        v
    }

    /// One report item per entry. Only an entry that was applied, and is not loose, is ok.
    /// `measured` is the largest metric among the checks a `max` entry covered.
    pub fn report(&self) -> Vec<Value> {
        self.entries.iter().zip(&self.uses).map(|(e, uses)| {
            let has = |u: Use| uses.iter().any(|x| x.use_ == u);
            let measured = uses.iter().filter_map(|x| x.value).reduce(f64::max);
            let elsewhere = uses.iter().map(|x| &x.fixture).find(|fx| fx.as_deref() != e.file.as_deref());
            let (ok, status) = if let Some(fx) = elsewhere {
                (false, format!("misplaced: it covers a check of {}, so move it from {} to {}",
                    fx.as_deref().map_or("no fixture".to_string(), |f| format!("fixture {f}")), e.path(), file_path(fx.as_deref())))
            } else if has(Use::Insufficient) {
                (false, "insufficient: the check fails even with this entry; Rune changed, so look again and update or remove it".to_string())
            } else if has(Use::Applied) {
                match (&e.allow, measured) {
                    (Allow::Max(max), Some(m)) if self.judge_loose_pixels && is_loose(*max, m) => (false, loose_status("max", *max, m)),
                    _ => (true, "applied".to_string()),
                }
            } else if has(Use::NotNeeded) {
                match (&e.allow, measured) {
                    // The value is just under the generic budget here, and another Mac can measure a little more.
                    (Allow::Max(max), Some(m)) if self.judge_loose_pixels && !is_loose(*max, m) => (true, "close: the check passes here, but the value is still near this limit".to_string()),
                    _ => (false, "stale: the check passes without this entry; remove it".to_string()),
                }
            } else {
                (false, "stale: matched no check in this run; remove it or fix its target".to_string())
            };
            let mut item = json!({"id": e.id, "check": e.target.check.name(), "target": e.target.to_json(), "allow": e.allow.to_json(),
                "reason": e.reason, "owner": e.owner, "file": e.path(), "ok": ok, "status": status, "at": uses.iter().map(|x| &x.at).collect::<Vec<_>>()});
            if matches!(e.allow, Allow::Max(_)) { item["measured"] = json!(measured); }
            item
        }).collect()
    }
}

/// The value of `const NAME: Type = value;` in `text`, if NAME is declared there.
fn const_value(text: &str, name: &str) -> Option<Option<f64>> {
    let decl = format!("const {name}:");
    let line = text.lines().find(|l| l.trim_start().trim_start_matches("pub ").trim_start_matches("pub(crate) ").starts_with(&decl))?;
    let v = line.split_once('=').map(|(_, r)| r.trim().trim_end_matches(';').trim());
    Some(v.and_then(|v| v.parse::<f64>().ok()))
}

/// Names of every `*_SHIM` constant declared in `text`.
fn shim_names(text: &str) -> Vec<String> {
    text.lines().filter_map(|l| {
        let rest = l.trim_start().trim_start_matches("pub ").trim_start_matches("pub(crate) ").strip_prefix("const ")?;
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        name.ends_with("_SHIM").then_some(name)
    }).collect()
}

/// Checks recorded shims against the sources, given as (path from the repository root, text).
/// A recorded shim must exist with the recorded value; every `*_SHIM` constant must be recorded.
pub fn check_shims(shims: &[Shim], sources: &[(String, String)]) -> Vec<Value> {
    let mut out: Vec<Value> = shims.iter().map(|s| {
        let found = sources.iter().find(|(p, _)| *p == s.file).map(|(_, t)| const_value(t, &s.constant));
        let (ok, status) = match found {
            None => (false, format!("stale: {} not found", s.file)),
            Some(None) => (false, format!("stale: {} is not declared in {}; remove this shim", s.constant, s.file)),
            Some(Some(None)) => (false, format!("{} has a value that is not a plain number", s.constant)),
            Some(Some(Some(v))) if (v - s.value).abs() > 1e-9 => (false, format!("value in source is {v}, recorded {}; update the file", s.value)),
            Some(Some(Some(_))) => (true, "present in source".to_string()),
        };
        json!({"id": s.id, "constant": s.constant, "file": s.file, "value": s.value, "reason": s.reason, "owner": s.owner, "ok": ok, "status": status})
    }).collect();
    for (path, text) in sources {
        for name in shim_names(text) {
            if !shims.iter().any(|s| s.constant == name && s.file == *path) {
                out.push(json!({"constant": name, "file": path, "ok": false,
                    "status": "not recorded: add it to parity/allowed/shared.json under \"shims\", with a reason and an owner"}));
            }
        }
    }
    out
}

/// How the report writes a pixel metric: at full precision. An allowance copied from the report
/// then accepts the same capture. A rounded value can be lower than the measurement (24 bad pixels
/// of 1159 is 0.020707..., which would round to 0.0207) and would fail as insufficient.
pub fn metric_json(value: f64) -> Value { json!(value) }

#[cfg(test)]
mod tests {
    use super::*;

    fn file(entries: Value) -> String { json!({"version": 1, "entries": entries}).to_string() }
    fn ring_entry(max: f64) -> Value {
        json!({"id": "ring-corners", "check": "pixels", "target": {"component": "ok", "scene": "ok_pressed", "field": "chrome_ratio"},
            "allow": {"max": max}, "reason": "Rune grows the focus ring radius differently.", "owner": "#5"})
    }
    fn ring() -> Target { Target::pixels("ok", "ok_pressed", "chrome_ratio") }
    const OVER: Measure = Measure::Metric { value: 0.0207, budget: 0.02 };

    #[test]
    fn recorded_difference_passes_and_is_reported() {
        let a = parse(&file(json!([ring_entry(0.025)]))).unwrap();
        let mut l = Ledger::new(&a.entries);
        assert_eq!(l.judge(&ring(), &OVER), Verdict { ok: true, allowed_by: Some("ring-corners".into()) });
        let r = l.report();
        assert_eq!(r[0]["ok"], json!(true));
        assert_eq!(r[0]["status"], json!("applied"));
        assert_eq!(r[0]["at"], json!(["pixels ok_pressed ok.chrome_ratio"]));
    }

    /// A tree or pixel entry can't name a Jewel-internal key, which every fixture of a kind has.
    #[test]
    fn an_entry_on_a_jewel_internal_key_is_rejected() {
        for (check, target) in [("tree", json!({"component": "Jewel.ComboBox.Popup", "field": "presence"})),
                                ("pixels", json!({"component": "Jewel.ComboBox.List", "scene": "s", "field": "chrome_ratio"}))] {
            let allow = if check == "tree" { json!({"rune": "absent"}) } else { json!({"max": 0.1}) };
            let entry = json!({"id": "e", "check": check, "target": target, "allow": allow, "reason": "Measured.", "owner": "#237"});
            let err = parse(&file(json!([entry]))).err().unwrap_or_else(|| panic!("{check}: accepted"));
            assert!(err.contains("a Jewel-internal key is not unique across fixtures; name the fixture's own key"), "{check}: {err}");
        }
    }

    #[test]
    fn every_pixel_metric_can_be_allowed_and_others_are_rejected() {
        for field in ["chrome_ratio", "text_mean_delta", "text_ink_delta", "image_mean_delta", "glyph_mean_delta"] {
            let entry = json!({"id": "e", "check": "pixels", "target": {"component": "r_b", "scene": "r_b_pressed", "field": field},
                "allow": {"max": 1.7}, "reason": "Measured.", "owner": "#28"});
            let a = parse(&file(json!([entry]))).unwrap_or_else(|e| panic!("{field}: {e}"));
            let over = Measure::Metric { value: 1.68, budget: 1.0 };
            assert!(Ledger::new(&a.entries).judge(&Target::pixels("r_b", "r_b_pressed", field), &over).ok, "{field}");
        }
        for field in ["glyph_max_delta", "text_ink_rune"] {
            let bad = json!({"id": "e", "check": "pixels", "target": {"component": "r_b", "scene": "r_b_pressed", "field": field},
                "allow": {"max": 60.0}, "reason": "Measured.", "owner": "#28"});
            assert!(parse(&file(json!([bad]))).is_err(), "{field}");
        }
    }

    #[test]
    fn allowance_copied_from_the_report_accepts_the_same_capture() {
        let value = 24.0 / 1159.0;
        let reported = metric_json(value).as_f64().unwrap();
        let a = parse(&file(json!([ring_entry(reported)]))).unwrap();
        let measure = Measure::Metric { value, budget: 0.02 };
        assert!(Ledger::new(&a.entries).judge(&ring(), &measure).ok);
        // The rounded value the report used to write would not accept it.
        let a = parse(&file(json!([ring_entry(0.0207)]))).unwrap();
        assert!(!Ledger::new(&a.entries).judge(&ring(), &measure).ok);
    }

    #[test]
    fn same_difference_without_an_entry_fails() {
        let a = parse(&file(json!([]))).unwrap();
        assert!(!Ledger::new(&a.entries).judge(&ring(), &OVER).ok);
        // An entry for another control does not cover it either.
        let a = parse(&file(json!([ring_entry(0.03)]))).unwrap();
        assert!(!Ledger::new(&a.entries).judge(&Target::pixels("cancel", "ok_pressed", "chrome_ratio"), &OVER).ok);
    }

    #[test]
    fn entry_that_matches_nothing_is_stale() {
        let a = parse(&file(json!([ring_entry(0.03)]))).unwrap();
        let mut l = Ledger::new(&a.entries);
        l.judge(&Target::pixels("cancel", "normal", "chrome_ratio"), &Measure::Metric { value: 0.0, budget: 0.02 });
        let r = l.report();
        assert_eq!(r[0]["ok"], json!(false));
        assert!(r[0]["status"].as_str().unwrap().starts_with("stale: matched no check"));
    }

    #[test]
    fn entry_the_check_no_longer_needs_is_stale() {
        let a = parse(&file(json!([ring_entry(0.03)]))).unwrap();
        let mut l = Ledger::new(&a.entries);
        assert!(l.judge(&ring(), &Measure::Metric { value: 0.01, budget: 0.02 }).ok);
        let r = l.report();
        assert_eq!(r[0]["ok"], json!(false));
        assert!(r[0]["status"].as_str().unwrap().starts_with("stale: the check passes without"));
    }

    /// Two Macs measured 0.0201 and 0.0199 for the same menu, with a generic budget of 0.02.
    #[test]
    fn entry_just_under_the_generic_budget_is_not_stale() {
        let a = parse(&file(json!([ring_entry(0.0222)]))).unwrap();
        for (value, ok) in [(0.0201, true), (0.0199, true), (0.0178, true), (0.0177, false)] {
            let mut l = Ledger::new(&a.entries);
            assert!(l.judge(&ring(), &Measure::Metric { value, budget: 0.02 }).ok);
            assert_eq!(l.report()[0]["ok"], json!(ok), "{value}: {}", l.report()[0]["status"]);
        }
    }

    #[test]
    fn difference_larger_than_recorded_fails() {
        let a = parse(&file(json!([ring_entry(0.021)]))).unwrap();
        let mut l = Ledger::new(&a.entries);
        assert!(!l.judge(&ring(), &Measure::Metric { value: 0.05, budget: 0.02 }).ok);
        assert_eq!(l.report()[0]["ok"], json!(false));
    }

    /// A `max` far above what it covers is loose and fails, with the measured value and the
    /// limit in its status; a limit that fits applies; an insufficient one still fails.
    #[test]
    fn a_loose_limit_fails_and_a_fitting_one_passes() {
        let status = |max: f64, values: &[f64], judge_loose: bool| {
            let a = parse(&file(json!([ring_entry(max)]))).unwrap();
            let mut l = Ledger::new(&a.entries);
            if !judge_loose { l = l.without_loose_pixels(); }
            for v in values { l.judge(&ring(), &Measure::Metric { value: *v, budget: 0.02 }); }
            let r = l.report().remove(0);
            (r["ok"].as_bool().unwrap(), r["status"].as_str().unwrap().to_string(), r["measured"].clone())
        };
        // 0.0207 is 69% of 0.03: loose.
        let (ok, s, measured) = status(0.03, &[0.0207], true);
        assert!(!ok);
        assert_eq!(s.split(';').next().unwrap(), "loose: measured 0.0207 under limit 0.03 (less than 80% of it)");
        assert_eq!(measured, json!(0.0207));
        // The largest value the entry covers counts: 0.0245 is 82% of 0.03.
        assert_eq!(status(0.03, &[0.0207, 0.0245], true), (true, "applied".into(), json!(0.0245)));
        // A limit set at the measured value fits.
        assert!(status(0.0207, &[0.0207], true).0);
        // An insufficient entry still fails as insufficient, not as loose.
        let (ok, s, _) = status(0.03, &[0.0207, 0.05], true);
        assert!(!ok && s.starts_with("insufficient:"), "{s}");
        // With headless goldens, pixel limits are not judged as loose.
        assert!(status(0.03, &[0.0207], false).0);
        // A limit of 0 is never loose.
        assert!(!is_loose(0.0, 0.0));
    }

    /// A limit of 0 is never loose, and an entry that measured nothing is stale, not loose.
    #[test]
    fn a_zero_limit_or_nothing_measured_is_not_loose() {
        let a = parse(&file(json!([ring_entry(0.0)]))).unwrap();
        let mut l = Ledger::new(&a.entries);
        // A budget below 0 makes the check fail alone, so the entry of 0 applies to a measured 0.
        assert!(l.judge(&ring(), &Measure::Metric { value: 0.0, budget: -1.0 }).ok);
        assert_eq!(l.report()[0]["status"], json!("applied"));
        let l = Ledger::new(&a.entries);
        assert!(l.report()[0]["status"].as_str().unwrap().starts_with("stale:"));
    }

    #[test]
    fn exact_rune_value_applies_only_to_that_value() {
        let a = parse(&file(json!([{"id": "enter", "check": "behaviour", "target": {"fixture": "buttons", "scenario": "click_and_keyboard", "step": 4, "field": "ok_clicks"},
            "allow": {"rune": 0}, "reason": "Rune sends Return to the default button.", "owner": "#5"}]))).unwrap();
        let t = Target::behaviour("buttons", "click_and_keyboard", 4, "ok_clicks");
        assert!(Ledger::new(&a.entries).judge(&t, &Measure::Exact { jewel: json!(1), rune: json!(0) }).ok);
        assert!(!Ledger::new(&a.entries).judge(&t, &Measure::Exact { jewel: json!(1), rune: json!(2) }).ok);
        // Another step is not covered.
        assert!(!Ledger::new(&a.entries).judge(&Target::behaviour("buttons", "click_and_keyboard", 5, "ok_clicks"), &Measure::Exact { jewel: json!(1), rune: json!(0) }).ok);
        // The same step of another fixture's scenario with the same name is not covered either.
        assert!(!Ledger::new(&a.entries).judge(&Target::behaviour("slim_buttons", "click_and_keyboard", 4, "ok_clicks"), &Measure::Exact { jewel: json!(1), rune: json!(0) }).ok);
    }

    #[test]
    fn a_behaviour_entry_names_its_fixture() {
        let e = |target: Value| file(json!([{"id": "enter", "check": "behaviour", "target": target,
            "allow": {"rune": 0}, "reason": "Rune sends Return to the default button.", "owner": "#5"}]));
        let msg = err(&e(json!({"scenario": "click_and_keyboard", "step": 4, "field": "ok_clicks"})));
        assert!(msg.contains("\"fixture\""), "{msg}");
        assert!(parse(&e(json!({"fixture": "buttons", "scenario": "click_and_keyboard", "step": 4, "field": "ok_clicks"}))).is_ok());
    }

    #[test]
    fn bounds_tolerance_and_exact_bounds() {
        let m = Measure::Bounds { jewel: [16.0, 16.0, 72.0, 28.0], rune: [16.0, 16.0, 73.0, 28.0], tolerance: 0.5 };
        let t = Target::tree("ok", "bounds");
        assert!(!Ledger::new(&[]).judge(&t, &m).ok);
        for allow in [json!({"tolerance_pt": 1.0}), json!({"rune": [16, 16, 73, 28]})] {
            let a = parse(&file(json!([{"id": "w", "check": "tree", "target": {"component": "ok", "field": "bounds"}, "allow": allow,
                "reason": "Rune measures the label 1 pt wider.", "owner": "anomalyco/rune#1"}]))).unwrap();
            assert!(Ledger::new(&a.entries).judge(&t, &m).ok, "{allow}");
        }
    }

    fn err(text: &str) -> String { parse(text).unwrap_err() }

    #[test]
    fn malformed_files_fail_with_a_clear_message() {
        assert!(err("{ \"version\": 1, ").starts_with("not valid JSON"));
        assert_eq!(err("{\"entries\": []}"), "\"version\" must be 1");
        let mut e = ring_entry(0.03);
        e.as_object_mut().unwrap().remove("reason");
        assert_eq!(err(&file(json!([e]))), "entry 1 (ring-corners): \"reason\" is missing");
        let mut e = ring_entry(0.03);
        e["check"] = json!("pixel");
        assert_eq!(err(&file(json!([e]))), "entry 1 (ring-corners): \"check\" \"pixel\" must be one of: tree, behaviour, pixels, tokens");
        let mut e = ring_entry(0.03);
        e["allow"] = json!({"rune": 1});
        assert_eq!(err(&file(json!([e]))), "entry 1 (ring-corners), allow: unknown key \"rune\" (expected one of: max)");
        let mut e = ring_entry(0.03);
        e["target"]["field"] = json!("chrome");
        assert!(err(&file(json!([e]))).contains("\"field\" \"chrome\" is not a pixels field"));
        let mut e = ring_entry(0.03);
        e["owner"] = json!("epic 5");
        assert!(err(&file(json!([e]))).contains("\"owner\" \"epic 5\" must be an issue reference"));
        let mut e = ring_entry(0.03);
        e["reasons"] = json!("typo");
        assert!(err(&file(json!([e]))).contains("unknown key \"reasons\""));
        let mut e2 = ring_entry(0.04);
        e2["id"] = json!("ring-2");
        assert!(err(&file(json!([ring_entry(0.03), e2]))).contains("same target as entry \"ring-corners\""));
        let mut e2 = ring_entry(0.04);
        e2["target"]["scene"] = json!("normal");
        assert_eq!(err(&file(json!([ring_entry(0.03), e2]))), "id \"ring-corners\" is used twice");
    }

    fn shim() -> Shim {
        Shim { id: "baseline".into(), constant: "BASELINE_SHIM".into(), file: "src/theme.rs".into(), value: 0.5, reason: "r".into(), owner: "#2".into() }
    }

    #[test]
    fn recorded_shim_must_exist_with_its_value() {
        let src = |t: &str| vec![("src/theme.rs".to_string(), t.to_string())];
        assert_eq!(check_shims(&[shim()], &src("pub const BASELINE_SHIM: f32 = 0.5;"))[0]["ok"], json!(true));
        assert_eq!(check_shims(&[shim()], &src("pub const BASELINE_SHIM: f32 = 1.0;"))[0]["ok"], json!(false));
        let gone = check_shims(&[shim()], &src("// BASELINE_SHIM was removed"));
        assert_eq!(gone[0]["ok"], json!(false));
        assert!(gone[0]["status"].as_str().unwrap().starts_with("stale"));
    }

    #[test]
    fn unrecorded_shim_fails() {
        let r = check_shims(&[], &[("src/a.rs".into(), "const PADDING_SHIM: f32 = 1.0;".into())]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["ok"], json!(false));
        assert_eq!(r[0]["constant"], json!("PADDING_SHIM"));
    }

    /// The real files parse, and every shim they record is present in Ruwel's sources.
    #[test]
    fn repository_files_are_valid_and_their_shims_are_present() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let a = load_dir(&root.join(DIR)).unwrap();
        assert!(!a.entries.is_empty());
        let r = check_shims(&a.shims, &crate::shim_sources(&root));
        assert!(r.iter().all(|x| x["ok"] == json!(true)), "{}", serde_json::to_string_pretty(&r).unwrap());
    }

    /// A directory of allowance files under the system's temporary directory, removed on drop.
    struct Dir(std::path::PathBuf);
    impl Dir {
        fn new(name: &str, files: &[(&str, Value)]) -> Dir {
            let d = std::env::temp_dir().join(format!("ruwel-allowed-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            for (f, v) in files { std::fs::write(d.join(f), v.to_string()).unwrap(); }
            Dir(d)
        }
    }
    impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    fn behaviour_entry(id: &str, fixture: &str) -> Value {
        json!({"id": id, "check": "behaviour", "target": {"fixture": fixture, "scenario": "keys", "step": 1, "field": "focused"},
            "allow": {"rune": "ok"}, "reason": "Measured.", "owner": "#5"})
    }

    /// The files of a directory merge into one list, and each entry knows its file.
    #[test]
    fn the_files_of_a_directory_merge() {
        let d = Dir::new("merge", &[("shared.json", json!({"version": 1, "entries": [], "shims": []})),
            ("buttons.json", json!({"version": 1, "entries": [ring_entry(0.03), behaviour_entry("enter", "buttons")]})),
            ("links.json", json!({"version": 1, "entries": [behaviour_entry("tab", "links")]})), (".DS_Store", json!(null))]);
        let a = load_dir(&d.0).unwrap();
        let got: Vec<(&str, String)> = a.entries.iter().map(|e| (e.id.as_str(), e.path())).collect();
        assert_eq!(got, [("ring-corners", "parity/allowed/buttons.json".to_string()), ("enter", "parity/allowed/buttons.json".into()),
            ("tab", "parity/allowed/links.json".into())]);
    }

    /// Each kind of entry must be in its own file, ids and targets are unique across files, and
    /// `shared.json` must exist.
    #[test]
    fn a_misfiled_or_repeated_entry_is_refused() {
        let shared = || ("shared.json", json!({"version": 1, "entries": []}));
        let fails = |name: &str, files: &[(&str, Value)], want: &str| {
            let d = Dir::new(name, files);
            let e = load_dir(&d.0).err().unwrap_or_else(|| panic!("{name}: accepted"));
            assert!(e.contains(want), "{name}: {e}");
        };
        fails("other", &[shared(), ("buttons.json", json!({"version": 1, "entries": [behaviour_entry("tab", "links")]}))],
            "it names fixture \"links\", so it belongs in parity/allowed/links.json");
        fails("shared", &[("shared.json", json!({"version": 1, "entries": [behaviour_entry("tab", "links")]}))],
            "it names fixture \"links\", so it belongs in parity/allowed/links.json");
        let token = json!({"id": "t", "check": "tokens", "target": {"component": "button", "field": "x"}, "allow": {"rune": 1}, "reason": "Measured.", "owner": "#5"});
        fails("tokens", &[shared(), ("buttons.json", json!({"version": 1, "entries": [token]}))], "a tokens entry belongs in parity/allowed/shared.json");
        let shim = json!({"id": "s", "constant": "A_SHIM", "file": "src/a.rs", "value": 1, "reason": "r", "owner": "#2"});
        fails("shims", &[shared(), ("buttons.json", json!({"version": 1, "entries": [], "shims": [shim]}))], "\"shims\" belong in parity/allowed/shared.json");
        fails("id", &[shared(), ("buttons.json", json!({"version": 1, "entries": [behaviour_entry("tab", "buttons")]})),
            ("links.json", json!({"version": 1, "entries": [behaviour_entry("tab", "links")]}))], "id \"tab\" is used in parity/allowed/buttons.json too");
        let mut other = ring_entry(0.04);
        other["id"] = json!("ring-2");
        fails("target", &[shared(), ("buttons.json", json!({"version": 1, "entries": [ring_entry(0.03)]})),
            ("links.json", json!({"version": 1, "entries": [other]}))], "has the same target as entry \"ring-corners\" in parity/allowed/buttons.json");
        fails("name", &[shared(), ("Buttons.json", json!({"version": 1, "entries": []}))], "not a fixture's file");
        fails("missing", &[("buttons.json", json!({"version": 1, "entries": []}))], "shared.json: cannot read");
    }

    /// A tree or pixel entry covers a check of the fixture whose file holds it; one that covers a
    /// check of another fixture, or one in shared.json that covers a fixture's check, is misplaced.
    #[test]
    fn an_entry_in_another_fixtures_file_is_misplaced() {
        let status = |home: Option<&str>, fixture: Option<&str>| {
            let mut a = parse(&file(json!([ring_entry(0.0207)]))).unwrap();
            a.entries[0].file = home.map(Into::into);
            let mut l = Ledger::new(&a.entries);
            l.in_fixture(fixture);
            l.judge(&ring(), &OVER);
            let r = l.report().remove(0);
            (r["ok"].as_bool().unwrap(), r["status"].as_str().unwrap().to_string(), r["file"].as_str().unwrap().to_string())
        };
        assert_eq!(status(Some("buttons"), Some("buttons")), (true, "applied".into(), "parity/allowed/buttons.json".into()));
        assert_eq!(status(None, None), (true, "applied".into(), "parity/allowed/shared.json".into()));
        assert_eq!(status(Some("links"), Some("buttons")).1,
            "misplaced: it covers a check of fixture buttons, so move it from parity/allowed/links.json to parity/allowed/buttons.json");
        assert_eq!(status(None, Some("buttons")).1,
            "misplaced: it covers a check of fixture buttons, so move it from parity/allowed/shared.json to parity/allowed/buttons.json");
        assert_eq!(status(Some("buttons"), None).1,
            "misplaced: it covers a check of no fixture, so move it from parity/allowed/buttons.json to parity/allowed/shared.json");
    }
}
