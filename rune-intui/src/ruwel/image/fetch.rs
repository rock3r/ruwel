//! The fetchers for local data (#630): files and `file:` URLs, bytes, `data:` URLs and the app's
//! embedded resources, with their memory cache keys and MIME types. They follow Coil 3.2.0's
//! `FileUriFetcher`, `ByteArrayFetcher`, `DataUriFetcher`, `FileUriKeyer`, `UriKeyer` and
//! `MimeTypeMap` (`coil-core/src/commonMain/kotlin/coil3/`).
//!
//! None of them uses the network, so they work when the request's network policy forbids it. The
//! loader adds the file, bytes and `data:` fetchers after the app's own factories, as Coil adds its
//! common components after the user's (`RealImageLoader.kt:293-302`). Resources need the app's
//! table, so the app adds a [`ResourceFetcherFactory`] itself.
//!
//! On the web, a file path is a URL that the browser fetches (#637), so the file fetcher declines
//! there.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::ImageLoader;
use super::components::{FetchResult, Fetcher, FetcherFactory, ImageSource, SourceFetchResult, Vary};
use super::request::{ExtraKey, Extras, ImageData, Options};
use super::result::{DataSource, LoadError};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Adds a file's modification time and length to its memory cache key, so that an edited file
/// loads again. Off by default, as Coil's `addLastModifiedToFileCacheKey`
/// (`request/imageRequests.kt:97-125`). Set it with
/// [`ImageRequest::add_last_modified_to_file_cache_key`](super::ImageRequest::add_last_modified_to_file_cache_key).
pub const ADD_LAST_MODIFIED_TO_FILE_CACHE_KEY: ExtraKey<bool> = ExtraKey::new("ruwel.add_last_modified_to_file_cache_key", || false);

/// Separates a file's key from its modification time. A file path cannot hold a NUL character,
/// so no other file's key can end the same way.
const MODIFIED_SEPARATOR: char = '\0';

// --- MIME types -----------------------------------------------------------------------------

/// The MIME type for a file extension, such as `png` or `SVG`. Coil's
/// `MimeTypeMap.getMimeTypeFromExtension` (`util/mimeTypes.kt:21-28`) with Coil's table
/// (`util/mimeTypes.kt:35-173`). Off Android, Coil has no other table
/// (`nonAndroidMain/.../mimeTypes.nonAndroid.kt`), and neither has Ruwel.
pub fn mime_type_from_extension(extension: &str) -> Option<&'static str> {
    if extension.trim().is_empty() {
        return None;
    }
    let lower = extension.to_ascii_lowercase();
    MIME_TYPES.iter().find(|(ext, _)| *ext == lower).map(|(_, mime)| *mime)
}

/// The MIME type for a URL's last path segment, after the fragment and the query are removed.
/// Coil's `MimeTypeMap.getMimeTypeFromUrl` (`util/mimeTypes.kt:7-19`).
pub fn mime_type_from_url(url: &str) -> Option<&'static str> {
    if url.trim().is_empty() {
        return None;
    }
    let url = url.rsplit_once('#').map_or(url, |(before, _)| before);
    let url = url.rsplit_once('?').map_or(url, |(before, _)| before);
    let segment = url.rsplit('/').next().unwrap_or(url);
    let extension = segment.rsplit_once('.').map_or("", |(_, ext)| ext);
    mime_type_from_extension(extension)
}

/// The MIME type for a file path, from its extension.
/// Coil's `NetworkFetcher.getMimeType`: the URL's extension wins over a missing or `text/plain`
/// content type.
pub(super) fn mime_type(url: &str, content_type: Option<&str>) -> Option<String> {
    let guess = match content_type {
        None => mime_type_from_url(url),
        Some(t) if t.starts_with("text/plain") => mime_type_from_url(url),
        Some(_) => None,
    };
    guess.or_else(|| content_type.map(|t| t.split(';').next().unwrap_or(t).trim())).map(str::to_owned)
}

fn mime_type_from_path(path: &Path) -> Option<String> { path.extension().and_then(|e| e.to_str()).and_then(mime_type_from_extension).map(str::to_owned) }

