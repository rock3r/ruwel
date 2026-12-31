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

`Theme::change_tokens` changes values by their key, for example from a theme file. It calls you with
each key and its value:

```rust
use ruwel::theme::TokenMut;

t.change_tokens(|key, token| match (key, token) {
    ("slider.metrics.trackHeight", TokenMut::Number(height)) => *height = 6.0,
    _ => {}
});
```

Value types follow Jewel:

- `Color` for a colour, `Option<Color>` where Jewel allows `Color.Unspecified` (`None`). An
  unspecified background draws nothing; an unspecified content colour falls back to `content_color`.
- `f32` for dp and sp; `Option<f32>` where Jewel allows `Dp.Unspecified`.
- `Size`, `Padding` (start, top, end, bottom) and `Offset` for `DpSize`, `PaddingValues` and `DpOffset`.
- `IconKey` for icon paths, and small enums (`StrokeAlignment`, `UnderlineBehavior`, `FontStyle`).

`TextStyle::to_rune()` turns a theme text style into Rune's. `Theme::body()` is the default text
style as Rune draws it.

Ruwel draws a text style's family, size, weight, slant, letter spacing and line height. It does not draw the other four
values, in any theme:

| Value | In Jewel | In Ruwel |
| --- | --- | --- |
| `color` | `Text` takes it when the call gives no colour | the component's own colour, such as `content_color` |
| `background` | the colour behind the text | nothing |
| `text_decoration` | a line under or through the text | nothing |
| `line_height_style` | how the line height is shared above and below the text | always Compose's default |

