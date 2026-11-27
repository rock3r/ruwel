# Image loading

Ruwel's image loader follows Coil 3, the loader that Jewel's Markdown images use. Jewel's oracle
uses Coil 3.2.0, so Ruwel matches Coil 3.2.0's steps and events. The epic is
[#625](https://github.com/rock3r/ruwel/issues/625).

This guide covers the first part, [#626](https://github.com/rock3r/ruwel/issues/626):

- requests, the loader and its components;
- interceptors and event listeners;
- slots, which hold a request's result;
- how the pipeline works, and where it follows Coil.

The code is in `rune-intui/src/ruwel/image/`. The loader runs each request on the calling thread.
Later issues add the rest:

| Issue | Adds |
| --- | --- |
| [#645](https://github.com/rock3r/ruwel/issues/645) | The dispatcher, cancellation and delivery to windows |
| [#627](https://github.com/rock3r/ruwel/issues/627) | The memory cache, and partitions from private headers |
| [#628](https://github.com/rock3r/ruwel/issues/628) | A size from layout |
| [#630](https://github.com/rock3r/ruwel/issues/630) | Fetchers for files, bytes, `data:` URLs and resources |
| [#634](https://github.com/rock3r/ruwel/issues/634) | `async_image` and the showcase page |

Until then the loader has no built-in fetchers, decoders or memory cache. An app or a test adds
its own.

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
            .add_decoder_factory(MyDecoderFactory),
    )
    .memory_cache(cache)          // any `Arc<dyn MemoryCache>`
    .interceptor(Logging)
    .event_listener(Arc::new(Timings::default()))
    .build();
```

One loader serves the whole app. Clones share it.

### Make a request

```rust
use ruwel::image::{ImageRequest, Scale, Size, SizeSpec};

let request = ImageRequest::new("https://example.com/cat.webp")
    .size(SizeSpec::Fixed(Size::new(256, 256)))
    .scale(Scale::Fill)
    .memory_cache_key_extra("version", "3");

let result = loader.execute(request);
```

A request carries:

| Field | Default | What it does |
| --- | --- | --- |
| `data` | — | A URL, a path, bytes, a resource name or the app's own type (`ImageData::Custom`) |
| `size` | `SizeSpec::Original` | The target size in pixels |
| `scale`, `precision` | `Fit`, `Exact` | How the image fits the size, and whether the size must match |
| `memory_cache_key` | none | A key of its own. The keyers do not run |
| `memory_cache_key_extras` | empty | Extra parts of the memory cache key |
| `disk_cache_key` | none | Used by the disk cache (#632) |
| `placeholder_memory_cache_key` | none | An image from the memory cache to show while the request loads |
| `memory_cache_policy`, `disk_cache_policy`, `network_cache_policy` | `Enabled` | Turn reads and writes on or off |
| `partition` | none | Keeps one user's results away from another's. It is part of every memory cache key, so a request never gets an image that another partition cached |
| `fetcher_factory`, `decoder_factory` | none | A factory that goes before the loader's own, for this request only |
| `extras` | empty | Values that components read, by `ExtraKey` |
| `listener` | none | Hears this request's start, success and error |

`ImageRequest::null()` makes a request with no data. It fails at once with `LoadError::NullData`.

### Add components

Each component checks the data itself, and returns `None` when it does not apply:

- A `Mapper` turns data into other data, such as a resource name into a URL. Every mapper runs, in
  order, on the data that the one before returned.
- A `Keyer` makes the memory cache key. The first key wins. Data with no key is not cached.
- A `FetcherFactory` makes a `Fetcher` for data it supports. The fetcher returns encoded bytes
  (`FetchResult::Source`) or an image that is already decoded (`FetchResult::Image`).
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

### A request's own factory

```rust
let request = ImageRequest::new("app://avatar").fetcher_factory(Arc::new(AvatarFetchers));
```

The request's factory goes before the loader's. Two requests with their own factories are equal
only when both use the same `Arc`, or when both factories return the same `identity()`. Declare an
identity if you build the factory again in each view run; otherwise every run is a new request.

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
`Send + Sync`, because #645 runs them on the loader's workers.

A request's own `listener` hears its start, success, error and cancel. It runs right after the
event listener's method of the same name.

### Slots

An `ImageSlot` holds a request's result. It replaces Coil's `Target`. The app keeps the slot in
its state, and clones share the record.

```rust
let slot = ImageSlot::new();
loader.load_into(&slot, ImageRequest::new(url.clone()));   // Started { generation: 1 }
loader.load_into(&slot, ImageRequest::new(url.clone()));   // Unchanged: nothing runs
loader.load_into(&slot, ImageRequest::new(other_url));     // Started { generation: 2 }

let snapshot = slot.snapshot();   // request, partition, generation, revision, state, last_good
```

- An equal request starts nothing. The request's `listener` is not part of equality.
- A different request gets a new generation. A result for an older generation is dropped.
- The revision goes up by 1 with each change. A memoized view takes it as an input.
- `state` is `Empty`, `Loading` (with a cached placeholder, if any), `Success` or `Error`.
- `last_good` is the newest image that loaded. A request in another partition clears it, and the
  state, at once.
- `try_snapshot` never waits for the lock, so a view can use it.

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
        E3 -- no --> F["fetch: try each factory<br/>(a request's own factory first)"]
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
| Null data fails before start | `loader.rs`, `run` | `RealImageLoader.kt:107-110` |
| Placeholder, `onStart`, request listener | `loader.rs`, `run` | `RealImageLoader.kt:120-124` |
| Size | `loader.rs`, `run` | `RealImageLoader.kt:126-130` |
| Interceptor chain, engine last | `intercept.rs`, `Chain::proceed` | `RealImageLoader.kt:54-60`, `132-143`; `intercept/RealInterceptorChain.kt:28-34` |
| Map | `intercept.rs`, `engine` | `intercept/EngineInterceptor.kt:60-63` |
| Key | `intercept.rs`, `memory_cache_key` | `memory/MemoryCacheService.kt:34-61` |
| Memory cache read | `intercept.rs`, `engine` | `intercept/EngineInterceptor.kt:65-72` |
| A request's own factories first | `components.rs`, `with_first` | `intercept/EngineInterceptor.kt:118-123` |
| Fetch loop | `intercept.rs`, `execute` | `intercept/EngineInterceptor.kt:153-184` |
| Decoded fetch result skips decoders | `intercept.rs`, `execute` | `intercept/EngineInterceptor.kt:133-140` |
| Decode loop | `intercept.rs`, `decode` | `intercept/EngineInterceptor.kt:186-219` |
| Memory cache write | `intercept.rs`, `engine` | `memory/MemoryCacheService.kt:198-218` |
| Slot, then success or error events | `loader.rs`, `finish` | `RealImageLoader.kt:145-149`, `175-206` |

### Event order

For a request with a keyer, a fetcher and a decoder:

| Case | Events |
| --- | --- |
| Memory cache miss | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `fetchStart`, `fetchEnd`, `decodeStart`, `decodeEnd`, `onSuccess` |
| Memory cache hit | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `onSuccess` |
| The fetcher fails | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `fetchStart`, `onError` |
| Null data | `onError` |

Other rules, all as in Coil 3.2.0:

- A factory that declines fires nothing.
- A fetcher that declines when it runs fires `fetchStart` and `fetchEnd` with no result. The next
  factory's fetcher follows. Decoders work the same way.
- A fetcher that returns a decoded image fires no decode events.
- A step that fails fires no end event for that step.
- A request with its own memory cache key fires no key events.

The tests in `rune-intui/src/ruwel/image/tests.rs` record these orders and compare them with
Coil's. Each test names the Coil lines it follows.

### Differences from Coil 3.2.0

| Difference | Reason | Owner |
| --- | --- | --- |
| Every memory cache key holds the request's partition, also a request's own key. Coil's keys have no partition | Two users' requests for the same URL must not share a cached image (#625, "Request identity and isolation") | #626 |
| Data is an `ImageData` enum. Components check the data themselves, where Coil filters by class first | Rust has no runtime class. `ImageData::Custom` holds any other type | #626 |
| A request's equality leaves out its listener, and compares its own factories by `Arc` or by a declared identity | A view builds the request again on each run. A new closure must not start a new load | #626 |
| No memory cache size check yet. Any value under the key is a hit | The size rules come with the memory cache | #627 |
| The size resolves at once. There is no size from layout yet | Size from layout needs the views | #628 |
| No transformations, so `transformStart` and `transformEnd` never fire | Pixel transformations are deferred | #642 |
| No cancellation, so `onCancel` never fires | Cancellation needs the dispatcher | #645 |
| No error, fallback or placeholder images on the result. The slot reports the state, and the view picks the image | Ruwel's views draw these | #634 |
