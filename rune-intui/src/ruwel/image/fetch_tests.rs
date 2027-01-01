//! Behaviour tests for the local fetchers, their keys and MIME types (#630).
//!
//! Coil's sources are cited at tag 3.2.0, under `coil-core/src/commonMain/kotlin/coil3/`:
//!
//! - `fetch/FileUriFetcher.kt:19-26`: a file's MIME type comes from its extension, and its data
//!   source is `DISK`. `FileUriFetcher.kt:28-37`: the factory takes `file:` URIs and URIs with no
//!   scheme (`util/utils.kt:100-103`).
//! - `fetch/ByteArrayFetcher.kt:14-23`: bytes have no MIME type, and their data source is `MEMORY`.
//! - `fetch/DataUriFetcher.kt:20-43`: a `data:` URI's MIME type is its media type, and its data
//!   source is `MEMORY`. `DataUriFetcher.kt:51`: the factory takes the `data` scheme only.
//! - `key/FileUriKeyer.kt:12-23`: a file's key holds its modification time only with
//!   `addLastModifiedToFileCacheKey`, which is off by default (`request/imageRequests.kt:125`).
//! - `key/UriKeyer.kt:8-10`: any other URI's key is its text.
//! - `map/PathMapper.kt:8-11`: a path is the URI `file:` and the path.
//! - `util/mimeTypes.kt:7-28`: the MIME type of a URL or an extension, from Coil's table.
//! - `RealImageLoader.kt:293-302`: the common fetchers come after the user's.
//! - `intercept/EngineInterceptor.kt:161-182`: `fetchStart`, then `fetchEnd`, or the error.
use super::super::*;
use super::Recorder;
use rune::ImageCache;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A new, empty folder for one test.
fn folder(name: &str) -> PathBuf {
    super::allow_many_open_files();
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("ruwel-fetch-{}-{name}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn encode(img: image::DynamicImage, format: image::ImageFormat) -> Vec<u8> {
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), format).unwrap();
    out
}
/// A 24 × 16 PNG of one colour.
fn png(colour: [u8; 3]) -> Vec<u8> { encode(image::RgbaImage::from_pixel(24, 16, image::Rgba([colour[0], colour[1], colour[2], 255])).into(), image::ImageFormat::Png) }
fn jpeg() -> Vec<u8> { encode(image::RgbImage::from_fn(32, 16, |x, _| image::Rgb([200, (x * 8) as u8, 40])).into(), image::ImageFormat::Jpeg) }
const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#3574F0"/></svg>"##;

fn base64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// A loader with Rune's decoder, a recorder, the built-in fetchers and `components` first.
fn loader(components: ComponentRegistry, events: &Arc<Recorder>) -> ImageLoader {
    let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
    ImageLoader::builder().components(components.add_decoder_factory(decoder)).event_listener(events.clone()).build()
}

fn success(result: ImageResult) -> SuccessResult {
    match result {
        ImageResult::Success(s) => s,
        ImageResult::Error(e) => panic!("expected success: {:?}", e.error),
    }
}
fn failure(result: ImageResult) -> LoadError {
    match result {
        ImageResult::Success(s) => panic!("expected an error, got {:?}", s.data_source),
        ImageResult::Error(e) => e.error,
    }
}
fn pixels(s: &SuccessResult) -> (Option<[u32; 2]>, Vec<u8>) { (s.image.size(), s.image.to_rgba().map(|(_, _, rgba)| rgba).unwrap_or_default()) }

/// What one fetch gives: the MIME type, the data source and the bytes.
type Fetched = (Option<String>, DataSource, Arc<[u8]>);
fn fetch(data: impl Into<ImageData>, components: ComponentRegistry) -> Result<Fetched, LoadError> {
    let data = data.into();
    let loader = ImageLoader::builder().components(components).build();
    let options = Options::new(&ImageRequest::new(data.clone()), Size::ORIGINAL);
    let (mut fetcher, _) = loader.components().new_fetcher(&data, &options, &loader, 0).expect("a fetcher");
    match fetcher.fetch()? {
        Some(FetchResult::Source(s)) => {
            let ImageSource::Bytes(bytes) = s.source;
            Ok((s.mime_type, s.data_source, bytes))
        }
        other => panic!("expected a source, got {other:?}"),
    }
}