/// Coil 3.2.0's table, in its order (`util/mimeTypes.kt:35-173`).
const MIME_TYPES: &[(&str, &str)] = &[
    ("bin", "application/octet-stream"),
    ("gz", "application/gzip"),
    ("json", "application/json"),
    ("pdf", "application/pdf"),
    ("yaml", "application/yaml"),
    ("avif", "image/avif"),
    ("avifs", "image/avif"),
    ("bmp", "image/bmp"),
    ("cgm", "image/cgm"),
    ("g3", "image/g3fax"),
    ("gif", "image/gif"),
    ("heif", "image/heic"),
    ("heic", "image/heic"),
    ("ief", "image/ief"),
    ("jpe", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("pjpg", "image/jpeg"),
    ("jfif", "image/jpeg"),
    ("jfif-tbnl", "image/jpeg"),
    ("jif", "image/jpeg"),
    ("png", "image/png"),
    ("btif", "image/prs.btif"),
    ("svg", "image/svg+xml"),
    ("svgz", "image/svg+xml"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("psd", "image/vnd.adobe.photoshop"),
    ("djv", "image/vnd.djvu"),
    ("djvu", "image/vnd.djvu"),
    ("dwg", "image/vnd.dwg"),
    ("dxf", "image/vnd.dxf"),
    ("fbs", "image/vnd.fastbidsheet"),
    ("fpx", "image/vnd.fpx"),
    ("fst", "image/vnd.fst"),
    ("mmr", "image/vnd.fujixerox.edmics-mmr"),
    ("rlc", "image/vnd.fujixerox.edmics-rlc"),
    ("mdi", "image/vnd.ms-modi"),
    ("npx", "image/vnd.net-fpx"),
    ("wbmp", "image/vnd.wap.wbmp"),
    ("xif", "image/vnd.xiff"),
    ("webp", "image/webp"),
    ("dng", "image/x-adobe-dng"),
    ("cr2", "image/x-canon-cr2"),
    ("crw", "image/x-canon-crw"),
    ("ras", "image/x-cmu-raster"),
    ("cmx", "image/x-cmx"),
    ("erf", "image/x-epson-erf"),
    ("fh", "image/x-freehand"),
    ("fh4", "image/x-freehand"),
    ("fh5", "image/x-freehand"),
    ("fh7", "image/x-freehand"),
    ("fhc", "image/x-freehand"),
    ("raf", "image/x-fuji-raf"),
    ("icns", "image/x-icns"),
    ("ico", "image/x-icon"),
    ("dcr", "image/x-kodak-dcr"),
    ("k25", "image/x-kodak-k25"),
    ("kdc", "image/x-kodak-kdc"),
    ("mrw", "image/x-minolta-mrw"),
    ("nef", "image/x-nikon-nef"),
    ("orf", "image/x-olympus-orf"),
    ("raw", "image/x-panasonic-raw"),
    ("rw2", "image/x-panasonic-raw"),
    ("rwl", "image/x-panasonic-raw"),
    ("pcx", "image/x-pcx"),
    ("pef", "image/x-pentax-pef"),
    ("ptx", "image/x-pentax-pef"),
    ("pct", "image/x-pict"),
    ("pic", "image/x-pict"),
    ("pnm", "image/x-portable-anymap"),
    ("pbm", "image/x-portable-bitmap"),
    ("pgm", "image/x-portable-graymap"),
    ("ppm", "image/x-portable-pixmap"),
    ("rgb", "image/x-rgb"),
    ("x3f", "image/x-sigma-x3f"),
    ("arw", "image/x-sony-arw"),
    ("sr2", "image/x-sony-sr2"),
    ("srf", "image/x-sony-srf"),
    ("xbm", "image/x-xbitmap"),
    ("xpm", "image/x-xpixmap"),
    ("xwd", "image/x-xwindowdump"),
    ("css", "text/css"),
    ("csv", "text/csv"),
    ("htm", "text/html"),
    ("html", "text/html"),
    ("ics", "text/calendar"),
    ("js", "text/javascript"),
    ("mjs", "text/javascript"),
    ("md", "text/markdown"),
    ("txt", "text/plain"),
    ("xml", "text/xml"),
    ("3gp", "video/3gpp"),
    ("3g2", "video/3gpp2"),
    ("h261", "video/h261"),
    ("h263", "video/h263"),
    ("h264", "video/h264"),
    ("jpgv", "video/jpeg"),
    ("jpgm", "video/jpm"),
    ("jpm", "video/jpm"),
    ("mj2", "video/mj2"),
    ("mjp2", "video/mj2"),
    ("ts", "video/mp2t"),
    ("mp4", "video/mp4"),
    ("mp4v", "video/mp4"),
    ("mpg4", "video/mp4"),
    ("m1v", "video/mpeg"),
    ("m2v", "video/mpeg"),
    ("mpa", "video/mpeg"),
    ("mpe", "video/mpeg"),
    ("mpeg", "video/mpeg"),
    ("mpg", "video/mpeg"),
    ("ogv", "video/ogg"),
    ("mov", "video/quicktime"),
    ("qt", "video/quicktime"),
    ("fvt", "video/vnd.fvt"),
    ("m4u", "video/vnd.mpegurl"),
    ("mxu", "video/vnd.mpegurl"),
    ("pyv", "video/vnd.ms-playready.media.pyv"),
    ("viv", "video/vnd.vivo"),
    ("webm", "video/webm"),
    ("f4v", "video/x-f4v"),
    ("fli", "video/x-fli"),
    ("flv", "video/x-flv"),
    ("m4v", "video/x-m4v"),
    ("mkv", "video/x-matroska"),
    ("asf", "video/x-ms-asf"),
    ("asx", "video/x-ms-asf"),
    ("wm", "video/x-ms-wm"),
    ("wmv", "video/x-ms-wmv"),
    ("wmx", "video/x-ms-wmx"),
    ("wvx", "video/x-ms-wvx"),
    ("avi", "video/x-msvideo"),
    ("movie", "video/x-sgi-movie"),
];

// --- URLs -----------------------------------------------------------------------------------

/// A URL's scheme, as Coil's `parseUri` reads it (`Uri.kt:144-264`): the text before the first
/// `:`, when that text is a valid scheme. A string with no scheme is a file path. On Windows, one
/// letter before `:` is a drive, not a scheme.
pub(super) fn scheme(url: &str) -> Option<&str> {
    let (scheme, _) = url.split_once(':')?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let drive = cfg!(windows) && scheme.len() == 1;
    (valid && !drive).then_some(scheme)
}

/// Decodes `%XX` escapes. A `%` that does not start an escape stays, as Coil's `percentDecode`
/// keeps it (`Uri.kt:266-300`).
fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// A path from percent-decoded bytes.
fn path_from_bytes(bytes: Vec<u8>) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        PathBuf::from(std::ffi::OsString::from_vec(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Whether `path` starts with a drive of Windows, such as `C:`.
fn starts_with_drive(path: &[u8]) -> bool { matches!(path, [letter, b':', ..] if letter.is_ascii_alphabetic()) }

/// The file a URL names, when it is a file URL: `file:` or no scheme, as Coil's `isFileUri`
/// (`util/utils.kt:100-103`). Coil's `filePath` (`Uri.kt:118-127`) drops the authority, the query
/// and the fragment, and decodes the path. `Some(None)` is a file URL with no path, which Coil
/// fails with "filePath == null" (`FileUriFetcher.kt:20`).
pub(super) fn file_url_path(url: &str) -> Option<Option<PathBuf>> {
    let rest = match scheme(url) {
        None => url,
        Some(s) if s.eq_ignore_ascii_case("file") => &url[s.len() + 1..],
        Some(_) => return None,
    };
    // `file://authority/path`: the authority ends at the next `/`. On Windows, a drive there starts
    // the path, as in a browser: `file://C:\x` is `file://` and a path.
    let rest = match rest.strip_prefix("//") {
        Some(after) if cfg!(windows) && starts_with_drive(after.as_bytes()) => after,
        Some(after) => after.find('/').map_or("", |i| &after[i..]),
        None => rest,
    };
    let end = rest.find(['?', '#']).unwrap_or(rest.len());
    let path = &rest[..end];
    if path.split('/').all(str::is_empty) {
        // Coil: a string with no scheme and no path is no file URL; `file:` with no path is one
        // whose fetch fails.
        return scheme(url).map(|_| None);
    }
    let mut decoded = percent_decode(path);
    // `file:///C:/x` names `C:/x` on Windows.
    if cfg!(windows) && decoded.first() == Some(&b'/') && starts_with_drive(&decoded[1..]) {
        decoded.remove(0);
    }
    Some(Some(path_from_bytes(decoded)))
}

/// True for a `data:` URL. Schemes are not case-sensitive (RFC 3986, section 3.1).
fn is_data_url(url: &str) -> bool { scheme(url).is_some_and(|s| s.eq_ignore_ascii_case("data")) }

/// The bytes and the MIME type of a `data:` URL (RFC 2397): base64 or percent-encoded. Coil reads
/// only base64 (`DataUriFetcher.kt:20-43`).
pub fn decode_data_url(url: &str) -> Result<(Vec<u8>, Option<String>), LoadError> {
    let invalid = |why: &str| LoadError::Fetch(format!("invalid data: URL ({why})"));
    if !is_data_url(url) {
        return Err(invalid("no data: scheme"));
    }
    let (header, body) = url[5..].split_once(',').ok_or_else(|| invalid("no comma"))?;
    let (media, base64) = match header.len().checked_sub(7).filter(|&i| header.is_char_boundary(i)) {
        Some(i) if header[i..].eq_ignore_ascii_case(";base64") => (&header[..i], true),
        _ => (header, false),
    };
    let mime = media.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let mime = (!mime.is_empty()).then_some(mime);
    let bytes = percent_decode(body);
    if !base64 {
        return Ok((bytes, mime));
    }
    use base64::Engine;
    let engine = base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::GeneralPurposeConfig::new().with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let text: Vec<u8> = bytes.into_iter().filter(|b| !b.is_ascii_whitespace()).collect();
    let bytes = engine.decode(text).map_err(|e| invalid(&format!("bad base64: {e}")))?;
    Ok((bytes, mime))
}

// --- Keys -----------------------------------------------------------------------------------

/// The file that `data` names, if it is a file: a path, a `file:` URL or a URL with no scheme.
/// `Some(None)` is a file URL with no path.
fn file_of(data: &ImageData) -> Option<Option<PathBuf>> {
    match data {
        ImageData::Path(path) => Some(Some(path.clone())),
        ImageData::Url(url) => file_url_path(url),
        _ => None,
    }
}

/// The key of a file, before the modification time: a URL's text, as Coil's `UriKeyer` keys it,
/// or `file:` and the path, as Coil's `PathMapper` makes that URL (`map/PathMapper.kt:8-11`). A
/// relative [`ImageData::Path`] is made absolute first, so a change of the working directory
/// changes the key. `None` for a path that is not UTF-8, or for a relative path when `io` is false.
fn file_base_key(data: &ImageData, path: &Path, io: bool) -> Option<String> {
    if let ImageData::Url(url) = data {
        return Some(url.clone());
    }
    if path.is_absolute() {
        return path.to_str().map(path_url);
    }
    if !io {
        return None;
    }
    let absolute = std::path::absolute(path).ok()?;
    absolute.to_str().map(path_url)
}

/// The `file:` URL that names `path`, so that a path's key equals the key of a URL for the same
/// file and of no other. `%`, `?` and `#` are escaped, because a URL decodes or cuts at them, and a
/// path that starts with `//` gets an empty authority, so that its first part is not read as a
/// host. Coil's `PathMapper` writes the path as it is (`map/PathMapper.kt:8-11`), so in Coil the
/// path `/a%20b` and the URL `file:/a%20b`, which names `/a b`, share a key.
fn path_url(path: &str) -> String {
    let escaped = path.replace('%', "%25").replace('?', "%3F").replace('#', "%23");
    if escaped.starts_with("//") { format!("file://{escaped}") } else { format!("file:{escaped}") }
}

/// The modification time, in nanoseconds since the Unix epoch, and the length of `path`.
fn modified(path: &Path) -> Option<(i128, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    let time = metadata.modified().ok()?;
    let nanos = match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_nanos() as i128,
        Err(e) => -(e.duration().as_nanos() as i128),
    };
    Some((nanos, metadata.len()))
}

/// The default keyers' key for local data, after the app's keyers:
///
/// - a file (a path, a `file:` URL, or a URL with no scheme): its URL, as Coil's `UriKeyer`. With
///   [`ADD_LAST_MODIFIED_TO_FILE_CACHE_KEY`], the modification time and length follow, as Coil's
///   `FileUriKeyer` adds the time (`key/FileUriKeyer.kt:12-23`). A file that Ruwel cannot read
///   the time of gets no key;
/// - bytes: `bytes:sha256:` and a hash of the bytes. Coil has no key for bytes;
/// - a `data:` URL: `data:sha256:` and a hash of the URL. Coil keys it by its whole text;
/// - any other URL: the URL. A resource: `resource:` and its name.
///
/// With `io` false, the key is given only when it needs no file system call and no hash: the fast
/// path asks for it in a view.
pub(crate) fn local_key(data: &ImageData, extras: &Extras, io: bool) -> Option<String> {
    if let Some(path) = file_of(data) {
        let path = path?;
        let base = file_base_key(data, &path, io)?;
        if !extras.get(&ADD_LAST_MODIFIED_TO_FILE_CACHE_KEY) {
            return Some(base);
        }
        if !io {
            return None;
        }
        let (nanos, len) = modified(&path)?;
        return Some(format!("{base}{MODIFIED_SEPARATOR}modified={nanos},length={len}"));
    }
    match data {
        ImageData::Url(url) if is_data_url(url) => io.then(|| format!("data:sha256:{}", super::memory::sha256_hex(url.as_bytes()))),
        ImageData::Url(url) => Some(url.clone()),
        ImageData::Resource(name) => Some(format!("resource:{name}")),
        ImageData::Bytes(bytes) => io.then(|| format!("bytes:sha256:{}", super::memory::sha256_hex(bytes))),
        _ => None,
    }
}

// --- Fetchers -------------------------------------------------------------------------------

fn source(bytes: Arc<[u8]>, mime_type: Option<String>, data_source: DataSource) -> FetchResult {
    FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(bytes), mime_type, data_source, vary: Vary::None })
}

/// Reads files: a [`ImageData::Path`], a `file:` URL, or a URL with no scheme. Coil's
/// `FileUriFetcher.Factory` (`fetch/FileUriFetcher.kt:28-37`) after its `PathMapper`. The MIME type
/// comes from the extension (`FileUriFetcher.kt:23`), and the data source is
/// [`DataSource::Disk`]. A missing file fails with an error whose
/// [`is_not_found`](LoadError::is_not_found) is true.
///
/// On the web it declines: a path there is a URL that the browser fetches.
pub struct FileFetcherFactory;

impl FetcherFactory for FileFetcherFactory {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        if cfg!(target_arch = "wasm32") {
            return None;
        }
        let path = file_of(data)?;
        Some(Box::new(FileFetcher { path, options: options.clone() }))
    }
}

