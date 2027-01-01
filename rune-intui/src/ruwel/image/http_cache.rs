//! The policies that decide when a stored HTTP response is reused (#633). They are pure: no
//! network, no disk and no clock.
//!
//! [`HttpCachePolicy::Default`] is `CacheStrategy.DEFAULT` of Coil 3.2.0's `coil-network-core`, and
//! [`HttpCachePolicy::CacheControl`] is the `CacheControlCacheStrategy` of its
//! `coil-network-cache-control`, which comes from OkHttp.
//!
//! The port differs from Coil where Coil fails the whole load: a date that it cannot parse counts
//! as missing here, and a quoted directive with no closing quote ends with the header. Coil also
//! adds `Warning` headers to a stale response, which nothing reads, so Ruwel does not.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0. OkHttp is
//! Copyright (C) 2013 and 2019 Square, Inc., under the same license.
use super::memory::VaryHashes;
use std::collections::BTreeMap;

const NOT_MODIFIED: u16 = 304;

/// HTTP headers, by lower-case name. Coil's `NetworkHeaders`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpHeaders(BTreeMap<String, Vec<String>>);

impl HttpHeaders {
    pub fn new() -> Self { Self::default() }

    /// Replaces every value of `name`.
    pub fn set(mut self, name: &str, value: impl Into<String>) -> Self {
        self.0.insert(name.to_ascii_lowercase(), vec![value.into()]);
        self
    }

    /// Adds a value after the values that `name` has.
    pub fn add(mut self, name: &str, value: impl Into<String>) -> Self {
        self.push(name, value.into());
        self
    }

    fn push(&mut self, name: &str, value: String) { self.0.entry(name.to_ascii_lowercase()).or_default().push(value); }

    /// The last value of `name`.
    pub fn get(&self, name: &str) -> Option<&str> { self.0.get(&name.to_ascii_lowercase())?.last().map(String::as_str) }

    /// The first value of `name`, which Coil's policy reads.
    fn first(&self, name: &str) -> Option<&str> { self.0.get(name)?.first().map(String::as_str) }

    /// Every name with each of its values.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> { self.0.iter().flat_map(|(n, values)| values.iter().map(move |v| (n.as_str(), v.as_str()))) }
}

impl From<&reqwest::header::HeaderMap> for HttpHeaders {
    fn from(map: &reqwest::header::HeaderMap) -> Self {
        let mut headers = HttpHeaders::new();
        for (name, value) in map {
            headers.push(name.as_str(), String::from_utf8_lossy(value.as_bytes()).into_owned());
        }
        headers
    }
}

/// What the disk cache keeps of a response, next to its body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpMetadata {
    pub status: u16,
    /// When the request was sent, in milliseconds since 1970.
    pub request_millis: i64,
    /// When the response's headers came.
    pub response_millis: i64,
    pub headers: HttpHeaders,
    /// The hashes of the request headers that the response varies on.
    pub vary: VaryHashes,
}

impl HttpMetadata {
    /// Coil's `CacheNetworkResponse.writeTo`, and then the varied headers. Coil also stores the
    /// cookies that the response set. They can sign a user in and nothing reads them from here, so
    /// Ruwel does not.
    pub fn encode(&self) -> Vec<u8> {
        let headers: Vec<_> = self.headers.iter().filter(|(name, _)| *name != "set-cookie").collect();
        let mut text = format!("{}\n{}\n{}\n{}\n", self.status, self.request_millis, self.response_millis, headers.len());
        for (name, value) in headers {
            text += &format!("{name}:{value}\n");
        }
        text += &format!("{}\n", self.vary.0.len());
        for (name, hash) in &self.vary.0 {
            text += &format!("{name}:{}\n", hash.as_deref().unwrap_or_default());
        }
        text.into_bytes()
    }

    /// `None` if the bytes are not from [`encode`](Self::encode). The caller then fetches the
    /// image again.
    pub fn decode(bytes: &[u8]) -> Option<HttpMetadata> {
        // Not `lines`, which drops a `\r` that ends a value.
        let mut lines = std::str::from_utf8(bytes).ok()?.strip_suffix('\n')?.split('\n');
        let mut metadata = HttpMetadata {
            status: lines.next()?.parse().ok()?,
            request_millis: lines.next()?.parse().ok()?,
            response_millis: lines.next()?.parse().ok()?,
            ..Default::default()
        };
        for _ in 0..lines.next()?.parse::<usize>().ok()? {
            let (name, value) = lines.next()?.split_once(':')?;
            metadata.headers.push(name, value.to_owned());
        }
        for _ in 0..lines.next()?.parse::<usize>().ok()? {
            let (name, hash) = lines.next()?.split_once(':')?;
            metadata.vary.0.insert(name.to_owned(), (!hash.is_empty()).then(|| hash.to_owned()));
        }
        lines.next().is_none().then_some(metadata)
    }
}