/// The path part of a `file:` URL for `path`: `/folder/a%20cat.png`, or `/C:/folder/a%20cat.png` on
/// Windows.
fn url_path(path: &Path) -> String {
    let text = path.to_str().unwrap().replace(' ', "%20");
    if cfg!(windows) { format!("/{}", text.replace('\\', "/")) } else { text }
}

/// The memory cache key the loader's keyers give.
fn key(request: &ImageRequest) -> Option<String> {
    let loader = ImageLoader::builder().build();
    loader.components().key(&request.data, &Options::new(request, Size::ORIGINAL))
}

/// Coil's table, by extension and by URL (`util/mimeTypes.kt:7-28`, `35-173`).
#[test]
fn mime_types_follow_coils_table() {
    assert_eq!(mime_type_from_extension("png"), Some("image/png"));
    assert_eq!(mime_type_from_extension("JPG"), Some("image/jpeg"));
    assert_eq!(mime_type_from_extension("svgz"), Some("image/svg+xml"));
    assert_eq!(mime_type_from_extension("webp"), Some("image/webp"));
    assert_eq!(mime_type_from_extension("icns"), Some("image/x-icns"));
    assert_eq!(mime_type_from_extension("movie"), Some("video/x-sgi-movie"));
    assert_eq!(mime_type_from_extension("xyz"), None);
    assert_eq!(mime_type_from_extension(" "), None);
    assert_eq!(mime_type_from_url("https://example.com/a/b/cat.PNG?size=2#top"), Some("image/png"));
    assert_eq!(mime_type_from_url("https://example.com/a.b/cat"), None);
    assert_eq!(mime_type_from_url("/images/logo.svg"), Some("image/svg+xml"));
    assert_eq!(mime_type_from_url(""), None);
}

/// A path, a `file:` URL in each of its forms, and a URL with no scheme all read the same file,
/// with the extension's MIME type and the `Disk` data source (`FileUriFetcher.kt:19-37`,
/// `util/utils.kt:100-103`, `Uri.kt:118-127`).
#[test]
fn files_load_from_a_path_or_a_file_url() {
    let dir = folder("forms");
    let file = dir.join("a cat.png");
    std::fs::write(&file, png([10, 200, 10])).unwrap();
    let encoded = url_path(&file);
    for data in [
        ImageData::Path(file.clone()),
        ImageData::Url(format!("file://{encoded}")),
        ImageData::Url(format!("file:{encoded}")),
        ImageData::Url(format!("file://localhost{encoded}")),
        ImageData::Url(format!("FILE://{encoded}?version=2#top")),
        ImageData::Url(format!("{encoded}?version=2")),
    ] {
        let (mime, source, bytes) = fetch(data.clone(), ComponentRegistry::new()).unwrap_or_else(|e| panic!("{data:?}: {e}"));
        assert_eq!((mime.as_deref(), source), (Some("image/png"), DataSource::Disk), "{data:?}");
        assert_eq!(&*bytes, &png([10, 200, 10])[..], "{data:?}");
    }
    // A path's key is a URL that reads the same file, even with `%`, `?` and `#` in its name.
    {
        // Windows does not allow `?` in a name.
        let odd = dir.join(if cfg!(windows) { "odd%41 name#y.png" } else { "odd%41 name?x#y.png" });
        std::fs::write(&odd, png([1, 2, 3])).unwrap();
        let url = key(&ImageRequest::new(odd.clone())).unwrap();
        assert_eq!(&*fetch(ImageData::Url(url.clone()), ComponentRegistry::new()).unwrap_or_else(|e| panic!("{url}: {e}")).2, &png([1, 2, 3])[..]);
    }
    // A file with no extension has no MIME type; the decoder reads its content.
    std::fs::write(dir.join("noext"), SVG).unwrap();
    assert_eq!(fetch(dir.join("noext"), ComponentRegistry::new()).unwrap().0, None);
}

