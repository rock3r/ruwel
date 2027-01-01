//! Merging equal requests (#629). While one request fetches and decodes, an equal one waits for
//! its image instead of doing the same work.
//!
//! - The work in flight is in a table, inside the engine: each request first runs its own
//!   interceptors and mappers, and reads the memory cache.
//! - The first request, the *leader*, does the work on its worker. The others wait, and give their
//!   places to other requests. The work is cancelled only when all of them are.
//! - A request that a fetcher, a decoder or an interceptor runs with `execute`, inside another
//!   request, never merges. So a worker never waits for work that waits for it.
//!
//! Coil 3.2.0 does not merge.
use super::CancelToken;
use super::ImageLoader;
use super::intercept::Executed;
use super::memory::MemoryCacheKey;
use super::request::{ImageData, ImageRequest, Options, Size, SizeSpec};
use super::result::LoadError;
use std::cell::Cell;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// A fetch and decode that runs now, from [`ImageLoader::in_flight`].
#[derive(Clone, Debug, PartialEq)]
pub struct InFlight {
    /// What it loads, after the mappers.
    pub data: ImageData,
    /// How many requests it runs for.
    pub requests: usize,
}

/// The execution key: every input that can change the result (#625, "Request identity and
/// isolation"). It is the request itself, with the mapped data and the resolved size, and without
/// what does not change the result, and with the resolved memory cache key: a keyer can give
/// another key for the same data, as for a file that changed.
pub(super) type ExecutionKey = (ImageRequest, MemoryCacheKey);

pub(super) fn execution_key(request: &ImageRequest, mapped: &ImageData, size: Size, cache_key: &MemoryCacheKey) -> ExecutionKey {
    let mut key = request.clone();
    key.data = mapped.clone();
    key.size = SizeSpec::Fixed(size);
    key.placeholder_memory_cache_key = None;
    key.listener = None;
    (key, cache_key.clone())
}

/// A loader's work in flight.
#[derive(Default)]
pub(super) struct Flights(Mutex<Vec<Entry>>);

struct Entry {
    key: ExecutionKey,
    flight: Arc<Flight>,
    /// The requests that were not cancelled.
    requests: usize,
}

/// One fetch and decode.
struct Flight {
    /// Cancelled once every request is.
    cancel: CancelToken,
    end: Mutex<End>,
    changed: Condvar,
}

enum End {
    Runs,
    Result(Result<Executed, LoadError>),
    /// The leader panicked.
    Lost,
}

impl Flights {
    pub(super) fn list(&self) -> Vec<InFlight> { lock(&self.0).iter().map(|e| InFlight { data: e.key.0.data.clone(), requests: e.requests }).collect() }

    /// The flight for `key`, and whether the caller leads it.
    fn join(&self, key: ExecutionKey) -> (Arc<Flight>, bool) {
        let mut entries = lock(&self.0);
        if let Some(entry) = entries.iter_mut().find(|e| e.key == key) {
            entry.requests += 1;
            return (entry.flight.clone(), false);
        }
        let flight = Arc::new(Flight { cancel: CancelToken::new(), end: Mutex::new(End::Runs), changed: Condvar::new() });
        entries.push(Entry { key, flight: flight.clone(), requests: 1 });
        (flight, true)
    }

    /// A request of `flight` was cancelled.
    fn leave(&self, flight: &Arc<Flight>) {
        let mut entries = lock(&self.0);
        if let Some(i) = entries.iter().position(|e| Arc::ptr_eq(&e.flight, flight)) {
            entries[i].requests -= 1;
            if entries[i].requests == 0 {
                entries.remove(i);
                drop(entries);
                flight.cancel.cancel();
            }
        }
        // The lock: a waiter that just saw no cancel waits before this tells it.
        drop(lock(&flight.end));
        flight.changed.notify_all();
    }

    fn land(&self, flight: &Arc<Flight>, end: End) {
        lock(&self.0).retain(|e| !Arc::ptr_eq(&e.flight, flight));
        *lock(&flight.end) = end;
        flight.changed.notify_all();
    }
}

thread_local! {
    /// True on a worker that leads a flight.
    static LEADS: Cell<bool> = const { Cell::new(false) };
}

/// Lands a flight, also when its work panics.
struct Lead<'a>(&'a Flights, &'a Arc<Flight>);

impl Drop for Lead<'_> {
    fn drop(&mut self) {
        LEADS.set(false);
        if matches!(*lock(&self.1.end), End::Runs) {
            self.0.land(self.1, End::Lost);
        }
    }
}

/// Runs `work` for the request with this execution `key`, or waits for an equal request's result.
pub(super) fn run(loader: &ImageLoader, key: ExecutionKey, options: &Options, work: impl Fn(&Options) -> Result<Executed, LoadError>) -> Result<Executed, LoadError> {
    // On the web nothing may block, and this waits by blocking. Requests can overlap there, while one
    // waits for the network, and each then does its own work.
    if cfg!(target_arch = "wasm32") || LEADS.get() || super::dispatch::is_nested() {
        return work(options);
    }
    let flights = loader.flights();
    let (flight, leads) = flights.join(key);
    {
        // Weak: the request's handle keeps the call, and must not keep the image.
        let (flights, flight) = (flights.clone(), Arc::downgrade(&flight));
        options.cancel.on_cancel(move || {
            if let Some(flight) = flight.upgrade() {
                flights.leave(&flight);
            }
        });
    }
    if leads {
        let _lead = Lead(flights, &flight);
        LEADS.set(true);
        let result = work(&Options { cancel: flight.cancel.clone(), ..options.clone() });
        flights.land(&flight, End::Result(result.clone()));
        return result;
    }
    // The number of requests in flight changed.
    loader.wake_windows();
    let shared = loader.dispatcher().aside(loader, || {
        let mut end = lock(&flight.end);
        while matches!(*end, End::Runs) && !options.cancel.is_cancelled() {
            end = flight.changed.wait(end).unwrap_or_else(|e| e.into_inner());
        }
        if options.cancel.is_cancelled() {
            return Some(Err(LoadError::Cancelled));
        }
        match &*end {
            End::Result(Ok(executed)) if executed.is_reusable() => Some(Ok(executed.clone())),
            End::Result(Err(error)) if *error != LoadError::Cancelled => Some(Err(error.clone())),
            _ => None,
        }
    });
    shared.unwrap_or_else(|| work(options))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> { mutex.lock().unwrap_or_else(|e| e.into_inner()) }