/// Reads one file.
pub struct FileFetcher {
    path: Option<PathBuf>,
    options: Options,
}

impl Fetcher for FileFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let Some(path) = &self.path else {
            return Err(LoadError::Fetch("the file URL has no path".into()));
        };
        if self.options.cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        let bytes = std::fs::read(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => LoadError::NotFound(path.display().to_string()),
            _ => LoadError::Fetch(format!("{}: {e}", path.display())),
        })?;
        Ok(Some(source(bytes.into(), mime_type_from_path(path), DataSource::Disk)))
    }
    fn name(&self) -> &'static str { "FileFetcher" }
}

/// Fetches [`ImageData::Bytes`] as they are, with no MIME type. Coil's `ByteArrayFetcher`
/// (`fetch/ByteArrayFetcher.kt:14-23`). The data source is [`DataSource::Memory`].
pub struct BytesFetcherFactory;

impl FetcherFactory for BytesFetcherFactory {
    fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Bytes(bytes) = data else { return None };
        Some(Box::new(BytesFetcher(bytes.clone())))
    }
}

/// Hands over one request's bytes.
pub struct BytesFetcher(Arc<[u8]>);

impl Fetcher for BytesFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> { Ok(Some(source(self.0.clone(), None, DataSource::Memory))) }
    fn name(&self) -> &'static str { "BytesFetcher" }
}

