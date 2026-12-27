//! Compares a Ruwel theme with Jewel's styling dump (`./gradlew dumpStyling` in `jewel-oracle/`).
//!
//! Every key in the dump must have a Ruwel token with an equal value. [`differences`] lists each key
//! where that is not so: a dump key with no Ruwel token, a Ruwel token with no dump key, or a
//! different value. The parity comparator (`parity/src/bin/parity.rs`) turns each difference into a failed
//! check, unless `parity/allowed/shared.json` records it.
use super::Theme;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

/// One dump file: `styling_<theme>.json`.
#[derive(Clone, Debug)]
pub struct Dump {
    /// `light`, `dark` or `light_header`.
    pub theme: String,
    pub jewel_version: String,
    pub values: BTreeMap<String, Value>,
    /// Values the dump could not write. Must be empty.
    pub unsupported: Vec<String>,
}

impl Dump {
    pub fn parse(text: &str) -> Result<Dump, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
        let s = |k: &str| v[k].as_str().map(String::from).ok_or(format!("\"{k}\" is missing"));
        let values = v["values"].as_object().ok_or("\"values\" is missing")?.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let unsupported = v["unsupported"].as_array().ok_or("\"unsupported\" is missing")?.iter().map(|u| u.to_string()).collect();
        Ok(Dump { theme: s("theme")?, jewel_version: s("jewelVersion")?, values, unsupported })
    }
}

/// A key where Ruwel and Jewel disagree. `None` means that side has no value for the key.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference { pub key: String, pub jewel: Option<Value>, pub ruwel: Option<Value> }

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (&self.jewel, &self.ruwel) {
            (Some(j), Some(r)) => write!(f, "{}: Jewel {j}, Ruwel {r}", self.key),
            (Some(j), None) => write!(f, "{}: no Ruwel token (Jewel {j})", self.key),
            (None, Some(_)) => write!(f, "{}: Ruwel token not in Jewel's dump", self.key),
            (None, None) => write!(f, "{}: no value on either side", self.key),
        }
    }
}

