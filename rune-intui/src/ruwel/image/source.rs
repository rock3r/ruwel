//! Resolving a Markdown image's source (#643): what the text names, as `![alt](source)`, becomes
//! [`ImageData`] that the loader can load. Jewel's `ImageSourceResolver`
//! (`markdown/core/.../rendering/ImageSourceResolver.kt`).
//!
//! A [`DefaultImageSourceResolver`] tries its [`ResolveCapability`]s in order and takes the first
//! result:
//!
//! - [`PlainUri`](ResolveCapability::PlainUri): an absolute URI, such as
//!   `https://example.com/a.png` or `file:///a.png`, as it is;
//! - [`Resources`](ResolveCapability::Resources): the name of one of the app's resources, with or
//!   without a leading `/`;
//! - [`AbsolutePath`](ResolveCapability::AbsolutePath): an absolute path, as it is;
//! - [`RelativePath`](ResolveCapability::RelativePath): a relative path, against a root folder.
//!
//! Jewel returns a string for every source, and a resource as the URL of the file in the app's
//! jar. A Rust app embeds its resources in the binary, so a resource here is
//! [`ImageData::Resource`], which a [`ResourceFetcherFactory`] loads.
use super::fetch::ResourceFetcherFactory;
use super::request::ImageData;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// Turns the source of a Markdown image into data for the loader, or `None` when it cannot.
pub trait ImageSourceResolver: Send + Sync {
    fn resolve(&self, raw: &str) -> Option<ImageData>;
}

/// One kind of source that a [`DefaultImageSourceResolver`] resolves. Jewel's
/// `ImageSourceResolver.ResolveCapability`.
#[derive(Clone)]
pub enum ResolveCapability {
    /// An absolute URI, as it is: [`ImageData::Url`]. Jewel's `PlainUri`.
    PlainUri,
    /// A name in the app's resources, without its leading `/`: [`ImageData::Resource`]. Jewel's
    /// `RelativePathInResources`, which looks in the classloader's resources.
    Resources(Arc<ResourceFetcherFactory>),
    /// An absolute path, as it is: [`ImageData::Path`]. Jewel's `AbsolutePath`.
    AbsolutePath,
    /// A relative path, against `root`, with `.` and `..` resolved: [`ImageData::Path`]. Jewel's
    /// `RelativePath(rootDir)`.
    RelativePath(PathBuf),
}

impl std::fmt::Debug for ResolveCapability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveCapability::PlainUri => f.write_str("PlainUri"),
            ResolveCapability::Resources(_) => f.write_str("Resources"),
            ResolveCapability::AbsolutePath => f.write_str("AbsolutePath"),
            ResolveCapability::RelativePath(root) => write!(f, "RelativePath(root={})", root.display()),
        }
    }
}

impl ResolveCapability {
    pub fn resolve(&self, raw: &str) -> Option<ImageData> {
        match self {
            ResolveCapability::PlainUri => is_absolute_uri(raw).then(|| ImageData::Url(raw.to_owned())),
            ResolveCapability::Resources(resources) => {
                let name = raw.strip_prefix('/').unwrap_or(raw);
                resources.contains(name).then(|| ImageData::Resource(name.to_owned()))
            }
            ResolveCapability::AbsolutePath => path(raw).filter(|p| p.is_absolute()).map(|_| ImageData::Path(raw.into())),
            ResolveCapability::RelativePath(root) => {
                let relative = path(raw).filter(|p| !p.is_absolute())?;
                let root = normalize(&std::path::absolute(root).ok()?);
                Some(ImageData::Path(normalize(&root.join(relative))))
            }
        }
    }
}

/// Resolves with its capabilities, in order. Jewel's `DefaultImageSourceResolver`.
#[derive(Clone, Debug)]
pub struct DefaultImageSourceResolver {
    capabilities: Vec<ResolveCapability>,
    log_failures: bool,
}

impl Default for DefaultImageSourceResolver {
    /// Jewel's default capabilities: plain URIs, the resources (none here, until
    /// [`with_resources`](Self::with_resources)) and absolute paths. It logs failures.
    fn default() -> Self { Self::new(Self::default_capabilities(), true) }
}