/// What to do for a request whose response is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheRead {
    /// Use the stored response.
    Stored,
    /// Send a request with these headers.
    Fetch(HttpHeaders),
}

/// What to store of a new response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheWrite {
    Nothing,
    /// The response and its body.
    Response,
    /// This metadata, with the stored body: the server answered that it did not change.
    Metadata(HttpMetadata),
}

/// When the loader uses a stored response.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HttpCachePolicy {
    /// Stores every successful response and always uses it, whatever the server's headers say.
    /// Coil's default.
    #[default]
    Default,
    /// Follows the server's `Cache-Control`, `Expires` and `Age` headers. A response that is too
    /// old is validated with `If-None-Match` or `If-Modified-Since`.
    CacheControl,
}

impl HttpCachePolicy {
    /// Whether to use `stored` for a request with the headers `request`, at `now_millis`.
    pub fn read(self, stored: &HttpMetadata, request: &HttpHeaders, now_millis: i64) -> CacheRead {
        match self {
            HttpCachePolicy::Default => CacheRead::Stored,
            HttpCachePolicy::CacheControl => read_cache_control(stored, request, now_millis),
        }
    }

    /// What to store of `response`, which answers a request with the headers `request`. `stored` is
    /// the response that is already there.
    pub fn write(self, stored: Option<&HttpMetadata>, request: &HttpHeaders, response: &HttpMetadata) -> CacheWrite {
        if self == HttpCachePolicy::CacheControl && !is_cacheable(&Directives::parse(&response.headers), &Directives::parse(request)) {
            return CacheWrite::Nothing;
        }
        match stored {
            Some(stored) if response.status == NOT_MODIFIED => {
                let mut merged = response.clone();
                for (name, values) in &stored.headers.0 {
                    merged.headers.0.entry(name.clone()).or_insert_with(|| values.clone());
                }
                for (name, hash) in &stored.vary.0 {
                    merged.vary.0.entry(name.clone()).or_insert_with(|| hash.clone());
                }
                CacheWrite::Metadata(merged)
            }
            _ => CacheWrite::Response,
        }
    }
}

/// The headers of a request, after its cache policies. Coil's `NetworkFetcher.newRequest`.
pub fn request_headers(headers: HttpHeaders, disk_read: bool, disk_write: bool, network_read: bool) -> HttpHeaders {
    let directives = match (network_read, disk_read) {
        (true, true) => return headers,
        (false, true) => "only-if-cached, max-stale=2147483647",
        (true, false) if disk_write => "no-cache",
        (true, false) => "no-cache, no-store",
        (false, false) => "no-cache, only-if-cached",
    };
    headers.set("cache-control", directives)
}

/// `CacheControlCacheStrategy.Computation.compute`.
fn read_cache_control(stored: &HttpMetadata, request: &HttpHeaders, now: i64) -> CacheRead {
    let fetch = || CacheRead::Fetch(request.clone());
    let (response_caching, request_caching) = (Directives::parse(&stored.headers), Directives::parse(request));
    let has_conditions = request.get("if-modified-since").is_some() || request.get("if-none-match").is_some();
    if !is_cacheable(&response_caching, &request_caching) || request_caching.no_cache || has_conditions {
        return fetch();
    }

    let mut fresh = freshness(stored, &response_caching);
    if let Some(max_age) = request_caching.max_age {
        fresh = fresh.min(millis(max_age));
    }
    let min_fresh = request_caching.min_fresh.map_or(0, millis);
    let max_stale = request_caching.max_stale.filter(|_| !response_caching.must_revalidate).map_or(0, millis);
    if !response_caching.no_cache && age(stored, now).saturating_add(min_fresh) < fresh.saturating_add(max_stale) {
        return CacheRead::Stored;
    }

    // If the condition holds, the server does not send the body again.
    let date = |name| stored.headers.first(name).filter(|d| parse_date(d).is_some());
    if let Some(etag) = stored.headers.first("etag") {
        CacheRead::Fetch(request.clone().add("if-none-match", etag))
    } else if let Some(date) = date("last-modified").or_else(|| date("date")) {
        CacheRead::Fetch(request.clone().add("if-modified-since", date))
    } else {
        fetch()
    }
}

fn is_cacheable(response: &Directives, request: &Directives) -> bool { !response.no_store && !request.no_store }

fn millis(seconds: i32) -> i64 { i64::from(seconds) * 1000 }

/// How long the response is fresh for, from the time the server sent it, in milliseconds.
fn freshness(stored: &HttpMetadata, caching: &Directives) -> i64 {
    if let Some(max_age) = caching.max_age {
        return millis(max_age);
    }
    let Some(expires) = stored.headers.first("expires").and_then(parse_date) else { return 0 };
    let served = stored.headers.first("date").and_then(parse_date).unwrap_or(stored.response_millis);
    expires.saturating_sub(served).max(0)
}