/// Equal as the dump means it: numbers to 1e-4, colours in any letter case.
pub fn same(jewel: &Value, ruwel: &Value) -> bool {
    match (jewel, ruwel) {
        (Value::Number(a), Value::Number(b)) => (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-4,
        (Value::String(a), Value::String(b)) if a.starts_with('#') => a.eq_ignore_ascii_case(b),
        _ => jewel == ruwel,
    }
}

/// Every key where `theme` and `dump` disagree, sorted by key.
pub fn differences(theme: &Theme, dump: &Dump) -> Vec<Difference> {
    let ours = theme.tokens();
    let mut out = vec![];
    for (key, jewel) in &dump.values {
        match ours.get(key) {
            Some(ruwel) if same(jewel, ruwel) => {}
            ruwel => out.push(Difference { key: key.clone(), jewel: Some(jewel.clone()), ruwel: ruwel.cloned() }),
        }
    }
    for (key, ruwel) in ours.iter().filter(|(k, _)| !dump.values.contains_key(*k)) {
        out.push(Difference { key: key.clone(), jewel: None, ruwel: Some(ruwel.clone()) });
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn committed(theme: &str) -> Dump {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../parity/jewel_styling/styling_{theme}.json"));
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        Dump::parse(&text).unwrap()
    }
    fn lines(d: Vec<Difference>) -> Vec<String> { d.iter().map(ToString::to_string).collect() }

    #[test]
    fn the_committed_dump_is_complete() {
        for (id, _) in Theme::VARIANTS {
            let d = committed(id);
            assert_eq!(d.theme, id);
            assert!(d.values.len() > 500, "{id}: only {} keys", d.values.len());
            assert!(d.unsupported.is_empty(), "{id}: {:?}", d.unsupported);
        }
    }

    #[test]
    fn a_changed_token_is_a_difference() {
        let mut t = Theme::light();
        t.button.default.colors.background_hovered = Some(t.palette.blue(5));
        assert_eq!(lines(differences(&t, &committed("light"))),
            vec!["button.default.colors.backgroundHovered: Jewel \"#3369D6FF\", Ruwel \"#4682FAFF\""]);
        let mut t = Theme::dark();
        t.global_metrics.outline_width = 3.0;
        assert_eq!(lines(differences(&t, &committed("dark"))), vec!["globalMetrics.outlineWidth: Jewel 2.0, Ruwel 3.0"]);
    }

    /// The slim buttons' metrics are their own tokens: giving them the regular buttons' values is a
    /// difference from Jewel's dump.
    #[test]
    fn a_changed_slim_button_token_is_a_difference() {
        assert!(differences(&Theme::light(), &committed("light")).is_empty());
        let mut t = Theme::light();
        t.button.slim_default.metrics.padding = t.button.default.metrics.padding.clone();
        t.button.slim_outlined.metrics.min_size.width = 72.0;
        assert_eq!(lines(differences(&t, &committed("light"))), vec![
            "button.slimDefault.metrics.padding.bottom: Jewel 2.0, Ruwel 6.0",
            "button.slimDefault.metrics.padding.top: Jewel 2.0, Ruwel 6.0",
            "button.slimOutlined.metrics.minSize.width: Jewel 60.0, Ruwel 72.0",
        ]);
    }

    /// The standalone icon button's colours are their own tokens: giving it the title bar's
    /// transparent colours, or another hover colour, is a difference from Jewel's dump.
    #[test]
    fn a_changed_icon_button_token_is_a_difference() {
        assert!(differences(&Theme::dark(), &committed("dark")).is_empty());
        let mut t = Theme::dark();
        t.icon_button.colors.background_hovered = Some(t.palette.gray(4));
        t.icon_button.colors.border_pressed = None;
        assert_eq!(lines(differences(&t, &committed("dark"))), vec![
            "iconButton.colors.backgroundHovered: Jewel \"#393B40FF\", Ruwel \"#43454AFF\"",
            "iconButton.colors.borderPressed: Jewel \"#4E5157FF\", Ruwel \"unspecified\"",
        ]);
    }

    /// The chip's colours and its percent corner are their own tokens: a pill written as a size, or
    /// another selected border, is a difference from Jewel's dump.
    #[test]
    fn a_changed_chip_token_is_a_difference() {
        assert!(differences(&Theme::light(), &committed("light")).is_empty());
        let mut t = Theme::light();
        t.chip.metrics.corner_size = crate::ruwel::theme::CornerSize::Dp(14.0);
        t.chip.colors.border_selected = t.palette.gray(9);
        assert_eq!(lines(differences(&t, &committed("light"))), vec![
            "chip.colors.borderSelected: Jewel \"#3574F0FF\", Ruwel \"#C9CCD6FF\"",
            "chip.metrics.cornerSize: Jewel {\"percent\":100.0}, Ruwel 14.0",
        ]);
    }

    /// The segmented control's values are their own tokens, an unspecified minimum width included.
    #[test]
    fn a_changed_segmented_control_token_is_a_difference() {
        assert!(differences(&Theme::dark(), &committed("dark")).is_empty());
        let mut t = Theme::dark();
        t.segmented_control_button.colors.background_selected_focused = t.palette.blue(4);
        t.segmented_control_button.metrics.min_size.width = Some(22.0);
        assert_eq!(lines(differences(&t, &committed("dark"))), vec![
            "segmentedControlButton.colors.backgroundSelectedFocused: Jewel \"#35538FFF\", Ruwel \"#375FADFF\"",
            "segmentedControlButton.metrics.minSize.width: Jewel \"unspecified\", Ruwel 22.0",
        ]);
    }

    /// The slider's values are their own tokens, each corner of its thumb shape included.
    #[test]
    fn a_changed_slider_token_is_a_difference() {
        assert!(differences(&Theme::light(), &committed("light")).is_empty());
        let mut t = Theme::light();
        t.slider.colors.track_filled = t.palette.blue(5);
        t.slider.thumb_shape.bottom_end = super::super::CornerSize::Dp(3.0);
        assert_eq!(lines(differences(&t, &committed("light"))), vec![
            "slider.colors.trackFilled: Jewel \"#588CF3FF\", Ruwel \"#4682FAFF\"",
            "slider.thumbShape.bottomEnd: Jewel {\"percent\":50.0}, Ruwel 3.0",
        ]);
    }

    /// The text area's values are their own tokens: its padding is not the text field's.
    #[test]
    fn a_changed_text_area_token_is_a_difference() {
        assert!(differences(&Theme::light(), &committed("light")).is_empty());
        let mut t = Theme::light();
        t.text_area.metrics.content_padding = t.text_field.metrics.content_padding.clone();
        assert_eq!(lines(differences(&t, &committed("light"))), vec![
            "textArea.metrics.contentPadding.bottom: Jewel 4.0, Ruwel 0.0",
            "textArea.metrics.contentPadding.end: Jewel 5.0, Ruwel 9.0",
            "textArea.metrics.contentPadding.start: Jewel 5.0, Ruwel 9.0",
            "textArea.metrics.contentPadding.top: Jewel 4.0, Ruwel 0.0",
        ]);
    }

    #[test]
    fn a_key_with_no_token_and_a_token_with_no_key_are_differences() {
        let mut dump = committed("light");
        dump.values.insert("button.default.metrics.newMetric".into(), json!(1.0));
        dump.values.remove("link.underlineBehavior");
        assert_eq!(lines(differences(&Theme::light(), &dump)), vec![
            "button.default.metrics.newMetric: no Ruwel token (Jewel 1.0)",
            "link.underlineBehavior: Ruwel token not in Jewel's dump",
        ]);
    }

    #[test]
    fn numbers_and_colours_compare_as_the_dump_means_them() {
        assert!(same(&json!(400), &json!(400.0)));
        assert!(same(&json!("#3574f0ff"), &json!("#3574F0FF")));
        assert!(!same(&json!(1.0), &json!(1.001)));
        assert!(!same(&json!("unspecified"), &json!("#00000000")));
    }

    #[test]
    fn the_light_header_theme_differs_from_light_only_in_the_title_bar() {
        let (a, b) = (Theme::light().tokens(), Theme::light_with_light_header().tokens());
        let diff: Vec<&String> = a.keys().filter(|k| a[*k] != b[*k]).collect();
        assert!(!diff.is_empty());
        assert!(diff.iter().all(|k| k.starts_with("titleBar.")), "{diff:?}");
    }
}