This is a decision ([#1004](https://github.com/rock3r/ruwel/issues/1004)). Jewel's Int UI themes set none of the four, so
nothing looks different. Rune's text style has no place for them, so each component would have to set them on each of its
texts. An app that wants a line under a text or a colour behind it sets that on the text's own element. The four values
stay in `TextStyle`, so that the comparison with Jewel's theme finds it when Jewel starts to set one.

## Changing the theme while the app runs

Keep the choice in the app's state, and build the theme from it in the view. After a change, the next
frame draws the whole window in the new theme. The app does not have to open its window again, and
the focused control keeps the focus.

```rust
let t = if s.dark { Theme::dark() } else { Theme::light() };

button(s, &t, "theme", "Dark theme", ButtonKind::Outlined, true, |s| s.dark = !s.dark);
```

![A window in the light theme, the light theme with a light title bar and the dark theme, in Jewel on the left and in Ruwel on the right](img/theme-switch.png)

*One window whose theme changes while it is open: Jewel on the left, Ruwel on the right.*

If you change values of a theme that is already on screen, call `Theme::touch` after it, or parts of
the window that Ruwel reuses keep the old values. `change_tokens` does this for you.

A new theme has English texts again. If your app translates them, see [the next section](#translating-ruwels-texts).

Two tests check a change of theme:

- The parity scenario `scenarios/theme_switch/switch.json` changes the theme of one window with the
  mouse and with the keyboard. It compares the pixels with Jewel's after each change.
- `each_page_follows_the_theme` (`showcase/src/showcase/mod.rs`) opens each page of the showcase in the
  light theme and changes it to the two others and back. Each time, the page must have the same pixels as
  a page that had this theme from the start. The page Memory and CPU is left out, because its numbers
  change all the time.

## Translating Ruwel's texts

Some components have texts of their own, such as Cut in a text field's menu, or "Close tab", which only a screen reader says.
They are in `Theme::texts`, in English. To translate them, give `Theme::with_texts` your own:

```rust
use ruwel::theme::{Texts, Theme};

fn theme(dark: bool) -> Theme {
    let italian = Texts { cut: "Taglia".into(), copy: "Copia".into(), ..Texts::default() };
    if dark { Theme::dark() } else { Theme::light() }.with_texts(italian)
}
```

![The showcase's Text fields page: the text menu of a field has Taglia, Copia, Incolla and Seleziona tutto](img/theme-texts.png)

![The same page in the dark theme](img/theme-texts-dark.png)

Every theme that you make starts with the English texts, so call `with_texts` on each one, and not only on the first. You can do
this in the view: the same theme with the same texts has the same generation, so the parts of the window that Ruwel reuses are not
built again.

`Texts` has these fields. A text that you leave out stays in English.

| Fields | Where |
| --- | --- |
| `cut`, `copy`, `paste`, `select_all`, `copy_as_markdown` | the menus of text fields and of texts that people can select |
| `banner_more` | the link of a banner for the actions that it doesn't show |
| `banner_information`, `banner_success`, `banner_warning`, `banner_error` | a banner's icon, for a screen reader |
| `search_placeholder` | an empty search field, if you set no placeholder |
| `search_history`, `search_clear` | the search field's buttons, for a screen reader |
| `close_tab` | the button that closes a tab, for a screen reader |
| `show_menu` | the arrow of a split button, for a screen reader |
| `expand`, `collapse` | the arrow of a tree's node, for a screen reader |
| `alert_note`, `alert_tip`, `alert_important`, `alert_warning`, `alert_caution` | the title of a Markdown alert |

`rune-intui/test/tests/texts.rs` shows every one of these components in a window, and checks that no English text is left after a
change of theme. The showcase's Text fields page has a checkbox that puts the texts in Italian, on every page.

### The parts of `ruwel-app`

Their texts are in `Texts::app`, with a struct for each part:

```rust
use ruwel::theme::{AboutTexts, AppTexts, NotificationTexts, Plural, ShortcutFieldTexts, TaskTexts, Texts};

let about = AboutTexts { title: "Informazioni su {app}".into(), close: "Chiudi".into(), copy_and_close: "Copia e chiudi".into() };
let tasks = TaskTexts {
    cancel: "Annulla {task}".into(),
    indicator_more: Plural {
        one: Some("Attività in background: {task}, e un'altra".into()),
        ..Plural::new("Attività in background: {task}, e altre {count}")
    },
    ..TaskTexts::default()
};
let notifications = NotificationTexts { clear_all: "Cancella tutto".into(), yesterday: "Ieri alle {time}".into(), ..NotificationTexts::default() };
let shortcut_field = ShortcutFieldTexts { placeholder: "Premi una scorciatoia".into(), ..ShortcutFieldTexts::default() };
let texts = Texts { app: AppTexts { language: "it".into(), about, tasks, notifications, shortcut_field, ..AppTexts::default() }.into(), ..Texts::default() };
```

![The About dialog of the showcase in Italian: Informazioni su Ruwel showcase, Chiudi, Copia e chiudi](img/app-texts.png)

![The same dialog in the dark theme](img/app-texts-dark.png)

- **A word in braces is a place for a value**, such as `{app}` for the name of the app. The comment of each field says which ones it
  has. Put them in the order that your language needs. Braces with any other word show as they are.
- **A text with a count is a `Plural`.** It has a form for each plural category of [CLDR](https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html).
  English uses `one` and `other`, and Polish also `few` and `many`. For a form that you leave out, `other` shows.
- **`language`** chooses the form, and how a number or a date looks. Rune's `rune-i18n` has the rules. The default is `en-GB`, because
  Ruwel always wrote a date as "1 Mar 2026". For American dates, such as "Mar 1, 2026", use `en-US`. Whether a time has 12 or 24 hours
  is the choice of the user in the settings of the computer, in every language.
- **Some texts are not for the view.** `notifications::poll` tells a screen reader about new notifications, so it takes the texts too.
  Give it the same ones as the theme.

| Part | Texts |
| --- | --- |
| `about` | the title and the buttons of [the About dialog](about.md). The report in it stays in English |
| `tasks` | the indicator and the list of the [background tasks](background-tasks.md) |
| `notifications` | the balloons, their menu, and the panel of the [notifications](notifications.md), and what a screen reader says about them |
| `command_palette` | the field, the list and the checkbox of the [command palette](actions.md#the-command-palette) |
| `shortcut_field` | the [shortcut field](actions.md#the-shortcut-field) and its menu |
| `keymap_page` | the buttons, the fields and the warnings of the [keymap page](actions.md#the-keymap-page) |
| `log_viewer` | the filters, the button and the hints of the [log viewer](logs.md#the-log-viewer). A record shows as it is in the file |
| `profiler` | the buttons, the sentences and the names in the panel of the [profiler](profiler.md) |
| `usage` | the text and the tooltip of [memory and CPU](usage.md) in the status bar, and the units |
| `settings` | the buttons, the search and the messages of the [settings dialog](settings.md) |
| `registry` | the same for the page with all flags, the [registry](feature-flags.md#the-registry) |
| `flags` | what both say about a value: what it must be, and when a change acts |
| `safe_mode` | the banner of [safe mode](safe-mode.md#the-banner) |
| `updates` | the dialog and the banner about a [new version](updates.md) |
| `update_errors` | why a check or an installation failed |
| `bug_report` | the [bug report dialog](bug-report.md), and the banners about a crash and a report that was not sent |
| `bug_report_errors` | why a file was not attached, or a report not made, saved or sent |
| `screenshot` | the step of that dialog that [draws on a screenshot](bug-report.md#add-a-screenshot) |
| `internal_error` | the notification and the page after an [internal error](internal-errors.md) |

Two things about shortcuts stay in English:

- **The names of the keys**, such as "Ctrl" or "Esc", because Rune writes them. Only the menu of the shortcut field has names of its own, on
  macOS, where the field shows signs.
- **The reason why a line of the saved keymap can't be read**, because a part of these reasons comes from Rune. The sentence around it is
  `unreadable_line`.

The titles and the groups of the actions come from the app.

## How Ruwel's tokens are checked against Jewel

```mermaid
flowchart LR
  J[Jewel 0.45<br/>IntUiTheme] -->|./gradlew dumpStyling| D[out/jewel/styling_*.json]
  D -->|Gradle test:<br/>must be equal| C[parity/jewel_styling/styling_*.json<br/>committed copy]
  R[Ruwel Theme<br/>theme/*.rs] -->|Theme::tokens| T[key → value]
  C -->|cargo test| X{compare}
  D -->|run_parity.sh| X
  T --> X
  A[parity/allowed/shared.json<br/>tokens entries] --> X
```

1. The Jewel oracle dumps every styling value of the three themes as flat keys, such as
   `button.default.colors.backgroundHovered` (`jewel-oracle/src/main/kotlin/styling/StylingDump.kt`).
2. Each Ruwel field has the dump key of the same value: the field path in camelCase. So
   `t.button.default.colors.background_hovered` is `button.default.colors.backgroundHovered`. The
   `tokens!` macro in `theme/tokens.rs` gives every style struct this mapping, and
   `Theme::tokens()` lists every key and value.
3. `theme/compare.rs` lists every key where the two lists differ. The comparator
   (`parity/src/bin/parity.rs`, `token_checks`) fails on each one: a dump key with no Ruwel token, a Ruwel
   token with no dump key, and a different value unless an allowed difference records it.
4. `cargo test` runs the same check on the committed copy in `parity/jewel_styling/`, so it runs
   without Gradle. The parity run (`run_parity.sh`) runs it on a fresh dump, and also fails if the
   committed copy differs from the fresh dump. The oracle's Gradle test
   `committedCopyMatchesAFreshDump` checks the same, and runs every night on Linux.

Colours are compared as `#RRGGBBAA` and numbers to 1e-4.

### How the use of each value is checked

A value that no component reads would do nothing when an app changes it. The test
`every_value_of_a_theme_is_drawn` (`parity/src/theme_use.rs`) finds such values. It plays every parity
fixture in changed themes, without a window:

1. Every colour gets a colour of its own. A colour that a frame draws is used, even if its default is
   equal to the default of another value.
2. The other values change together, then in smaller groups, until the test knows which value changes a
   frame. The test's own fixture with styles is also drawn with the colours of step 1, because a border
   that has the colour of its background does not show its width.

`parity/theme_not_drawn.json` lists the values that nothing draws, each with the reason. A name that ends
with `*` stands for every value whose key starts so. The test fails for a value that is missing there,
and for an entry with a value that is drawn. It takes minutes, so the nightly run has it:

```sh
cd rune-intui && cargo test -p ruwel-parity --bin rune-intui -- --ignored every_value_of_a_theme
```

### When Jewel changes

Update the committed copy, then make the Ruwel tokens match:

```sh
cd jewel-oracle && ./gradlew dumpStyling -PoutDir=../parity/jewel_styling
cd ../rune-intui && cargo test
```

### Recording a difference

If Ruwel must differ from Jewel, add a `tokens` entry to `parity/allowed/shared.json`. The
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
difference needs fails as stale. The format is the same as for the other checks (see "Allowed differences" in
[PARITY_HARNESS.md](PARITY_HARNESS.md)).

## Values that are not in the dump

- **The palette.** The dump has the colours the palette resolves to, not the palette itself.
  `theme/palette.rs` is a copy of Jewel's generated `DefaultColorPalette.Light` and `.Dark`.
- **`extras.text_selection_background`.** Jewel standalone keeps Compose's default selection
  colours; Ruwel uses a palette blue. It is not compared with Jewel yet.
- **`extras.skeleton`.** Jewel has no skeleton. The values are Ruwel's own (see
  [skeleton-loading.md](skeleton-loading.md#specification)).
- **`texts`.** The components' own texts, which are not a style.

Checkboxes and radio buttons draw Jewel's SVG icons through the theme's icon data
(`icons::theme_data`, see `docs/icons.md`), so their colours and geometry come from the icons and
the Int UI icon palette, not from theme values. The `checkboxes` and `radios` parity fixtures
compare them with Jewel's pixels.

## The font

Ruwel draws its text with the Inter faces that Jewel's Int UI standalone ships
(`fonts/inter/*.ttf` in its JAR), not with the Inter that Rune bundles. The two are different
releases: Jewel's is Inter 4.000 and Rune's is 4.001. Their advances are the same, but 4.001 lacks
some of 4.000's kerning pairs. "Settings" at Inter 13, for example, is 50.09 points wide in Rune's
Inter and 49.78 in Jewel's, which is a device pixel wider at 2x: enough to move every control to its
right.

`tools/embed_assets.py` copies the faces that Ruwel uses from the Jewel JAR that `setup.sh` fetches to
`rune-intui/embedded/fonts/`. `ruwel::fonts` holds them as `JEWEL_INTER`. An
app gets them, and the JetBrains Mono of the editor, from `ruwel::fonts::app`, unless its `AppSpec`
has `fonts` of its own. Headless runtimes, in the parity run and in the tests, come from
`ruwel::fonts::runtime`. Rune's text measuring follows the last text system made in the process, so
a runtime with Rune's built-in fonts would change the others' measurements. A test in
`rune-intui/src/ruwel/fonts.rs` checks that "Settings" is 100 device pixels at Inter 13 and 2x, as
Compose draws it.

## Typography

`theme.typography` holds Jewel's `JewelTheme.typography`: the H0 to H4 headings, the label,
regular, medium and small styles, and the editor and console styles. Each is a Ruwel `TextStyle`;
`to_rune()` gives the style for a Rune text, and `ruwel::wrapping::wrapping_text(style, scale, ..)`
a text that wraps with Compose's line spacing:

```rust
text("Settings").font(t.typography.h1_text_style.to_rune()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)
wrapping_text(&t.typography.small, scale, description)
```

### What the typography page shows

The showcase's Typography page is Jewel's: a row per style, with the style's name in a 64-point
column in the info colour, aligned to its end, beside a sample in that style. The name and the
sample sit on the same first baseline (`row().items_baseline()`, #556). A divider follows, then an
info text. The Long text checkbox swaps the samples for a paragraph that wraps.

![The typography page: the H0 to H4, Label, Regular, Medium, Small, Editor and Console styles, and Info, each with its name on the left](img/typography.png)

### Where Ruwel differs from Jewel

Each sample is as wide as Jewel's: as wide as its text, or as wide as the row when it wraps, and
each style's first baseline is Compose's, for one line and for several (`El::first_baselines`,
#595), and so is its height: one line takes Skia's single line in layout (`El::one_line_height`),
and the margins make several lines Compose's, so five lines of H1 are 278 px at 2x, as in Jewel.
The glyphs are on Jewel's rows in every style: the margin above a wrapping text takes off what
Rune's line puts over the font's ascent. Ruwel knows the metrics of Inter and JetBrains Mono, so
all of this holds for both: three lines of Editor are 53.5 points, as in Jewel.

### How typography is tested

The `typography` parity fixture is the page, without its scrolling container, in a window tall
enough for the long text. The parity run compares its tree and pixels with Jewel's. Its scenario,
`long_text`, clicks the Long text checkbox, captures the wrapped page on both sides, then clicks it
again and captures the short page.

## Rune adjustments

Compose trims the leading above a text's first line and below its last line (its default
`LineHeightStyle` uses `Trim.Both`). So one line of Inter takes only its ascent and descent,
`size x (1984 + 494) / 2048`, rounded to whole device pixels: 15.73 dp for Inter 13 (16 px at 1x,
31 px at 2x) and 14.52 dp for Inter 12 (15 px at 1x, 29 px at 2x).

Rune does the same trim when a text asks for it with `El::text_box_trim`. `rune-line-trim.patch` rounds
its height as Compose does (anomalyco/rune#107, see [RUNE_PATCHES.md](RUNE_PATCHES.md)).
`TextStyle::to_rune()` gives Rune the theme's line height, and every Ruwel text asks for the trim
and for whole device pixels (`.rounded_lines().text_box_trim(rune::TextBoxTrim::Both)`). The first baseline then sits one
ascent below the text's top, as in Compose. Ruwel's texts also ask for
`.text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)`: a larger run, a
taller fallback font or an inline image then stays inside the text.

Rune trims to the font's unrounded ascent and descent and rounds the result to the nearest device
pixel, as Skia does. A theme test lays out one line of Inter 13 and of Inter 12 at 1x, 1.25x, 1.5x,
1.75x, 2x, 2.5x and 3x, and each is Compose's height (`ComposeLines::single`). With the shim, Inter
12 was a pixel taller at 1.25x, 1.75x and 2.5x. For JetBrains Mono, whose metrics Ruwel does not
know, Rune trims from the font's own ascent and descent.

Text that wraps onto several lines is laid out by `wrapping::wrapping_text`, which takes the scale.
A word that is too long for its line breaks where the line ends, as in Compose.
Compose doesn't space those lines by the style's line height: Skia rounds each line to whole device
pixels, from the font's metrics scaled to the line height, and the line that starts every line is
scaled by the font's height rounded to whole pixels first (`TextStyle::compose_lines` cites the Skia
code). Inter 13 on a 17 sp line is 32, 35, …, 35 and 34 px at 2x, so lines are 17.5 dp apart, not 17,
and five lines are 85.5 dp; Inter 12 on 15 is 29, 30 and 30 px, so three lines of `InfoText` are
44.5 dp. Rune's trim cannot give these heights, because Rune spaces every line by one line height.
So `wrapping_text` does not trim. It gives Rune the middle line as its line height and takes the
rest off with negative margins, half above, rounded down to whole pixels, which puts the glyphs on
Jewel's pixel rows (#331).

With the line box right, Compose and Rune place the baseline at the same height, so no constant
moves the text. An earlier `BASELINE_SHIM` of 0.5 pt only made up for a line box 0.5 pt too tall
at 2x, and was removed.

The tokens keep Jewel's line heights (17 sp, 15 sp and so on), so the comparison stays exact.
