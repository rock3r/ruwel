# How Ruwel draws icons

This page explains how Ruwel's icon code is built and why. To use icons, read the user guide,
[docs/icons.md](icons.md). The code is in `rune-intui/src/ruwel/icons.rs` and the modules under
`rune-intui/src/ruwel/icons/`.

Ruwel follows the IntelliJ Platform's icon code at the revision of the pinned icons JAR,
263.7307.200. Jewel's standalone `Icon` runs the same platform renderers, so Jewel is the parity
oracle for how an icon is laid out and painted. For which file an icon reads, Ruwel follows the
platform, and checks the result against Jewel and against explicit expected files.

## The pipeline

Every icon goes through the same steps. A request names a path, such as
`expui/general/settings.svg`, or a key, which gives a path (see [Keys](#keys)), plus the theme,
the size and the display scale. Some requests also carry
an SVG patcher, theme hints or layers.

```mermaid
flowchart LR
    req["Request<br/>path, dark, size, scale"] --> res["Resolve<br/>theme override,<br/>candidates()"]
    res --> src["Sources<br/>app's, Embedded, Jar"]
    src --> patch["Patch the SVG<br/>theme palette,<br/>SvgPatcher"]
    patch --> ras{"Rasterize"}
    ras -- "plain icon" --> gpu["Rune ImageCache<br/>(decoder threads)"]
    ras -- "tint, alpha, a shape,<br/>a custom layer or loader" --> cpu["CPU raster<br/>resvg, loaders,<br/>paint, tiny-skia"]
    gpu --> el["El with .pixels()"]
    cpu --> el
```

1. `Icons::resolve` turns the path into an ordered list of files to try. Theme hints
   can first replace the path (`IconHints::path`). Then `candidates()` lists the `_dark` file in
   the dark theme, `@2x` files on HiDPI displays and size variants such as
   `settings@20x20.svg` when a size was asked for explicitly. A layer of a laid-out icon has a
   policy instead (`Icons::variant`), and `Icons::size_file` reads the file of the size it picks. For a stroked icon, `stroke_candidates()` puts the
   hand-drawn `_stroke` variant first and lists only light files, in every theme. The rules come from
   `ImageDescriptor.kt` in the platform.
2. Ruwel looks up the candidates in the first icon source, in order, and reads the first file
   that exists. Only when that source has none of them does it try the next source.
3. When the file is an SVG, Ruwel rewrites its attributes before rasterizing it: first with the
   theme's palette (`theme_data.rs`), then with any `SvgPatcher` (`patch.rs`), and last with the
   stroke patch (`stroke.rs`). Ruwel draws bitmaps as they are, as the platform does.
4. A plain icon goes to Rune's `ImageCache`, which rasterizes SVGs with resvg on
   decoder threads. An icon whose pixels must change after rasterizing, such as a tinted icon, a
   faded icon or an icon with a shape or custom layer, is rasterized on the CPU instead (see
   [Painting on the CPU](#painting-on-the-cpu)). A file that an app's `IconLoader` reads is
   decoded by that loader and handed to Rune as pixels.
5. Finally, `Icons` wraps the raster in an `El`. The element is sized in points, and on a HiDPI
   display each of its points covers several of the raster's pixels.

## Where icon bytes come from

`IconSource` is a trait with one method, `bytes(path)`. `Icons::new` uses two sources, which
`Icons::platform_sources` returns:

| Source | What it holds | Targets |
| --- | --- | --- |
| `Embedded` | The icons listed in `rune-intui/icons.txt`, each with its variant files (`_dark`, `@2x`, size variants, `_stroke` and `Selected`), and the Jewel icons in `jewel-icons.txt`. They are in `rune-intui/embedded/icons/`, where `tools/embed_assets.py` copies them from the JARs that `setup.sh` fetches. | All, the web included |
| `Jar` | Any icon, read on demand from `vendor/icons/icons-263.7307.200.jar`. | Native only |

An app adds its own sources in front of these with `Icons::with_app_sources`:

| Source | What it holds | Targets |
| --- | --- | --- |
| `Bundle` | Files built into the app, by path, such as files added with `include_bytes!`. | All, the web included |
| `Folder` | Files under a folder on disk. A path that is absolute or contains `..` reads nothing. | Native only |

`Icons::with_sources` takes any list of sources, which tests use to read only the JAR.

`Icons` asks the first source for each file in the candidate list, in order. It asks the next
source only when the first one has none of those files. Because of this order, an app file at a
platform path replaces the platform icon in every theme and at every scale. An app icon also
takes its `_dark`, `@2x` and size variants only from the app's own source, never from the
platform's. Jewel picks the files for a key with the class loader of the key's `iconClass`. Ruwel has
no class loaders, and the order of the sources replaces them.

## Keys

`IconKey` is Jewel's `IconKey`: an old-UI path and a new-UI path. `IconKey::intellij` is
`IntelliJIconKey`, and `IconKey::path` is `PathIconKey`. Ruwel draws the new UI, so
`Icons::icon_key` and `IconLayer::key` read the new-UI path, as Jewel's `iconKey(key)` does.

`AllIconsKeys` is generated and committed. A test fails when it doesn't match the Jewel version the
oracle uses:

```mermaid
flowchart LR
    gradle["jewel-oracle/jewel.properties<br/>Jewel version and commit"] --> setup["setup.sh<br/>jewel-ui sources JAR,<br/>built from that commit"]
    setup --> build["tools/embed_assets.py<br/>reads AllIconsKeys.java"]
    build --> gen["embedded/keys.rs<br/>one module per class,<br/>one const per key"]
```

Jewel generates `AllIconsKeys.java` from the platform's `AllIcons` class, by reflection. The
icons JAR has no `AllIcons` class, and its own `AllIconDescriptors` uses other names. So Ruwel
reads Jewel's generated file instead. The tool reads one declaration per line and stops
at any line it does not expect, so a change of format cannot drop keys without notice. The
module keeps Jewel's names, so `AllIconsKeys.General.Settings` becomes
`AllIconsKeys::General::Settings`. A size comment becomes the key's doc comment, and
`@Deprecated` becomes `#[deprecated]`.

Unit tests in `keys.rs` check the number of keys, some names and paths, and that every new-UI path
is in the icons JAR. The only path that is not is the deprecated product icon. The `icons` parity
fixture draws five keys in each theme, and Jewel draws them with `iconKey(key)`.

## Extension points

The platform lets code outside it add image locations, loaders, and layers with their own
renderers. Ruwel has one point for each, with no class loaders or Swing (`icons/extend.rs`):

| Platform | Ruwel |
| --- | --- |
| `ImageResourceLocation` | A path, read by an `IconSource`. A source can read any path in its own way, and a path without a `.` gets no variant files. |
| `ImageResourceLoader` | `IconLoader`: decodes a format to RGBA pixels and can give the image's own size. `Icons::with_loader` adds one, and loaders come before the SVG and PNG decoders. |
| An `IconLayer` and its `IconLayerRenderer` | `CustomLayer`: gives its size, which the layout treats like a shape's, and paints into its box. |
| `LayerPaintingContext` | `LayerCanvas`: `draw_rect`, `draw_circle` (fill or clear), `draw_image` and `draw_pixels`, on the icon's CPU raster. |

A custom layer is a variant of `IconLayer`, so it goes through `compose` like any other layer,
and `Ink::Custom` marks it for the CPU path. The `composited` cache key includes each custom
layer's `id`, which is why `id` must change whenever the picture does. The built-in shapes paint
through the same `LayerCanvas` calls. A file that a loader reads skips the SVG patches, because
those patches rewrite SVG attributes. Tint and alpha still apply, because they change pixels.

## Layout: from modifiers to device pixels

An icon built with modifiers or layers is laid out before anything is drawn. The goal is to land
on the same device pixels as the platform, so the arithmetic is the platform's, step by step:

- `layout.rs` holds the units (`IconUnit::Dp` and `IconUnit::Px`), the scale rules
  (`IconScale`), the alignment and `IconLayout`, the modifiers of one layer. It rounds as Kotlin's
  `roundToInt` does, at the same points as the platform.
- `layers.rs` composes several layers. A layer is measured in device pixels at the scale it is drawn
  at, as the platform's `LayerLayout.measure` does. Measuring and placing are two steps, as in the
  platform's `DefaultIconRenderer`.

`layers::compose` returns a `Composed`: the icon's size in device pixels, and a list of `Drawn`
entries in painting order. Each entry says what it paints (`Ink`: an image file, a circle or a
rectangle), its modifiers, its box, and what it is cut at. A single icon with modifiers is a one-layer icon, so
`IconLayout::place` and `Icons::icon_laid_out` go through `compose` too.

```mermaid
flowchart LR
    layers["IconLayer tree<br/>image, row, column, box,<br/>icon, spacer, shape"] -- "build" --> nodes["Nodes"]
    nodes -- "used(): measure" --> size["Icon size<br/>in device pixels"]
    nodes -- "render(): place in slots" --> drawn["Drawn list<br/>(Ink, layout, box)"]
    size --> composed["Composed"]
    drawn --> composed
```

Ruwel draws what Jewel draws, so it copies the platform's rules even where they look wrong. It
records those in [docs/JEWEL_FINDINGS.md](JEWEL_FINDINGS.md), and a test pins each one. The layout
code has none now: Jewel 0.45 fixed them, and Ruwel followed.

## Painting on the CPU

Rune draws images on the GPU, and it has no colour filter, no blend mode that clears pixels and no
offscreen layer. Jewel uses all three. So Ruwel changes those pixels on the CPU and then hands Rune
a finished raster:

| What | How Jewel does it | How Ruwel does it |
| --- | --- | --- |
| Tint and alpha | A Compose `ColorFilter.tint(color, blendMode)` and the layer's alpha, which Skia applies to the icon's pixels. | `paint.rs` applies the same blend formulas, taken from Skia's raster pipeline, to the icon's RGBA pixels (`Icons::draw_painted`). |
| Shapes and cutouts | The icon is painted into a save layer the size of the icon. A cutout is a shape drawn with `BlendMode.Clear` inside that layer. | `Icons::composited` paints the whole icon into one tiny-skia pixmap through a `LayerCanvas`: each image is rasterized and drawn into its box, and each shape clears its cutout, then fills. |
| Custom layers | Each layer's renderer paints through the `LayerPaintingContext`. | A `CustomLayer` paints through the same `LayerCanvas`. |

The CPU raster of an image uses the same resvg settings as Rune's image cache, so a plain image
has the same pixels on both paths. A headless comparison for #74 confirmed this: in the scaled
badge cell, the part of the icon outside the badge differs from Jewel by the same amount on both
paths.

An icon without tint, alpha or shapes stays on the GPU path. Each of its images is its own `El`,
placed at its box, and the icon clips them only when one reaches past its edge.

### Skia's edges

resvg and Skia cover a curved edge differently. resvg (through tiny-skia) samples each pixel 4 by
4 times. Skia, which rasterizes Jewel's SVGs on the CPU, uses analytic anti-aliasing: it turns
each curve into a few line segments, snaps their ends to quarter pixels in y, and computes the area
of each pixel that the path covers. On the on/off button at 2x, the two differ by up to 24 levels
on about 120 edge pixels of each image (#505).

![The on button's knob at 2x, 12 times enlarged: Jewel, Ruwel with resvg and Ruwel with the port; below, in red, the pixels more than 3 levels from Jewel's, 61 with resvg and none with the port](img/on-off-knob-edges.png)

`icons/analytic.rs` is a port of Skia's rasterizer, and `Icons::icon_themed_analytic` draws an SVG
with it. The on/off button uses it. Other icons still use resvg, because a change there changes
the pixels of every fixture with an icon.

```mermaid
flowchart LR
    svg["SVG bytes,<br/>patched by the theme"] --> usvg["usvg tree"]
    usvg --> fill["each fill:<br/>the path"]
    usvg --> stroke["each stroke:<br/>tiny-skia's stroker"]
    stroke -- "no wider than<br/>a device pixel" --> hair["tiny-skia's hairline<br/>(a port of Skia's)"]
    fill --> edges["analytic edges<br/>SkAnalyticEdge"]
    stroke --> edges
    edges --> walk["edge walk<br/>convex or general"]
    walk --> add["additive blitter<br/>mask or row runs"]
    add --> blend["ARGB32 blend<br/>of a solid colour"]
    hair --> px["premultiplied<br/>RGBA raster"]
    blend --> px
    px --> rune["Rune image"]
```

The port follows Skia's code step by step and keeps its names, so the two can be read side by side:

| Ruwel (`analytic.rs`) | Skia |
| --- | --- |
| `Edge::set_line`, `set_quadratic`, `set_cubic` and their `update_*` | `SkAnalyticEdge.cpp`: fixed-point line segments, ends snapped to 1/4 pixel in y |
| `build_edges`, `combine_vertical` | `SkEdgeBuilder.cpp`: one edge per segment, curves cut where y turns |
| `walk_convex_edges`, `walk_edges` | `aaa_walk_convex_edges`, `aaa_walk_edges` in `SkScan_AAAPath.cpp` |
| `Blit::trapezoid_row` and its helpers | `blit_trapezoid_row`: the covered area of each pixel in one row |
| `Additive::Mask`, `Additive::Rle` | `MaskAdditiveBlitter` (paths up to 32 pixels wide), `RunBasedAdditiveBlitter` and `SafeRLEAdditiveBlitter` |
| `Dst` | `SkARGB32_Blitter` and `SkARGB32_Opaque_Blitter`: a solid colour blended into the bitmap |

The port draws what an icon of solid fills and strokes needs. For anything else, such as a
gradient, a group with opacity, a clip, a mask, a filter, an image, text, a dashed stroke, a path
that leaves the image or a plain rectangle (Skia fills those in another way), `svg_rgba` returns
`None`, and the icon is rasterized by resvg instead.

Two small differences remain. Skia's SIMD blends round a little differently on each CPU; the port
uses the portable formulas, within one level of them. And the outline of a stroke comes from
tiny-skia's stroker, a port of an older Skia, which places a few points of a stroked circle
differently: up to 2 pixels of a toggle image differ from Skia's by more than 3 levels.

The tests in `analytic.rs` compare the port with Skia: straight edges against coverage values that
Skia gives, and the six toggle images at 1x and 2x against Skia's rasters in
`icons/skia_reference/`. `tools/skia_reference.py` makes those rasters with skia-python, which
renders an SVG as Compose's SVG painter does.

## Time: animations and deferred icons

Rune has no clock that views can read. Its poll hook gets the frame clock instead, which is
virtual in headless runs. So `Icons` keeps a clock of its own, which the app sets from that hook:

```mermaid
sequenceDiagram
    participant Rune
    participant App as App poll hook
    participant Icons
    participant View
    Rune->>App: poll(clock)
    App->>Icons: poll(clock, tx)
    Icons-->>Rune: wake_after(next step)
    Icons-->>App: redraw?
    App-->>Rune: true when a step is due
    Rune->>View: view()
    View->>Icons: icon_layered(...)
    Icons-->>Icons: move animations on, note the next step
```

`compose_live` asks a `Live` for what each animation and deferred icon shows. `Icons` answers from
its clock, which moves each animation on as `AnimatedIconLayerRenderer` does, and notes when the
next draw is due. When a draw finds a due time earlier than any noted before, `Icons` calls the
window's waker, so that the next poll can schedule the wake. `compose` uses `Still`, which shows
every animation at its first draw.

A fade sets the alpha of the nested layer its frame is drawn in. As in Jewel's painting context,
that alpha multiplies each drawing call of the frame's layers, and a nested layer of a row,
column, box or nested icon starts again at alpha 1. A fading icon is painted on the CPU, and its
rasters are not cached, because every step has another alpha.

A deferred icon lists itself in `Composed::pending` while it is not ready. After the layout,
`Icons` starts the work of each pending icon, once: on a thread on desktop, and at the next poll
on the web. When the work is done, a flag makes the next poll return true, and the icon then
draws its result.

## Caching

`Icons` keeps these caches, each keyed by everything that changes what it holds:

| Cache | Key | Holds |
| --- | --- | --- |
| `loaded` | path, theme, whether a size variant was asked for, size, scale, patcher, theme hints, stroke | Rune `Image`s from the image cache |
| `sizes` | path, theme, scale | an image's own size in points, for layout |
| `fitting` | path, theme, whether it is stroked, scale, the largest size it may read | the size variant that the `Fitting` policy found, so a redraw does not look for up to 64 files again |
| `painted` | path, theme, size in device pixels, scale, tint, alpha, stroke | tinted or faded rasters |
| `analytic` | path, theme hints, size in device pixels, scale | rasters made with Skia's analytic anti-aliasing |
| `composited` | the laid-out icon (with each custom layer's `id`), theme, scale | whole icons with shape or custom layers, but not those that are fading |
| `animations` | the animation's frames | which step each animation is on, and when that step started |

A change of theme, scale, patcher or hints is a new key, so switching the theme patches an icon
again instead of reusing the old colours. Rune's `ImageCache` also deduplicates by content.

`Icons::blocking` makes every draw wait until its raster is ready. Parity fixtures and tests use
it, so the first frame already shows every icon. Apps leave it off: the waker redraws the window
when a raster is ready.

## How it is tested

Each part of the pipeline has its own oracle:

| Part | Oracle | Where |
| --- | --- | --- |
| Which file is read | Expected files written out from the platform's rules (the fixture's `reference` scene) | `rune-intui/parity/tests/icons_render.rs` |
| Patching, theme palettes | Jewel, which applies the same operations | the `icons` parity fixture, unit tests in `patch.rs` and `theme_data.rs` |
| Layout, paint, layers, shapes | Jewel's new-API `Icon`, which runs the platform's renderers | the `icons` parity fixture, unit tests in `layout.rs`, `paint.rs` and `layers.rs` |
| Keys | Jewel's own `AllIconsKeys.java` and `iconKey(key)` | unit tests in `keys.rs`, the `icons` parity fixture's key rows |
| Animations, first frame | Jewel's new-API `Icon` with `animation { }` | the `icons` parity fixture's animation row |
| Animation and deferred timelines | The platform's rules, on a virtual clock: Jewel reads the wall clock | unit tests in `animation.rs` and `icons.rs`, `tests/icon_timeline.rs` |
| App sources, loaders, custom layers | Hand-written expectations: Jewel has no counterpart without class loaders | unit tests in `sources.rs` and `icons.rs` |

The rendering tests also check, at 1x, 2x and fractional scales, that each image or shape lands
in the box worked out by hand from the platform's rules. Details are in
[docs/icons.md](icons.md#how-icon-rendering-is-tested).

## Adding to the pipeline

An app that needs a new format or a new kind of layer does not change the pipeline: it adds an
`IconLoader` or a `CustomLayer` (see [Extension points](#extension-points)).

Whatever the change, keep the platform's order of steps and its rounding, and add a parity cell
that Jewel draws too.

The showcase's Icon layers and Icon shapes pages show the layout and the CPU path at work:

| Icon layers, light | Icon shapes, dark |
| --- | --- |
| ![The showcase's Icon layers page, light theme](img/icon-layers-light.png) | ![The showcase's Icon shapes page, dark theme](img/icon-shapes-dark.png) |
