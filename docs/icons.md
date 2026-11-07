# Icons

Ruwel draws IntelliJ Platform icons from the official icons JAR, the same files Jewel and the IDE
use. This page covers how to show an icon and which file Ruwel reads for it.

## Show an icon

Each window needs one `Icons` value. Create it in the app's setup function, when the window
starts:

```rust
let icons = Icons::new(waker); // in AppSpec::setup
```

To show an icon, call `icon` with four values: the icon's new-UI path, whether the theme is dark,
the size in points, and the window's scale:

```rust
icons.icon("expui/general/settings.svg", theme.dark, 16.0, cx.env().scale)
```

`icon` returns an element that is `size` points wide and high. The element is empty while Ruwel
decodes the icon. It also stays empty when the JAR has no file for the request.

## Which file Ruwel reads

A path names the light, 1x icon. Ruwel picks the right file for the request in the same order as
IntelliJ:

| Request | Files tried, in order |
| --- | --- |
| Light, 1x | `settings.svg`, `settings@2x.svg` |
| Light, HiDPI | `settings@2x.svg`, `settings.svg` |
| Dark, 1x | `settings_dark.svg`, `settings_dark@2x.svg`, `settings@2x_dark.svg`, then the light files |
| Dark, HiDPI | `settings@2x_dark.svg`, `settings_dark@2x.svg`, `settings_dark.svg`, then the light files |

Any display scale other than 1 counts as HiDPI. When an icon has no dark file, the dark theme
shows the light one.

### Size variants

Some icons have a second drawing for a larger size. For example, `settings@20x20.svg` is the
settings icon drawn for 20 points, with strokes that fit that size. IntelliJ uses these in
toolbars. To use one, call `icon_sized`:

```rust
icons.icon_sized("expui/general/settings.svg", theme.dark, 20.0, scale)
```

The showcase's Icons page shows the difference. On each row, the third icon is the size variant;
the second is the 16 point drawing scaled to 20 points. The grey text under each icon is the file
Ruwel read.

| Light | Dark |
| --- | --- |
| ![The showcase's Icons page, light theme](img/icons-light.png) | ![The showcase's Icons page, dark theme](img/icons-dark.png) |

`icon_sized` tries the size variant first (and its dark version in the dark theme). If the JAR
has no variant for that size, it scales the icon, as `icon` does. `icon` never uses size variants,
so it draws what Jewel draws.

## Patch an icon's colours

An `SvgPatcher` rewrites attributes of an SVG icon before Ruwel draws it. Build one, then call
`icon_patched` instead of `icon`:

```rust
let blue = SvgPatcher::new().replace_if_matches("fill", "#6C707E", "#3574F0");
icons.icon_patched("expui/general/settings.svg", theme.is_dark, 16.0, scale, &blue)
```

A patcher is a list of operations. Ruwel applies them in order to every element of the SVG:

| Operation | What it does to an element |
| --- | --- |
| `replace(name, value)` | Rewrites the attribute if the element has it. It never adds one, so an element that inherits the attribute keeps inheriting it. |
| `replace_if_matches(name, expected, value)` | Rewrites it only if its value matches `expected`. |
| `replace_unless_matches(name, expected, value)` | Rewrites it only if its value does not match `expected`. |
| `remove(name)` | Deletes the attribute. |
| `remove_if_matches(name, expected)`, `remove_unless_matches(name, expected)` | Delete it only if its value matches, or does not match, `expected`. |
| `add(name, value)` | Writes the attribute if the element does not have it. |
| `set(name, value)` | Does the same as `add`, as in the IntelliJ Platform. It does not overwrite a value. |

Colour attributes such as `fill` and `stroke` compare as colours: `#fff` matches `#FFFFFF`, and
any alpha is ignored. Other values, such as `url(#Gradient)`, must match exactly. A colour with
alpha, such as `#3574F080`, is written as two attributes: `fill="#3574f0"` and
`fill-opacity="0.5019608"`. `combine_with` joins two patchers; the first one's operations run
first. Patchers apply to SVG icons only. Bitmaps are drawn as they are.

`filter(path, ...)` records operations for one part of the SVG, but Ruwel does not apply them.
The IntelliJ Platform does not apply them either, and it does not define which elements a
filter path selects.

The showcase's Icon patching page draws `settings.svg` through each kind of operation:

| Light | Dark |
| --- | --- |
| ![The showcase's Icon patching page, light theme](img/icon-patching-light.png) | ![The showcase's Icon patching page, dark theme](img/icon-patching-dark.png) |

## Lay out an icon

An `IconLayout` gives an icon margins and a scale before Ruwel draws it, as the layout modifiers
of the new icon API do. Build one, then call `icon_laid_out`:

```rust
let layout = IconLayout::new().margin(Dp(2.0), Dp(1.0), Dp(3.0), Px(4));
icons.icon_laid_out("expui/general/settings.svg", theme.is_dark, &layout, None, scale)
```

The icon takes the space of its image plus its margins. Its image size is the SVG's own size,
16 pt when the SVG has none, times its scale:

| Modifier | What it does |
| --- | --- |
| `margin(left, top, right, bottom)` | Adds space around the image. A margin is in points (`Dp`) or device pixels (`Px`). |
| `scale(IconScale::Factor(f))` | Draws the image `f` times its size. |
| `scale(IconScale::FitArea { width, height, relative })` | The icon takes the area; the image grows or shrinks to the largest size that fits it, keeping its proportions. |
| `scale(IconScale::FillArea { width, height, relative })` | The icon takes the area. The image is scaled as the IntelliJ Platform computes it, which shrinks it instead of filling the area (see `docs/JEWEL_FINDINGS.md`). |
| `align(...)` | Has no effect on a single icon, as in the platform: an icon moves within a slot, and only layered icons have slots. |

With `relative`, the area also grows with a scale passed to the whole icon. The fourth argument
of `icon_laid_out` is that scale: like `Icon(scale = ...)` in Jewel, it multiplies the image and
the margins.

Ruwel measures in device pixels and rounds each length as the platform does, half up. At 1.5x, a
1 pt margin is 1.5 px and rounds to 2 px, so the icon lands on the same pixels as in the IDE.

The showcase's Icon layout page draws `settings.svg` through each modifier. A frame shows the
space the icon takes:

| Light | Dark |
| --- | --- |
| ![The showcase's Icon layout page, light theme](img/icon-layout-light.png) | ![The showcase's Icon layout page, dark theme](img/icon-layout-dark.png) |

## Fade and tint an icon

`IconLayout` also carries an icon's alpha and tint, as the new icon API's `alpha` and
`colorFilter(ColorFilter.tint(color, blendMode))` modifiers do:

```rust
let red = IconLayout::new().tint(Tint::hex("#DB3B4B", BlendMode::Color).unwrap());
icons.icon_laid_out("expui/nodes/class.svg", theme.is_dark, &red, None, scale)
```

The tint colour blends with each pixel of the icon in one of six modes, then the alpha multiplies
the result:

| Mode | What the icon keeps, and what it takes from the tint |
| --- | --- |
| `SrcIn` | Keeps its shape and takes the tint's colour. |
| `Hue` | Keeps its saturation and luminosity and takes the tint's hue. |
| `Saturation` | Keeps its hue and luminosity and takes the tint's saturation. |
| `Luminosity` | Keeps its hue and saturation and takes the tint's luminosity. |
| `Color` | Keeps its luminosity and takes the tint's hue and saturation. |
| `Multiply` | Multiplies its colours by the tint's. |

Ruwel uses the formulas Skia uses when Jewel draws the icon. In every mode but `SrcIn`, Skia also
blends the tint into the transparent pixels around the icon, so the icon's whole box takes the
tint colour. Ruwel does the same; the IntelliJ Platform's Swing renderer does not (see
`docs/JEWEL_FINDINGS.md`).

The showcase's Icon paint page draws `class.svg` faded and in each blend mode:

| Light | Dark |
| --- | --- |
| ![The showcase's Icon paint page, light theme](img/icon-paint-light.png) | ![The showcase's Icon paint page, dark theme](img/icon-paint-dark.png) |

## Draw icons as the theme does

A theme can change icons in two ways: it can replace an icon's path with another, and it can
recolour icons with its palette. Jewel calls both the theme's icon data. Ruwel has Int UI's
(`INT_UI_LIGHT` and `INT_UI_DARK`). To draw an icon through it, call `icon_themed` with the
theme's `IconHints`:

```rust
let hints = IconHints::int_ui(theme.is_dark);
icons.icon_themed("com/intellij/ide/ui/laf/icons/intellij/checkBox.svg", &hints, 24.0, scale)
```

Ruwel applies the hints as Jewel's standalone theme does:

1. **Path override.** If the theme overrides the path, Ruwel reads the replacement file instead.
   Int UI sends the old checkbox and radio paths (`laf/icons/intellij/` in light,
   `laf/icons/darcula/` in dark) to the new UI's files under `themes/expUI/icons/dark/`.
2. **Palette.** The original path decides how the file is recoloured:
   - Checkbox and radio icons are recoloured by the `id` of each element. An element with the id
     `Checkbox.Background.Default_Checkbox.Border.Default` gets the theme's colour for the first
     key as its fill and for the second as its stroke.
   - The tree arrows (`treeCollapsed.svg`, `treeExpanded.svg`) and all other icons are recoloured
     by colour. A palette entry such as `Actions.Red` replaces IntelliJ's default red (`#DB5860`
     in light, `#C75450` in dark) wherever an icon uses it.

Int UI light recolours the checkbox and radio files with its light palette. Int UI dark declares
no palette, so the dark files keep their own colours. The showcase's Theme icons page shows both:

| Light | Dark |
| --- | --- |
| ![The showcase's Theme icons page, light theme](img/theme-icons-light.png) | ![The showcase's Theme icons page, dark theme](img/theme-icons-dark.png) |

