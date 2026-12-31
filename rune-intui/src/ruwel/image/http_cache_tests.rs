//! The cases of Coil 3.2.0's `CacheControlCacheStrategyTest` and `CacheNetworkResponseTest`, under
//! their names there, and then Ruwel's own.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::super::result::DataSource;
use super::*;

/// Friday, November 8, 2024 8:00:00 AM UTC, as in Coil's tests.
const NOW: i64 = 1_731_052_800_000;
const BODY: &str = "ONE-TWO-THREE";

fn headers(pairs: &[(&str, &str)]) -> HttpHeaders { pairs.iter().fold(HttpHeaders::new(), |h, (name, value)| h.add(name, *value)) }

fn response(status: u16, pairs: &[(&str, &str)]) -> HttpMetadata {
    HttpMetadata { status, request_millis: NOW, response_millis: NOW, headers: headers(pairs), ..Default::default() }
}

/// Coil's `NetworkFetcher.fetch`, with one entry in place of the disk cache.
struct Cache {
    policy: HttpCachePolicy,
    now: i64,
    stored: Option<(Vec<u8>, String)>,
    /// The headers of each request that went to the server.
    requests: Vec<HttpHeaders>,
}

impl Cache {
    fn new(policy: HttpCachePolicy) -> Cache { Cache { policy, now: NOW, stored: None, requests: Vec::new() } }

    fn metadata(&self) -> HttpMetadata { HttpMetadata::decode(&self.stored.as_ref().unwrap().0).unwrap() }

    /// Fetches the image. The server would answer with `status`, `pairs` and `body`.
    fn fetch(&mut self, status: u16, pairs: &[(&str, &str)], body: &str) -> (DataSource, String) {
        let old = self.stored.as_ref().map(|(metadata, body)| (HttpMetadata::decode(metadata).unwrap(), body.clone()));
        let mut request = HttpHeaders::new();
        if let Some((metadata, body)) = &old {
            match self.policy.read(metadata, &request, self.now) {
                CacheRead::Stored => return (DataSource::Disk, body.clone()),
                CacheRead::Fetch(conditional) => request = conditional,
            }
        }
        self.requests.push(request.clone());
        let response = HttpMetadata { request_millis: self.now, response_millis: self.now, ..response(status, pairs) };
        match self.policy.write(old.as_ref().map(|o| &o.0), &request, &response) {
            CacheWrite::Nothing => return (DataSource::Network, body.to_owned()),
            CacheWrite::Response => self.stored = Some((response.encode(), body.to_owned())),
            CacheWrite::Metadata(metadata) => self.stored.as_mut().unwrap().0 = metadata.encode(),
        }
        (DataSource::Network, self.stored.as_ref().unwrap().1.clone())
    }
}

fn network(body: &str) -> (DataSource, String) { (DataSource::Network, body.to_owned()) }

#[test]
fn no_store_is_never_cached_or_returned() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    for _ in 0..2 {
        assert_eq!(cache.fetch(200, &[("Cache-Control", "no-store")], BODY), network(BODY));
        assert_eq!(cache.stored, None);
    }
    assert_eq!(cache.requests.len(), 2);
}

#[test]
fn etag_is_verified_304() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    let sent = [("Cache-Control", "no-cache"), ("ETag", "fake_etag")];
    assert_eq!(cache.fetch(200, &sent, BODY), network(BODY));
    assert_eq!(cache.metadata().headers.get("ETag"), Some("fake_etag"));
    assert_eq!(cache.fetch(304, &sent, ""), network(BODY), "the stored body");
    assert_eq!(cache.requests.len(), 2);
    assert_eq!(cache.requests[1].get("If-None-Match"), Some("fake_etag"));
}

#[test]
fn etag_is_verified_different() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    cache.fetch(200, &[("Cache-Control", "no-cache"), ("ETag", "first_etag")], "abcdefg");
    assert_eq!(cache.fetch(200, &[("Cache-Control", "no-cache"), ("ETag", "second_etag")], "1234567"), network("1234567"));
    assert_eq!(cache.requests[1].get("If-None-Match"), Some("first_etag"));
    assert_eq!(cache.metadata().headers.get("ETag"), Some("second_etag"));
}

