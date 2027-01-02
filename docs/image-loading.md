# Image loading

Ruwel's image loader follows Coil 3, the loader that Jewel's Markdown images use. Jewel's oracle
uses Coil 3.2.0, so Ruwel matches Coil 3.2.0's steps and events. The epic is
[#625](https://github.com/rock3r/ruwel/issues/625).

This guide covers these parts:

- [#626](https://github.com/rock3r/ruwel/issues/626): requests, the loader and its components,
  interceptors, event listeners, slots, and how the pipeline follows Coil;
- [#645](https://github.com/rock3r/ruwel/issues/645): the dispatcher, which runs requests off the UI
  thread, cancellation, delivery to every window, and the showcase's Image loading page;
- [#628](https://github.com/rock3r/ruwel/issues/628): size resolution. The `RuneDecoder` reads each
  source's size from its header and decodes it at the size the request needs;
- [#627](https://github.com/rock3r/ruwel/issues/627): the memory cache, its keys, and the
  partitions that keep users apart;
- [#630](https://github.com/rock3r/ruwel/issues/630): the fetchers for local data: files, bytes,
  `data:` URLs and the app's embedded resources, with their keys and MIME types;
- [#631](https://github.com/rock3r/ruwel/issues/631): the network fetcher on native;
- [#632](https://github.com/rock3r/ruwel/issues/632): the disk store;
- [#633](https://github.com/rock3r/ruwel/issues/633): the disk cache under the network fetcher, and
  its HTTP cache policies;
- [#634](https://github.com/rock3r/ruwel/issues/634): `async_image`, presentations, and the
  showcase's Images page;
- [#643](https://github.com/rock3r/ruwel/issues/643): the resolver that turns a Markdown image's
  source into data for the loader.
- [#629](https://github.com/rock3r/ruwel/issues/629): merging equal requests, and account switches.
- [#636](https://github.com/rock3r/ruwel/issues/636): preloading into the memory cache and to the
  disk.

The code is in `rune-intui/src/ruwel/image/`. Later issues add the rest:

| Issue | Adds |
| --- | --- |
| [#647](https://github.com/rock3r/ruwel/issues/647) | `async_image`'s content scales, alignment and tint, and what an element with no size of its own loads |
| [#637](https://github.com/rock3r/ruwel/issues/637) | The component fixtures in the web harness; `async_image` and the showcase's Images page there, [lists of widths](#a-list-of-widths), [the web build](#on-the-web) and [its network fetcher](#the-network-on-the-web) are here |

The loader has built-in fetchers for files, bytes and `data:` URLs (see [Local data](#local-data)),
and for `http(s)` URLs (see [Remote images](#remote-images)). The one built-in decoder
is the `RuneDecoderFactory`, which an app adds to its components. The loader has a memory cache of 64 MiB by default, and default
keyers for URLs, files, bytes and resources.

## Use the loader

### Build a loader

```rust
use ruwel::image::{ComponentRegistry, ImageLoader};

let loader = ImageLoader::builder()
    .components(
        ComponentRegistry::new()
            .add_mapper(ResourceMapper)
            .add_keyer(UrlKeyer)
            .add_fetcher_factory(MyFetcherFactory)
            .add_fetcher_factory(ResourceFetcherFactory::new().add("logo.svg", &include_bytes!("logo.svg")[..]))
            .add_decoder_factory(MyDecoderFactory),
    )
    .memory_cache_bytes(32 << 20) // the default is 64 MiB; `no_memory_cache()` turns it off
    .interceptor(Logging)
    .event_listener(Arc::new(Timings::default()))
    .build();
```

One loader serves the whole app. Clones share it. `max_workers(n)` sets how many requests run at
once; the default is 8.

### Make a request

```rust
use ruwel::image::{ImageRequest, Scale, Size, SizeSpec};

let request = ImageRequest::new("https://example.com/cat.webp")
    .size(SizeSpec::Fixed(Size::new(256, 256)))
    .scale(Scale::Fill)
    .memory_cache_key_extra("version", "3");

let handle = loader.enqueue(request.clone());   // returns at once; a worker runs it
let result = loader.execute(request);           // waits; call it on a task thread
```

A request carries:

| Field | Default | What it does |
| --- | --- | --- |
| `data` | — | A URL, a path, bytes, a resource name, [a list of widths](#a-list-of-widths) (`ImageData::Widths`) or the app's own type (`ImageData::Custom`) |
| `size` | `SizeSpec::Original` | The target size in pixels: `Original`, `Fixed(size)` or `FromLayout(size)` |
| `scale`, `precision` | `Fit`, `Exact` | How the image fits the size, and whether the size must match |
| `memory_cache_key` | none | A key of its own. The keyers do not run |
| `memory_cache_key_extras` | empty | Extra parts of the memory cache key |
| `disk_cache_key` | none | The disk cache's key in place of the URL (see [The disk cache](#the-disk-cache)) |
| `placeholder_memory_cache_key` | none | An image from the memory cache to show while the request loads |
| `memory_cache_policy`, `disk_cache_policy`, `network_cache_policy` | `Enabled` | Turn reads and writes on or off |
| `partition` | none | Keeps one user's results away from another's. It is part of every memory cache key, so a request never gets an image that another partition cached. Private headers add to it (see [Partitions](#partitions)) |
| `web_credentials` | `Omit` | Whether the browser sends its cookies on the web. Anything but `Omit` needs a `partition` (see [Cookies on the web](#cookies-on-the-web)). |
| `method`, `body`, headers | `GET`, none, none | The HTTP request. A fetcher reads them from its `Options`, and sends another header with `Options::with_header`. Only a `GET` with no body uses the caches by default |
| `animate` | `false` | Plays an animated image. The memory cache keeps a still result apart from an animated one |
| `transformations` | empty | Changes to the decoded pixels, in order (see [Transform the pixels](#transform-the-pixels)) |
| `fetcher_factory`, `decoder_factory` | none | A factory that goes before the loader's own, for this request only |
| `extras` | empty | Values that components read, by `ExtraKey`. `max_size` and `animate` are extras |
| `listener` | none | Hears this request's start, success and error |

`ImageRequest::null()` makes a request with no data. It fails at once with `LoadError::NullData`: a
slot has the error when `load_into` returns, and `execute` returns it, also while every worker is busy.

### Add components

Each component checks the data itself, and returns `None` when it does not apply:

- A `Mapper` turns data into other data, such as a resource name into a URL. Every mapper runs, in
  order, on the data that the one before returned.
- A `Keyer` makes the memory cache key. The first key wins. After the app's keyers come the
  default ones (see [Cache keys](#cache-keys)). Data with no key is not cached.
- A `FetcherFactory` makes a `Fetcher` for data it supports. The fetcher returns encoded bytes
  (`FetchResult::Source`) or an image that is already decoded (`FetchResult::Image`). After the
  app's factories come the built-in ones for files, bytes, `data:` URLs and `http(s)` URLs.
- A `DecoderFactory` makes a `Decoder` for bytes it supports. The decoder returns an image.

A factory can decline by returning `None` from `create`. A fetcher or decoder can also decline when
it runs, by returning `Ok(None)`. Either way, the next factory tries. An `Err` ends the request.

```rust
struct WebpOnly;
impl DecoderFactory for WebpOnly {
    fn create(&self, r: &SourceFetchResult, _: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> {
        (r.mime_type.as_deref() == Some("image/webp")).then(|| Box::new(MyWebpDecoder::new(r)) as Box<dyn Decoder>)
    }
}
```

### Local data

The loader loads these kinds of data without the network. So they load when the request's
network policy forbids the network, for example `network_cache_policy(CachePolicy::Disabled)`.

| Data | Example | Fetcher | MIME type | Data source |
| --- | --- | --- | --- | --- |
| A file path | `ImageData::Path("/img/a.png".into())` | `FileFetcher` | From the extension | `Disk` |
| A `file:` URL | `"file:///img/a%20b.png"` | `FileFetcher` | From the extension | `Disk` |
| A URL with no scheme | `"/img/a.png"` | `FileFetcher` | From the extension | `Disk` |
| Bytes | `ImageData::Bytes(bytes)`, or a `Vec<u8>` | `BytesFetcher` | None. The decoder reads the content | `Memory` |
| A `data:` URL | `"data:image/png;base64,iVBO…"` | `DataUrlFetcher` | The URL's media type | `Memory` |
| An embedded resource | `ImageData::Resource("logo.svg".into())` | `ResourceFetcher` | From the name's extension | `Memory` |

The loader adds the first three fetchers itself, after the app's own fetcher factories. So an app
can still handle these kinds first. Resources need the app's table, so the app adds it:

```rust
use ruwel::image::{ComponentRegistry, ImageData, ImageRequest, ResourceFetcherFactory};

let resources = ResourceFetcherFactory::new()
    .add("logo.svg", &include_bytes!("../assets/logo.svg")[..])
    .add("avatar.png", &include_bytes!("../assets/avatar.png")[..]);
let components = ComponentRegistry::new().add_fetcher_factory(resources);

let request = ImageRequest::new(ImageData::Resource("logo.svg".into()));
```

Some details:

- A `file:` URL can have a host (`file://localhost/a.png`), a query and a fragment. The fetcher
  drops them, and decodes `%XX` escapes in the path. A URL with no scheme is a file path too, as in
  Coil.
- On Windows, the usual form is `file:///C:/img/a%20b.png`. `file://` and then a path, such as
  `file://C:\img\a b.png`, works too. A network folder has four slashes,
  `file:////server/share/a.png`, because the fetcher drops a host. `ImageData::Path` takes any path
  and needs no escapes.
- A `data:` URL can be base64 (`;base64,`) or percent-encoded text, such as an SVG. Base64 can
  leave out its padding and hold line breaks. The MIME type is the media type without its
  parameters, so `image/svg+xml;charset=utf-8` reports `image/svg+xml`.
- `mime_type_from_extension` and `mime_type_from_url` give Coil's MIME type for an extension or a
  URL. The decoder uses the MIME type to tell an SVG from a raster. Without one, it reads the
  content.
- On the web, a file path is a URL that the browser fetches (#637). The file fetcher declines
  there.

A missing file or resource fails with `LoadError::NotFound`. Check it with `is_not_found`:

```rust
if let Some(error) = loader.execute(request).error() {
    if error.is_not_found() {
        // Show a "missing image" state.
    }
}
```

A folder, a file that cannot be read, and a bad `data:` URL fail with `LoadError::Fetch`. Bytes
that are not an image fail in the decoder, with `LoadError::Decode`.

#### An edited file

A file's key does not change when the file changes, so the memory cache keeps showing the old
image. To load an edited file again, add its modification time to the key:

```rust
let request = ImageRequest::new(path).add_last_modified_to_file_cache_key(true);
```

The loader then reads the file's modification time and length when it makes the key. It is off by
default, as Coil's `addLastModifiedToFileCacheKey`, because it reads the file system for each
request. A request with it does not take the [fast path](#the-fast-path).

### Remote images

The loader loads `http(s)` URLs. An image from the network has the data source `Network`. The
request's method, headers and body go to the server. On the web the browser's `fetch` sends them,
with the rules in [The network on the web](#the-network-on-the-web); `HttpSettings` and the disk
cache below are native only.

`HttpSettings` sets how a loader uses the network:

```rust
use ruwel::image::HttpSettings;

let loader = ImageLoader::builder()
    .http(
        HttpSettings::new()
            .read_timeout(Duration::from_secs(5))
            .proxy("http://user:password@proxy.example.com:8080")
            .proxy_bypass("localhost,.example.com")
            .certificate_authority(include_bytes!("../assets/company-ca.pem")),
    )
    .build();
```

| Setting | Default | What it does |
| --- | --- | --- |
| `connect_timeout` | 10 s | The limit on DNS, the connection and TLS together |
| `read_timeout` | 10 s | The limit on each wait for data |
| `total_timeout` | 60 s | The limit on the whole request, with its redirects |
| `max_response_bytes` | 64 MiB | The largest response, after decompression |
| `max_per_host` | 4 | How many requests to one host run at once |
| `max_in_flight` | 6 | How many remote requests run at once. Keep it under `max_workers`, so that local images do not wait for the network |
| `proxy`, `proxy_bypass`, `no_proxy` | The environment's | See below |
| `certificate_authority` | None | A certificate authority to trust, in PEM. Call it again for more. The platform's stay trusted |

**Proxies.** By default they come from `HTTP_PROXY`, `HTTPS_PROXY` and `NO_PROXY`, or from the
system's settings on macOS and Windows. `proxy` replaces them for both schemes, `proxy_bypass` lists
the hosts that skip it, and `no_proxy` uses none.

**An authority of your own.** Give the authority and the server's certificate different subject
names. If the names are the same, Windows takes the server's certificate for one that signed itself.
It then refuses it, with "The signature of the certificate cannot be verified".

**Redirects.** The loader follows 10. One to another scheme, host or port drops `Authorization`,
`Cookie`, `Proxy-Authorization` and the headers that `private_header` marks.
A redirect's `Vary` counts as the image's own, so the memory cache keeps its results apart.

**Errors:**

| Case | Error |
| --- | --- |
| A status that is not 2xx, or a 304 with nothing stored | `LoadError::HttpStatus(status)` |
| The request's network policy does not allow reads | `LoadError::NetworkDisabled`. An image in the memory cache or the disk cache still loads |
| Anything else: DNS, TLS, a time limit, a response that is too large | `LoadError::Fetch(message)` |

### A list of widths

`ImageData::Widths` holds the same image at several widths: each source's width in pixels and its
URL. The loader loads the narrowest source at least as wide as the request's size, as Rune's
`url_set` picks. When no source is wide enough, or the width is undefined, it loads the widest.

```rust
let widths: Arc<[(u32, String)]> = Arc::from([
    (320, "https://example.com/cat-320.jpg".to_owned()),
    (640, "https://example.com/cat-640.jpg".to_owned()),
    (1280, "https://example.com/cat-1280.jpg".to_owned()),
]);
// At 2x, an element 200 pt wide is 400 px wide: it loads cat-640.jpg.
let request = ImageRequest::new(ImageData::Widths(widths)).size(SizeSpec::FromLayout(Size::ORIGINAL));
```

- The list needs no order. Of two sources of the same width, the first in the list loads.
- The source is picked before the keyers and the fetchers run, so the chosen URL is the data they
  see. Headers, partitions, the caches and the web's network fetcher work as for that URL, and two
  lists that pick the same source share it in the memory cache.
- A request that is sized from layout waits for its size, as any request does. A larger size later,
  from a restart or a new request, loads the wider source, not the narrow one in the memory cache.
- An empty list fails with `LoadError::NoWidths`.

### Markdown image sources

A Markdown image names its source as text: `![A cat](images/cat.png)`. An `ImageSourceResolver`
turns that text into `ImageData` for the loader, or `None`, as Jewel's `ImageSourceResolver` does.
Ruwel's Markdown component ([markdown.md](markdown.md)) does not draw images yet (#422); it will take a
resolver.

```rust
let resources = ResourceFetcherFactory::new().add("logo.svg", &include_bytes!("../assets/logo.svg")[..]);
let resolver = DefaultImageSourceResolver::with_root("/docs/guide", true).with_resources(&resources);
let data = resolver.resolve("images/cat.png"); // Some(ImageData::Path("/docs/guide/images/cat.png"))
```

`DefaultImageSourceResolver` tries its capabilities in order and takes the first result:

| Capability | Takes | Gives |
| --- | --- | --- |
| `PlainUri` | an absolute URI, such as `https://example.com/a.png` or `file:///a.png` | `ImageData::Url`, as it is |
| `Resources` | the name of a resource in the resolver's table, with or without a leading `/` | `ImageData::Resource`, without the `/` |
| `AbsolutePath` | an absolute path | `ImageData::Path`, as it is |
| `RelativePath(root)` | a relative path | `ImageData::Path`: the root and the path, with `.` and `..` resolved |

- **The default** has `PlainUri`, `Resources` and `AbsolutePath`, as Jewel's. Its resource table is
  empty until `with_resources`, which takes the table the loader fetches resources from.
  `with_root` adds `RelativePath`. `new` takes any capabilities in any order.
- **Failures.** With `log_failures`, a source that no capability resolves is written to the
  standard error, with the capabilities.
- **URIs** follow Java's `URI.create`: a URI has a scheme, the characters a URI may hold, and
  escapes of two hex digits. So `a b.png` is no URI, and `C:/a.png` is a URI with the scheme `c`:
  on Windows it resolves as a URL, not a path, as in Jewel, because `PlainUri` comes first.
  `[` and `]` go only in the query, the fragment or around an IPv6 host, so `https://x/a[1].png`
  is no URI, and `http://` with nothing after it is none either. Java also checks an IPv6
  address's grammar; Ruwel checks only that it holds hex digits, `:` and `.`.
- **Resources.** Jewel gives a resource as the URL of its file in the app's jar. A Rust app embeds
  its resources, so a resource stays `ImageData::Resource`, which a `ResourceFetcherFactory` loads.
- **Paths** are not read: a path that does not exist still resolves, as in Jewel. A path is one
  that Java's `Path.of` takes: on Windows, none of `<>"|?*`, no control character, no `:` but a
  drive's, and no name that ends in a space; elsewhere, no NUL.

The tests are Jewel's `DefaultImageSourceResolverTest` as a table, with the same inputs (`source_tests.rs`).
The showcase's Image loading page lists sources and what each resolver makes of them.

![The Markdown image sources on the Image loading page: each source, and what the default resolver and one with a root folder make of it](img/image-loading-sources.png)

### Size, scale and precision

Add the `RuneDecoderFactory` to decode images with Rune at the size each request needs:

```rust
use ruwel::image::{ComponentRegistry, ImageRequest, Precision, RuneDecoderFactory, Scale, Size, SizeSpec};

let cache = Arc::new(rune::ImageCache::new(waker));   // the window's waker
let components = ComponentRegistry::new()
    .add_fetcher_factory(MyFetchers)
    .add_decoder_factory(RuneDecoderFactory::new(cache));

let request = ImageRequest::new(url)
    .size(SizeSpec::Fixed(Size::new(128, 128)))   // pixels, not points
    .scale(Scale::Fit)
    .precision(Precision::Inexact);
```

The size says how large the image draws, in physical pixels:

| `SizeSpec` | Target |
| --- | --- |
| `Original` (the default) | The source's own size. Jewel's Markdown images use it |
| `Fixed(size)` | A size you choose. One side can be `Dimension::Undefined`, which never limits |
| `FromLayout(size)` | The size of the element that draws the image, at its first layout. The view fills it in (#647) |

`Scale` says how the source fits the target when their aspect ratios differ. `Fit` (the default)
keeps the whole image inside the target. `Fill` covers the target, so one side can be larger.

`Precision` says whether the size must match. With `Exact` (the default), Coil scales the image up
to the target. Rune never scales a raster up, so Ruwel loads the full source, and the image scales
up when it draws. With `Inexact`, a smaller image is good enough. An SVG always rasterizes at the
target size, up to 4096 px, whatever the precision.

Two more settings are request extras:

- `max_size(size)` limits the decoded size. The default is 4096 × 4096, as Coil's `maxBitmapSize`.
  It limits the result, not the memory that a decode uses on its way.
- `animate(true)` plays an animated GIF, WebP or APNG. It is off by default, because Coil on
  desktop shows only the first frame. An animation plays only when the source fits the target
  and the maximum size. Otherwise the result is the first frame.

Rune decodes a source of up to 8192 px a side whole. Two formats load over that, at any size
smaller than 8192 px:

- A PNG of up to 32768 px a side and 16384 × 16384 pixels in all: Rune decodes it a row at a time
  and scales the rows as they arrive, so it never holds the whole image (#640). A 12000 × 12000 PNG
  scaled to 1024 px takes 0.8 s and about 21 MB. The showcase's Images page loads a 12000 × 1200
  PNG panorama into a box 480 pt wide:

  ![A panorama of green hills under a blue sky, in a wide, short box](img/async-images-panorama.png)
- A JPEG: Rune decodes it at 1/8, 1/4 or 1/2 of its size, the smallest that covers the size asked
  for, and scales the rest of the way (#639). A 12000 × 12000 JPEG scaled to 1024 px takes 0.15 s
  and about 40 MB; an 8192 × 8192 one, decoded whole, takes 0.37 s and about 490 MB.

An interlaced PNG over 8192 px fails to load, and so does a JPEG over it that is lossless, CMYK,
deeper than 8 bits, or progressive and over 256 MiB of coefficients. Any other format over 8192 px
fails too.

The result says what happened. `SuccessResult::source_size` is the source's size, upright.
`is_sampled` is true when the image is smaller than the source; it is always true for an SVG, as
in Coil, because a larger request can rasterize it again. `is_still_frame` is true when the source
is animated and the image shows only its first frame. A slot's `ImageState::Success` carries
`source_size` and `is_still_frame` too.

Some examples, for a target of 100 × 100 px:

| Source | Scale, precision | Loaded |
| --- | --- | --- |
| 400 × 200 | `Fit`, either | 100 × 50 |
| 400 × 200 | `Fill`, either | 200 × 100 |
| 50 × 25 | `Fit`, `Exact` | 50 × 25 (Coil: 100 × 50) |
| 300 × 200 | `Fit`, either | 100 × 67 (Coil: 100 × 66) |
| JPEG stored 400 × 200, EXIF "turn 90°" | `Fit`, either | 50 × 100, upright |
| SVG with `viewBox="0 0 16 8"` | `Fit`, either | 100 × 50 |

### Transform the pixels

A `Transformation` changes a decoded image's pixels, as Coil's does. A request runs its
transformations in order:

```rust
use ruwel::image::{Bitmap, Transformation};

struct Grayscale;
impl Transformation for Grayscale {
    fn cache_key(&self) -> String { "grayscale".into() }
    fn transform(&self, mut input: Bitmap, _size: Size) -> Bitmap {
        for p in input.rgba.as_chunks_mut::<4>().0 {
            let luma = (p[0] as f32 * 0.2126 + p[1] as f32 * 0.7152 + p[2] as f32 * 0.0722).round() as u8;
            p[..3].fill(luma);
        }
        input
    }
}

let request = ImageRequest::new(url).transformations([Arc::new(Grayscale) as Arc<dyn Transformation>]);
```

`transform` gets the image after scaling, upright, as straight-alpha sRGB. It also gets the
request's target size. It can return an image of another size.

The rules:

- **The cache key** must name the transformation and all its parameters, such as `blur:8`. Two
  transformations with the same key share cached images.
- **Animations.** An animated source gives its first frame, also with `animate(true)`.
- **Threads.** On native, `transform` runs on one of Rune's decoder threads. On the web it runs on
  the main thread, so a slow one stops the page.
- **Decoders.** The `RuneDecoder` runs transformations. A request fails with
  `LoadError::Transform` when a custom decoder does not run them, or when a fetcher returns an
  image that is already decoded. A custom decoder reads `options.transformations` and sets
  `DecodeResult::is_transformed`.
- **Errors.** A result fails the request when a side is 0 or over 8192 pixels, or when the number
  of bytes does not match the size. So does a panic, on native.

### A request's own factory

```rust
let request = ImageRequest::new("app://avatar").fetcher_factory(Arc::new(AvatarFetchers));
```

The request's factory goes before the loader's. Two requests with their own factories are equal
only when both use the same `Arc`, or when both factories return the same `identity()`. Declare an
identity if you build the factory again in each view run; otherwise every run is a new request.

### The memory cache

The loader keeps decoded images in a `RealMemoryCache`, as Coil's `RealMemoryCache` does. It has two
levels:

- **A strong LRU, limited by bytes.** The default limit is 64 MiB. Each value counts its decoded
  pixel bytes, as below.
- **A weak level.** When the LRU evicts a value, the value stays reachable while a Ruwel result or
  a slot still holds it. A Rune element that only draws the image does not keep it reachable,
  because the element holds Rune's pixels and not the cache's value.

```rust
let cache = Arc::new(RealMemoryCache::new(32 << 20));
let loader = ImageLoader::builder().memory_cache(cache.clone()).build();

cache.remove(&key);         // from both levels
cache.trim_to_size(8 << 20); // evict from the LRU; evicted values move to the weak level
cache.clear();              // empty both levels
let stats = cache.stats();  // entries, bytes, hits and misses
```

A value counts for the decoded pixel bytes that Rune holds for its image, from Rune's
`Image::decoded_bytes` (#641): every mip level, and every frame of an animation. A 256 × 256 still
counts 349,524 bytes, and a 100-frame GIF of that size 34,952,400. Other memory, such as GPU
textures, is not counted. An image that still decodes counts 0 bytes until it is ready.

These values are not kept in the strong level, only in the weak one:

- a value larger than the whole limit, as in Coil;
- an image that plays an animation, which Coil keeps nowhere in memory. Rune keeps each
  animation's start in a window while anything holds its pixels, so a cache hit would resume it
  where the window last drew it, not at its first frame. The decoder says whether it plays
  (`DecodeResult::is_animated`). A still image, or an animation decoded as its first frame, is kept
  strongly even with `animate(true)`. A fetcher's own image cannot say, so with `animate(true)` it
  counts as playing.

A cached value answers a request only when it gives what a fresh load of that request would give.
Ruwel checks this in three ways, depending on the request and on what the decoder reported.

**The decoder reported its source.** Ruwel's own decoder reports the source it planned from
(`DecodeResult::source`). The cache then plans a fresh decode with the decoder's own rule
(`sizing::plan`), from every request field the decoder reads: size, `Scale`, precision, `max_size`
and `animate`. The cached value answers only when both of these hold:

- the fresh decode would play it the same way: a playing animation, a still first frame, or a
  still image;
- the fresh decode would give the same size, within one pixel. For an inexact request, the value
  may also be larger, as Coil's `Precision.INEXACT` allows.

**The request has transformations.** The key holds everything that decides the decode (see
[Pixel transformations](#pixel-transformations)), so the value answers when the keys are equal.

**The decoder did not report a source.** This happens for a fetcher's own image, a custom
decoder, and a format whose header Ruwel cannot read. The cache then uses Coil's rules
(`MemoryCacheService.isCacheValueValidForSize`):

| Cached value | Request | Valid when |
| --- | --- | --- |
| Not sampled | Original size, or inexact precision | Always, if the value fits `max_size` |
| Sampled | Original size | Never |
| Any | Exact precision | The size matches, with one pixel of tolerance |
| Any | Inexact precision | The value is the target size or larger, with one pixel of tolerance |
| A raster that was not sampled | A larger exact size | Always. Rune never decodes more pixels than the source has |
| An SVG | A larger exact size | Never. An SVG rasterizes again at the larger size |

`Scale` decides which side these rules compare, as in Coil. `max_size` limits only a defined side,
as the decoder does.

In every case, a value with `Vary` hashes answers only a request with equal hashes.

The test `cache_warmth_never_changes_what_a_request_gives` checks the first case end to end. It
loads every ordered pair of 15 request rows, with animation off and on, for a still PNG, an
animated GIF and an SVG: 1,350 pairs. In each pair, the second request must give what a fresh load
gives.

### Cache keys

The default keyers come after the app's keyers. They give:

| Data | Key |
| --- | --- |
| A URL | The URL |
| A file path | `file:` and the absolute path, with `%`, `?` and `#` escaped, so the key is a URL for the same file |
| A file, with `add_last_modified_to_file_cache_key(true)` | The key above, a NUL character, then `modified=<nanoseconds>,length=<bytes>` |
| Bytes | `bytes:sha256:` and a SHA-256 hash of the bytes |
| A `data:` URL | `data:sha256:` and a SHA-256 hash of the URL |
| A resource | `resource:` and its name |
| Custom data | None. An app keyer gives one |

A file with the modification time option gets no key when the loader cannot read its time, for
example when it does not exist. A path that is not UTF-8 gets no key either. Neither is cached.

A memory cache key holds:

- the request's own `memory_cache_key`, or else the keyers' key;
- the request's `memory_cache_key_extras`;
- the declared `identity()` of a request's own fetcher and decoder factories, as the extras
  `ruwel#fetcher` and `ruwel#decoder`;
- `ruwel#animated` for a request with animation on;
- the transformations, the target size and the decode settings of a request with transformations
  (see [Pixel transformations](#pixel-transformations));
- the request's partition.

Some requests do not use the memory cache. They get no key and fire no key events:

- a request with another method than `GET`, or with a body, unless it gives its own
  `memory_cache_key`;
- a request with its own fetcher or decoder factory that declares no identity, unless it gives its
  own `memory_cache_key`;
- data that no keyer keys, such as custom data.

### Partitions

The partition keeps users apart in every cache. A request gets one in two ways:

- The app gives one with `partition("session-42")`, such as a session identity. When the user
  changes, the app changes the partition.
- A request with a private header gets one from a SHA-256 hash of the private headers' names and
  values. The private headers are `Authorization`, `Cookie` and `Proxy-Authorization`, and any
  header that the app marks with `private_header(name)`.

A request's `full_partition()` holds both parts, and a third for a request that sends the browser's
cookies ([below](#cookies-on-the-web)). Two partitions are equal only when every part is. Header names
are not case-sensitive. The partition and the caches keep only the hash, never a header's value.

```rust
let alice = ImageRequest::new(url.clone()).header("Authorization", alice_token);
let bob = ImageRequest::new(url).header("Authorization", bob_token);
// Different partitions: Bob never gets Alice's cached image.
```

A request's placeholder key is read in the request's own partition, so another user's image never
shows while a request loads.

#### Account switches

When the user signs out or changes account, load each slot again with the new account's headers, or
with another `partition`. `load_into` then clears the slot's record before it returns: the state,
`last_good` and the cached image it holds. So the next frame shows nothing of the old account's, also
when the URL and the headers are the same. Nothing that the old account's request does later reaches
the slot.

Give the partition with the request if you can. An interceptor can also set it, but then the view
knows the partition only after the image loads:

- The app's request stays equal when the account changes, so it starts nothing. For an `async_image`,
  call the slot's `restart()`. A slot that the app fills with `load_into` has no restart (it returns
  false): load the request into a new `ImageSlot`.
- A slot drops such an image at its next request or restart, also when the account is the same. So
  `last_good` is empty while that request loads, and `use_existing_image_as_placeholder` shows the
  builder's placeholder.

A server that tells users apart by something that the request does not show, such as a client
certificate, needs a `partition`. Ruwel cannot see the difference.

### Merged requests

When several requests for the same image run at once, they share one fetch and one decode. Each has
its own size, keys, slot and events. Only the request that does the work fires the fetch and decode
events.

Requests merge only when every input that can change the result is equal: the data after the mappers,
the resolved size, scale and precision, the animation setting and the other extras, the request's own
fetcher and decoder factories, the headers, the keys, the resolved memory cache key (which changes
with a file when its modification time is in the key), the cache policies and the partition. A
request's listener and its placeholder key make no difference.

Some requests never merge:

- those that [do not use the memory cache](#cache-keys), such as a `POST`. A request with another
  method than `GET`, or with a body, does not merge even with its own key;
- one that a fetcher, a decoder or an interceptor runs with `execute`, inside another request;
- any request on the web. Two can overlap there while they wait for the network, and each then fetches
  on its own.

A response that [varies on `*`](#vary), or on a header that Ruwel cannot see, goes only to the
request that fetched it. The others then fetch on their own.

Cancelling one request leaves the others. When all are cancelled, the fetch stops.
`loader.in_flight()` lists the work that runs now, with the number of requests each is for.

### The disk cache

A loader with a disk cache keeps `http(s)` responses on disk, so they survive a restart. A loader
has none by default. The policy decides when a stored response answers a request:

```rust
use ruwel::image::{DiskStore, HttpCachePolicy, HttpSettings};

let loader = ImageLoader::builder()
    .disk_cache(DiskStore::in_app_cache_dir("com.example.notes")?)
    .http(HttpSettings::new().cache_policy(HttpCachePolicy::CacheControl))
    .build();
```

| Policy | A stored response | A new response |
| --- | --- | --- |
| `Default` | is always used | is stored |
| `CacheControl` | is used while it is fresh, and validated with the server after that | is stored, unless it or the request says `no-store` |

See [The HTTP cache policies](#the-http-cache-policies) for how `CacheControl` decides.

- **Data source.** A response from the disk reports `Disk`. A response that the server validated
  with a 304 reports `Network`, as in Coil, though its body comes from the disk.
- **What is stored.** A response with a 2xx status. A 304 updates the stored headers and keeps the
  body. Another status fails and changes nothing.
- **The key.** The request's `disk_cache_key`, or else the URL. The partition is part of it, so two
  users of one URL get an entry each (see [Partitions](#partitions)). So is the identity of a
  request's own fetcher factory. A request with another method than `GET` or with a body has no
  entry unless it gives its own `disk_cache_key`, and neither has one whose own fetcher factory
  declares no identity.
- **`Vary`.** A stored response answers only a request with the same values of the headers that it
  varies on. The entry keeps their SHA-256 hashes, never the values. A response that varies on `*`
  is not stored.
- **The request's policies.** `disk_cache_policy` turns reading and writing the disk on or off. A
  request with `network_cache_policy(CachePolicy::Disabled)` loads a stored response, also a stale
  one, and fails with `NetworkDisabled` when there is none.
- **An entry with no metadata** is always used. An app can fill the cache by hand that way, as in
  Coil.

`loader.disk_cache()` gives the store, with `len`, `size` and `clear`.

### `Vary`

A fetcher reports a response's `Vary` header in `SourceFetchResult::vary`, for example
`Vary::parse("Accept-Language")`. The memory cache then keeps a SHA-256 hash of each varied request
header's value, never the value. The cached value answers only a request with equal hashes.

A response is not cached when it varies on `*`, or on a header that Ruwel cannot always see. That is
`Cookie`, which the browser can set on the web.

### The fast path

`load_into` can show a memory cache hit before it returns, so the image is in the same frame as the
request. This is Coil's immediate dispatch of a cache hit, on a narrow path. The view takes it only
when all of these hold:

- the loader has no interceptors and no mappers, and has not shut down;
- the size is fixed or original, and the memory cache policy allows reads;
- the request has no private headers and no placeholder key, and may use the memory cache;
- the key needs no keyer of the app's, no file system call and no hash: the request gives its own
  key, or the app added no keyer and the data is a URL, a resource, or an absolute file path without
  the modification time option. Bytes, `data:` URLs and relative paths go to the queue;
- the cache's lock is free. The view only tries the lock, and never waits;
- the cached value has no varied headers, and its size fits.

On the fast path, `load_into` returns `Started { memory_cache_hit: true, .. }`, and the slot
already shows the image. A worker fires the hit's events later, the same events as a queued hit.
So no user code runs in the view. Every other request goes to the queue, where interceptors and
listeners see it as before.

### Interceptors

An interceptor wraps everything after it, the memory cache included. It can:

- watch: call `chain.proceed()` and look at the result;
- change the request or the size: `chain.with_request(r).proceed()`, `chain.with_size(s).proceed()`;
- answer without loading: return its own `ImageResult` and not call `proceed`.

```rust
struct Logging;
impl Interceptor for Logging {
    fn intercept(&self, chain: Chain<'_>) -> ImageResult {
        let data = format!("{:?}", chain.request().data);
        let result = chain.proceed();
        if let ImageResult::Success(s) = &result {
            println!("{data}: {:?}", s.data_source);   // MemoryCache on a hit
        }
        result
    }
}
```

Interceptors run in the order they were added. An interceptor cannot set the data to null; the
request then fails with `LoadError::Interceptor`.

### Event listeners

An `EventListener` hears every step of every request. Each method does nothing by default, so a
listener overrides only what it needs. Give the loader one listener with `event_listener`, or a
factory that makes one for each request with `event_listener_factory`. Listeners must be
`Send + Sync`, because they run on the loader's workers.

A request's own `listener` hears its start, success, error and cancel. It runs right after the
event listener's method of the same name.

### Slots

An `ImageSlot` holds a request's result. It replaces Coil's `Target`. The app keeps the slot in
its state, and clones share the record.

```rust
let slot = ImageSlot::new();
loader.load_into(&slot, ImageRequest::new(url.clone()));   // Started { generation: 1, handle }
loader.load_into(&slot, ImageRequest::new(url.clone()));   // Unchanged: nothing starts
loader.load_into(&slot, ImageRequest::new(other_url));     // Started { generation: 2, .. }: cancels 1

let snapshot = slot.snapshot();   // request, partition, generation, revision, state, last_good
```

`load_into` returns at once. A worker writes the loading state and then the result into the slot.

- An equal request starts nothing. The request's `listener` is not part of equality.
- If the slot's request was cancelled, an equal request starts it again. So a view that asks for
  the same image on every run loads it again after a cancel.
- While that retry waits in the queue, an equal request starts nothing.
- After `shutdown`, an equal request starts nothing. Otherwise each view run would load the image,
  `shutdown` would cancel it and wake the window, and the view would load it again.
- A different request gets a new generation. A result for an older generation is dropped.
- The revision goes up by 1 with each change. A memoized view takes it as an input.
- `state` is `Empty`, `Loading` (with a cached placeholder, if any), `Success`, `Error` or
  `Cancelled`.
- A new request for the slot cancels its old one. If two threads load into one slot at once, the
  slot keeps the newest generation's request. Dropping the last clone of the slot also cancels its
  request.
- `last_good` is the newest image that loaded. A request in another partition clears it, and the
  state, at once. While the slot holds it, the memory cache's weak level still finds it.
- `try_snapshot` never waits for the lock, so a view can use it.

A view usually does not call `load_into`: see [Show an image with `async_image`](#show-an-image-with-async_image).

### Show an image with `async_image`

`async_image` (#634) loads an image and shows it, as Coil's `AsyncImage` does. The app's state owns
two things for it: the slot, and an `ImagePresentation` for each place that shows the slot.

```rust
// Once, in `AppSpec::setup`, where the window registers its waker:
let presentation = slot.presentation(&registration);

// In the view:
let request = ImageRequest::new(url).size(SizeSpec::FromLayout(Size::ORIGINAL)).scale(Scale::Fill);
async_image(&s.loader, &s.presentation, &request)
    .content_description("A cat")
    .placeholder(spinner(t))
    .error(failed(t))
    .build()
    .size(96.0, 96.0)
```

| Loading | Loaded, failed and no data | Dark |
| --- | --- | --- |
| ![A grid of spinners](img/async-images-loading.png) | ![A grid of images, with a failed one and one with no data](img/async-images.png) | ![The same page in the dark theme](img/async-images-dark.png) |

- **`placeholder`, `error` and `fallback`** take any element. `fallback` shows when the request has
  no data, and its default is `error`. If the request's placeholder key is in the memory cache, that
  image shows instead of `placeholder`.
- **`content`** draws every state itself, from the `ImageState`. It is Coil's `SubcomposeAsyncImage`.
- **Size.** With `SizeSpec::FromLayout`, the image loads at the element's size times the window's
  scale, so give the element a size. The size inside the spec counts for nothing. `Scale::Fill`
  crops the image to the element, and `Scale::Fit` shows all of it. As in Coil, the first layout of
  a request fixes the size: an element of no size waits for one, also for a new request after it
  shrank to nothing, and later sizes or window scales load nothing. A new request in the same update
  as a resize loads at the size of before, since the view runs before layout. So an element that grows after its image loads shows that image scaled up and
  softer. To load it at the new size, call `slot.restart()` or make another request. Each axis
  loads as Compose's constraints would bound it, which Rune's `El::on_layout_bounds` gives (#743).
  An image with no width of its own in a row loads at the width left in the row.
  An axis that a scroll viewport leaves unbounded loads at the source's own size, as Coil loads an
  axis with no bound, even when layout makes the element as wide as the row. A size fixed on the
  element itself loads at that size, and at 0 the element waits, as in Coil. The oracle's
  `CoilResizeTest` checks the behaviour that Ruwel copies.
- **Content scale.** `.content_scale(ContentScale::…)` takes Compose's seven content scales: `Fit`
  (the default, or `Crop` for a request with `Scale::Fill`), `Crop`, `FillBounds`, `FillWidth`,
  `FillHeight`, `Inside` and `None`. `.alignment(horizontal, vertical)` places an image smaller than
  the element, or picks the part of a larger one that shows; the default is the centre. Rune's
  layout picks the size, so the first frame is right. The
  `async_image_scale` parity fixture compares each content scale and four alignments with Coil's
  (`rune-intui/parity/src/fixtures/async_image_scale.rs`).
- **Retry.** `slot.restart()` loads the image again, for example from a button, at the element's
  size of now. Drawing an image that failed or was cancelled does not load it again.
- **State.** `slot.state()` is the state at the size that was asked for last, and
  `slot.state_for(size)` at one size.
- **Layout.** The element uses `on_layout_bounds`. Put your own on an element around it.

Draw the image in every window that has a presentation of the slot, and let `poll` compare
`slot.revision()`, as in [Register each window](#register-each-window).

The `async_image` parity fixture compares four images with Coil 3.2.0's `AsyncImage` in the Jewel
oracle: a loaded image, the placeholder of a load that never ends, the error of a failed load and
the fallback for no data (`rune-intui/parity/src/fixtures/async_image.rs`).

#### Crossfade

`ImageRequest::crossfade(true)` fades a loaded image in over 200 ms, and `crossfade_millis(ms)` sets
another length (#635). The fade follows Coil 3.2.0's `CrossfadePainter`, linear, under its rules:

- Only a success that is not from the memory cache, and that follows a load, fades. An image that
  is already loaded shows at once, as does a size that has loaded before, when the presentation
  goes back to it, and an image in a presentation that showed nothing before.
- With `content`, the app draws every state itself, so nothing fades.
- The image fades in over what the presentation showed while it loaded: the builder's placeholder
  fades out at the same time. A placeholder from the memory cache stays whole until the fade ends.
- With `use_existing_image_as_placeholder(true)`, a new request shows the image that the
  presentation showed before while it loads, and the new image fades in over it.
- The fade starts at the frame that first draws the image, so an image that loads off screen fades when it is scrolled in. At
  its end it lets the placeholder go, also in a window that draws nothing more.
- An image that leaves the tree during its fade shows at once when it is back.
- Under Reduce Motion the image shows at once, in a view that `ruwel::fonts::app` or `ruwel::app_view::run` runs. A switch to another partition drops the fade.

Neither setting is part of the request's equality: switching the crossfade does not load the image
again. The Images page of the showcase has a switch for it and a **Load again** button.

The Images page's grid has a second page. **Next page** turns to it, and its images load as the
first page's did. **Preload next page** runs [`preload`](#preload-an-image) for the other page's
images, at the tiles' size in pixels at 2x, so that Next page then shows them at once from the
memory cache. The `images-next-page` scene preloads the second page and turns to it.

![The tile at nine frames from the click on Load again: the loaded image, the placeholder, then the image fading in over 200 ms](img/async-image-crossfade.png)

#### Sizes and lifetimes

Each size that a slot shows at is a *target* with its own request and result. Two places with one
size share one request, also in two windows. A target stays while a presentation holds it:

- A presentation lets its target go when it shows another size, when the app drops it, or when its
  window drops its registration.
- A target that no presentation holds is a *spare*. The slot keeps two of them for each window, so a
  size that comes back shows at once. An older spare is cancelled, and its late result is dropped.
  A window's spares go when the window drops its registration.
- Dropping the slot and its presentations cancels everything. Rune has no event when an element
  leaves the tree, so an app that stops showing an image must drop its presentation.

A new size shows the placeholder until it has loaded.

#### A list of images

`ImageSlots` keeps a slot for each item, by the item's own identity. A row's number does not do:
when the list is sorted, each item must keep its image.

```rust
s.images.set(s.items.iter().map(|item| item.id), &registration);   // when the list changes
async_image(&s.loader, s.images.get(&item.id).expect("set"), &request)
```

#### Inside `memo_pure`

A memoized view with an image takes `slot.revision()` in its props. Otherwise it keeps the old
state on the screen. The layout lint's `stale-image` rule finds that mistake in debug builds.

#### Accounts

Give each user's requests a [partition](#partitions). A view checks it before it draws: after the
user changes, it shows nothing of the last user's, not even for a frame while the slot is locked.

### Run requests off the UI thread

`enqueue` and `load_into` put the request in the loader's queue and return at once. A worker, on
one of Rune's task threads, runs the pipeline. Listeners, interceptors, fetchers and decoders all
run on the workers, never on the UI thread.

`execute` waits for the result. Call it from a task thread, never from the UI thread. With no data
it needs no worker: it runs in place and returns the error at once. Called from
one of the same loader's workers, for example in an interceptor, it runs the request in place, so
that it never waits for a worker it holds itself. `shutdown` still cancels it, and after
`shutdown` it does not start. Called from another loader's worker, it queues as any request does,
so it keeps that loader's `max_workers`; when that loader's worker in turn waits for a request on
the first loader, the request runs in place there too, so two loaders that load through each other
never deadlock. It is not on the web, where nothing may block.

### Preload an image

`preload` fills the memory cache before a view needs the image. It runs the request without a
slot, as Coil's preloading recipe enqueues a request without a target, and returns at once:

```rust
for url in next_page {
    loader.preload(ImageRequest::new(url.clone()).size(SizeSpec::Fixed(Size::new(256, 256))));
}
```

A view that later makes an equal request finds the image in the memory cache, on the fast path
when it can take it. Equal means the same data, partition and memory cache key, and a size and
scale that the cached image is valid for: preload at the size the view will ask for. The handle
cancels it, as any request's does.

`preload_to_disk` fills the disk cache instead, as Coil's recipe for it does. It runs the request
with the memory cache off, so it neither reads nor fills it, and with a `BlackholeDecoderFactory`,
so it fetches the bytes and skips the decode:

```rust
loader.preload_to_disk(ImageRequest::new(url));
```

It drops the request's transformations: there is nothing to transform, and the disk key does not
depend on them. With the image in memory and the disk empty, it still fetches into the disk. A view that later
makes the request loads it from the disk, as `Disk`. The fetch writes to the disk only through a
loader with a [disk cache](#the-disk-cache) and a request that may be stored there. The event
listener sees `decodeStart` and `decodeEnd` for `BlackholeDecoder`, as Coil's does, and no other
decoder. The request's result is one shared empty image: a transparent pixel.

### Cancel a request

```rust
let handle = loader.enqueue(request);
handle.cancel();          // Coil's Disposable.dispose
handle.is_cancelled();    // true
handle.is_disposed();     // true once it ended or was cancelled

slot.cancel();            // cancels the slot's current request
loader.shutdown();        // cancels everything, and every request after it
```

| When | What happens |
| --- | --- |
| Queued | The request never runs. The slot reports `Cancelled` at once. A worker fires `onCancel`, and no other event |
| Running | The slot reports `Cancelled` at once. The pipeline stops before its next step and drops its result. A worker fires `onCancel`. If the request does the work for others too, that work goes on, and `onCancel` fires when it ends |
| Ended | Nothing changes, and no event fires |

A fetcher or decoder that runs for a long time reads `options.cancel` and stops early. An
interceptor reads `chain.is_cancelled()`. `execute` returns `LoadError::Cancelled` for a cancelled
request.

A request cancelled while Rune decodes its image ends at once and frees its worker. Rune skips the
decode if it was still queued, but finishes one that has started (#638).

### Register each window

Rune's waker wakes one window. So each window registers its own waker in its `AppSpec::setup`:

```rust
setup: Some(|s, waker| {
    s.registration = Some(s.loader.register_waker(waker));
}),
poll: Some(|s, _clock, _tx| {
    // A worker wrote a slot: run the views again if its revision moved.
    let revision = s.avatar.revision();
    std::mem::replace(&mut s.seen, revision) != revision
}),
```

After a worker writes a slot, it calls every registered waker. Each shown window then polls and runs
its views again. A hidden window runs its views when it is shown. Dropping the registration removes
the waker.

### On the web

The loader runs in the web build. A browser page has one thread, so there is no worker thread: a
worker is a task that runs on the browser's thread after the current event. `execute` and
`RequestHandle::wait` are not there, because nothing may block that thread.

- Bytes, `data:` URLs and the app's resources load as on native, at the same sizes (#628).
- A file path is not a file in a browser. The file fetcher declines it, and the request fails.
- `http(s)` URLs load with the browser's `fetch`, through `WebFetcherFactory` (below).
- A slot can report `Success` while Rune still decodes the image: its size is `None` until then.
  Rune wakes the cache's waker when the image is ready.
- A cancel stops a request that has not run. Once Rune decodes, the decode cannot stop; a newer
  request for the slot drops the older one's result.

#### The network on the web

`WebFetcherFactory` is the web's network fetcher, in place of `HttpFetcherFactory`. It runs in a
loader task, starts a `fetch`, and waits for the response with `rune::task::wait`, which suspends
the task's fiber while the page goes on. That needs WebAssembly JS Promise Integration (JSPI),
which Chromium has from version 137, and Rune's task runners. Ruwel's web entry starts them
(`rune-intui/src/lib.rs`). An app with its own entry calls `rune::task::start_runners()` from a
`#[wasm_bindgen(jspi)]` export. Without JSPI or the runners, a network request fails at once with
a `LoadError::Fetch` that says so.

What the browser's `fetch` gets, and what differs from Coil's network fetcher on the web (Ktor
3.1.0's JS engine, which leaves `credentials` and `cache` at the browser's defaults):

- **Method, headers and body** are the request's. A header that needs it gets a CORS preflight.
  A server that sends no CORS headers for the page's origin gets a refused response, which fails
  with a `LoadError::Fetch`.
- **No cookies, unless the request asks.** A `fetch` has `credentials: "omit"`. Coil sends the page's
  cookies to its own origin (`same-origin`). Ruwel leaves them out, because its caches cannot see
  them and would share one user's image with another. See [Cookies on the web](#cookies-on-the-web).
- **Some headers never leave the page.** The browser drops a header that a page may not set, such as
  `Cookie`, `Host` or `Origin`, and reports no error. The browser checks measure this for `Cookie`.
- **No browser cache for a partition.** A request with a partition, from the app or from a private
  header, has `cache: "no-store"`, so the browser's HTTP cache cannot answer it with another
  user's response. Other requests use the browser's cache as usual. Coil uses it for every
  request.
- **`Vary`.** The browser shows a cross-origin response's `Vary` only when the server lists it in
  `Access-Control-Expose-Headers`, and never shows the `Vary` of a redirect it followed. A
  response whose `Vary` the page cannot read, cross-origin or behind a redirect, might vary on
  anything, so the memory cache does not reuse it: an equal request fetches and decodes
  again. Without a partition the browser's HTTP cache usually serves the bytes, so the cost is
  mostly the decode. A server you control can lift this with
  `Access-Control-Expose-Headers: Vary`: the memory cache then reuses its images as on native,
  unless they come through a redirect.
- **Redirects.** The browser follows them, and drops `Authorization` on a redirect to another
  origin. A request with another private header has `redirect: "error"`, so a redirect fails it,
  since the browser would send that header on to the new origin.
- **Cancel.** A cancel aborts the `fetch` through its `AbortController`, also while the response
  arrives, and the slot reports `Cancelled`.
- **Status.** A status other than 2xx fails with `LoadError::HttpStatus`. Every result reports
  `DataSource::Network`: the web has no disk cache.
- **Not on the web:** `HttpSettings` (timeouts, the response size limit, proxies, DNS and
  certificates are the browser's), the disk cache and the per-host limits.

#### Cookies on the web

Some servers know the user by a cookie. A request can ask the browser to send it:

```rust
use ruwel::image::{ImageRequest, WebCredentials};

let avatar = ImageRequest::new("https://example.com/me/avatar.png")
    .web_credentials(WebCredentials::SameOrigin)
    .partition(format!("account-{account_id}"));
```

| `WebCredentials` | The browser sends its cookies |
| --- | --- |
| `Omit`, the default | never |
| `SameOrigin` | only to the page's own origin |
| `Include` | to every origin |

Use `SameOrigin` if the images come from the page's own origin. With `Include`, a redirect can lead to
another server, and the browser then sends that server's cookies too. It does so even if that server does
not let the page read the answer: CORS decides who reads an answer, not whether the request is sent.

**The partition is required.** Ruwel cannot see these cookies, so it cannot tell two users apart. Without
a partition, or with an empty one, the request fails with `LoadError::CredentialsWithoutPartition` and
nothing is fetched. This also holds for a preload, and for a request with an `Authorization` header: the
cookies can change while that header stays the same. Name the account with an identifier that is not
secret, and never with a session token: the partition shows in a request's `Debug` text.

The rule is the same on the desktop, so you see the error there too. The desktop has no browser cookies
to send, but the setting is still part of the partition there: an image that loaded with `Include` does
not answer a request with `Omit`, also when they share a `memory_cache_key`. On the web the browser's
HTTP cache is not used either.

**When the account changes**, do these steps in this order:

1. Stop making requests for the old account, and cancel those that have not ended. Cancel a preload
   through its handle.
2. Change the cookies, by signing out or in.
3. Make the new requests, with the new account's partition.

The browser reads the cookies when a fetch starts, not when the app makes the request. Without the first
step, a request that still waits in the queue gets the new user's image, and the cache keeps it under the
old account's partition. Another tab can also change the cookies. Ruwel does not notice, so the app must
find out and then do steps 1 and 3.

**What the server must send** for `Include` to another origin:

- `Access-Control-Allow-Origin` with the page's exact origin. The browser refuses `*`, and the request
  fails with a `LoadError::Fetch`.
- `Access-Control-Allow-Credentials: true`.

The browser still decides which cookies it sends. A cookie's `SameSite` attribute, or a browser setting
that blocks third-party cookies, can hold one back. The server then sees a request without it. A response
to a request with cookies can also set new ones.

The showcase's Image loading page has a row with the three modes, with and without a partition:

![The cookie row, with Include selected: the request with a partition loads, and the one without fails](img/image-cookies.png)

#### Decoding on the web

Rune decodes a PNG, an APNG and an SVG on the browser's thread, in one piece, so no frame draws
while it runs. Measured in headless Chrome 158 on an Apple M1 Max, a frame every 16.7 ms
before the decode:

| 4096 × 4096 source | Longest frame, through the loader | Straight through Rune's `ImageCache` |
| --- | --- | --- |
| PNG | 550 ms | 517 ms |
| APNG, 2 frames, animation on | 1117 ms | 1067 ms |
| SVG, rasterized at 4096 px | 1817 ms | 1817 ms |

The loader's own steps add at most about 60 ms; the rest is Rune's decode. The 12000 × 1200 px PNG
panorama of the showcase's Images page, loaded at 960 × 96 px, takes 83 to 86 ms from its bytes to
the decoded image, the loader's steps included: six page loads of the release build in headless
Chrome 159 on an Apple M1 Max, at a display scale of 2. Until Rune decodes off the browser's thread ([WEB_DECODE_OFF_THREAD.md](rune-requests/WEB_DECODE_OFF_THREAD.md)), an app
on the web should ask for images at the size it draws them, not at the 4096 px maximum.

A web build with the `web-checks` feature runs the loader's browser checks instead of the showcase when the URL ends in
`#image-loader-check`, `#image-loader-frames` or `#image-loader-draw`. `rune-intui/tests/web/image_loader.mjs`
serves `out/web`, opens them in headless Chromium through Playwright, fails if a check fails, and prints the
frame times above. It also opens the showcase's Images page (`#images`) and fails unless each
`async_image` there shows its image, or its stand-in for the image that fails and the one with no
data. On `#image-loader-draw` it watches the pixels of four images for 3 seconds: an APNG stays on its
first frame with animation off and plays with it on, one over the maximum size stays on its first
frame, and a 6000 px PNG shows whole. A fifth image, in two places, changes its session: both drop the
old user's image before the new one arrives:

```sh
./web.sh --features web-checks
node rune-intui/tests/web/image_loader.mjs
```

The nightly run plays it on a computer without a GPU ([CI.md](CI.md)).

The script also starts `rune-intui/tests/web/image_server.mjs` on a second origin and gives it to
the page as `?images=ORIGIN`, so the network checks fetch cross-origin, under CORS. The page takes only
an origin on `127.0.0.1`, and a build without the feature has no checks, so a link can never make a
published showcase send these requests. The server
answers with PNGs of a given size and colour, statuses, redirects and a login cookie. Each request
can be delayed, and can carry or leave out CORS, `Vary` and `Cache-Control` headers. The server
records every request it gets, with its headers, and marks a request the client aborted. After the
checks, the script looks at what reached the server for each network check: the headers, a cookie
only when the request asks for it, two requests for a partition, an abort on a cancel, and nothing for a request the policy
forbids or that was cancelled before it ran. Its own
tests run with `node --test rune-intui/tests/web/`.

Another script compares the pixels of two `async_image` fixtures in a browser with the desktop's. See
[PARITY_HARNESS.md](PARITY_HARNESS.md#in-a-browser).

### The showcase page

The showcase's Image loading page loads three images from a fetcher that waits 0.6, 1.2 and 1.8 s.
Its loader runs two requests at once, so the third waits in the queue. The page has Load and Cancel
buttons, a memory cache panel and the loader's event log.

The cache panel shows the cache's entries, bytes, hits and misses, and has a Clear cache button.
Each Load is a new request for the same URLs, so a second Load hits the cache. The images then show
in the same frame, through the fast path, and their tiles say "From cache".

Below the log, the page loads five sources at the size of their 64-point tiles, 128 px at 2x.
Each tile shows the source size and the loaded size. The JPEG has an EXIF orientation, and loads
upright. The 2048 px SVG rasterizes at the tile's size. The first GIF plays, because it fits. The
second GIF has a maximum size of 64 px, so it loads as a still first frame.

![The sizing row: five sources with their source and loaded sizes](img/image-loading-sizes.png)

The next row loads one image of each local kind through the built-in fetchers: a JPEG file from the
temporary folder, PNG bytes, an SVG in a percent-encoded `data:` URL, and the showcase's own icon
as an embedded resource. Each tile says where its image came from.

![The local data row: a file from disk, and bytes, a data: URL and a resource from memory](img/image-loading-local.png)

The next row has a transformation picker: none, grayscale, blur, or both in that order.

![The transformed row, with the grayscale and the blur](img/image-loading-transformed.png)

Then the page lists Markdown image sources and what the default resolver and one with a root
folder make of each (see [Markdown image sources](#markdown-image-sources)).

The last row loads from the network when you press its button: a WebP, an SVG behind a redirect,
and an image that is missing. The first press opens the showcase's disk cache, in its cache folder.
Under the row are the HTTP cache policy, the disk cache's entries and bytes, and a Clear disk cache
button. Each press is a new request. After Clear cache, the next press loads the two images from
the disk, and their tiles say "From disk". The 404 is not stored. Preload to disk fetches the row
into the disk cache with `preload_to_disk`, without loading it into the tiles. The policy switch
builds the loader again with the other policy.

![The network row loaded a second time: two images from the disk, one that failed with status 404, and the disk cache with their two entries](img/image-loading-network.png)

The photo is [A wild cherry in flower](https://commons.wikimedia.org/wiki/File:Fr%C3%BChling_bl%C3%BChender_Kirschenbaum.jpg)
by Benjamin Gimmel, [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/), made smaller. The logo is
[Rust's](https://github.com/rust-lang/rust-artwork/tree/master/logo),
[CC BY](https://creativecommons.org/licenses/by/4.0/).

The last row loads an account's image into two views at once. The two requests share one fetch, so
the list under the buttons shows one line for both. Switch account loads the other account's image:
the views clear at once. Each account's image then comes from the cache for that account only.

![Two views load Ann's image, with one line in flight for two requests](img/image-loading-merged.png)

| Loading | Done | Cancelled | From the cache |
| --- | --- | --- | --- |
| ![Red and Green load with spinners; Blue waits in the queue](img/image-loading-loading.png) | ![All three images loaded, with their events in the log](img/image-loading-done.png) | ![All three requests cancelled; the log shows onCancel for each](img/image-loading-cancelled.png) | ![The second Load: all three images from the memory cache, with 3 hits](img/image-loading-cached.png) |

The scenes are `image-loading` (the sizing row), `image-loading-transformed`, `image-loading-loading`,
`image-loading-done`, `image-loading-cancelled`, `image-loading-cached`, `image-loading-merged`,
`image-loading-done-dark` and, on native, `image-loading-network`. That one empties the disk cache,
loads the network row from the internet, empties the memory cache and loads the row again:

```sh
cargo run --bin showcase -- --snap out.png --scene image-loading-cached --scale 2 --size 720x740
cargo run --bin showcase -- --snap sizes.png --scene image-loading --scale 2 --size 720x1500
cargo run --bin showcase -- --snap merged.png --scene image-loading-merged --scale 2 --size 720x1900
```

In the dark theme, the log shows the queue at work: Blue starts only when Red's worker is free.

![The done scene in the dark theme: Blue's onStart comes when Red ends](img/image-loading-done-dark.png)

## How it works

### The pipeline

```mermaid
flowchart TD
    A[execute or load_into] --> B{data is null?}
    B -- yes --> ERR[onError]
    B -- no --> C["slot: Loading (cached placeholder)<br/>onStart"]
    C --> D[resolveSizeStart / resolveSizeEnd]
    D --> I1[interceptor 1 ... interceptor n]
    subgraph Engine["Engine (after the last interceptor)"]
        E1[mapStart / mapEnd] --> E2["keyStart / keyEnd<br/>(skipped for a request's own key)"]
        E2 --> E3{memory cache hit?}
        E3 -- no --> M{"equal request in flight?<br/>(#629)"}
        M -- yes --> MW[wait for its result] --> W
        M -- no --> F["fetch: try each factory<br/>(a request's own factory first)"]
        F --> G{FetchResult}
        G -- Image --> W[write memory cache]
        G -- Source --> H["decode: try each factory<br/>(a request's own factory first)"]
        H --> W
    end
    I1 --> E1
    E3 -- yes --> R[result]
    W --> R
    R --> I2[back out through the interceptors]
    I2 --> S["slot: Success or Error<br/>onSuccess or onError"]
```

Each step is one function:

| Step | Ruwel | Coil 3.2.0 (`coil-core/src/commonMain/kotlin/coil3/`) |
| --- | --- | --- |
| Null data fails before start | `loader.rs`, `load_into`, `execute` and `run` | `RealImageLoader.kt:107-110` |
| Placeholder, `onStart`, request listener | `loader.rs`, `run` | `RealImageLoader.kt:120-124` |
| Size | `loader.rs`, `run` | `RealImageLoader.kt:126-130` |
| Interceptor chain, engine last | `intercept.rs`, `Chain::proceed` | `RealImageLoader.kt:54-60`, `132-143`; `intercept/RealInterceptorChain.kt:28-34` |
| Map | `intercept.rs`, `engine` | `intercept/EngineInterceptor.kt:60-63` |
| Key | `intercept.rs`, `memory_cache_key` | `memory/MemoryCacheService.kt:34-61` |
| Memory cache read | `intercept.rs`, `engine` | `intercept/EngineInterceptor.kt:65-72` |
| Size check of a cached value | `memory.rs`, `is_valid` | `memory/MemoryCacheService.kt:78-165` |
| Strong and weak levels | `memory.rs`, `RealMemoryCache` | `memory/RealMemoryCache.kt`, `memory/StrongMemoryCache.kt`, `memory/WeakMemoryCache.kt` |
| A request's own factories first | `components.rs`, `with_first` | `intercept/EngineInterceptor.kt:118-123` |
| Fetch loop | `intercept.rs`, `execute` | `intercept/EngineInterceptor.kt:153-184` |
| Decoded fetch result skips decoders | `intercept.rs`, `execute` | `intercept/EngineInterceptor.kt:133-140` |
| Decode loop | `intercept.rs`, `decode` | `intercept/EngineInterceptor.kt:186-219` |
| Transformations | `decoder.rs`, `RuneDecoder::load_scaled`; `transform.rs` | `intercept/EngineInterceptor.kt:147-149` |
| Built-in fetchers after the app's | `components.rs`, `new_fetcher` | `RealImageLoader.kt:293-302` |
| Files, bytes, `data:` URLs | `fetch.rs`, `FileFetcher`, `BytesFetcher`, `DataUrlFetcher` | `fetch/FileUriFetcher.kt`, `fetch/ByteArrayFetcher.kt`, `fetch/DataUriFetcher.kt` |
| `http(s)` URLs | `http.rs`, `HttpFetcher` | `coil-network-core`, `NetworkFetcher.kt` |
| Default keys | `fetch.rs`, `local_key` | `key/FileUriKeyer.kt`, `key/UriKeyer.kt`, `map/PathMapper.kt` |
| MIME types | `fetch.rs`, `mime_type_from_extension` | `util/mimeTypes.kt` |
| Memory cache write | `intercept.rs`, `engine` | `memory/MemoryCacheService.kt:198-218` |
| Slot, then success or error events | `loader.rs`, `finish` | `RealImageLoader.kt:145-149`, `175-206` |

### Size resolution

The size resolves on the worker, before the interceptors (`loader.rs`, `run`). Every `SizeSpec`
resolves at once: `FromLayout` carries the size that the view measured. The decoder does the rest
on the worker, in `decoder.rs` and `sizing.rs`:

```mermaid
flowchart TD
    B[fetched bytes] --> H{"header<br/>(sizing.rs, read_header)"}
    H -- "SVG (MIME type or content)" --> S["view box, or width and height,<br/>or 512 × 512"]
    H -- raster --> R["image crate: size, EXIF orientation,<br/>animated or not"]
    H -- "unknown format" --> U["load_scaled at the maximum size<br/>no source size"]
    S --> P["plan: Coil's output size<br/>→ the square's side"]
    R --> P
    P --> A{"animate, animated,<br/>fits target and maximum?"}
    A -- yes --> L["ImageCache::load<br/>(every frame)"]
    A -- no --> Q["ImageCache::load_scaled(bytes, side, 1.0)<br/>(first frame only)"]
    L --> W["wait on the worker (native)"]
    Q --> W
```

Rune's `load_scaled` fits the source into a square and keeps its aspect ratio. So `plan` first
computes the size that Coil's desktop decoder would give, then asks Rune for a square whose side
is the longer side of that size:

1. Coil's `DecodeUtils.computeDstSize` gives the destination size. The original size is the source
   size. An undefined side is unbounded. The maximum size clamps each side.
2. Coil's `computeSizeMultiplier` is the smaller (fit) or the larger (fill) of the two ratios. For
   a raster with `Inexact` precision, Coil clamps it to 1 (`utils.nonAndroid.kt`). Its SVG
   decoder does not (`SvgDecoder.kt`).
3. Each side is the multiplier times the source side, truncated.
4. The square's side is the longer of those two sides.

Every SVG goes through `load_scaled`, which rasterizes up to 4096 px. `ImageCache::svg` and
`load_mime` clamp at 1024 px, so the decoder does not use them. The MIME type does not change the
pixels: with or without `image/svg+xml`, the same bytes and square give the same Rune image.

The tests in `rune-intui/src/ruwel/image/sizing_tests.rs` check Coil's arithmetic for fit and fill,
exact and inexact precision, landscape and portrait sources, EXIF-rotated JPEGs and SVGs. They also
check a 2048 px SVG with and without its MIME type, the maximum size, and an animated GIF over the
maximum. Where Rune's result differs from Coil's, the test checks the difference in the table at
the end of this guide.

### The dispatcher

```mermaid
flowchart LR
    V["view or app:<br/>enqueue / load_into"] --> Q[("queue")]
    Q --> W1["worker 1"]
    Q --> W2["worker ..."]
    Q --> WN["worker n<br/>(n ≤ max_workers)"]
    W1 --> P["pipeline<br/>(listeners run here)"]
    P --> S["slot: write state,<br/>revision + 1"]
    S --> K["call every<br/>registered waker"]
    K --> WIN1["window 1: poll,<br/>views run again"]
    K --> WIN2["window 2 (hidden):<br/>runs when shown"]
```

- A worker is a task on `rune::task::spawn`. It takes jobs until none can run, then ends.
- A new worker starts only while fewer than `max_workers` run. Rune's task pool starts a new thread
  whenever every thread is busy, so the dispatcher must set the limit itself.
- A worker takes the first job that can run now, so it never waits. A job for an `http(s)` URL can
  run when its host has fewer than `max_per_host` running, and the network fewer than
  `max_in_flight`. So a host that stalls holds up only its own images.
- The dispatcher reads the host from the request's URL before the request runs. A redirect still
  counts for the first host, as in OkHttp.
- Mappers and interceptors run on a worker, after the dispatcher chose the job. So the network
  limits do not count a URL that they make. At most `max_workers` of those requests run at once.
- A panic in a fetcher, a decoder, an interceptor or a listener ends its own request, with
  `LoadError::Dispatch`. The worker goes on to the next job. So does the caller of `execute`, when
  a request with no data runs on its thread.
- On the web, Rune's tasks run on the browser's thread after the current event. Nothing in the
  dispatcher blocks there, and it never calls `Image::wait`.

Each request has one state machine, behind one lock:

```mermaid
stateDiagram-v2
    [*] --> Queued: enqueue
    Queued --> Running: a worker takes it
    Queued --> Cancelled: cancel (becomes a notice<br/>at the front of the queue)
    Running --> Delivering: result written to the slot
    Running --> Cancelled: cancel (the pipeline stops<br/>at its next step)
    Delivering --> Done: success or error<br/>listeners ran
    Done --> [*]
    Cancelled --> [*]
```

A cancel in `Delivering` changes nothing, and `wait` returns only after the listeners ran, as a
Coil job ends after its listeners. The lock order is always the request's state, then the slot. So
a cancel and a result never both reach the slot: whichever takes the request's lock first wins.

### The three keys

Three keys say when two requests may share something:

| Key | Says | Holds | Code |
| --- | --- | --- | --- |
| Memory cache key | which cached image may answer a request | the data's key, its extras, the request's own factories and the partition. A size check decides whether the cached pixels fit | `memory.rs`, `MemoryCacheKey` |
| Execution key | which running fetch and decode may answer a request | every input that can change the result, also the exact size, headers, policies and resolved memory cache key | `flight.rs`, `execution_key` |
| Disk cache key | which stored response may answer a request | the URL or the request's `disk_cache_key`, the partition, and the identity of a request's own fetcher factory | `http.rs`, `disk_key` |

The execution key is the strictest, because a running request has no result yet to check. A wrong
mismatch costs one fetch; a wrong match would show the wrong image. It is an `ImageRequest` with the
mapped data and the resolved size, and without the listener and the placeholder key. So a new field
of `ImageRequest` joins the key through its `PartialEq`.

### Merging equal requests

`flight.rs` keeps a loader's work in flight in a table, by execution key. A request joins after it
misses the memory cache:

- The first request, the leader, fetches and decodes on its worker. The others wait, and do not
  count for `max_workers` or the network limits while they do, so other images still load. Each
  takes a worker's place again before it goes on, and its host's place if it has to fetch after all.
  At most 64 requests wait this way, because each keeps a thread. More of them keep their places.
- The work has its own cancel token. Each request leaves when it is cancelled, and the last one to
  leave cancels the token. Joining and leaving take the table's lock, so no request joins work that
  was cancelled.
- Every request then writes the memory cache and finishes as usual. An error goes to all of them.
- If the leader panics, each of the others does the work on its own.
- A worker that leads, or whose job another worker waits for, never waits for work in flight. So no
  worker waits, through others, for itself.
- The table and the requests' handles hold no image: it goes with the last result.

### The HTTP client

**The choice: `reqwest` 0.13.5, through its async API on a shared runtime of two threads, with the
`hickory-resolver` DNS resolver.** A worker hands the request to the runtime and waits. A cancel
drops the request, which closes its socket and frees the worker. `http.rs` has it.

macOS checks a certificate synchronously during the handshake, and the check can ask the network, so
it can block its runtime thread for seconds. In the tests on the CI machine, something blocked the
runtime, then of one thread, for 5.9 s. The runtime
has a second thread for the other requests, and the waiting worker keeps the total limit itself, so
a request still ends at its limit while its runtime thread is blocked.

The worst results of each prototype on an M1 Max. The worker limit is 1,100 ms, and a normal
request to the other host takes 53 to 61 ms at worst:

| Prototype | `Cancelled` | Worker free | Cleanup: threads left | Other host | Passes |
| --- | --- | --- | --- | --- | --- |
| `ureq` 3.5.2 | 0.1 ms | 961 ms | 32 after DNS stalls | 61 ms | No |
| `reqwest` blocking | 0.3 ms | 958 ms | 40 after DNS stalls | 59 ms | No |
| `reqwest` blocking, hickory DNS | Not run | 959 ms | None | 57 ms | Yes |
| `reqwest` async, system DNS | 0.2 ms | 10 ms | 92 after DNS stalls | 57 ms | No |
| `reqwest` async, hickory DNS | 0.1 ms | 9 ms | None | 73 ms | Yes |

No prototype left a socket open. `Cancelled` does not depend on the client, because the slot
reports it before the worker stops.

- **DNS decides it.** The system's lookup blocks a thread, and nothing can stop it. The thread
  stays until the system gives up: 12 s in the test. The stall for the system's lookup was a
  replaced `getaddrinfo`, and for hickory a name server that never answers.
- **Two prototypes pass.** The async API is the choice because it frees a worker about 100 times
  sooner, and because it has separate limits for a read and for the whole request. The blocking API
  has one limit for both.
- **`ureq` also fails two behaviour tests.** It keeps `Authorization` when a redirect changes the
  port, or goes from HTTP to HTTPS on the same port. It uses one proxy for both schemes, so
  `HTTPS_PROXY` also takes HTTP requests. `reqwest` passes every behaviour test.

How Ruwel handles what the prototypes left open:

- **Local names.** Hickory asks only the main name servers, so it does not find `.local` names or
  names that only a VPN's server knows. When the name servers say that a name does not exist,
  Ruwel asks the system. Nothing can stop that lookup, so at most 4 run at once. When a name
  server does not answer, Ruwel does not ask the system, which would wait too. A name that public
  DNS and a VPN both know gets the main name servers' answer.
- **A change of network.** Ruwel reads the system's name servers again every 30 s.
- **Private headers.** `reqwest` drops `Authorization` and `Cookie` on a redirect, but not a header
  that the app marks as private, such as `X-Api-Key`. So Ruwel follows redirects itself.
- **Size.** It adds 79 crates to the lock file, with the crates for Windows and Linux. The web
  build has none of them.

The tests in `http_tests.rs` run these criteria and the behaviour tests below through a loader.

The prototypes ran on macOS only. They and their results are on the unmerged branch
`agent/646-prototype`.

These pass criteria were set before any measurement:

| Criterion | Passes when |
| --- | --- |
| Cancel | `Cancelled` reaches the slot within one frame, 16 ms |
| Worker | The worker and its host permit are free within the read time limit plus 100 ms |
| Cleanup | After 100 cancelled stalls, no transport thread or socket is left once the limits run out |
| Other hosts | While one host stalls, requests to another host finish within twice their normal time |

The tests use a 1 s limit on DNS, connect and each read, and a 3 s limit on the whole request. A
stall is in DNS, in the TLS handshake or in the body. It lasts longer than every limit, and each
timing is repeated 20 times. The worst of the 20 counts. The worker's time starts at the cancel.

The client must also pass these behaviour tests:

- TLS with the platform's roots, with an app's certificate authority, and with both at once;
- a proxy from the environment, `NO_PROXY`, and a proxy that needs a password;
- redirects that change the host, the port or the scheme drop credentials;
- 50 requests to one host keep the limit for each host.

### The disk store

`DiskStore` keeps bytes and metadata by key, in a directory (`disk.rs`). The network fetcher keeps
its responses there (see [The disk cache](#the-disk-cache)). It is not on the web.

```rust
use ruwel::image::DiskStore;

let store = DiskStore::in_app_cache_dir("com.example.notes")?;
let mut editor = store.edit("https://example.com/cat.webp")?;
editor.write_all(&body)?;
editor.commit(&metadata)?;                  // dropping the editor instead discards it

if let Some(mut snapshot) = store.get("https://example.com/cat.webp")? {
    let (metadata, body) = (snapshot.metadata().to_vec(), snapshot.body()?);
}
```

`in_app_cache_dir` gives the default directory and limit. `DiskStore::open(directory, max_bytes)`
sets both.

- The directory is `images` in the app's cache folder: `~/Library/Caches/<app>` on macOS,
  `%LOCALAPPDATA%\<app>\Cache` on Windows and `$XDG_CACHE_HOME/<app>` (`~/.cache/<app>`) on Linux.
- The limit is 2% of the disk's free space, but at least 10 MiB and at most 250 MiB, as in Coil.
  The bodies and the metadata count, and the journal does not.
- Over the limit, the least recently used entries go first. A read is a use.
- An entry that is larger than the limit is not kept.

Each commit of a key is a new generation, in a file of its own. The directory holds:

| File | What it holds |
| --- | --- |
| `0000000000000000`, and so on | One generation: the body, then the metadata. It never changes once it is published |
| `journal` | A line for each generation that was published, with the lengths and checksums of its body and metadata, a line for each key that was removed, and a line for each read, which keeps the order of use. Each line has a checksum |
| `lock` | Locked from the first time a process opens the store until that process exits. In the process, the store opens again only when the last store, snapshot and editor are gone. Another process can open the directory only once this one exits: a child process that any thread starts holds a copy of the lock's descriptor until it runs its program, so a lock that closed with the store could stay held for a moment and fail the next open (#716) |

The journal names each key by its SHA-256 hash, because a URL can hold a password. For the same
reason, an error and the `Debug` text of a request, its `Options`, its data and its memory cache key
show a URL without its user name, password, query and fragment, and headers without their values.

```mermaid
flowchart TD
    E["edit: make a new file"] --> B["write the body"]
    B --> C{"commit?"}
    C -- "no: the editor drops" --> X["delete the new file"]
    C -- yes --> M["add the metadata to the file"]
    M --> J["add a line to the journal"]
    J --> I["the key's entry is the new file"]
    I --> T["over the limit: add a remove line for the<br/>least recently used entries, and drop them"]
    T --> O{"does a snapshot hold<br/>the old or dropped file?"}
    O -- no --> D["delete that file"]
    O -- "yes: when the last one closes" --> D
```

The journal's line is the commit. A crash before the line is whole leaves the old generation, and
after it the new one. `open` recovers the store:

```mermaid
flowchart TD
    L["lock the directory"] --> R["read the journal:<br/>skip a line whose checksum is wrong"]
    R --> F["drop each entry whose file is missing<br/>or has the wrong length"]
    F --> D["delete each generation's file<br/>that has no entry"]
    D --> W["write a new journal<br/>and rename it into place"]
```

- The store does not flush its files to the hardware. A power cut can lose the newest entries, as
  a cache can. A read checks the checksums, and removes a damaged entry.
- The journal is written again when 2,000 of its lines are out of date, as in Coil's
  `DiskLruCache`.
- The store deletes only files with the names that it gives.

**Why a store of Ruwel's own.** The comparison wrote 600 entries of 300 KB, 180 MB in all, then
wrote each one again, on an M1 Max in a release build:

| | Ruwel's own | `redb` 5.0.1 | `cacache` 13.1.0 |
| --- | --- | --- | --- |
| Publishes in one step | Yes | Yes | Yes |
| A snapshot keeps its generation | Yes | Yes | Yes |
| Recovers after a crash | Yes | Yes | Yes |
| Keeps a second process out | Yes | Yes | No |
| Mean write | 0.5 ms | 8.3 ms | 1.4 ms |
| Mean read | 0.06 ms | 0.003 ms, from its own memory | 0.9 ms |
| On disk after 600 entries | 180 MB | 572 MB | 180 MB |
| On disk after each was written again | 180 MB | 572 MB | 360 MB |
| Crates it needs | `crc32fast`, which Ruwel already builds | 1 | 72 |

`redb` gives every guarantee, but its file takes three times the images' size, so a limit in bytes
would not mean much. It also flushes each commit, which a cache does not need. `cacache` keeps the
old copies, and lets two processes in.

### The HTTP cache policies

`HttpCachePolicy` decides when a stored HTTP response answers a request. It does no work of its own:
it gets the stored metadata, the request's headers and the time, and says what to do. The network
fetcher asks it, as Coil's `NetworkFetcher` asks its `CacheStrategy` (`http.rs`):

```mermaid
flowchart TD
    G{"a stored response for the key,<br/>with the request's Vary hashes?"} -- no --> N["send the request"]
    G -- "yes, no metadata" --> D["load it: Disk"]
    G -- yes --> R{"policy.read"}
    R -- Stored --> D
    R -- "Fetch: validating headers" --> N
    N --> S{"status"}
    S -- 2xx --> W{"policy.write"}
    S -- "304, with a stored response" --> W
    S -- other --> E["fail: HttpStatus"]
    W -- Response --> B["store the body and metadata"]
    W -- Metadata --> M["store the merged headers<br/>with the stored body"]
    W -- Nothing --> L["load the response: Network"]
    B --> L
    M --> L
```

| Policy | A stored response | A new response |
| --- | --- | --- |
| `Default`, Coil's `CacheStrategy.DEFAULT` | is always used | is always stored |
| `CacheControl`, Coil's `CacheControlCacheStrategy` | is used while it is fresh, and validated after that | is stored, unless it or the request says `no-store` |

Under `CacheControl`:

- A response is fresh for its `max-age`, or else until its `Expires`. With neither, it is never
  fresh. Its age counts from its `Date` and `Age` headers and the time it took to arrive.
- The request's own `max-age`, `min-fresh`, `max-stale` and `no-cache` change that limit.
- A response that is too old goes to the server with `If-None-Match` and its `ETag`. Without one,
  it goes with `If-Modified-Since` and its `Last-Modified`, or else its `Date`.

When the server answers 304, both policies keep the stored body. The 304's headers replace the
stored ones of the same name. The entry then varies on the headers in both `Vary` headers, with the
hashes of this request's values, and a 304 with `Vary: *` is not stored. Coil reads no `Vary`.

`HttpMetadata` is what the store keeps next to a body: the status, the times, the response's headers
and the hashes of the request headers that the response varies on. It is text, in the format of
Coil's `CacheNetworkResponse` with the hashes after it. Metadata that cannot be read counts as no
stored response. The cookies that a response sets are not stored: they can sign a user in, and
nothing reads them from there.

### The slot

The slot holds its current request's handle. Under that handle's lock, `load_into` gives the slot
a new generation, queues the request and keeps its handle. Then it cancels the old handle. A result
or a cancel for an older generation does not change the record. A view reads the record with
`try_snapshot`, which never waits for the record's lock.

A queued or running job holds the slot weakly. When the app drops the last clone of a slot, the
slot cancels its request. A worker takes a strong reference to the slot only while it writes the
slot, and drops it after it releases the request's lock.

### Event order

For a request with a keyer, a fetcher and a decoder:

| Case | Events |
| --- | --- |
| Memory cache miss | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `fetchStart`, `fetchEnd`, `decodeStart`, `decodeEnd`, `onSuccess` |
| Memory cache hit | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `onSuccess` |
| Merged with a request in flight | the same as a hit |
| The fetcher fails | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `fetchStart`, `onError` |
| Miss, with transformations | as a miss, with `transformStart`, `transformEnd` after `decodeEnd` |
| Null data | `onError` |
| Cancelled while queued | `onCancel` |
| Cancelled while running | the events up to the step that was running, then `onCancel` |

Other rules, all as in Coil 3.2.0:

- A factory that declines fires nothing.
- A fetcher that declines when it runs fires `fetchStart` and `fetchEnd` with no result. The next
  factory's fetcher follows. Decoders work the same way.
- A fetcher that returns a decoded image fires no decode events.
- A step that fails fires no end event for that step.
- A request with its own memory cache key fires no key events.

A fast-path hit fires the same events as a queued memory cache hit, on a worker, after the slot
shows the image.

The tests in `rune-intui/src/ruwel/image/tests.rs` record these orders and compare them with
Coil's. Each test names the Coil lines it follows.

### Pixel transformations

**Ruwel decodes the source to sRGB pixels with Rune's own functions, runs the transformations on them, and gives the result to
Rune**, which builds the mips. On native this is one background task. On the web the browser decodes, and its pixels come later. So
the image is pending until they are transformed (`ImageCache::reserve_keyed`).

The memory cache key of a request with transformations holds everything that decides its pixels:

- each transformation's cache key, in order, as `ruwel#transformation_0`, `ruwel#transformation_1`
  and so on;
- the target size, as `ruwel#size`;
- the scale, the precision and the maximum size, as `ruwel#decode`. Coil's key does not have
  these. A transformation can change the image's size, so Ruwel cannot check a cached image by it.

Rune's own image cache also gets the target size and the keys, so two requests share pixels only
when both match.

The tests compare a grayscale and a blur with what Coil 3.2.0 gives. The Gradle project
`coil-oracle` makes those images, in `rune-intui/tests/data/coil-transformations`.

#642 measured three designs. #709 built the hook, as a patch to Rune. Since 2026-12-31 Ruwel uses its own decode, with Rune's
functions, because it needs no patch (see [RUNE_PATCHES.md](RUNE_PATCHES.md#removed-patches)).

The two designs, and a third that the measurement added:

- **Own decode.** Ruwel decodes, transforms the pixels and hands them to `ImageCache::rgba`.
- **Hook.** Rune decodes, calls the transformation, and builds the mips.
- **Readback.** Rune decodes, Ruwel reads the pixels back with `Image::to_rgba`, transforms them
  and hands them to `ImageCache::rgba`. It needs no patch and no codecs.

Own decode was measured at its best: the prototype let it call Rune's own decode functions.
These are median times on an M1 Max, in a release build, with a grayscale transformation:

| Source | Decoded size | Own decode | Hook | Readback |
| --- | --- | --- | --- | --- |
| PNG | 2048 × 1536 | 51 ms | 47 ms | 74 ms |
| JPEG | 2048 × 1536 | 45 ms | 38 ms | 65 ms |
| SVG | 2048 × 1536 | 60 ms | 53 ms | Wrong size |
| AVIF | 2048 × 1312 | 117 ms | 110 ms | 133 ms |
| PNG | 512 × 384 | 39 ms | 42 ms | 44 ms |
| JPEG | 512 × 384 | 33 ms | 33 ms | 35 ms |

The other results:

- **Time.** A blur adds about the same time to own decode and the hook. With an identity
  transformation, the hook takes as long as a plain load.
- **Memory.** The peak and the kept bytes on the Rust heap are the same in every design where the
  size is right, because the mips set the peak.
- **Colours.** Own decode and the hook give identical pixels for every source: PNG, JPEG and SVG,
  with and without alpha, a Display P3 profile and EXIF orientation. Own decode gets this only
  because it calls Rune's functions. Readback loses colour on translucent images, up to 96 levels
  after a grayscale, because it reads premultiplied 8-bit pixels.
- **SVG size.** The hook keeps the SVG's document size as the intrinsic size. `ImageCache::rgba`
  cannot take one, so own decode reports the raster's size. Readback shrinks the raster to the
  document size.
- **Against Coil 3.2.0.** With the same transformations, opaque PNG and JPEG images without a
  profile differ by at most 2 levels, with EXIF orientation too. Other differences are there
  before any transformation: SVG edges, translucent pixels, and Display P3 images, where Coil gives
  the transformation pixels with no conversion and no colour space.

As built, own decode took about 50 ms more than the hook for a 4000 × 3000 source at full size,
and the same at 600 × 450. A transformed SVG's `Image::intrinsic_size` is its size in pixels. The result's `source_size` has the
document's size.

The measurement was on native only. The prototype and the benchmark are on the unmerged branch
`agent/642-prototype`.

### Differences from Coil 3.2.0

| Difference | Reason | Owner |
| --- | --- | --- |
| Every memory cache key holds the request's partition, also a request's own key. Coil's keys have no partition | Two users' requests for the same URL must not share a cached image (#625, "Request identity and isolation") | #626 |
| Data is an `ImageData` enum. Components check the data themselves, where Coil filters by class first | Rust has no runtime class. `ImageData::Custom` holds any other type | #626 |
| `ImageData::Widths` loads one of several sources by the size. Coil has no list of widths: a Compose app picks the URL in its own `Mapper`, from `Options.size` | Rune's `url_set` takes a list of widths, and #637 asks the loader for one on native and on the web | #637 |
| A request's equality leaves out its listener, and compares its own factories by `Arc` or by a declared identity | A view builds the request again on each run. A new closure must not start a new load | #626 |
| The size resolves at once. `SizeSpec::FromLayout` carries the size the view measured; Coil's `ConstraintsSizeResolver` suspends until layout | The view measures before it makes the request | #647 |
| Exact precision never decodes more pixels than a raster source has. Coil scales up. The image scales up when it draws | Rune's `load_scaled` never scales a raster up | #628 |
| The shorter side is rounded. Coil truncates it, so it can be 1 px smaller | Rune's `scaled_dimensions` and SVG rasterizer round | #628 |
| An SVG whose view box has another aspect ratio than its width and height draws with the width and height's ratio. Coil uses the view box's | Rune rasterizes the document at its own size | #628 |
| An SVG with no size of its own and a target that is not square loads as a square. Coil stretches it to the target | Rune keeps the document's aspect ratio, which usvg sets to 1 | #628 |
| A maximum size over 4096 px still gives an SVG of at most 4096 px | Rune's SVG rasterizer caps each side at 4096 px | #628 |
| A source whose header the `image` crate cannot read, such as AVIF, decodes at the maximum size, with no source size. It counts as sampled when its longest side reaches that size, so the cache never gives it to a request that a fresh decode answers with more pixels. Since #630, files and bytes reach this case too, when the app turns on a Rune decoder for such a format. Ruwel reads an ICNS itself, as its largest PNG, and plans it like any raster | Ruwel needs the header to plan; Rune can still decode these formats. The pinned Rune has no header reader for AVIF | #688 |
| On the web, a decoded image can still be pending when the result arrives | Nothing may wait on the web. Rune wakes the cache's waker when it is ready | #628 |
| Animation is off by default, and `animate(true)` plays an animation that fits. Coil on desktop shows only the first frame | Rune can play GIF, WebP and APNG | #628 |
| The memory cache's default limit is a fixed 64 MiB. Coil 3.2.0 takes a share of the memory it assumes on the JVM | Rust has no heap limit to take a share of | #627 |
| A full-size raster in the cache is valid for a larger exact request. Coil decodes again, larger | Rune never decodes more pixels than the source has, so a new decode gives the same pixels | #627 |
| Images that play an animation are kept only in the weak level. Coil keeps none in memory | A hit from the strong level would resume the animation where a window last drew it | #641 |
| Bytes have a key, a SHA-256 hash of the bytes. Coil has no keyer for a `ByteArray`, so it never caches bytes | Every local kind should be cached, and a hash keys bytes without holding them | #630 |
| A `data:` URL's key is a SHA-256 hash of the URL. Coil keys it by its whole text | A large URL would sit in the cache's keys, which the cache does not count | #630 |
| On Windows, a drive after `file://` starts the path, so `file://D:\a.png` reads from drive D. Coil 3.2.0 takes `D:` for a host and drops it (read in its source, not run) | The app names a file on that drive. Browsers read the URL this way too | #1044 |
| A path's key is `file:` and the absolute path, with `%`, `?` and `#` escaped. Coil writes the path as given, so in Coil the path `/a%20b` and the URL `file:/a%20b`, which names `/a b`, share a key | A key must name one file. A relative path depends on the working directory | #630 |
| With the modification time option, the key adds the time in nanoseconds and the length, after a NUL character. Coil adds `-<milliseconds>`, so in Coil `a.png` with the option can share the key of a file called `a.png-<milliseconds>`. A file whose time cannot be read gets no key; Coil fails the request | A key must name one version of one file. An edit within one millisecond must still change the key | #630 |
| A `data:` URL can be percent-encoded, base64 can leave out its padding and hold whitespace or `%XX` escapes, and the scheme is not case-sensitive. Coil reads strict base64 only | RFC 2397 allows both encodings, and #625 asks for both | #630 |
| A `data:` URL's MIME type leaves out the media type's parameters. Coil reports the whole text between `data:` and `;base64,` | The decoder compares the type only | #630 |
| The file fetcher reads the whole file in the fetch step, so a missing file fails there, after `fetchStart`. Coil opens the file in the decoder, so its error comes after `decodeStart` | Ruwel's decoders take bytes; a missing file is the fetcher's error, with `is_not_found` | #630 |
| Embedded resources come from a table the app gives, with the `Memory` data source. Coil on the JVM reads Compose resources from the app's jar (`JarFileFetcher`), with `DISK` | A Rust app embeds its images in its binary | #630 |
| On the web, the file fetcher declines. Coil reads files on every platform | A path on the web is a URL that the browser fetches | #637 |
| On the web, `fetch` sends no cookies unless the request asks with `web_credentials` and has a partition from the app. Coil's Ktor engine leaves the browser's default, which sends them to the page's own origin | The caches cannot see cookies, so they would share one user's image with another | #637 |
| On the web, a request with a partition skips the browser's HTTP cache (`cache: "no-store"`). Coil uses that cache for every request | The browser's cache does not know the partition, and could answer one user with another's response | #637 |
| On the web, the memory cache does not reuse a cross-origin response whose `Vary` the browser hides. Coil keys only by URL | Such a response might vary on anything, as `Vary: *` does | #637 |
| On the web, a request with a private header other than `Authorization`, `Cookie` or `Proxy-Authorization` fails on a redirect. Coil follows it | The browser would send that header on to another origin, which native Ruwel never does | #637 |
| Requests with private headers, or with a partition, never share a memory cache entry with other requests. A non-`GET` request, or one with a body, is not cached unless it gives its own key. A response with `Vary` is reused only for equal header hashes. Coil keys only by URL | Two users' requests for the same URL must not share a cached image (#625, "Request identity and isolation") | #627 |
| A memory cache hit shows in the first frame only on the fast path. Otherwise it shows after a worker runs | A view must not wait for the queue, and must not run user code | #627 |
| The weak level keeps one value for each key, and drops dead entries every 10 writes. Coil's weak cache can keep several images for one key | One value is enough without hardware bitmaps or several sizes in flight | #627 |
| No `allowHardware` check in the size rules | Ruwel has no hardware bitmaps | #627 |
| When the decoder reports its source, the cache plans a fresh decode and reuses a value only if the fresh decode would give the same playback and size. Coil 3.2.0 compares sizes only, with `maxBitmapSize` applied to bitmaps and after the full-size shortcut | A hit must give what a fresh load gives. Coil's size rules let a cached value ignore `max_size`, an SVG's limit or the playback rule | #627 |
| `transformStart` has no input image, and fires only once the transformed image is there. So the time to `transformEnd` means nothing, and a transformation that fails fires neither | The transformations run in the decoder's own step | #709 |
| A transformation of a source with an ICC profile gets sRGB pixels. Coil gives it unconverted pixels, with no colour space | Rune converts every source to sRGB | #709 |
| A request with transformations fails when its image comes decoded from a fetcher, or from a decoder that does not run them. Coil transforms any bitmap | Reading Rune's pixels back loses colour on translucent images | #709 |
| A cancel reports `Cancelled` to the slot. Coil does not tell the target | A view must stop its loading indicator | #645 |
| A request cancelled while queued fires `onCancel` with no `onStart`. In Coil, an enqueued request starts on the main thread at once, so its `onStart` fires first | Listeners run on the workers, never on the UI thread; a queued request has not started | #645 |
| `execute` returns `LoadError::Cancelled`. Coil throws a `CancellationException` | Rust has no exceptions | #645 |
| Requests run on at most `max_workers` workers, 8 by default. Coil runs the pipeline on the main thread and fetches and decodes on its own dispatchers | Rune's task pool starts a thread for every busy task, so Ruwel must limit them | #645 |
| A fetcher or decoder stops early only if it reads `options.cancel`. Coil cancels the coroutine at its next suspension point | Rust threads cannot be interrupted | #645 |
| The loader includes the network fetcher, and runs at most 4 requests for each host and 6 in all. Coil adds a network client as a separate artifact, which sets its own limits | One slow host must not take every worker | #631 |
| A redirect to another origin drops the headers that the app marks as private. Coil leaves redirects to its client | Private headers must not reach another server | #631 |
| Equal requests that run at once share one fetch and one decode. Coil runs each | The same image in several views should load once | #629 |
| A stored response's date that cannot be read counts as missing. Coil throws, so the load fails | A server's bad date must not break an image that the server can send again | #633 |
| A stale response that is used gets no `Warning` header | Nothing reads it, in Coil either | #633 |
| A 304 with no stored response fails with `HttpStatus(304)`. Coil stores its empty body, and the decode fails | The load fails either way. The error names the cause | #633 |
| A loader has no disk cache by default. Coil's default loader has one in the app's cache folder | Ruwel does not know the app's name for the folder, and a test or a tool must not write to the user's cache | #633 |
| The HTTP cache policy is a setting of `HttpSettings`. Coil gives its `CacheStrategy` to `NetworkFetcher.Factory` | The loader includes the network fetcher (#631) | #633 |
| A stored response answers only a request with the same hashes of the headers it varies on, and the disk cache key holds the partition and the identity of a request's own fetcher factory. Coil's disk cache reads neither `Vary` nor a partition | Two users, or two variants of one URL, must not share a stored response (#625, "Request identity and isolation") | #633 |
| A stored response has no `Set-Cookie` header. Coil stores every header | Cookies can sign a user in, and nothing reads them from the disk cache | #633 |
| Only a 2xx response is stored, and a 304 updates one, as in Coil 3.2.0. Coil 3.4 also stores a non-2xx response that may be cached, such as a 404, and stops storing one that may not, such as a 500 | The oracle runs Coil 3.2.0 | #633 |
| A request that the disk answers still takes a place among its host's `max_per_host` while it runs. Coil limits only the requests that reach the network | The dispatcher counts a request against its host before it runs, so before the disk answers | #633 |
| No error, fallback or placeholder images on the result. They are elements of `async_image` | Ruwel's views draw these | #634 |
| An image that leaves the tree goes on loading until the app drops its presentation. Coil cancels it | Rune has no event when an element leaves the tree | #634 |
| `preload_to_disk` is a method of the loader. Coil has a recipe in its FAQ: a request with the memory cache off and a `BlackholeDecoder.Factory` | The recipe is the same request; the method names it | #636 |
| `preload_to_disk` drops the request's transformations. Coil's recipe keeps them, and Coil runs them on the blackhole's empty image, made a bitmap | Ruwel's decoder runs the transformations (#709), and the blackhole decoder runs none. The work would be wasted | #636 |
| `BlackholeDecoderFactory`'s image is a transparent pixel, and an app cannot give its own. Coil's is a transparent `ColorImage` with no size, and its factory takes a function that makes the image | A Rune `Image` has a size. No caller needs another image | #636 |
| The disk store does not keep an entry larger than its limit, and keeps the others. Coil removes every other entry, and then that one | One large image must not empty the cache | #715 |
| Two editors can write one key at once, and the last commit wins. Coil refuses the second editor | The second request would not be cached | #632 |