/// The other forms that name a file on Windows: `file://` and a path as Windows writes it, which has
/// the drive where a URL has its host, and a path with no scheme. A path in the form that
/// `canonicalize` gives has a key that reads the same file.
#[cfg(windows)]
#[test]
fn windows_paths_in_urls_load() {
    let dir = folder("windows");
    let file = dir.join("a cat.png");
    std::fs::write(&file, png([10, 200, 10])).unwrap();
    let text = file.to_str().unwrap();
    let forward = text.replace('\\', "/");
    let long = std::fs::canonicalize(&file).unwrap();
    assert!(long.to_str().unwrap().starts_with(r"\\?\"), "{long:?}");
    for url in [
        format!("file://{text}"),
        format!("file://{forward}"),
        format!("file:///{text}"),
        format!("file:{text}"),
        text.to_owned(),
        key(&ImageRequest::new(file.clone())).unwrap(),
        key(&ImageRequest::new(long)).unwrap(),
    ] {
        let (_, _, bytes) = fetch(ImageData::Url(url.clone()), ComponentRegistry::new()).unwrap_or_else(|e| panic!("{url}: {e}"));
        assert_eq!(&*bytes, &png([10, 200, 10])[..], "{url}");
    }
}

/// The path on Windows of each form of a URL for a file on another computer. As in Coil, the
/// fetcher drops a URL's host, so a network folder needs four slashes.
#[cfg(windows)]
#[test]
fn a_network_folder_is_a_path_and_not_a_host_on_windows() {
    use super::super::fetch::file_url_path;
    let path = |url: &str| file_url_path(url).unwrap().unwrap();
    for url in ["file:////server/share/a%20b.png", r"\\server\share\a b.png", r"file:\\server\share\a%20b.png"] {
        assert_eq!(path(url), Path::new(r"\\server\share\a b.png"), "{url}");
    }
    assert_eq!(path("file://server/share/a.png"), Path::new("/share/a.png"));
}

/// Each local fetcher, through the whole pipeline: the events Coil fires, and the image.
#[test]
fn each_local_fetcher_loads_through_the_pipeline() {
    let dir = folder("pipeline");
    let file = dir.join("a.png");
    std::fs::write(&file, png([10, 200, 10])).unwrap();
    let resources = ResourceFetcherFactory::new().add("logo.png", png([10, 200, 10]));
    let events = Arc::new(Recorder::default());
    let loader = loader(ComponentRegistry::new().add_fetcher_factory(resources), &events);
    let cases: [(ImageData, &str, DataSource); 4] = [
        (file.clone().into(), "FileFetcher", DataSource::Disk),
        (png([10, 200, 10]).into(), "BytesFetcher", DataSource::Memory),
        (format!("data:image/png;base64,{}", base64(&png([10, 200, 10]))).into(), "DataUrlFetcher", DataSource::Memory),
        (ImageData::Resource("logo.png".into()), "ResourceFetcher", DataSource::Memory),
    ];
    let mut seen = Vec::new();
    for (data, fetcher, data_source) in cases {
        let result = success(loader.execute(ImageRequest::new(data.clone()).memory_cache_policy(CachePolicy::Disabled)));
        assert_eq!(result.data_source, data_source, "{data:?}");
        let fetches: Vec<String> = events.take().into_iter().filter(|e| e.starts_with("fetch") || e.starts_with("decode")).collect();
        assert_eq!(fetches, [format!("fetchStart({fetcher})"), format!("fetchEnd({fetcher}, result)"), "decodeStart(RuneDecoder)".into(), "decodeEnd(RuneDecoder, result)".into()], "{data:?}");
        seen.push(pixels(&result));
    }
    assert_eq!(seen[0].0, Some([24, 16]));
    assert!(seen.iter().all(|p| *p == seen[0]), "every source gives the same pixels");
    assert_eq!(&seen[0].1[..4], &[10, 200, 10, 255]);
}

/// PNG, JPEG and SVG files decode to the pixels that the same bytes give through the bytes
/// fetcher: the file fetcher changes nothing but the data source and the MIME type.
#[test]
fn png_jpeg_and_svg_files_decode_as_their_bytes() {
    let dir = folder("formats");
    let events = Arc::new(Recorder::default());
    let loader = loader(ComponentRegistry::new(), &events);
    for (name, bytes, size) in [("a.png", png([200, 40, 40]), [24, 16]), ("b.jpg", jpeg(), [32, 16]), ("c.svg", SVG.as_bytes().to_vec(), [20, 10])] {
        std::fs::write(dir.join(name), &bytes).unwrap();
        let from_file = success(loader.execute(ImageRequest::new(dir.join(name))));
        let from_bytes = success(loader.execute(ImageRequest::new(bytes)));
        assert_eq!(from_file.image.size(), Some(size), "{name}");
        assert_eq!(pixels(&from_file), pixels(&from_bytes), "{name}");
        assert_eq!(from_file.source_size, Some(size), "{name}");
    }
}

/// A missing file, or a resource that is not in the table, fails with `is_not_found`. The fetch
/// fires `fetchStart` and no `fetchEnd` (`EngineInterceptor.kt:161-182`).
#[test]
fn missing_files_and_resources_are_not_found() {
    let dir = folder("missing");
    let events = Arc::new(Recorder::default());
    let loader = loader(ComponentRegistry::new().add_fetcher_factory(ResourceFetcherFactory::new().add("here.png", png([1, 2, 3]))), &events);
    for (data, fetcher) in [(ImageData::Path(dir.join("gone.png")), "FileFetcher"), (format!("file://{}", url_path(&dir.join("gone.png"))).into(), "FileFetcher"), (ImageData::Resource("gone.png".into()), "ResourceFetcher")] {
        let error = failure(loader.execute(ImageRequest::new(data.clone())));
        assert!(error.is_not_found(), "{data:?}: {error:?}");
        let fetches: Vec<String> = events.take().into_iter().filter(|e| e.starts_with("fetch")).collect();
        assert_eq!(fetches, [format!("fetchStart({fetcher})")], "{data:?}");
    }
    // A folder is not "not found": it is another error.
    let error = failure(loader.execute(ImageRequest::new(dir.clone())));
    assert!(matches!(error, LoadError::Fetch(_)), "{error:?}");
    // `file:` with no path fails as Coil's `checkNotNull(uri.filePath)` (`FileUriFetcher.kt:20`).
    let error = failure(loader.execute(ImageRequest::new("file:")));
    assert!(matches!(error, LoadError::Fetch(_)), "{error:?}");
    // A resource with no resource table has no fetcher.
    let bare = super::super::ImageLoader::builder().build();
    assert!(matches!(bare.execute(ImageRequest::new(ImageData::Resource("x".into()))).error(), Some(LoadError::NoFetcher(_))));
}

/// Bytes that are not an image, and an empty file, fail in the decoder, not the fetcher.
#[test]
fn bad_bytes_fail_in_the_decoder() {
    let dir = folder("bad");
    std::fs::write(dir.join("empty.png"), b"").unwrap();
    let events = Arc::new(Recorder::default());
    let loader = loader(ComponentRegistry::new(), &events);
    for data in [ImageData::from(b"not an image".to_vec()), ImageData::Path(dir.join("empty.png")), "data:image/png;base64,AAAA".into()] {
        let error = failure(loader.execute(ImageRequest::new(data.clone())));
        assert!(matches!(error, LoadError::Decode(_)), "{data:?}: {error:?}");
        assert!(events.take().iter().any(|e| e.starts_with("fetchEnd(") && e.ends_with("result)")), "{data:?}: the fetch succeeded");
    }
}

/// `data:` URLs in base64 and percent-encoded (RFC 2397). Coil reads base64 only
/// (`DataUriFetcher.kt:21-33`); its MIME type is the media type (`DataUriFetcher.kt:27`).
#[test]
fn data_urls_decode_base64_and_percent_encoding() {
    let png = png([5, 6, 7]);
    let b64 = base64(&png);
    let ok = |url: &str| decode_data_url(url).unwrap_or_else(|e| panic!("{url}: {e}"));
    assert_eq!(ok(&format!("data:image/png;base64,{b64}")), (png.clone(), Some("image/png".into())));
    // Without padding, with line breaks, with percent escapes, and with upper-case parts.
    let unpadded = b64.trim_end_matches('=');
    assert_eq!(ok(&format!("data:image/png;base64,{unpadded}")).0, png);
    assert_eq!(ok(&format!("data:image/png;base64,{}\n{}", &b64[..10], &b64[10..])).0, png);
    assert_eq!(ok(&format!("data:image/png;base64,{}", b64.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D"))).0, png);
    assert_eq!(ok(&format!("DATA:Image/PNG;BASE64,{b64}")), (png.clone(), Some("image/png".into())));
    // Percent-encoded text, with media type parameters.
    let svg = format!("data:image/svg+xml;charset=utf-8,{}", SVG.replace('<', "%3C").replace('>', "%3E").replace('#', "%23").replace('"', "%22"));
    assert_eq!(ok(&svg), (SVG.as_bytes().to_vec(), Some("image/svg+xml".into())));
    // No media type: the decoder reads the content.
    assert_eq!(ok(&format!("data:;base64,{b64}")).1, None);
    assert_eq!(ok(&format!("data:,{SVG}")).1, None);

    for bad in ["data:image/png;base64", "data:image/png;base64,***", "https://example.com/a.png"] {
        assert!(matches!(decode_data_url(bad), Err(LoadError::Fetch(_))), "{bad}");
    }
    // A bad `data:` URL fails in the fetcher, through the pipeline.
    let events = Arc::new(Recorder::default());
    let error = failure(loader(ComponentRegistry::new(), &events).execute(ImageRequest::new("data:image/png;base64,***")));
    assert!(matches!(error, LoadError::Fetch(_)), "{error:?}");
    assert!(!error.is_not_found());
}

/// Bytes, `data:` URLs, resources and files never use the network, so they load when the request
/// forbids it.
#[test]
fn local_data_loads_when_the_network_is_forbidden() {
    let dir = folder("offline");
    std::fs::write(dir.join("a.png"), png([1, 2, 3])).unwrap();
    let events = Arc::new(Recorder::default());
    let loader = loader(ComponentRegistry::new().add_fetcher_factory(ResourceFetcherFactory::new().add("a.png", png([1, 2, 3]))), &events);
    for data in [ImageData::Path(dir.join("a.png")), png([1, 2, 3]).into(), format!("data:image/png;base64,{}", base64(&png([1, 2, 3]))).into(), ImageData::Resource("a.png".into())] {
        let request = ImageRequest::new(data.clone()).network_cache_policy(CachePolicy::Disabled).disk_cache_policy(CachePolicy::Disabled);
        let result = success(loader.execute(request));
        assert_ne!(result.data_source, DataSource::Network, "{data:?}");
    }
}

/// The app's fetcher factories go before the built-in ones (`RealImageLoader.kt:293-302`), and a
/// URL with another scheme is not a file.
#[test]
fn the_apps_fetchers_go_first_and_other_schemes_are_not_files() {
    struct Mine;
    struct MineFetcher;
    impl FetcherFactory for Mine {
        fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { matches!(data, ImageData::Path(_)).then(|| Box::new(MineFetcher) as Box<dyn Fetcher>) }
    }
    impl Fetcher for MineFetcher {
        fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
            Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(png([9, 9, 9]).into()), mime_type: None, data_source: DataSource::Network, vary: Vary::None })))
        }
        fn name(&self) -> &'static str { "Mine" }
    }
    let (_, source, _) = fetch(PathBuf::from("/no/such/file.png"), ComponentRegistry::new().add_fetcher_factory(Mine)).unwrap();
    assert_eq!(source, DataSource::Network);
    let loader = ImageLoader::builder().build();
    for url in ["ftp://example.com/a.png", "app:avatar", "res://cat.png"] {
        let options = Options::new(&ImageRequest::new(url), Size::ORIGINAL);
        assert!(loader.components().new_fetcher(&url.into(), &options, &loader, 0).is_none(), "{url}");
    }
}