/// Coil's issue 1256, and 1838 for the header that is not ASCII.
#[test]
fn http_not_modified_response_combines_headers_with_cached_response() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    let first = [("Cache-Control", "no-cache"), ("Cache-Header", "none"), ("ETag", "fake_etag"), ("Content-Disposition", "inline; filename=\"alimentación.webp\"")];
    cache.fetch(200, &first, BODY);
    assert_eq!(cache.fetch(304, &[("Response-Header", "none")], ""), network(BODY));
    assert_eq!(cache.metadata().headers, headers(&first).add("Response-Header", "none"));
}

#[test]
fn unexpired_max_age_is_returned_from_cache() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    cache.fetch(200, &[("Cache-Control", "max-age=60")], BODY);
    assert_eq!(cache.fetch(200, &[], "new"), (DataSource::Disk, BODY.into()));
    assert_eq!(cache.requests.len(), 1);
}

#[test]
fn expired_max_age_is_not_returned_from_cache() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    cache.fetch(200, &[("Cache-Control", "max-age=60")], BODY);
    cache.now += 65_000;
    assert_eq!(cache.fetch(200, &[], "new"), network("new"));
    assert_eq!(cache.requests.len(), 2);
}

#[test]
fn expired_header_is_not_returned_from_cache() {
    for expires in ["Fri, 9 Aug 2024 12:00:00 GMT", "0"] {
        let mut cache = Cache::new(HttpCachePolicy::CacheControl);
        cache.now = 1_723_436_400_000;
        cache.fetch(200, &[("Cache-Control", "public"), ("Expires", expires)], BODY);
        assert_eq!(cache.fetch(200, &[], "new"), network("new"), "{expires}");
    }
}

#[test]
fn unexpired_header_is_returned_from_cache() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    cache.now = 1_623_436_400_000;
    cache.fetch(200, &[("Cache-Control", "public"), ("Expires", "Fri, 9 Aug 2024 12:00:00 GMT")], BODY);
    assert_eq!(cache.fetch(200, &[], "new"), (DataSource::Disk, BODY.into()));
}

/// Coil's issue 2935. 1 January 2000 was a Saturday.
#[test]
fn headers_are_parsed_lazily() {
    let stored = response(200, &[
        ("Cache-Control", "max-age=2592000, s-maxage=2592000, public"),
        ("Date", "Thu, 10 Apr 2025 13:15:20 GMT"),
        ("Last-Modified", "Thu, 1 Jan 2000 00:00:00 GMT"),
    ]);
    assert_eq!(HttpCachePolicy::CacheControl.read(&stored, &HttpHeaders::new(), NOW), CacheRead::Stored);
}

#[test]
fn can_serialize_and_deserialize_cache_response() {
    let expected = HttpMetadata {
        status: 301,
        request_millis: 1_701_673_257,
        response_millis: 1_701_674_491,
        headers: headers(&[("name1", "value1"), ("name2", "value2"), ("name2", "value3"), ("name", "微信图片"), ("url", "https://example.com"), ("cr", "a\r")]),
        vary: VaryHashes([("accept".into(), Some("0a1b".into())), ("cookie".into(), None)].into()),
    };
    let bytes = expected.encode();
    assert_eq!(HttpMetadata::decode(&bytes), Some(expected));
    for end in 0..bytes.len() {
        assert_eq!(HttpMetadata::decode(&bytes[..end]), None, "cut at {end}");
    }
}

#[test]
fn the_default_policy_ignores_the_servers_headers() {
    let mut cache = Cache::new(HttpCachePolicy::default());
    cache.fetch(200, &[("Cache-Control", "no-store, max-age=0"), ("Expires", "0")], BODY);
    cache.now += 1_000_000_000;
    assert_eq!(cache.fetch(200, &[], "new"), (DataSource::Disk, BODY.into()));
}

#[test]
fn a_304_replaces_the_headers_it_has() {
    let mut cache = Cache::new(HttpCachePolicy::CacheControl);
    cache.fetch(200, &[("Cache-Control", "max-age=60"), ("ETag", "e"), ("X", "1"), ("X", "2")], BODY);
    cache.now += 65_000;
    cache.fetch(304, &[("Cache-Control", "max-age=30"), ("X", "3")], "");
    assert_eq!(cache.metadata().headers, headers(&[("Cache-Control", "max-age=30"), ("ETag", "e"), ("X", "3")]));
    assert_eq!(cache.metadata().response_millis, cache.now);
    cache.now += 29_000;
    assert_eq!(cache.fetch(200, &[], "new").0, DataSource::Disk, "fresh again");
    cache.now += 2_000;
    assert_eq!(cache.fetch(200, &[], "new").0, DataSource::Network);
}