impl DefaultImageSourceResolver {
    /// A resolver with `capabilities`, tried in order. With `log_failures`, a source that none of
    /// them resolves is written to the standard error.
    pub fn new(capabilities: Vec<ResolveCapability>, log_failures: bool) -> Self { DefaultImageSourceResolver { capabilities, log_failures } }

    /// Jewel's `ImageSourceResolver.create(rootDir, logResolveFailure)`: the default capabilities and
    /// paths relative to `root`.
    pub fn with_root(root: impl Into<PathBuf>, log_failures: bool) -> Self {
        let mut capabilities = Self::default_capabilities();
        capabilities.push(ResolveCapability::RelativePath(root.into()));
        Self::new(capabilities, log_failures)
    }

    /// The default capabilities: plain URIs, no resources yet, and absolute paths.
    pub fn default_capabilities() -> Vec<ResolveCapability> {
        vec![ResolveCapability::PlainUri, ResolveCapability::Resources(Arc::default()), ResolveCapability::AbsolutePath]
    }

    /// Looks for resources in `resources`: the same table the loader fetches them from.
    pub fn with_resources(mut self, resources: &ResourceFetcherFactory) -> Self {
        for capability in &mut self.capabilities {
            if let ResolveCapability::Resources(r) = capability {
                *r = Arc::new(resources.clone());
            }
        }
        self
    }

    pub fn capabilities(&self) -> &[ResolveCapability] { &self.capabilities }
}

impl ImageSourceResolver for DefaultImageSourceResolver {
    fn resolve(&self, raw: &str) -> Option<ImageData> {
        let result = self.capabilities.iter().find_map(|c| c.resolve(raw));
        if result.is_none() && self.log_failures {
            eprintln!("Failed to resolve image source: {raw}. Supported capabilities: {:?}", self.capabilities);
        }
        result
    }
}

/// The path `raw` names, unless Java's `Path.of` refuses it.
fn path(raw: &str) -> Option<&Path> { java_path_ok(raw, cfg!(windows)).then(|| Path::new(raw)) }

/// Whether Java's `Path.of` takes `raw`: anything but a NUL on Unix. On Windows
/// (`WindowsPathParser`), no control character, none of `<>"|?*`, no `:` but a drive's, and no
/// name that ends in a space.
fn java_path_ok(raw: &str, windows: bool) -> bool {
    if raw.contains('\0') {
        return false;
    }
    if !windows {
        return true;
    }
    let drive = raw.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && raw.as_bytes().get(1) == Some(&b':');
    let chars_ok = raw.char_indices().all(|(i, c)| match c {
        ':' => drive && i == 1,
        '<' | '>' | '"' | '|' | '?' | '*' => false,
        c => c >= ' ',
    });
    chars_ok && !raw.split(['/', '\\']).any(|name| name.ends_with(' '))
}

/// `path` with `.` dropped and each `..` taking off the name before it, without reading the file
/// system, as Java's `Path.normalize`. A `..` at the root stays at the root; a leading `..` of a
/// relative path stays.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => out.push(".."),
            },
            other => out.push(other),
        }
    }
    out
}

/// Whether `raw` parses as an absolute URI, as Java's `URI.create(raw).isAbsolute()`: a scheme (a
/// letter, then letters, digits, `+`, `-` or `.`) and a `:`, and only characters that a URI may
/// hold, with each `%` before two hex digits and at most one `#`.
fn is_absolute_uri(raw: &str) -> bool {
    let Some((scheme, rest)) = raw.split_once(':') else { return false };
    let mut chars = scheme.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic()) || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return false;
    }
    // Java: an absolute URI with an empty scheme-specific part ("a:") fails to parse.
    if rest.is_empty() || rest.starts_with('#') {
        return false;
    }
    if raw.matches('#').count() > 1 {
        return false;
    }
    // Java: "//" with nothing after it lacks the authority it expects.
    if rest == "//" {
        return false;
    }
    if rest.starts_with('/') && !brackets_as_java(rest) {
        return false;
    }
    // Java reads the zone after a `%` in an IPv6 host as a scope, not as an escape.
    let unscoped = without_ipv6_scope(raw);
    let bytes = unscoped.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'%' {
            if !(bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit) && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit)) {
                return false;
            }
            i += 3;
            continue;
        }
        // Java's URI takes any character outside ASCII that is not a control or a space.
        let illegal = c < 0x21 || c == 0x7f || matches!(c, b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}');
        if illegal {
            return false;
        }
        i += 1;
    }
    !raw.chars().any(|c| !c.is_ascii() && (c.is_control() || c.is_whitespace()))
}

