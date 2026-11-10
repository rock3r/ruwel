# Ruwel themes and tokens

Ruwel has three Int UI themes, the same three that Jewel's standalone sample cycles through:

| Ruwel | Jewel | Dump file |
| --- | --- | --- |
| `Theme::light()` | `lightThemeDefinition()` with `TitleBarStyle.light()` (a dark header) | `styling_light.json` |
| `Theme::light_with_light_header()` | the same, with `TitleBarStyle.lightWithLightHeader()` | `styling_light_header.json` |
| `Theme::dark()` | `darkThemeDefinition()` with `TitleBarStyle.dark()` | `styling_dark.json` |

The code is in `rune-intui/src/ruwel/theme/`.

## Using a theme

Every component takes the theme as `&Theme` and reads all its colours and metrics from it:

```rust
use ruwel::{ButtonKind, Theme, button};

let t = Theme::dark();
button(s, &t, "ok", "OK", ButtonKind::Default, true, |s| s.clicks += 1);
```

`Theme` has the same parts as Jewel's theme:

| Field | Jewel |
| --- | --- |
| `palette` | `JewelTheme.colorPalette` (`gray(i)`, `blue(i)`, … 1-based) |
| `global_colors`, `global_metrics` | `JewelTheme.globalColors`, `JewelTheme.globalMetrics` |
| `disabled_appearance_values` | `LocalDisabledAppearanceValues` |
| `content_color` | `JewelTheme.contentColor` |
| `default_text_style`, `editor_text_style`, `console_text_style`, `typography` | the text styles and `JewelTheme.typography` |
| `button.default`, `button.outlined`, `checkbox`, `radio_button`, `link`, `text_field` | the component styles |
| `decorated_window`, `title_bar` | `LocalDecoratedWindowStyle`, `LocalTitleBarStyle` |
| `extras` | values Ruwel needs that Jewel's styling has no key for (see below) |

A component picks the colour for its current state (hovered, pressed, an inactive window, and so on)
through its colour struct's `*_for` methods. See [STATE.md](STATE.md).

## Changing a value

Every value that an app can set on its own in Jewel is a separate field in Ruwel, even where two
defaults are equal. For example, `link.colors.content_hovered` equals `content` by default, but you
can change either one:

```rust
let mut t = Theme::light();
t.button.default.colors.background_hovered = Some(t.palette.blue(5));
t.link.colors.content_hovered = t.palette.blue(1);
```

Value types follow Jewel:

- `Color` for a colour, `Option<Color>` where Jewel allows `Color.Unspecified` (`None`). An
  unspecified background draws nothing; an unspecified content colour falls back to `content_color`.
- `f32` for dp and sp; `Option<f32>` where Jewel allows `Dp.Unspecified`.
- `Size`, `Padding` (start, top, end, bottom) and `Offset` for `DpSize`, `PaddingValues` and `DpOffset`.
- `IconKey` for icon paths, and small enums (`StrokeAlignment`, `UnderlineBehavior`, `FontStyle`).

`TextStyle::to_rune()` turns a theme text style into Rune's. `Theme::body()` is the default text
style as Rune draws it.

## How Ruwel's tokens are checked against Jewel

```mermaid
flowchart LR
  J[Jewel 0.42<br/>IntUiTheme] -->|./gradlew dumpStyling| D[out/jewel/styling_*.json]
  D -->|Gradle test:<br/>must be equal| C[parity/jewel_styling/styling_*.json<br/>committed copy]
  R[Ruwel Theme<br/>theme/*.rs] -->|Theme::tokens| T[key → value]
  C -->|cargo test| X{compare}
  D -->|run_parity.sh| X
  T --> X
  A[parity/allowed_differences.json<br/>tokens entries] --> X
```

1. The Jewel oracle dumps every styling value of the three themes as flat keys, such as
   `button.default.colors.backgroundHovered` (`jewel-oracle/src/main/kotlin/styling/StylingDump.kt`).
2. Each Ruwel field has the dump key of the same value: the field path in camelCase. So
   `t.button.default.colors.background_hovered` is `button.default.colors.backgroundHovered`. The
   `tokens!` macro in `theme/tokens.rs` gives every style struct this mapping, and
   `Theme::tokens()` lists every key and value.
3. `theme/compare.rs` lists every key where the two lists differ. The comparator
   (`src/bin/parity.rs`, `token_checks`) fails on each one: a dump key with no Ruwel token, a Ruwel
   token with no dump key, and a different value unless an allowed difference records it.
4. `cargo test` runs the same check on the committed copy in `parity/jewel_styling/`, so it runs
   without Gradle. The parity run (`run_parity.sh`) runs it on a fresh dump, and also fails if the
   committed copy differs from the fresh dump. The oracle's Gradle test
   `committedCopyMatchesAFreshDump` checks the same, and runs every night on Linux.

Colours are compared as `#RRGGBBAA` and numbers to 1e-4.

### When Jewel changes

Update the committed copy, then make the Ruwel tokens match:

```sh
cd jewel-oracle && ./gradlew dumpStyling -PoutDir=../parity/jewel_styling
cd ../rune-intui && cargo test
```

### Recording a difference

If Ruwel must differ from Jewel, add a `tokens` entry to `parity/allowed_differences.json`. The
`component` is the dump's theme id (`light`, `dark` or `light_header`), the `field` is the dump key,
and `allow.rune` is Ruwel's value as the dump would write it:

```json
{
  "id": "dark-outlined-background",
  "check": "tokens",
  "target": {"component": "dark", "field": "button.outlined.colors.background"},
  "allow": {"rune": "#2B2D30FF"},
  "reason": "One sentence on why.",
  "owner": "#5"
}
```

An entry applies only while the values differ and Ruwel has the recorded value. An entry that no
difference needs fails as stale. The format is the same as for the other checks (see the README,
"Allowed differences").

## Values that are not in the dump

- **The palette.** The dump has the colours the palette resolves to, not the palette itself.
  `theme/palette.rs` is a copy of Jewel's generated `DefaultColorPalette.Light` and `.Dark`.
- **`extras.text_selection_background`.** Jewel standalone keeps Compose's default selection
  colours; Ruwel uses a palette blue. It is not compared with Jewel yet.

Checkboxes and radio buttons draw Jewel's SVG icons through the theme's icon data
(`icons::theme_data`, see `docs/icons.md`), so their colours and geometry come from the icons and
the Int UI icon palette, not from theme values. The `checkboxes` and `radios` parity fixtures
compare them with Jewel's pixels.

## Rune adjustments

One constant adapts Jewel's text to Rune. It comes from a Rune limitation: Rune cannot trim the
leading of a line box (anomalyco/rune#107). It is recorded under `shims` in
`parity/allowed_differences.json`.

- `LINE_TRIM_SHIM` (1.5 pt): Compose trims the leading above the first line and below the last
  line. So one line of Inter 13 sp with a 17 sp line height takes its ascent and descent, 15.73 dp,
  rounded to whole device pixels: 16 dp at 1x and 15.5 dp at 2x. `TextStyle::to_rune()` gives Rune
  a line box 1.5 pt smaller than the theme's line height. Every Ruwel text asks Rune to round its
  line box up to whole device pixels (`El::rounded_lines`), so a 15.5 pt box comes out at
  Compose's height at every common scale.

With the line box right, Compose and Rune place the baseline at the same height, so no constant
moves the text. An earlier `BASELINE_SHIM` of 0.5 pt only made up for a line box 0.5 pt too tall
at 2x, and was removed.

The token keeps Jewel's value (17 sp), so the comparison stays exact.