/// The stored body still varies on what it did when it came.
#[test]
fn a_304_keeps_the_varied_headers() {
    let hashes = |pairs: &[(&str, &str)]| VaryHashes(pairs.iter().map(|(n, h)| (n.to_string(), Some(h.to_string()))).collect());
    let stored = HttpMetadata { vary: hashes(&[("accept", "old"), ("accept-language", "it")]), ..response(200, &[("Vary", "Accept, Accept-Language")]) };
    for (new, expected) in [(vec![], vec![("accept", "old"), ("accept-language", "it")]), (vec![("accept", "new")], vec![("accept", "new"), ("accept-language", "it")])] {
        let not_modified = HttpMetadata { vary: hashes(&new), ..response(304, &[]) };
        let CacheWrite::Metadata(merged) = HttpCachePolicy::Default.write(Some(&stored), &HttpHeaders::new(), &not_modified) else { panic!("no metadata") };
        assert_eq!(merged.vary, hashes(&expected));
    }
}

/// What the cache-control policy does with a response from `NOW`, `seconds` later.
fn read(stored: &HttpMetadata, request: &[(&str, &str)], seconds: i64) -> CacheRead { HttpCachePolicy::CacheControl.read(stored, &headers(request), NOW + seconds * 1000) }

/// The last second at which the stored response answers the request.
fn fresh_until(stored: &[(&str, &str)], request: &[(&str, &str)]) -> Option<i64> {
    let stored = response(200, stored);
    (0..=200).take_while(|s| read(&stored, request, *s) == CacheRead::Stored).last()
}

#[test]
fn the_requests_directives_limit_the_age() {
    let max_age = [("Cache-Control", "max-age=100")];
    assert_eq!(fresh_until(&max_age, &[]), Some(99));
    for (directives, until) in [
        ("max-age=50", Some(49)),
        ("max-age=150", Some(99)),
        ("min-fresh=30", Some(69)),
        ("max-stale=30", Some(129)),
        ("max-stale", Some(200)),
        ("max-age=50, min-fresh=10, max-stale=5", Some(44)),
        ("no-cache", None),
        ("no-store", None),
    ] {
        assert_eq!(fresh_until(&max_age, &[("Cache-Control", directives)]), until, "{directives}");
    }
    assert_eq!(fresh_until(&max_age, &[("Pragma", "no-cache")]), None);
    let must = [("Cache-Control", "max-age=100, must-revalidate")];
    assert_eq!(fresh_until(&must, &[("Cache-Control", "max-stale=30")]), Some(99), "must-revalidate forbids a stale response");
}

#[test]
fn the_responses_age_counts() {
    // `NOW` is Fri, 08 Nov 2024 08:00:00 GMT.
    for (pairs, until) in [
        (vec![("Cache-Control", "max-age=100"), ("Age", "40")], Some(59)),
        (vec![("Cache-Control", "max-age=100"), ("Date", "Fri, 08 Nov 2024 07:59:30 GMT")], Some(69)),
        (vec![("Cache-Control", "max-age=100"), ("Date", "Fri, 08 Nov 2024 07:59:30 GMT"), ("Age", "40")], Some(59)),
        (vec![("Cache-Control", "max-age=100"), ("Date", "Fri, 08 Nov 2024 08:10:00 GMT")], Some(99)),
        (vec![("Expires", "Fri, 08 Nov 2024 08:01:40 GMT")], Some(99)),
        (vec![("Expires", "Fri, 08 Nov 2024 08:01:40 GMT"), ("Cache-Control", "max-age=20")], Some(19)),
        // The server's clock is 30 s behind: it meant 130 s, of which 30 s passed on the way.
        (vec![("Expires", "Fri, 08 Nov 2024 08:01:40 GMT"), ("Date", "Fri, 08 Nov 2024 07:59:30 GMT")], Some(99)),
        // No guess from `Last-Modified`.
        (vec![("Last-Modified", "Fri, 08 Nov 2019 08:00:00 GMT")], None),
        (vec![("Expires", "-1")], None),
        (vec![], None),
    ] {
        assert_eq!(fresh_until(&pairs, &[]), until, "{pairs:?}");
    }
    let slow = HttpMetadata { request_millis: NOW - 10_000, ..response(200, &[("Cache-Control", "max-age=100")]) };
    assert_eq!(read(&slow, &[], 89), CacheRead::Stored);
    assert_ne!(read(&slow, &[], 90), CacheRead::Stored, "the time the response took counts too");
}

