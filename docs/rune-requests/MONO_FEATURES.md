# `El::font_features` cannot turn ligatures on in `Family::Mono`

Not needed any more: Rune a0965e85 has this itself, its 9bf7ba508, for
[anomalyco/rune#12216](https://github.com/anomalyco/rune/issues/12216). `rune-mono-features.patch` was removed on
2026-12-27.

Filed as [anomalyco/rune#12216](https://github.com/anomalyco/rune/issues/12216), for #428. The patch is
`rune-mono-features.patch` ([RUNE_PATCHES.md](../RUNE_PATCHES.md)). The text below is the draft, measured on
Rune's unpatched `dev` branch on 2026-12-26.

**Version:** `dev` at `fe9b5cfd`, macOS 27.3, JetBrains Mono as the mono font.

Rune turns `liga`, `clig`, `calt` and `dlig` off in `Family::Mono`. An app that wants its code font's ligatures asks for them on the text, and nothing changes:

```rust
rune::text("a -> b, x != y").font(TextStyle { family: Family::Mono, ..TextStyle::new(13.0, 400.0) })
    .font_features([(*b"liga", 1), (*b"clig", 1), (*b"calt", 1)])
```

| Text in JetBrains Mono | Ligatures |
| --- | --- |
| `Family::Mono` | off |
| `Family::Mono` with `El::font_features` | **off** |
| `Family::Mono` with the same features in `El::span_features`, over the whole text | on |
| `Family::Named("JetBrains Mono")` | on |

## Cause, read in the source

The shaper puts its own list after the element's, so the last word is its own: `features.iter().chain(&LIGATURES_OFF)` in `layout/shape/cold.rs` and in `cold_ascii.rs`, and `mono_off` after `base` in `merge_family_features`. `TextStyle::features` goes through the same lists.

We found no note in the docs that these four features can't be turned on for `Family::Mono`.

## Request

Turn off only the ligature features that the style and the element don't set:

```rust
pub(crate) fn with_ligatures_off(features: &[Feature]) -> Vec<Feature> {
    let unset = LIGATURES_OFF.iter().filter(|l| !features.iter().any(|f| f.tag == l.tag));
    features.iter().chain(unset).copied().collect()
}
```

`merge_family_features` needs the same filter. Two other places rely on the list coming last, and need a change too:

- `active_feature_tags` in `layout/tabular/tables/mod.rs` takes the four features away after it reads the style's. It would call digits safe to swap in place although a ligature can merge them. It must take them away first.
- `FeatureCache::resolve` sets an element's value on the first entry with its tag, but the shaper uses the last. With `'liga' 0, 'liga' 1` in the style and `liga` 0 on the element, ligatures would come on. It must set the last entry.

We compared what Rune draws for 2,000 lines at five scroll positions: each glyph's rectangle, its place in the atlas and its colour. With this change, `El::font_features` gives the same as `El::span_features` does today. A text that sets none of the four features draws as before.
