//! Loads `http(s)` URLs on the web with the browser's `fetch` (#637).
//!
//! The fetcher runs in a loader task and waits for the response with `rune::task::wait`, which
//! suspends the task's JSPI fiber while the page goes on. So the web build starts Rune's task
//! runners from a `#[wasm_bindgen(jspi)]` entry (`lib.rs`). Where task work cannot wait (a
//! browser without JS Promise Integration, or no runners), a network request fails at once.
//!
//! A `fetch` sends cookies only if the request asks for it with
//! [`web_credentials`](super::ImageRequest::web_credentials), and one with a partition skips the
//! browser's HTTP cache (`cache: "no-store"`), so the browser cannot answer one user's request
//! with another's response. A cancel aborts the `fetch` through its `AbortController`. A response
//! whose `Vary` the page cannot read, from another origin or behind a redirect, is never reused. The
//! browser follows redirects, and drops `Authorization` on a redirect to another origin; a request
//! with another private header fails on a redirect, since the browser would send that header on.
use super::components::{FetchResult, Fetcher, FetcherFactory, ImageSource, SourceFetchResult, Vary};
use super::fetch::{mime_type, scheme};
use super::request::{DEFAULT_PRIVATE_HEADERS, ImageData, Options, WebCredentials};
use super::result::{DataSource, LoadError};
use super::ImageLoader;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = r#"
export function ruwelFetch(url, method, headers, body, credentials, noStore, follow) {
    const controller = new AbortController();
    const init = { method, headers, credentials, redirect: follow ? 'follow' : 'error', signal: controller.signal };
    if (body !== undefined) init.body = body;
    if (noStore) init.cache = 'no-store';
    const response = (async () => {
        const response = await fetch(url, init);
        if (!response.ok) return [response.status];
        const bytes = new Uint8Array(await response.arrayBuffer());
        return [response.status, bytes, response.headers.get('content-type') ?? undefined, response.headers.get('vary') ?? undefined, response.type, response.redirected];
    })();
    return [controller, response];
}
export function ruwelAbort(controller) { controller.abort(); }
"#)]
extern "C" {
    /// Starts a `fetch`: its `AbortController`, and a promise of `[status]` for a status other
    /// than 2xx, else `[status, bytes, content type, vary, response type, redirected]`.
    #[wasm_bindgen(js_name = ruwelFetch)]
    fn start_fetch(url: &str, method: &str, headers: js_sys::Array, body: Option<js_sys::Uint8Array>, credentials: &str, no_store: bool, follow: bool) -> js_sys::Array;
    #[wasm_bindgen(js_name = ruwelAbort)]
    fn abort(controller: &JsValue);
}

thread_local! {
    /// The `AbortController` of each `fetch` that runs. A cancel's call reaches it by its number,
    /// since a cancel's call must be `Send` and a `JsValue` is not.
    static RUNNING: RefCell<HashMap<u64, JsValue>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Loads `http(s)` URLs on the web. [`HttpFetcherFactory`](super::HttpFetcherFactory) is its
/// native counterpart; there is no disk cache on the web, so every result comes from the network
/// and reports [`DataSource::Network`].
pub struct WebFetcherFactory;

impl FetcherFactory for WebFetcherFactory {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        let http = scheme(url).is_some_and(|s| s.eq_ignore_ascii_case("http") || s.eq_ignore_ascii_case("https"));
        http.then(|| Box::new(WebFetcher { url: url.clone(), options: options.clone() }) as Box<dyn Fetcher>)
    }
}

/// Loads one `http(s)` URL with `fetch`.
pub struct WebFetcher {
    url: String,
    options: Options,
}

impl Fetcher for WebFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let o = &self.options;
        if !o.network_cache_policy.read_enabled() {
            return Err(LoadError::NetworkDisabled);
        }
        // The loader checks this too, but a fetcher of the app's can call this one with options of its own.
        if !o.partition.names_its_session() {
            return Err(LoadError::CredentialsWithoutPartition);
        }
        if !rune::task::can_wait() {
            return Err(LoadError::Fetch("the network needs the loader's tasks on JSPI fibers: a browser with JS Promise Integration, and rune::task::start_runners from a #[wasm_bindgen(jspi)] entry".into()));
        }
        let headers = js_sys::Array::new();
        for (name, value) in &o.headers {
            headers.push(&js_sys::Array::of2(&name.into(), &value.into()));
        }
        let body = o.body.as_ref().map(|b| js_sys::Uint8Array::from(&b[..]));
        let follow = o.private_headers.iter().all(|p| DEFAULT_PRIVATE_HEADERS.iter().any(|d| d.eq_ignore_ascii_case(p)));
        let credentials = match o.partition.web_credentials() {
            WebCredentials::Omit => "omit",
            WebCredentials::SameOrigin => "same-origin",
            WebCredentials::Include => "include",
        };
        let started = start_fetch(&self.url, &o.method, headers, body, credentials, !o.partition.is_shared(), follow);
        let id = NEXT.replace(NEXT.get() + 1);
        RUNNING.with(|r| r.borrow_mut().insert(id, started.get(0)));
        o.cancel.on_cancel(move || RUNNING.with(|r| r.borrow().get(&id).map(abort)).unwrap_or_default());
        let settled = rune::task::wait(&started.get(1).into());
        RUNNING.with(|r| r.borrow_mut().remove(&id));
        if o.cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        let response: js_sys::Array = match settled {
            Some(Ok(response)) => response.into(),
            Some(Err(error)) => return Err(LoadError::Fetch(describe(&error))),
            None => return Err(LoadError::Fetch("the task could not wait for the response".into())),
        };
        let status = response.get(0).as_f64().unwrap_or_default() as u16;
        if response.length() == 1 {
            return Err(LoadError::HttpStatus(status));
        }
        let bytes = js_sys::Uint8Array::from(response.get(1)).to_vec();
        let content_type = response.get(2).as_string();
        let vary = o.response_vary(vary(response.get(3).as_string(), response.get(4).as_string().as_deref(), response.get(5).is_truthy()));
        let mime_type = mime_type(&self.url, content_type.as_deref());
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(bytes.into()), mime_type, data_source: DataSource::Network, vary })))
    }
    fn name(&self) -> &'static str { "WebFetcher" }
}

/// The response's `Vary`. A response from another origin shows `Vary` only when the server
/// exposes it with `Access-Control-Expose-Headers`, so one that shows none may vary on anything.
/// The browser never shows the `Vary` of the redirects it followed, so a response that came
/// through one may also vary on anything: the native fetcher adds each redirect's `Vary`.
fn vary(value: Option<String>, response_type: Option<&str>, redirected: bool) -> Vary {
    match (value, response_type) {
        _ if redirected => Vary::Any,
        (Some(value), _) => Vary::parse(&value),
        (None, Some("basic")) => Vary::None,
        (None, _) => Vary::Any,
    }
}

/// A rejected `fetch`'s reason, such as the `TypeError` of a CORS failure.
fn describe(error: &JsValue) -> String {
    error.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message())).or_else(|| error.as_string()).unwrap_or_else(|| format!("{error:?}"))
}