#[test]
fn a_stale_response_is_validated() {
    let (modified, date) = (("Last-Modified", "Thu, 07 Nov 2024 08:00:00 GMT"), ("Date", "Fri, 08 Nov 2024 08:00:00 GMT"));
    for (pairs, condition) in [
        (vec![("ETag", "\"e\""), modified, date], Some(("if-none-match", "\"e\""))),
        (vec![modified, date], Some(("if-modified-since", modified.1))),
        (vec![date], Some(("if-modified-since", date.1))),
        (vec![("Last-Modified", "yesterday"), date], Some(("if-modified-since", date.1))),
        (vec![], None),
    ] {
        let expected = condition.iter().fold(headers(&[("Accept", "image/*")]), |h, (name, value)| h.add(name, *value));
        assert_eq!(read(&response(200, &pairs), &[("Accept", "image/*")], 0), CacheRead::Fetch(expected), "{pairs:?}");
    }
    let own = [("If-None-Match", "mine")];
    assert_eq!(read(&response(200, &[("Cache-Control", "max-age=100"), ("ETag", "e")]), &own, 0), CacheRead::Fetch(headers(&own)), "the request's own condition");
}

#[test]
fn directives_are_read_as_coil_reads_them() {
    let parse = |value: &str| Directives::parse(&headers(&[("Cache-Control", value)]));
    assert_eq!(parse("NO-CACHE ; Max-Age = 5"), Directives { no_cache: true, max_age: Some(5), ..Default::default() });
    assert_eq!(parse("private=\"a, no-store\", max-age=\"7\""), Directives { max_age: Some(7), ..Default::default() });
    assert_eq!(parse("max-age=99999999999").max_age, Some(i32::MAX));
    assert_eq!(parse("max-age=-5").max_age, Some(0));
    assert_eq!(parse("max-age=soon").max_age, None);
    assert_eq!(parse("max-age=\"7").max_age, Some(7), "no closing quote");
    assert_eq!(parse(",,=,é=\"é").max_age, None);
}

#[test]
fn dates_are_read_as_coil_reads_them() {
    for text in [
        "Fri, 08 Nov 2024 08:00:00 GMT",
        "Fri,08 Nov 2024 08:00:00 GMT",
        "Fri, 8-Nov-24 08:00:00 UT",
        "08-11-2024 08:00 Z",
        "Fri, 08 Nov 2024 09:30:00 +0130",
        "Fri, 08 Nov 2024 06:00:00 -0200",
    ] {
        assert_eq!(parse_date(text), Some(NOW), "{text}");
    }
    assert_eq!(parse_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
    assert_eq!(parse_date("Thu, 29 Feb 2024 00:00:00 GMT"), Some(1_709_164_800_000));
    assert_eq!(parse_date("Wed, 31 Dec 1969 23:59:59 GMT"), Some(-1000));
    for text in ["", "0", "-1", "Sat, 08 Nov 2024 08:00:00 GMT", "Thu, 30 Feb 2024 00:00:00 GMT", "29 Feb 2023 00:00:00 GMT", "08 Nov 2024 24:00:00 GMT", "08 Nov 2024 08:00:00 CET", "08 Nov 2024 08:00:00 é", "08 Nov 2024 08:00:00 "] {
        assert_eq!(parse_date(text), None, "{text}");
    }
}

#[test]
fn the_cache_policies_become_request_directives() {
    let own = headers(&[("Cache-Control", "max-age=5"), ("Accept", "image/*")]);
    for (disk_read, disk_write, network_read, expected) in [
        (true, true, true, "max-age=5"),
        (true, false, true, "max-age=5"),
        (true, true, false, "only-if-cached, max-stale=2147483647"),
        (false, true, true, "no-cache"),
        (false, false, true, "no-cache, no-store"),
        (false, true, false, "no-cache, only-if-cached"),
    ] {
        let sent = request_headers(own.clone(), disk_read, disk_write, network_read);
        assert_eq!(sent, own.clone().set("Cache-Control", expected), "{disk_read} {disk_write} {network_read}");
    }
}

#[test]
fn headers_come_from_the_http_client() {
    let mut map = reqwest::header::HeaderMap::new();
    map.append("X-A", "1".parse().unwrap());
    map.append("x-a", "2".parse().unwrap());
    map.append("x-b", reqwest::header::HeaderValue::from_bytes("é".as_bytes()).unwrap());
    assert_eq!(HttpHeaders::from(&map), headers(&[("x-a", "1"), ("x-a", "2"), ("x-b", "é")]));
}
