# Where the pictures, videos and test files come from

Before you add a picture, a video or a test file, add it here: who made it, or what makes it, or its
source and its license. A file whose origin is not known does not go in.

`NOTICE` has the licenses of the parts that are not Ruwel's own.

## Made for Ruwel

| Files | How they were made |
| --- | --- |
| `assets/async_image.png` | A short script that computes a gradient |
| `assets/async_image_scale.png` | ImageMagick: four rectangles, a circle and a square |
| `assets/got_it_image.png` | A short script with Pillow: a gradient, a circle and a rectangle |
| `assets/icon_sizes/` | Written by hand: one rectangle in each SVG |
| `rune-intui/showcase/src/showcase/app-icons/` | The showcase's icon. The SVGs are written by hand, and `ruwel.ppm` is a gradient that a script computes |
| `rune-intui/showcase/icons/` | Made from `app-icons/ruwel.svg` with `rsvg-convert`, `iconutil` and ImageMagick |
| `rune-intui/showcase/src/showcase/media/` | `make.sh` in the folder makes the three files: plain colours and a tone |
| `rune-intui/tests/data/coil-transformations/source-*` | A small Rust program that computes a pattern. One JPEG has an EXIF orientation |
| `rune-intui/tests/data/coil-transformations/coil-*` | `coil-oracle/` makes them from the sources with Coil 3.2.0 |
| `rune-intui/src/ruwel/icons/skia_reference/` | `tools/skia_reference.py` draws Jewel's on/off button icons with Skia |
| `parity/jewel_code/samples/`, `parity/jewel_markdown_html/samples.txt` | Written for the tests |
| `jewel-oracle/src/findings/resources/findings/` | Written by hand: plain shapes |

The other files in `parity/` that a program writes say so in
[REPOSITORY_LAYOUT.md](REPOSITORY_LAYOUT.md).

## From others

| Files | Source and license |
| --- | --- |
| `parity/jewel_markdown_spec/` | The examples of the CommonMark Spec 0.31.2, CC BY-SA 4.0, and a few texts of Jewel's tests, Apache 2.0. The folder's `LICENSE` says which |
| `rune-intui/embedded/icons/`, `rune-intui/src/ruwel/markdown/alerts/` | Jewel and the IntelliJ Platform, Apache 2.0. See `NOTICE` |
| `rune-intui/embedded/fonts/` | Inter and JetBrains Mono, SIL Open Font License 1.1. See `NOTICE` |
| `jewel-oracle/gradle/wrapper/gradle-wrapper.jar` | Gradle, Apache 2.0. The JAR has the license |

## The pictures of the documentation

The pictures in `docs/img/` and `docs/jewel-findings/img/` show Ruwel, its showcase, Jewel, or both side by
side. `docs/img/popup-layers.svg` is a drawing made for the guide, and the pictures of a trace show the
Perfetto UI (Apache 2.0).

One picture shows images of others. `docs/img/image-loading-network.png` has two that the showcase loads
from the internet:

- [A wild cherry in flower](https://commons.wikimedia.org/wiki/File:Fr%C3%BChling_bl%C3%BChender_Kirschenbaum.jpg)
  by Benjamin Gimmel, [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/), from
  [Google's WebP gallery](https://developers.google.com/speed/webp/gallery1), made smaller;
- the [Rust logo](https://github.com/rust-lang/rust-artwork/tree/master/logo),
  [CC BY](https://creativecommons.org/licenses/by/4.0/), Rust Foundation.

A screenshot must not show a wallpaper or a photo whose license does not allow it. Crop it, or take it over a
plain colour.