/// `raw` without the scope (`%eth0`) of its IPv6 host, if it has one. [`brackets_as_java`] checks
/// the scope's characters.
fn without_ipv6_scope(raw: &str) -> std::borrow::Cow<'_, str> {
    let Some(colon) = raw.find(':') else { return raw.into() };
    let Some(after) = raw[colon + 1..].strip_prefix("//") else { return raw.into() };
    let start = colon + 3;
    let authority = &after[..after.find(['/', '?', '#']).unwrap_or(after.len())];
    let (Some(open), Some(close)) = (authority.find('['), authority.find(']')) else { return raw.into() };
    match authority[open..close].find('%') {
        Some(pct) => format!("{}{}", &raw[..start + open + pct], &raw[start + close..]).into(),
        None => raw.into(),
    }
}

/// Whether the `[` and `]` in a hierarchical URI's part after the scheme are where Java's `URI`
/// takes them: in the query or the fragment, or around an IPv6 host, with an optional port after
/// it. Java checks the address's grammar; this checks only that it holds hex digits, `:` and `.`,
/// with at least one `:`, and an optional scope after a `%`.
fn brackets_as_java(hierarchical: &str) -> bool {
    let before_fragment = hierarchical.split('#').next().unwrap_or_default();
    let before_query = before_fragment.split('?').next().unwrap_or_default();
    let (authority, path) = match before_query.strip_prefix("//") {
        Some(rest) => rest.split_at(rest.find('/').unwrap_or(rest.len())),
        None => ("", before_query),
    };
    let bracket = |s: &str| s.contains(['[', ']']);
    if bracket(path) {
        return false;
    }
    let (user, host) = authority.split_once('@').unwrap_or(("", authority));
    if bracket(user) {
        return false;
    }
    let Some(inside) = host.strip_prefix('[') else { return !bracket(host) };
    let Some((address, port)) = inside.split_once(']') else { return false };
    // Java: a scope after `%` is one or more letters, digits, `_` or `.`.
    let (address, scope) = address.split_once('%').map_or((address, None), |(a, s)| (a, Some(s)));
    let scope_ok = scope.is_none_or(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.')));
    let port_ok = port.is_empty() || port.strip_prefix(':').is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()));
    address.contains(':') && address.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.')) && port_ok && scope_ok
}

#[cfg(test)]
mod tests {
    use super::java_path_ok;

    /// Java's `Path.of` on each platform, as `WindowsPathParser` and `UnixPathParser` read it.
    #[test]
    fn paths_java_takes() {
        let cases = [
            ("C:/images/a.png", true, true),
            ("C:\\images\\a.png", true, true),
            ("\\\\server\\share\\a.png", true, true),
            ("images/a b.png", true, true),
            ("a\0b", false, false),
            ("a?.png", false, true),
            ("a*.png", false, true),
            ("a<b>.png", false, true),
            ("a|b.png", false, true),
            ("a\"b.png", false, true),
            ("a\tb.png", false, true),
            ("images/a:b.png", false, true),
            ("1:/a.png", false, true),
            ("images /a.png", false, true),
            ("a.png ", false, true),
        ];
        for (raw, windows, unix) in cases {
            assert_eq!(java_path_ok(raw, true), windows, "Windows: {raw:?}");
            assert_eq!(java_path_ok(raw, false), unix, "Unix: {raw:?}");
        }
    }
}
