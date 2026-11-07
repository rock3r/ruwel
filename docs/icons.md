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

## Where icons come from

`Icons::new` reads from two places, in this order:

1. **Embedded icons.** The build copies every icon listed in `rune-intui/icons.txt` into the
   program, together with its variant files. These icons work on every target, the web included.
   To embed another icon, add its path to that file.
2. **The icons JAR.** On desktop, Ruwel reads every other icon from the JAR that `setup.sh`
   downloads.

To read from other places, implement `IconSource` and pass your sources to
`Icons::with_sources`.

## Caching

Each request is resolved and rasterized once. Asking again with the same path, theme, size,
scale and patcher reuses the result, even when the file is missing. A new theme, size, scale or
patcher is a new request, so changing the theme or moving the window to another display shows
the right file.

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
- **The showcase's stroke.** The Icon patching page adds a half-unit stroke. The fixture's
  `showcase-stroke` scene draws it beside a one-unit stroke, and the rendering test checks that
  it is thinner. Jewel does not render this scene.
