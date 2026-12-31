# Request: skip native decodes that nobody wants

Draft of a request to Rune, written for Ruwel's image loader (#638). It is not filed. Rune now
skips such decodes itself. The patch `rune-skip-dropped-decodes.patch` prototyped the rest, and was removed on
2026-12-30 (see [RUNE_PATCHES.md](../RUNE_PATCHES.md#removed-patches)).

## Goal

A list of images that scrolls fast asks for many images and drops most of them before they decode.
The images still on screen should not wait for the ones that scrolled past.

## The gap, read in source at Rune `4918969f`

- On the web, the task that fetches and decodes an image holds it weakly and stops when nothing
  holds it (`wanted`).
- On native, `ImageCache` queues a `Job` whose `JobTarget::Image` holds the `Image` itself. The job
  keeps the image alive, and a decoder decodes it even when every handle the app had is gone.
- `Image::wait` blocks in `OnceLock::wait` until the decode ends. A loader that waits for an image
  on a worker thread cannot let it go when its request is cancelled, so its handle keeps the job
  alive too.

## Measured, on macOS, release, 20 runs

The time from a request for a 2048 × 2048 PNG file (`ImageCache::file`) to its image:

| | Rune `4918969f` | With the change |
| --- | --- | --- |
| Alone | 28 ms | 28 ms |
| After 64 such files requested and dropped | 516 ms | 33 ms |

## Request

Hold the image weakly in a native decode job, as the web build does, and skip a job whose image
nobody holds when a decoder takes it. A decode that has started still finishes.

```rust
enum JobTarget {
    Image(Weak<State>),
    Pixels { target: pixels::WeakPixels, ticket: u64 },
}

// in the decoder loop
JobTarget::Image(state) => {
    let Some(state) = state.upgrade() else { continue };
    Image::new(state).finish(job.input.decode_caught());
    (job.waker)();
}
```

The cache's map already holds images weakly, so a request for the same image after the job was
skipped makes a new entry and queues it again.

Add a wait that a cancel can end:

```rust
/// Waits as `wait` does, unless `stop` turns true first: `None` then. The thread parks; the end of
/// the decode unparks it, and whoever sets `stop` unparks it too.
pub fn wait_unless(&self, stop: impl Fn() -> bool) -> Option<Result<[u32; 2], &ImageError>>;
```

The prototype keeps the waiting threads in a static list, by image id, and `finish` unparks those
that wait for its image. A thread that waits this way costs no CPU; a loop that checks a flag every
millisecond cost about 9 ms of CPU for each second it waited.