/// The keys of local data. A path is the URL `file:` and the path (`PathMapper.kt:8-11`); a URL is
/// its text (`UriKeyer.kt:8-10`). Ruwel also keys bytes and hashes `data:` URLs.
#[test]
fn local_data_has_memory_cache_keys() {
    let k = |data: ImageData| key(&ImageRequest::new(data));
    // An absolute path has a drive on Windows.
    let root = if cfg!(windows) { "C:" } else { "" };
    assert_eq!(k(PathBuf::from(format!("{root}/images/a.png")).into()), Some(format!("file:{root}/images/a.png")));
    assert_eq!(k("file:///images/a.png".into()), Some("file:///images/a.png".into()));
    assert_eq!(k("/images/a.png".into()), Some("/images/a.png".into()));
    // A relative URL is its text too, as in Coil.
    assert_eq!(k("images/a.png".into()), Some("images/a.png".into()));
    assert_eq!(k(ImageData::Resource("logo.png".into())), Some("resource:logo.png".into()));
    // A relative path is made absolute, so a change of the working directory changes the key.
    // Coil keys `file:` and the path as given.
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(k(PathBuf::from("a.png").into()), Some(format!("file:{}", cwd.join("a.png").display())));
    // Bytes: a hash of the bytes. Equal bytes share a key; other bytes do not.
    let bytes = k(vec![1u8, 2, 3].into()).unwrap();
    assert!(bytes.starts_with("bytes:sha256:") && bytes.len() == "bytes:sha256:".len() + 64, "{bytes}");
    assert_eq!(k(vec![1u8, 2, 3].into()), Some(bytes.clone()));
    assert_ne!(k(vec![1u8, 2, 4].into()), Some(bytes));
    // `data:` URLs: a hash of the whole URL, so a large URL does not sit in the cache's keys.
    let data = k("data:image/png;base64,AAAA".into()).unwrap();
    assert!(data.starts_with("data:sha256:") && data.len() == "data:sha256:".len() + 64, "{data}");
    assert_ne!(k("data:image/gif;base64,AAAA".into()), Some(data));
    // A path's key is the URL that names the same file, and no other: `%`, `?` and `#` are
    // escaped, and a path that starts with `//` gets an empty authority.
    assert_eq!(k(PathBuf::from(format!("{root}/a%20b?c#d.png")).into()), Some(format!("file:{root}/a%2520b%3Fc%23d.png")));
    assert_ne!(k(PathBuf::from(format!("{root}/a%20b")).into()), k(format!("file:{root}/a%20b").into()));
    assert_eq!(k(PathBuf::from("//host/x.png").into()), Some("file:////host/x.png".into()));
    assert_ne!(k(PathBuf::from("//host/x.png").into()), k("file://host/x.png".into()));
    // Custom data has no default key.
    assert_eq!(k(ImageData::Custom(Arc::new(7u32))), None);
}