/// Decodes `data:` URLs (RFC 2397), base64 or percent-encoded. Coil's `DataUriFetcher`
/// (`fetch/DataUriFetcher.kt:15-59`), which reads base64 only. The MIME type is the URL's media
/// type without its parameters, and the data source is [`DataSource::Memory`].
pub struct DataUrlFetcherFactory;

impl FetcherFactory for DataUrlFetcherFactory {
    fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        is_data_url(url).then(|| Box::new(DataUrlFetcher(url.clone())) as Box<dyn Fetcher>)
    }
}

/// Decodes one `data:` URL.
pub struct DataUrlFetcher(String);

impl Fetcher for DataUrlFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let (bytes, mime) = decode_data_url(&self.0)?;
        Ok(Some(source(bytes.into(), mime, DataSource::Memory)))
    }
    fn name(&self) -> &'static str { "DataUrlFetcher" }
}

/// The app's embedded images, by name, for [`ImageData::Resource`]. The MIME type comes from the
/// name's extension, and the data source is [`DataSource::Memory`]. A name that is not in the
/// table fails with an error whose [`is_not_found`](LoadError::is_not_found) is true.
///
/// ```ignore
/// let resources = ResourceFetcherFactory::new()
///     .add("logo.svg", include_bytes!("../assets/logo.svg"))
///     .add("avatar.png", include_bytes!("../assets/avatar.png"));
/// let components = ComponentRegistry::new().add_fetcher_factory(resources);
/// ```
///
/// Coil on the JVM loads Compose resources from the app's jar (`JarFileFetcher`); a Rust app embeds
/// its images in the binary instead.
#[derive(Clone, Default)]
pub struct ResourceFetcherFactory {
    resources: HashMap<String, Arc<[u8]>>,
}

