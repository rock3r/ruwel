//! Puts names and counts in the texts of `Theme::texts`, which an app can translate.
use ruwel::theme::{AppTexts, Plural};
use rune_i18n::{Decimal, LocaleFormats, PluralCategory};

/// `text` with each `{name}` replaced by its value. Braces with another name stay, and a value is never read as a text.
pub(crate) fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        filled.push_str(before);
        match values.iter().find_map(|(name, value)| Some((value, after.strip_prefix(name)?.strip_prefix('}')?))) {
            Some((value, after)) => { filled.push_str(value); rest = after }
            None => { filled.push('{'); rest = after }
        }
    }
    filled + rest
}

/// [`fill`] for the form that `count` needs in the app's language, with the count in `{count}`.
pub(crate) fn fill_count(texts: &AppTexts, text: &Plural, count: u64, values: &[(&str, &str)]) -> String {
    let formats = LocaleFormats::new(&texts.language);
    let form = match formats.plural(count) {
        PluralCategory::Zero => &text.zero,
        PluralCategory::One => &text.one,
        PluralCategory::Two => &text.two,
        PluralCategory::Few => &text.few,
        PluralCategory::Many => &text.many,
        PluralCategory::Other => &None,
    };
    let count = formats.integer(i64::try_from(count).unwrap_or(i64::MAX));
    fill(form.as_ref().unwrap_or(&text.other), &[&[("count", count.as_str())], values].concat())
}

/// `value` with this many decimals, also when they are zeros, as the app's language writes it.
pub(crate) fn number(texts: &AppTexts, value: f64, decimals: usize) -> String {
    let rounded = format!("{value:.decimals$}");
    Decimal::try_from_str(&rounded).map_or(rounded, |value| LocaleFormats::new(&texts.language).format_decimal(&value))
}