/// An edited file gets a new key only with `add_last_modified_to_file_cache_key`
/// (`FileUriKeyer.kt:12-23`, off by default as `imageRequests.kt:125`). Through the loader, the
/// second load is a memory cache hit with the old pixels without the option, and a fresh load of
/// the new file with it.
#[test]
fn an_edited_file_gets_a_new_key_only_with_the_modification_time_option() {
    let dir = folder("edited");
    let file = dir.join("a.png");
    std::fs::write(&file, png([200, 0, 0])).unwrap();
    let plain = ImageRequest::new(file.clone());
    let timed = ImageRequest::new(file.clone()).add_last_modified_to_file_cache_key(true);
    let (plain_before, timed_before) = (key(&plain).unwrap(), key(&timed).unwrap());
    assert!(timed_before.starts_with(&format!("{plain_before}\0modified=")), "{timed_before:?}");

    let events = Arc::new(Recorder::default());
    let loader = loader(ComponentRegistry::new(), &events);
    let red = success(loader.execute(plain.clone()));
    success(loader.execute(timed.clone()));

    // The same length, and a later modification time: only the time tells the files apart.
    std::fs::write(&file, png([0, 0, 200])).unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
    assert_eq!(key(&plain).unwrap(), plain_before);
    assert_ne!(key(&timed).unwrap(), timed_before);

    let again = success(loader.execute(plain));
    assert_eq!(again.data_source, DataSource::MemoryCache);
    assert_eq!(pixels(&again), pixels(&red));
    let fresh = success(loader.execute(timed));
    assert_eq!(fresh.data_source, DataSource::Disk);
    assert_eq!(&pixels(&fresh).1[..4], &[0, 0, 200, 255]);

    // Coil appends `-<millis>` to the URL, so the key of `a.png` with the option can equal the key
    // of a file called `a.png-<millis>` without it. Ruwel's separator is a NUL, which no path holds.
    let other = ImageRequest::new(PathBuf::from(format!("{}-1", file.display())));
    assert_ne!(key(&other), key(&ImageRequest::new(file.clone()).add_last_modified_to_file_cache_key(true)));
    // A file whose time cannot be read gets no key: it is not cached, and the load fails as usual.
    let gone = ImageRequest::new(dir.join("gone.png")).add_last_modified_to_file_cache_key(true);
    assert_eq!(key(&gone), None);
    assert!(failure(loader.execute(gone)).is_not_found());
}