Ruwel's `checkbox` and `radio` components draw these icons. Like Jewel's painter, they add
suffixes to the theme's icon path for the control's state and try the files in Jewel's order:
`Selected`, then `Focused`, `Pressed`, `Hovered` or `Disabled`. A focused checked checkbox tries
`checkBoxSelectedFocused.svg`, then `checkBoxSelected.svg`, `checkBoxFocused.svg` and
`checkBox.svg`. There are no hovered or pressed files, so those states draw the icon at rest, as
in Jewel. Both components take the window's `Icons` and scale:

```rust
checkbox(s, theme, icons, cx.env().scale, "updates", "Check for updates", checked, true, toggle)
```

For another theme, describe its icon data in a `ThemeIconData` and build the hints with
`IconHints::new(dark, &data, &palette)`. Palette values are colour names from the theme's palette
(`Gray14`, `Blue4`) or hex colours (`#RRGGBBAA`).

## Where icons come from

`Icons::new` reads from two places, in this order:

1. **Embedded icons.** The build copies every icon listed in `rune-intui/icons.txt` into the
   program, together with its variant files, and every file listed in
   `rune-intui/jewel-icons.txt` from Jewel's Int UI standalone JAR (the checkbox and radio icons).
   These icons work on every target, the web included. To embed another icon, add its path to the
   file for its JAR.
2. **The icons JAR.** On desktop, Ruwel reads every other icon from the JAR that `setup.sh`
   downloads.

To read from other places, implement `IconSource` and pass your sources to
`Icons::with_sources`.

## Caching

Each request is resolved and rasterized once. Asking again with the same path, theme, size,
scale, patcher and theme hints reuses the result, even when the file is missing. A change to any
of them is a new request, so changing the theme recolours a themed icon, and moving the window to
another display shows the right file.

## Differences from Jewel

Jewel's standalone renderer reads only the `_dark` file, fails when it is missing, and never
uses `@2x` or size variants. Ruwel follows the IntelliJ Platform instead (`ImageDescriptor.kt`,
at the revision of the pinned icons JAR, 263.7307.200).

## How icon rendering is tested

The `icons` parity fixture draws five requests in a light row and a dark row. Its Rune side is
`rune-intui/src/fixtures/icons.rs`, and its Jewel side is `jewel-oracle/.../IconsFixture.kt`.

- **Against Jewel.** Jewel is the oracle for the 16 point cells, which read only the base file
  and its `_dark` sibling. The parity run compares them with Jewel's own rendering.
- **Against the expected files.** Jewel cannot check `@2x` files or size variants. For those
  cells, the fixture's `reference` scene draws the file that each request should read, as
  written out from IntelliJ's rules. `rune-intui/tests/icons_render.rs` renders both scenes at 1x
  and at 2x and checks that every cell matches its expected file pixel for pixel.
- **Patching.** Two more rows draw `settings.svg` through five patchers, in light and dark. Jewel
  applies the same operations, so the parity run compares these cells with Jewel. The rendering
  test also checks that each patch changes the icon, except the light-only `replace` in the dark
  row, which must leave it exactly as it was. The patcher's own rules are unit tests in
  `rune-intui/src/ruwel/icons/patch.rs`.
- **Checkboxes and radio buttons.** The `checkboxes` and `radios` fixtures compare the
  components with Jewel's `CheckboxRow` and `RadioButtonRow`. The comparator judges each control's
  glyph, the cell of Jewel's `checkboxSize` or `radioButtonSize` at the start of the row, by the
  image rule, and its label by the text rule.
- **Layout.** A row draws `settings.svg` through a margin, a factor, a fit area, a fill area, a
  scale of the whole icon, and an align. Jewel's new-API `Icon` draws the same cells, so the parity
  run compares their sizes in the tree and their pixels. The rendering test also checks, at 1.25x
  and 1.5x, that each image lands in the box worked out by hand from the platform's rules. The
  arithmetic is unit-tested in `rune-intui/src/ruwel/icons/layout.rs`.
- **Paint.** Two rows, light and dark, draw `class.svg` at alpha 0.5 and with a red tint in each
  blend mode. The parity run compares them with Jewel. The rendering test also checks two solid
  pixels of each cell against the colours Jewel draws there, and the blend formulas are unit-tested
  in `rune-intui/src/ruwel/icons/paint.rs`.
- **Theme icon data.** The last two rows draw checkbox and radio icons through Int UI's hints,
  light and dark. Jewel draws the same paths through its classic `Icon(key)`, which applies the
  same icon data, so the parity run compares them. The rendering test checks the light palette's
  colours and the dark files' own colours. The fixture's `theme-switch` scene draws one icon under
  three sets of hints through one cache, and the test checks that each draws its own colours. The
  hints' rules are unit tests in `rune-intui/src/ruwel/icons/theme_data.rs`.
- **The showcase's stroke is checked too.** The Icon patching page adds a stroke half a unit wide. The fixture's
  `showcase-stroke` scene draws that stroke next to a stroke one unit wide, and the rendering test
  checks that the showcase's stroke is the thinner of the two. Only Ruwel renders this scene, so
  the parity run does not compare it with Jewel.