/// The response's age in milliseconds, by RFC 7234, 4.2.3.
fn age(stored: &HttpMetadata, now: i64) -> i64 {
    let since = |start: i64, end: i64| end.saturating_sub(start).max(0);
    let apparent = stored.headers.first("date").and_then(parse_date).map_or(0, |served| since(served, stored.response_millis));
    let received = non_negative(stored.headers.first("age")).map_or(apparent, |age| apparent.max(millis(age)));
    received.saturating_add(since(stored.request_millis, stored.response_millis)).saturating_add(since(stored.response_millis, now))
}

/// The directives of `Cache-Control` and `Pragma` that the policy reads.
#[derive(Debug, Default, PartialEq, Eq)]
struct Directives {
    no_cache: bool,
    no_store: bool,
    must_revalidate: bool,
    max_age: Option<i32>,
    max_stale: Option<i32>,
    min_fresh: Option<i32>,
}

impl Directives {
    /// Reads the first value of each header, as Coil does.
    fn parse(headers: &HttpHeaders) -> Directives {
        let mut found = Directives::default();
        for mut rest in ["cache-control", "pragma"].into_iter().filter_map(|name| headers.first(name)) {
            while !rest.is_empty() {
                let end = rest.find(['=', ',', ';']).unwrap_or(rest.len());
                let name = rest[..end].trim().to_ascii_lowercase();
                let mut parameter = None;
                if rest[end..].starts_with('=') {
                    rest = rest[end + 1..].trim_start_matches([' ', '\t']);
                    if let Some(quoted) = rest.strip_prefix('"') {
                        let (value, after) = quoted.split_once('"').unwrap_or((quoted, ""));
                        parameter = Some(value);
                        rest = after;
                    } else {
                        let (value, after) = rest.split_once([',', ';']).unwrap_or((rest, ""));
                        parameter = Some(value.trim());
                        rest = after;
                    }
                } else {
                    rest = rest.get(end + 1..).unwrap_or_default();
                }
                match name.as_str() {
                    "no-cache" => found.no_cache = true,
                    "no-store" => found.no_store = true,
                    "must-revalidate" => found.must_revalidate = true,
                    "max-age" => found.max_age = non_negative(parameter),
                    "max-stale" => found.max_stale = non_negative(parameter).or(Some(i32::MAX)),
                    "min-fresh" => found.min_fresh = non_negative(parameter),
                    _ => {}
                }
            }
        }
        found
    }
}

/// Coil's `toNonNegativeInt`.
fn non_negative(value: Option<&str>) -> Option<i32> { value?.parse::<i64>().ok().map(|v| v.clamp(0, i32::MAX.into()) as i32) }

/// Parses the dates that Coil's `BROWSER_DATE_TIME_FORMAT` does, such as
/// `Fri, 9 Aug 2024 12:00:00 GMT`, into milliseconds since 1970.
fn parse_date(text: &str) -> Option<i64> {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    fn number(text: &str, digits: std::ops::RangeInclusive<usize>) -> Option<i64> {
        (digits.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
    }
    let (weekday, rest) = match text.split_once(',') {
        Some((name, rest)) => (Some(DAYS.iter().position(|d| *d == name)? as i64), rest.strip_prefix(' ').unwrap_or(rest)),
        None => (None, text),
    };
    let (day, rest) = rest.split_once(['-', ' '])?;
    let (month, rest) = rest.split_once(['-', ' '])?;
    let (year, rest) = rest.split_once(' ')?;
    let (time, zone) = rest.split_once(' ')?;

    let day = number(day, 1..=2)?;
    let month = match MONTHS.iter().position(|m| *m == month) {
        Some(index) => index as i64 + 1,
        None => number(month, 2..=2)?,
    };
    let year = match number(year, 2..=4)? {
        y if year.len() == 4 => y,
        y if year.len() == 2 => if y < 70 { 2000 + y } else { 1900 + y },
        _ => return None,
    };
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        2 => if is_leap { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    let mut parts = time.split(':');
    let (hour, minute) = (number(parts.next()?, 2..=2)?, number(parts.next()?, 2..=2)?);
    let second = parts.next().map_or(Some(0), |s| number(s, 2..=2))?;
    if parts.next().is_some() || !(1..=month_days).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let offset = match zone {
        "GMT" | "UT" | "Z" => 0,
        _ => {
            let sign = match zone.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let digits = number(&zone[1..], 4..=4)?;
            sign * (digits / 100 * 60 + digits % 100)
        }
    };
    // The days since 1970-01-01, in years that start in March so that a leap day comes last.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + day - 1 - 719_468;
    // 1970-01-01 was a Thursday.
    if weekday.is_some_and(|w| w != (days + 3).rem_euclid(7)) {
        return None;
    }
    Some((((days * 24 + hour) * 60 + minute - offset) * 60 + second) * 1000)
}

#[cfg(test)]
#[path = "http_cache_tests.rs"]
mod tests;
