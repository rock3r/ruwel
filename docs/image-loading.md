# Image loading

Ruwel's image loader follows Coil 3, the loader that Jewel's Markdown images use. Jewel's oracle
uses Coil 3.2.0, so Ruwel matches Coil 3.2.0's steps and events. The epic is
[#625](https://github.com/rock3r/ruwel/issues/625).

This guide covers the first two parts:

- [#626](https://github.com/rock3r/ruwel/issues/626): requests, the loader and its components,
  interceptors, event listeners, slots, and how the pipeline follows Coil;
- [#645](https://github.com/rock3r/ruwel/issues/645): the dispatcher, which runs requests off the UI
  thread, cancellation, delivery to every window, and the showcase's Image loading page.

The code is in `rune-intui/src/ruwel/image/`. Later issues add the rest:

| Issue | Adds |
| --- | --- |
| [#627](https://github.com/rock3r/ruwel/issues/627) | The memory cache, and partitions from private headers |
| [#628](https://github.com/rock3r/ruwel/issues/628) | A size from layout |
| [#630](https://github.com/rock3r/ruwel/issues/630) | Fetchers for files, bytes, `data:` URLs and resources |
| [#634](https://github.com/rock3r/ruwel/issues/634) | `async_image`, presentations, and its own showcase sections |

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

One loader serves the whole app. Clones share it. `max_workers(n)` sets how many requests run at
once; the default is 4.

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

- An equal request starts nothing, unless the slot's request was cancelled: then it starts again, so a
  view that asks for the same image on every run loads it again after a cancel. While that retry
  waits in the queue, an equal request starts nothing. After `shutdown`, an equal request starts
  nothing, so a view does not cancel and load again for ever. The request's `listener` is not
  part of equality.
- A different request gets a new generation. A result for an older generation is dropped.
- The revision goes up by 1 with each change. A memoized view takes it as an input.
- `state` is `Empty`, `Loading` (with a cached placeholder, if any), `Success`, `Error` or
  `Cancelled`.
- A new request for the slot cancels its old one. Two threads may load into one slot at once: the
  slot keeps the newest generation's request. Dropping the last clone of the slot cancels its
  request too.
- `last_good` is the newest image that loaded. A request in another partition clears it, and the
  state, at once.
- `try_snapshot` never waits for the lock, so a view can use it.

### Run requests off the UI thread

`enqueue` and `load_into` put the request in the loader's queue and return at once. A worker, on
one of Rune's task threads, runs the pipeline. Listeners, interceptors, fetchers and decoders all
run on the workers, never on the UI thread.

`execute` waits for the result. Call it from a task thread, never from the UI thread. Called from a
worker, for example in an interceptor, it runs the request in place. `shutdown` still cancels
it, and after `shutdown` it does not start. It is not on the web, where
nothing may block.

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
| Running | The slot reports `Cancelled` at once. The pipeline stops before its next step and drops its result. A worker fires `onCancel` |
| Ended | Nothing changes, and no event fires |

A fetcher or decoder that runs for a long time reads `options.cancel` and stops early. An
interceptor reads `chain.is_cancelled()`. `execute` returns `LoadError::Cancelled` for a cancelled
request.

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

### The showcase page

The showcase's Image loading page loads three images from a fetcher that waits 0.6, 1.2 and 1.8 s.
Its loader runs two requests at once, so the third waits in the queue. The page has Load and Cancel
buttons and the loader's event log.

| Loading | Done | Cancelled |
| --- | --- | --- |
| ![Red and Green load with spinners; Blue waits in the queue](img/image-loading-loading.png) | ![All three images loaded, with their events in the log](img/image-loading-done.png) | ![All three requests cancelled; the log shows onCancel for each](img/image-loading-cancelled.png) |

The scenes are `image-loading-loading`, `image-loading-done`, `image-loading-cancelled` and
`image-loading-done-dark`:

```sh
cargo run --bin showcase -- --snap out.png --scene image-loading-done --scale 2 --size 720x660
```

In the dark theme, the log shows the queue at work: Blue starts only when Red's worker is free.

![The done scene in the dark theme: Blue's onStart comes at 617 ms, when Red ends](img/image-loading-done-dark.png)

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

- A worker is a task on `rune::task::spawn`. It takes jobs until the queue is empty, then ends.
- A new worker starts only while fewer than `max_workers` run. Rune's task pool starts a new thread
  whenever every thread is busy, so the limit is the dispatcher's job.
- A job is only work that can run now. A worker never waits for another job.
- On the web, Rune's tasks run on the browser's thread after the current event. Nothing in the
  dispatcher blocks there, and it never calls `Image::wait`.

Each request has one state machine, behind one lock:

```mermaid
stateDiagram-v2
    [*] --> Queued: enqueue
    Queued --> Running: a worker takes it
    Queued --> Cancelled: cancel (becomes a notice<br/>at the front of the queue)
    Running --> Done: result written to the slot
    Running --> Cancelled: cancel (the pipeline stops<br/>at its next step)
    Done --> [*]
    Cancelled --> [*]
```

The lock order is always the request's state, then the slot. So a cancel and a result never both
reach the slot: whichever takes the request's lock first wins.

### The slot

The slot holds its current request's handle. `load_into` gives the slot a new generation and a new
handle, and cancels the old handle. A result or a cancel for an older generation does not change the
record. The slot's record is behind its own lock; a view reads it with `try_snapshot`, which never
waits.

A queued job holds the slot weakly. When the app drops the last clone of a slot, the slot cancels
its request.

### Event order

For a request with a keyer, a fetcher and a decoder:

| Case | Events |
| --- | --- |
| Memory cache miss | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `fetchStart`, `fetchEnd`, `decodeStart`, `decodeEnd`, `onSuccess` |
| Memory cache hit | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `onSuccess` |
| The fetcher fails | `onStart`, `resolveSizeStart`, `resolveSizeEnd`, `mapStart`, `mapEnd`, `keyStart`, `keyEnd`, `fetchStart`, `onError` |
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
| A cancel reports `Cancelled` to the slot. Coil does not tell the target | A view must stop its loading indicator | #645 |
| A request cancelled while queued fires `onCancel` with no `onStart`. In Coil, an enqueued request starts on the main thread at once, so its `onStart` fires first | Listeners run on the workers, never on the UI thread; a queued request has not started | #645 |
| `execute` returns `LoadError::Cancelled`. Coil throws a `CancellationException` | Rust has no exceptions | #645 |
| Requests run on at most `max_workers` workers, 4 by default. Coil runs the pipeline on the main thread and fetches and decodes on its own dispatchers | Rune's task pool starts a thread for every busy task, so Ruwel must limit them | #645 |
| A fetcher or decoder stops early only if it reads `options.cancel`. Coil cancels the coroutine at its next suspension point | Rust threads cannot be interrupted | #645 |
| No error, fallback or placeholder images on the result. The slot reports the state, and the view picks the image | Ruwel's views draw these | #634 |