/// The fast path takes a key that needs no file system call and no hash: an absolute path without
/// its modification time. Bytes, `data:` URLs, relative paths and the modification time go to the
/// queue, which still hits the warm cache.
#[test]
fn the_fast_path_takes_only_keys_without_io_or_hashing() {
    let dir = folder("fast");
    std::fs::write(dir.join("a.png"), png([1, 2, 3])).unwrap();
    let events = Arc::new(Recorder::default());
    let loader = loader(ComponentRegistry::new(), &events);
    let fixed = |data: ImageData| ImageRequest::new(data).size(SizeSpec::Fixed(Size::new(24, 16)));
    let cases = [
        (fixed(dir.join("a.png").into()), true),
        (fixed(dir.join("a.png").into()).add_last_modified_to_file_cache_key(true), false),
        (fixed(png([1, 2, 3]).into()), false),
        (fixed(format!("data:image/png;base64,{}", base64(&png([1, 2, 3]))).into()), false),
    ];
    for (request, fast) in cases {
        success(loader.execute(request.clone()));
        let slot = ImageSlot::new();
        let start = loader.load_into(&slot, request.clone());
        start.handle().unwrap().wait();
        assert!(matches!(start, LoadStart::Started { memory_cache_hit, .. } if memory_cache_hit == fast), "{:?}: {start:?}", request.data);
        let ImageState::Success { data_source, .. } = slot.state() else { panic!("{:?}", request.data) };
        assert_eq!(data_source, DataSource::MemoryCache, "{:?}", request.data);
    }
    // A relative path needs the working directory, so it does not take the fast path.
    assert!(loader.fast_hit(&fixed(PathBuf::from("a.png").into())).is_none());
}