impl ResourceFetcherFactory {
    pub fn new() -> Self { Self::default() }
    /// Adds the resource `name`. A second resource with the same name replaces the first.
    pub fn add(mut self, name: impl Into<String>, bytes: impl Into<Arc<[u8]>>) -> Self {
        self.resources.insert(name.into(), bytes.into());
        self
    }
    /// Whether the table holds the resource `name`.
    pub fn contains(&self, name: &str) -> bool { self.resources.contains_key(name) }
}

impl FetcherFactory for ResourceFetcherFactory {
    fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Resource(name) = data else { return None };
        Some(Box::new(ResourceFetcher { name: name.clone(), bytes: self.resources.get(name).cloned() }))
    }
}

/// Hands over one embedded resource.
pub struct ResourceFetcher {
    name: String,
    bytes: Option<Arc<[u8]>>,
}

impl Fetcher for ResourceFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let bytes = self.bytes.clone().ok_or_else(|| LoadError::NotFound(format!("resource {}", self.name)))?;
        Ok(Some(source(bytes, mime_type_from_path(Path::new(&self.name)), DataSource::Memory)))
    }
    fn name(&self) -> &'static str { "ResourceFetcher" }
}

/// The fetchers the loader adds after the app's, in Coil's order (`RealImageLoader.kt:300-302`).
/// The network fetcher is last: [`HttpFetcherFactory`](super::HttpFetcherFactory) on native, and
/// [`WebFetcherFactory`](super::WebFetcherFactory) on the web.
pub(crate) static BUILT_IN_FETCHERS: &[&dyn FetcherFactory] = &[
    &FileFetcherFactory,
    &BytesFetcherFactory,
    &DataUrlFetcherFactory,
    #[cfg(not(target_arch = "wasm32"))]
    &super::http::HttpFetcherFactory,
    #[cfg(target_arch = "wasm32")]
    &super::web_fetch::WebFetcherFactory,
];
