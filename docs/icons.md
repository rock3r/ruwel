# Icons

Ruwel draws IntelliJ Platform icons from the official icons JAR, the same files Jewel and the IDE
use. This page covers how to show an icon and which file Ruwel reads for it. How the icon code is
built, and why, is in [docs/ICONS_ARCHITECTURE.md](ICONS_ARCHITECTURE.md).

## Show an icon

Each window needs one `Icons` value, also for its dialogs. A clone shares the cache and the waker, so a closure can own one. Create
it in the app's setup function, when the window starts:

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

The table does not apply to an icon drawn with a stroke. Ruwel tries other files for it, and
[Draw an icon as an outline](#draw-an-icon-as-an-outline) lists them.

### Size variants

Some icons have a second drawing for a larger size. For example, `settings@20x20.svg` is the
settings icon drawn for 20 points, with strokes that fit that size. IntelliJ uses these in
toolbars. To use one, call `icon_sized`:

```rust
icons.icon_sized("expui/general/settings.svg", theme.dark, 20.0, scale)
```

The showcase's Icons page shows the difference. On the first two rows, the third icon is the size variant;
the second is the 16 point drawing scaled to 20 points. The grey text under each icon is the file
Ruwel read.

| Light | Dark |
| --- | --- |
| ![The showcase's Icons page, light theme](img/icons-light.png) | ![The showcase's Icons page, dark theme](img/icons-dark.png) |

`icon_sized` tries the size variant first (and its dark version in the dark theme). If the JAR
has no variant for that size, it scales the icon, as `icon` does. `icon` never uses size variants.
A [laid-out](#lay-out-an-icon) or [layered](#layer-an-icon) icon uses one on its own when an image
is drawn at exactly that size, as Jewel's new icon API does: `settings.svg` at a factor of 1.25 is
20 points, so Ruwel reads `settings@20x20.svg`. A stroked icon reads the stroke version of that
size, such as `run@20x20_stroke.svg`, when there is one next to `run@20x20.svg`.

`IconLayout::size_variants(policy)` changes this for a laid-out or layered icon:

| Policy | Which size variant an image reads |
| --- | --- |
| `SizeVariantPolicy::Exact` | The one of exactly the size it is drawn at. This is the default. |
| `SizeVariantPolicy::Fitting` | The largest one that is no larger than the size it is drawn at, scaled up to that size. At 24 points, `settings.svg` reads `settings@20x20.svg`. The variant must be larger than the icon's own file and have its proportions. Ruwel looks for 64 sizes at most, as the platform does. |
| `SizeVariantPolicy::None` | None: Ruwel always scales the icon's own file. |

The third row of the showcase's Icons page draws `settings.svg` with `None`, with `Fitting`, and with
the file of the other theme (see below).

### An icon on a background of its own

The theme decides whether an image reads its dark file. When the background does not follow the
theme, such as a dark bar in a light theme, choose the file with
`IconLayout::force_dark_variant()` or `IconLayout::force_light_variant()`:

```rust
let on_dark = IconLayout::new().force_dark_variant();
icons.icon_laid_out("expui/general/settings.svg", theme.is_dark, &on_dark, None, scale)
```

An icon without a dark file, and a stroked icon, reads its light file either way.

Both modifiers pass down from a row, column, box, nested icon or animation to the images inside it.
The innermost one wins.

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
| `set(name, value)` | Writes the attribute on every element, over any value it has. |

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
| `scale(IconScale::FitArea { width, height, relative, upscale, downscale })` | The image grows or shrinks to the largest size that fits the area, keeping its proportions. The icon takes the size of the image. With `upscale: false`, an image smaller than the area keeps its size, so the area is a maximum. With `downscale: false`, a larger one does, so the area is a minimum. |
| `scale(IconScale::FillArea { width, height, relative })` | The icon takes the area. The image grows or shrinks to the smallest size that covers it, keeping its proportions. It is centred, and Ruwel cuts what reaches past the area. |
| `align(...)` | Moves the image within its slot. A single icon's slot is its own space, so align moves the image only with uneven margins and a centre align. See [Layer an icon](#layer-an-icon). |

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

Each pixel keeps its own alpha, so the transparent pixels around the icon stay transparent. Jewel
and the IntelliJ Platform's Swing renderer paint the same colours.

### Tinted icons

Jewel's `Icon(key, contentDescription, tint = color)` has a short form in Ruwel, `Icons::of`. It
takes the icon's key and a `rune::Color`, and reads the scale from the window and the light or dark
variant from the theme, so the icon is never drawn at the wrong scale:

```rust
icons.of(AllIconsKeys::Actions::Refresh).size(24.0).tint(Color::WHITE).description("Refresh").view(cx, t)
```

As in Jewel, the tint is `ColorFilter.tint`: `SrcIn`, so each pixel takes the tint's colour and keeps
its own coverage, and a translucent tint fades the icon with it. Without `tint` the icon takes the
theme's icon colours, as Jewel's `Icon(key)` does. Without `description` it is decorative and hidden
from assistive technology, as with a null `contentDescription`. Where there is no `Cx`,
`Icons::icon_key_tinted(key, dark, size, scale, color)` draws the same icon.

![Tinted icons in the light and the dark theme: Refresh in white on a blue square, Settings in red at 24 points, Refresh in a half-transparent red, and Add untinted](img/tinted-icons.png)

The `tinted_icons` fixture (`rune-intui/parity/src/fixtures/tinted_icons.rs`, and
`jewel-oracle/src/main/kotlin/fixtures/TintedIconsFixture.kt`) compares these four icons with
Jewel's tinted `Icon`, in both themes (#539).

The showcase's Icon paint page draws `class.svg` faded and in each blend mode:

| Light | Dark |
| --- | --- |
| ![The showcase's Icon paint page, light theme](img/icon-paint-light.png) | ![The showcase's Icon paint page, dark theme](img/icon-paint-dark.png) |

## Draw an icon as an outline

`IconLayout::stroke(color)` draws an icon as an outline in one colour, as the new icon API's
`stroke(color)` modifier does. The colour is RGBA, with straight alpha:

```rust
const TEXT: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];
let outline = IconLayout::new().stroke(TEXT);
icons.icon_laid_out("expui/run/run.svg", theme.is_dark, &outline, None, scale)
```

A stroked icon reads its files in a different order:

1. In a layout, the stroke version of the size it is drawn at, then the plain file of that size. See
   [Size variants](#size-variants).
2. Its hand-drawn stroke variant, such as `run_stroke.svg` for `run.svg`. Only some icons have
   one, mostly the run and debug actions.
3. When the icon has no such variant, Ruwel tries its light files, in the same order as the light
   rows of the table in [Which file Ruwel reads](#which-file-ruwel-reads).

A stroked icon reads light files in the dark theme too. The stroke colours are defined for the
light files, so the stroke colour comes from the theme instead of the file.

Ruwel then patches the SVG, after any patcher of your own:

- In a stroke variant, which is drawn in white, white becomes the stroke colour. Opaque white
  changes nothing.
- In any other file, the icon's light background colours, such as `#E7EFFD`, become transparent.
  Its foreground colours, such as the grey `#6C707E` and the blue `#3574F0`, become the stroke
  colour. Colours that are in neither list keep their own colour. The lists are the IntelliJ
  Platform's (`StrokePatcher.kt`), and Ruwel copies them in
  `rune-intui/src/ruwel/icons/stroke.rs`.

A stroke on a row, column, box or nested icon passes down to the images inside it, as a tint does.
It works with `alpha` and `tint`, which apply to the outline.

The showcase's Icon stroke page draws four icons as they are and stroked in the theme's text
colour:

| Light | Dark |
| --- | --- |
| ![The showcase's Icon stroke page, light theme](img/icon-stroke-light.png) | ![The showcase's Icon stroke page, dark theme](img/icon-stroke-dark.png) |

## Layer an icon

An icon can be made of several layers, as an icon built with the new icon API's designer. Pass
the layers to `icon_layered`:

```rust
let half = || IconLayout::new().scale(IconScale::Factor(0.5));
let bottom_right = IconAlign { vertical: Vertical::Bottom, horizontal: Horizontal::Right };
let layers = vec![
    IconLayer::image("expui/general/settings.svg", IconLayout::new()),
    IconLayer::image("expui/nodes/class.svg", half().align(bottom_right)),
];
icons.icon_layered(&layers, theme.is_dark, None, scale)
```

Each layer has an `IconLayout`, with the modifiers described in [Lay out an icon](#lay-out-an-icon):

| Layer | What it does |
| --- | --- |
| `IconLayer::image(path, layout)` | Draws an icon file. |
| `IconLayer::row(layout, children)` | Places its children side by side. It is as wide as their widths added up and as high as the highest. |
| `IconLayer::column(layout, children)` | Places its children one under another. It is as high as their heights added up and as wide as the widest. |
| `IconLayer::boxed(layout, children)` | Stacks its children. It is as big as the largest. |
| `IconLayer::spacer(layout)` | Takes 1 pt square in a row or column, and draws nothing. |
| `IconLayer::icon(layout, layers)` | Draws another layered icon, measured as a whole. |

The icon is as big as its largest top-level layer. Each layer is drawn in a slot, and its
`align` moves it within that slot:

- Every top-level layer gets a slot the size of the whole icon. That is how a small layer sits
  in a corner of a larger one.
- A row gives each child a slot as high as the row. Each child starts where the previous one
  ends, so only the vertical align has an effect.
- A column gives each child a slot as wide as the column, so only the horizontal align has an
  effect.
- A box gives each child a slot the size of the whole box, so both aligns have an effect.

A scale on a row, column, box or nested icon also scales everything inside it. Ruwel cuts every
layer at the icon's edge, as the platform does. A tint on a row, column, box or nested icon passes
down to the images inside it unless they have their own. The alpha of a nested icon multiplies the
alpha of everything inside it. The alpha of a row, column or box does not pass down.

The showcase's Icon layers page draws a few layered icons at 1.5x:

| Light | Dark |
| --- | --- |
| ![The showcase's Icon layers page, light theme](img/icon-layers-light.png) | ![The showcase's Icon layers page, dark theme](img/icon-layers-dark.png) |

## Add shapes and badges

A layer can be a filled circle or rectangle. A badge is a shape in a corner of the icon, with a
gap around it so that it stands apart from the image under it:

```rust
const RED: [u8; 4] = [0xDB, 0x3B, 0x4B, 0xFF];
let layers = vec![
    IconLayer::image("expui/general/settings.svg", IconLayout::new()),
    IconLayer::default_badge(RED),
];
icons.icon_layered(&layers, theme.is_dark, None, scale)
```

| Layer | What it does |
| --- | --- |
| `IconLayer::shape(color, shape, layout)` | Fills `IconShape::circle(radius)` or `IconShape::rectangle(width, height)` with `color`. |
| `IconLayer::badge(color, shape, align, cutout, layout)` | A shape with `align` and a cutout of `cutout`. |
| `IconLayer::default_badge(color)` | The platform's default badge: a circle of radius 2.8 pt at the top right, with a 1.2 pt cutout. |

The colour is RGBA, with straight alpha. It stays the same in the light and dark themes.

A shape takes space and aligns like an image. Two modifiers work differently on a shape:

- `IconLayout::cutout(size)` clears the layers painted before the shape, `size` beyond its edge,
  and then the shape is filled. The clear goes down to whatever is behind the icon, such as the
  panel. Ruwel rounds the margin to whole pixels: a circle's radius grows by the rounded margin,
  and a rectangle grows by it on each side. A rectangle clears only when the margin is positive.
  An image with a cutout clears a rectangle around itself in the same way.
- A tint or alpha modifier does not change a shape, which is always painted in its own colour. A
  tint that a row, column, box or nested icon passes down does not reach it either.

Ruwel paints an icon with a shape or a cutout on the CPU, as one image the size of the icon, so that a
cutout can clear the layers under it. It caches the result per icon, theme and display scale.

The showcase's Icon shapes page draws a few badges at 1.5x:

| Light | Dark |
| --- | --- |
| ![The showcase's Icon shapes page, light theme](img/icon-shapes-light.png) | ![The showcase's Icon shapes page, dark theme](img/icon-shapes-dark.png) |

## Animate an icon

An animation is a layer that shows one frame at a time, as the new icon API's
`animation { frame(...) }` does. A frame stays for its duration in milliseconds, and it can fade
in before and fade out after:

```rust
let spinner = IconLayer::animation(IconLayout::new(), vec![
    AnimationFrame::new(600, vec![IconLayer::image("expui/run/run.svg", IconLayout::new())]),
    AnimationFrame::fading(300, 700, 300, vec![IconLayer::image("expui/run/stop.svg", IconLayout::new())]),
]);
icons.icon_layered(&[spinner], theme.is_dark, None, scale)
```

The animation moves on the window's frame clock. Pass that clock to the icons in the app's poll
hook, which Rune calls at the start of every frame:

```rust
poll: Some(|s, clock, tx| s.icons.poll(clock, tx)),
```

`poll` asks Rune to wake the window when the next step is due, and returns true when the window
should draw again. Without the hook, an animation stays on its first frame.

Ruwel moves an animation on as the IntelliJ Platform does (`AnimatedIconLayerRenderer`):

- Ruwel splits each frame into up to three steps: the fade in, the frame itself, and the fade
  out. When one of these lasts 0 ms, Ruwel leaves it out.
- The animation moves on only when it is drawn. A draw more than a step's duration after the step
  started shows the next step, which starts at that draw. A long pause moves the animation on by
  one step only.
- After each draw the animation asks for the next one: 50 ms later during a fade, and when the
  step ends otherwise. The platform moves on only when more than the step's duration has passed,
  so Ruwel asks for that draw 1 ms after the step ends.
- A fade's alpha follows half a cosine, so it starts and ends slowly.

The animated layer takes the space of its largest frame. The frame that shows is drawn in that
space, as the children of a box are. Ruwel keeps where each animation is by its frames, so two
animations with the same frames move together. An animation inside a frame that is not showing
takes its space but does not move on, because it is not drawn.

A fade reaches every layer in the frame, and each layer fades on its own, as in the platform. Where
two layers overlap in the middle of a fade, the overlap is less transparent than the rest.

## Show an icon that takes time to work out

A deferred icon shows a placeholder until its work is done, as the IntelliJ Platform's
`deferredIconDescriptor(placeholder) { ... }` does. Create it once, in the app's state, and draw it
as a layer:

```rust
let icon = DeferredIcon::new(Some(vec![placeholder]), || {
    // slow work, such as reading a file's contents
    vec![IconLayer::image("expui/nodes/class.svg", IconLayout::new())]
});
icons.icon_layered(&[IconLayer::deferred(&icon, IconLayout::new())], theme.is_dark, None, scale)
```

The first draw starts the work, once. On desktop the work runs on a thread of its own. The web has
no threads, so there the first draw queues the work and wakes the window, and the next poll runs
it. If the work panics, the icon keeps its placeholder. When the result is ready, `poll` returns true
in every window that drew the icon, and the next draw shows the result. The work runs once, even
when several windows share the icon. The app's poll hook must call `icons.poll`, as for
animations.

Until the work is done, the icon is drawn as a nested icon of its placeholder, at the
placeholder's size. Without a placeholder it draws nothing and takes no space. The result can be a
different size, so the layout can move when it arrives.

In a test or a snapshot, call `icon.finish_now()` first. It does the work on the calling thread, so the
picture does not depend on when a worker thread finishes.

A `DeferredIcon` made again in every draw would start its work again each time. Keep it in the
app's state, as the showcase does.

The showcase's Icon animation page draws two animations and a deferred icon. These images show
the page's first frame: the fading row is still at alpha 0, and the deferred icon shows its grey
circle.

| Light | Dark |
| --- | --- |
| ![The showcase's Icon animation page, light theme](img/icon-animation-light.png) | ![The showcase's Icon animation page, dark theme](img/icon-animation-dark.png) |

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

1. **Embedded icons.** Ruwel has every icon listed in `rune-intui/icons.txt` built in, together
   with its variant files, and every file listed in `rune-intui/jewel-icons.txt` from Jewel's Int UI
   standalone JAR (the checkbox and radio icons). The files are in `rune-intui/embedded/icons/`.
   These icons work on every target, the web included. To embed another icon, add its path to the
   list for its JAR. Then run `./setup.sh` and `python3 tools/embed_assets.py`. An icon that no
   source has leaves an empty place, and a debug build prints one warning about it.
2. **The icons JAR.** On desktop, Ruwel reads every other icon from the JAR that `setup.sh`
   downloads.

To read from other places, implement `IconSource` and pass your sources to
`Icons::with_sources`, or add them in front of the platform's with `Icons::with_app_sources`
(see [Add your app's icons](#add-your-apps-icons)).

## Name an icon with a key

Instead of a path, you can name a platform icon with a key, as Jewel's `AllIconsKeys` does.
`AllIconsKeys` has every key that Jewel has, with the same names:

```rust
use ruwel::icons::AllIconsKeys;
icons.icon_key(AllIconsKeys::General::Settings, theme.is_dark, 16.0, scale)
```

In a layered icon, `IconLayer::key(key, layout)` is the key's image:

```rust
IconLayer::key(AllIconsKeys::Actions::Execute, IconLayout::new())
```

A key holds two paths: one for the old UI and one for the new UI. `AllIconsKeys::Actions::Execute`
is `actions/execute.svg` in the old UI and `expui/run/run.svg` in the new UI. Ruwel draws the
new UI, so it reads the new-UI path. Which file it reads for that path follows
[Which file Ruwel reads](#which-file-ruwel-reads). `AllIconsKeys::ALL` lists every key by its
Jewel name, such as `"General.Settings"`.

`IconKey::path("app/logo.svg")` is a key with one path for both UIs, like Jewel's `PathIconKey`.
Use it for your own icons.

`tools/embed_assets.py` generates `AllIconsKeys` from the `AllIconsKeys.java` file in Jewel's `jewel-ui`
sources JAR. `setup.sh` builds that JAR from the same Jewel sources the oracle uses
(`docs/PROVENANCE.md`, section "Which Jewel"). A test checks that every key's new-UI path is in the
icons JAR. Two keys have no file there. `AllIconsKeys::Icon`, the product icon, is one, and Jewel
marks that key as deprecated. `AllIconsKeys::General::Home` (`expui/general/home.svg`), new in
Jewel 0.43, is the other: its icon came after the 263.7307.200 icons JAR that Ruwel pins.

Keys do not add icons to the web build. On the web, a key draws only when its new-UI path is in
`icons.txt`.

## Add your app's icons

An app can add its own icons in front of the platform's, from a folder or built into the program:

```rust
use ruwel::icons::{Bundle, Folder};

static APP_ICONS: &[(&str, &[u8])] = &[
    ("app/logo.svg", include_bytes!("icons/logo.svg")),
    ("app/logo_dark.svg", include_bytes!("icons/logo_dark.svg")),
];

let icons = Icons::with_app_sources(waker, vec![
    Box::new(Bundle::new(APP_ICONS)), // built into the program, works on the web
    Box::new(Folder::new("assets/icons")), // read from disk, desktop only
]);
icons.icon("app/logo.svg", theme.is_dark, 16.0, scale)
```

Ruwel reads an app icon in the same way as a platform icon. In the dark theme it reads
`logo_dark.svg` when the source has that file, and on a HiDPI display it reads `logo@2x.svg`.
Put the variant files next to the icon, with the same names as the platform's files.

Ruwel tries the sources in order. In each source it looks for every file the request could read,
and only when a source has none of them does it try the next source. So an app file at a
platform path, such as `expui/general/settings.svg`, replaces the platform icon in both themes and
at every scale: when the app has no `settings_dark.svg`, the dark theme draws the app's
`settings.svg`, not the platform's dark file. A `Folder` reads only
files under its own folder: a path that starts with `/` or contains `..` reads nothing.

Jewel finds an app's icons with a class loader (the `iconClass` of a key). Ruwel has no class
loaders, so the order of the sources decides instead.

## Decode another image format

Ruwel decodes SVG and PNG. For any other format, add an `IconLoader`, which works like the
IntelliJ Platform's `ImageResourceLoader`:

```rust
struct Ppm;
impl IconLoader for Ppm {
    fn reads(&self, path: &str) -> bool { path.ends_with(".ppm") }
    fn decode(&self, bytes: &[u8], px: u32) -> Option<(u32, u32, Vec<u8>)> {
        // the width, the height and straight-alpha RGBA8 pixels
    }
}

let icons = Icons::with_app_sources(waker, sources).with_loader(Ppm);
```

`px` is the size, in device pixels, of the image's longer side as it is drawn. A vector format
can draw at that size. A bitmap can ignore it, and Ruwel then scales the bitmap to fit. To give
the image its own size in points, implement `size`. Without it, the image is 16 points square,
as a bitmap is in the platform.

Ruwel tries loaders in the order they were added, and before its own SVG and PNG decoders.
Patchers, theme hints and stroke change only SVG files, so they do not change a file that a
loader decodes. Tint and alpha do change it. The showcase's `Ppm` loader in
`rune-intui/showcase/src/showcase/icons.rs` is a complete example.

A source can also name its files in its own way, for example `db:logo` for an icon from a
database. Ruwel reads a path without a `.` as it is, without variant files.

## Paint a layer of your own

A `CustomLayer` is a layer that your app paints. In the IntelliJ Platform, the same thing is a new
kind of layer with its own `IconLayerRenderer`:

```rust
struct Progress { done: f32 }
impl CustomLayer for Progress {
    fn id(&self) -> String { format!("progress {}", self.done) }
    fn size(&self) -> (IconUnit, IconUnit) { (IconUnit::Dp(16.0), IconUnit::Dp(3.0)) }
    fn paint(&self, canvas: &mut LayerCanvas, [x, y, w, h]: [i32; 4], _scale: f32) {
        canvas.draw_rect(GREY, [x, y, w, h], DrawMode::Fill);
        canvas.draw_rect(BLUE, [x, y, (w as f32 * self.done).round() as i32, h], DrawMode::Fill);
    }
}

let layers = vec![IconLayer::column(IconLayout::new(), vec![
    IconLayer::key(AllIconsKeys::General::Settings, IconLayout::new()),
    IconLayer::custom(Progress { done: 0.6 }, IconLayout::new()),
])];
icons.icon_layered(&layers, theme.is_dark, None, scale)
```

The icon lays out a custom layer as it lays out a shape. `size` is the layer's own size, and
margins, `align` and `scale` change it in the same way. `paint` gets the layer's box in device
pixels, from the icon's top-left corner. The canvas has the same calls as the platform's
`LayerPaintingContext`:

- `draw_rect` and `draw_circle`, with `DrawMode::Fill` or `DrawMode::Clear`. Clear makes the
  area transparent, as a badge's cutout does. The platform also has a stroke mode, which none of
  its own layers use, and Ruwel leaves it out.
- `draw_image(path, rect, layout)` draws an icon file from the window's sources, with the
  layout's tint, alpha and stroke.
- `draw_pixels(width, height, rgba, rect)` draws pixels that the layer made itself.

Ruwel caches the painted icon by `id`, so two layers with the same id must look the same. Put
every value that changes the picture into the id. A tint or stroke on a parent layout does not
reach a custom layer.

Ruwel paints an icon with a custom layer on the CPU, as it paints an icon with a shape (see
[Add shapes and badges](#add-shapes-and-badges)).

The showcase's Icon keys page shows each of these features at work. It draws three keys and the showcase's own icon in both themes. It also draws a PPM file, which a custom loader decodes, and a progress bar, which a custom layer paints.

| Light | Dark |
| --- | --- |
| ![The showcase's Icon keys page, light theme](img/icon-keys-light.png) | ![The showcase's Icon keys page, dark theme](img/icon-keys-dark.png) |

## Caching

Each request is resolved and rasterized once. Asking again with the same path, theme, size,
scale, patcher and theme hints reuses the result, even when the file is missing. A change to any
of them is a new request, so changing the theme recolours a themed icon, and moving the window to
another display shows the right file.

## Differences from Jewel

Jewel's new icon API uses a size variant whenever one fits the size exactly. `Icons::icon` never
does, so an app asks for it with `Icons::icon_sized`.

The platform also has `DarkStateModifier`, the dark state of a whole Swing icon, as
`IconLoader.getDarkIcon` sets it. Ruwel leaves it out: it is internal to the platform, only the
IDE's Swing icons add it, and `force_dark_variant()` on a nested icon does the same.

The order in which Ruwel tries the files comes
from the IntelliJ Platform (`ImageDescriptor.kt`, at the revision of the pinned icons JAR,
263.7307.200).

## How icon rendering is tested

The `icons` parity fixture draws five requests in a light row and a dark row. Its Rune side is
`rune-intui/parity/src/fixtures/icons.rs`, and its Jewel side is `jewel-oracle/.../IconsFixture.kt`.

- **Against Jewel.** The parity run compares every cell with Jewel's own rendering. Jewel draws the
  scaled 20 point cell with size variants turned off.
- **Against the expected files.** The fixture's `reference` scene draws the file that each request
  should read, as written out from IntelliJ's rules. `rune-intui/parity/tests/icons_render.rs` renders both scenes at 1x
  and at 2x and checks that every cell matches its expected file pixel for pixel.
- **Patching.** Two more rows draw `settings.svg` through five patchers, in light and dark. Jewel
  applies the same operations, so the parity run compares these cells with Jewel. The rendering
  test also checks that each patch changes the icon, except the light-only `replace` in the dark
  row, which must leave it exactly as it was. The patcher's own rules are unit tests in
  `rune-intui/src/ruwel/icons/patch.rs`.
- **Against the IDE's Swing renderer.** The IDE's Swing side draws icons with JSVG through the
  platform's SVG loader, which patches attributes with its own code. The oracle's `renderJsvg`
  task (`jewel-oracle/src/jsvg/kotlin/JsvgRender.kt`) draws the five patched cells, light and dark,
  at 1x and 2x, through that loader. `rune-intui/tests/jsvg_patched.rs` then draws them with
  Ruwel's patcher and compares. At 2x each cell is within 1.2 of JSVG, which is the difference
  between how resvg and JSVG antialias edges. The same icon without its patch is at least 10 away,
  so the test fails at 3.0. It does not judge 1x, where a 16 px icon is mostly edges. A sixth
  cell, a plain `remove("fill")`, shows that the Swing side does not patch the root `<svg>`
  element and Jewel does ([JEWEL_FINDINGS.md](JEWEL_FINDINGS.md)), and the test checks that
  difference. Without the renders the test says so and passes. With `RUWEL_REQUIRE_JSVG=1`, as the
  nightly job runs it, it fails instead. JSVG is a reference: Jewel stays the oracle.
- **Checkboxes and radio buttons.** The `checkboxes` and `radios` fixtures compare the
  components with Jewel's `CheckboxRow` and `RadioButtonRow`. The comparator judges each control's
  glyph, the cell of Jewel's `checkboxSize` or `radioButtonSize` at the start of the row, by the
  image rule, and its label by the text rule.
- **Layout.** A row draws `settings.svg` through a margin, a factor, a fit area, a fill area, a
  scale of the whole icon, and a bottom-right align that the margins leave no room to move. Jewel's new-API `Icon` draws the same cells, so the parity
  run compares their sizes in the tree and their pixels. The rendering test also checks, at 1.25x
  and 1.5x, that each image lands in the box worked out by hand from the platform's rules. The
  arithmetic is unit-tested in `rune-intui/src/ruwel/icons/layout.rs`.
- **Areas with one direction.** Three cells draw `settings.svg` in a fit area that may only shrink or
  only grow it. Jewel draws the same cells.
- **The choice of a file.** Four cells draw an image whose row turns size variants off, one that
  reads the 20 point variant at 24 points, a row that forces the dark file with an image in it that
  forces the light one, and a stroked icon of 20 points. The last one is the fixture's own icon
  (`assets/icon_sizes/`), as no icon in the JAR has a stroke version of a size. Its three files are
  different shapes, so the parity run shows which one was read. The rules are unit-tested in
  `rune-intui/src/ruwel/icons.rs`.
- **Paint.** Two rows, light and dark, draw `class.svg` at alpha 0.5 and with a red tint in each
  blend mode. The parity run compares them with Jewel. The rendering test also checks two solid
  pixels of each cell against the colours Jewel draws there, and the blend formulas are unit-tested
  in `rune-intui/src/ruwel/icons/paint.rs`.
- **Layers.** A row draws six layered icons: two top-level layers, one layer centred in a fit
  area, a row, a column, a box, and a nested icon scaled by 1.5. Jewel draws the same icons, so
  the parity run compares them. The rendering test also checks, at 1x, 2x and 1.25x, that the
  small `class.svg` in each icon lands in the box worked out by hand from the platform's rules.
  The layout arithmetic is unit-tested in `rune-intui/src/ruwel/icons/layers.rs`.
- **Shapes.** Two rows, light and dark, draw a circle and a rectangle on their own, the default
  badge, a translucent rectangle badge, a circle with a cutout, and a badge under a scale of the
  whole icon. Jewel draws the same icons, so the parity run compares them. The rendering test
  also checks, at 1x, 2x and 1.25x, that each badge is filled with its own colour and that the area
  between the badge and the edge of its cutout shows the panel. The cutout geometry is unit-tested
  in `rune-intui/src/ruwel/icons/layers.rs`. In the badge cell scaled by 1.5, `class.svg` is 48 px.
  Ruwel draws it and the badge at the same pixels and sizes as Jewel, but resvg and Jewel's on-screen
  Skia antialias the edges of the glyph differently. Most of the difference is on `class.svg`, and
  it is the same when Ruwel draws the image without the badge. Headless, the cell differs by 0.8;
  on screen it differs by up to 1.05, so `parity/allowed/icons.json` allows up to 1.08.
- **Stroke.** Two rows, light and dark, stroke `run.svg` (which has a hand-drawn variant) in blue
  and in white, `settings.svg` in red, `class.svg` in green, a row of `stop.svg` and `settings.svg`
  in orange, and `settings.svg` stroked and faded. Jewel draws the same icons, so the parity run
  compares them. The rendering test checks, in both themes at 1x and 2x, that `run.svg` is a blue
  outline with no green, that `settings.svg` is red, and that `class.svg` is green with a
  transparent fill. The patches and the order of files are unit-tested in
  `rune-intui/src/ruwel/icons/stroke.rs` and `rune-intui/src/ruwel/icons.rs`. In the light row,
  the green outline of `class.svg` sits on the light panel, where resvg and Skia antialias the
  edges of the ring and the glyph differently. The fill is transparent on both sides, and the
  colours and sizes match. The cell differs by 1.02, so `parity/allowed/icons.json` allows
  up to 1.05; the same cell in the dark row differs by 0.44.
- **Keys.** Two rows, light and dark, draw five keys whose new-UI file differs from the old-UI
  one, such as `AllIconsKeys::Actions::Execute` (`run.svg`). Jewel draws them with
  `iconKey(key)`, so the parity run compares them. Unit tests in
  `rune-intui/src/ruwel/icons/keys.rs` check the names, the paths and the number of keys, and that
  every new-UI path is in the icons JAR.
- **App sources, loaders and custom layers.** Jewel cannot read these without class loaders, so
  unit tests check them against hand-written expectations. The tests are in
  `rune-intui/src/ruwel/icons/sources.rs` and `rune-intui/src/ruwel/icons.rs`. The tests read app files
  with their own dark files and check that app files come before the platform's. They decode a
  test format with a loader and check that its size and pixels reach the icon. They lay out a
  custom layer in a row and check its box and the pixels it paints.
- **Animations.** A light row draws the first frame of two animations: one whose largest frame
  is a row, and one with a badge. Jewel's animator reads the wall clock, so only the first draw is
  the same on both sides. Each first frame lasts an hour, so the time of the capture does not
  matter, and the parity run compares the cells. The badge cell is drawn at the same pixels and
  sizes as Jewel, but resvg and Jewel's on-screen Skia antialias the edges of the badge's circle and
  of `class.svg` differently. Headless the cell differs by 0.93; on screen by 1.12, so
  `parity/allowed/icons.json` allows up to 1.15. The timelines are tested on a virtual clock
  against the platform's rules: unit tests in `rune-intui/src/ruwel/icons/animation.rs` and
  `rune-intui/src/ruwel/icons.rs` check the frame and the alpha at given times and when the next
  draw is due. `rune-intui/tests/icon_timeline.rs` runs a Rune window on its virtual frame clock
  and checks that the window draws again exactly when a step is due.
- **Deferred icons.** A unit test holds the work until the test lets it go. The test checks that
  the icon draws its placeholder first, that the work starts once, and that `poll` asks for a
  draw when the result is ready. Then it checks that the next draw shows the result at its own
  size. Jewel is not the oracle here, because its deferred icons need the IDE's resolver service.
- **Theme icon data.** Two rows, one light and one dark, draw checkbox and radio icons through
  Int UI's hints. Jewel draws the same paths through its classic `Icon(key)`, which applies the
  same icon data, so the parity run compares them. The rendering test checks the light palette's
  colours and the dark files' own colours. The fixture's `theme-switch` scene draws one icon under
  three sets of hints through one cache, and the test checks that each draws its own colours. The
  hints' rules are unit tests in `rune-intui/src/ruwel/icons/theme_data.rs`.
- **The showcase's stroke is checked too.** The Icon patching page adds a stroke half a unit wide. The fixture's
  `showcase-stroke` scene draws that stroke next to a stroke one unit wide, and the rendering test
  checks that the showcase's stroke is the thinner of the two. Only Ruwel renders this scene, so
  the parity run does not compare it with Jewel.

## Parity checklist

Epic #11 lists what the new icon API can do. This table maps each item to what checks it. A
*parity cell* is a cell of the `icons` fixture that Jewel draws too, so the parity run compares it
with Jewel. A *render test* is in `rune-intui/parity/tests/icons_render.rs`, and a *unit test* is in the
module named. The reference revisions are pinned: Jewel 0.45.0 with its `icons-api` and
`icons-impl`, all built from intellij-community commit `dfcf42c94bb9`, and the IntelliJ Platform
icons JAR at 263.7307.200.

| Capability | Checked by | Reference |
| --- | --- | --- |
| Icons JAR | `the_official_jar_*` unit tests in `icons.rs`; every parity cell | the platform's files |
| Icons built into the program | `embedded_icons_are_the_jars_files_with_their_variants` (`icons.rs`) | the JAR's bytes |
| App folders and bundles | `sources.rs` unit tests; `app_sources_*` and `with_app_sources_puts_the_app_first` (`icons.rs`) | hand-written |
| Image, nested icon, box, row, column, spacer | `light_layers_*` parity cells; `layers.rs` unit tests; render test `layered_icons_place_each_layer_where_the_platform_does` | Jewel |
| Shape, circle, rectangle, badge | `*_shapes_*` parity cells, light and dark; `layers.rs` unit tests; render test `badges_clear_their_cutout_down_to_the_panel_in_both_themes` | Jewel |
| Animation: frames and fades | `light_animation_*` parity cells (first frame); `animation.rs` and `icons.rs` unit tests; `tests/icon_timeline.rs` on Rune's virtual clock | Jewel for the first frame; the platform's rules for timelines |
| Align, margin, scale | `light_layout_*` parity cells; `layout.rs` unit tests; render test `layout_modifiers_place_the_icon_where_the_platform_does_at_fractional_scales` | Jewel |
| Alpha, colour filter and tint, every blend mode | `*_paint_*` parity cells, light and dark; `paint.rs` unit tests; render test `alpha_and_every_blend_mode_paint_the_colours_jewel_paints` | Jewel |
| Cutout margin | the shape parity cells; `a_badge_sits_*`, `a_rectangle_clears_*` and `an_image_clears_*` (`layers.rs`) | Jewel |
| Stroke | `*_stroke_*` parity cells, light and dark; `stroke.rs` unit tests; render test `stroked_icons_are_outlines_in_the_stroke_colour_in_both_themes` | Jewel |
| SVG patching: set, add, replace, remove | `*_patch_*` parity cells, light and dark; `patch.rs` unit tests; render test `patches_recolour_the_icon_and_a_condition_that_does_not_match_changes_nothing`; `tests/jsvg_patched.rs` | Jewel; the IDE's Swing renderer as a reference |
| Conditional patches and a missing attribute | `conditions_*`, `unless_matches_*` and `replace_rewrites_only_elements_that_carry_the_attribute` (`patch.rs`) | the platform's rules |
| Path filters | `path_filters_are_recorded_but_not_applied` (`patch.rs`) | the platform and Jewel apply neither (JEWEL_FINDINGS) |
| Order of patches and modifiers | `theme_hints_then_the_patcher_then_the_stroke_patch_an_icon_in_that_order` and `operations_apply_in_order_and_combine_in_order` | the platform's order |
| Dark variants | `dark_*` cells of the `icons` fixture; `dark_tries_every_dark_spelling_then_falls_back_to_light` | Jewel for `_dark`; expected files for the rest |
| Theme palette and path overrides | `*_theme_*` parity cells; `theme_data.rs` unit tests; render test `themed_checkboxes_get_the_light_palette_and_dark_keeps_the_files_colours` | Jewel |
| Selection palette | not ported (see below) | none to compare with |
| Size variant policies, forced dark and light files, stroke versions of a size | the `light_files_*` parity cells; `a_size_variant_policy_picks_the_file`, `a_policy_and_a_forced_theme_pass_down_and_the_innermost_wins` and `a_stroked_icon_reads_the_stroke_version_of_its_size` (`icons.rs`); `a_fitting_variant_keeps_the_images_proportions` (`layers.rs`) | Jewel, and the platform's `SizeVariantPolicyTest` |
| Size variants and `@2x` bitmaps | the `reference` scene and render test `the_size_variant_and_the_retina_bitmap_change_the_pixels`; `the_official_jar_*` unit tests | Jewel, and expected files |
| Rasters cached per scale and theme | `each_request_is_resolved_once_and_a_new_scale_or_theme_resolves_again`, `a_painted_icon_at_another_display_scale_reads_its_own_file`, `a_laid_out_icon_reads_its_file_once` (`icons.rs`) | hand-written |
| Fit area, fill area, factor; relative and absolute | the layout parity cells and `light_layers_fit_*`; `fit_area_*`, `a_fit_area_can_only_*`, `fill_area_*`, `an_absolute_area_keeps_the_icon_scale_but_not_a_parents` (`layout.rs`) | Jewel |
| Points and pixels, inherited scale | `a_row_adds_the_rounded_sizes_of_its_children`, `a_layout_scale_multiplies_the_scale_of_its_children`, `an_icon_scale_scales_slots_and_offsets` (`layers.rs`) | the platform's rules |
| Intrinsic size | `reads_the_svg_root_size` (`icons.rs`); `a_plain_icon_is_its_svg_size_at_the_display_density` (`layout.rs`) | the platform's rules |
| Clipping what overflows | the `light_layout_fill` parity cell; `a_fill_cuts_the_layer_at_its_box_but_not_its_cutout` (`layers.rs`) | Jewel |
| App image locations and loaders | `a_custom_loader_sizes_and_decodes_its_format_and_svg_still_decodes` (`icons.rs`) | hand-written; Jewel has no counterpart without class loaders |
| Custom layers | `a_custom_layer_takes_its_own_space_and_paints_into_its_box` (`icons.rs`) | hand-written |
| Deferred icons | the deferred unit tests in `icons.rs`: placeholder then result, no placeholder, several windows, the web, a result before or during a draw, a closed window, a hidden frame | the platform's rules |
| Icon keys | `keys.rs` unit tests; the `*_key_*` parity cells | Jewel's `AllIconsKeys.java` and `iconKey(key)` |
| Combinations | the `light_layers_*` cells (images in layouts, a nested icon scaled), `light_shapes_scaled_badge` (a badge under a scale), `*_stroke_row` and `*_stroke_faded` (stroke with a layout and with alpha), `light_animation_badge` (a badge in an animation frame) | Jewel |
| Fractional display scales | render tests at 1.25x and 1.5x (`layout_modifiers_*`, `layered_icons_*`, `badges_*`); `rounding_is_kotlins_round_half_up` (`layout.rs`) | the platform's rounding |
| Theme change on a cached icon | the fixture's `theme-switch` scene and render test `a_theme_switch_patches_a_cached_icon_again`; `new_theme_hints_resolve_and_patch_a_cached_icon_again` (`icons.rs`) | Jewel's palette |

Jewel's own gaps are in [JEWEL_FINDINGS.md](JEWEL_FINDINGS.md), apart from Ruwel's differences,
which are in `parity/allowed/` (the icons fixture's are in `icons.json`).

The selection palette is the only item of the epic's scope that Ruwel does not port, because the
new icon pipeline does not use it. At 263.7307.200 these are its only uses:

- **The IDE's Swing side.** `UITheme` turns the theme's `iconColorsOnSelection` into a
  `selectionColorPatcher` (`platform/platform-impl/src/com/intellij/ide/ui/UITheme.kt`, lines 344
  to 380). The old Swing SVG loader applies it to icons in selected rows.
- **Jewel's bridge.** When Jewel runs inside the IDE, its bridge copies the same map into
  `ThemeIconData.selectionColorPalette`. The code is `BridgeIconData.kt` in
  `platform/jewel/ide-laf-bridge`.
- **Jewel's data class.** `ThemeIconData` in `platform/jewel/foundation` has a function,
  `selectionColorMapping()`, that converts the map to colours. No code in Jewel calls it.

`platform/icons-api` and `platform/icons-impl` have no selection state or selection modifier, and
no Jewel renderer reads the selection palette. So there is no behaviour of the new pipeline to port
or to check against. If the new pipeline adds selected-icon colours, Ruwel will port them then.
