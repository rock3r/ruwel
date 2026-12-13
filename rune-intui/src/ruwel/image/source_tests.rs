//! The source resolver (#643): Jewel's `DefaultImageSourceResolverTest` as a table, with the same
//! inputs. Jewel returns a resource as the URL of its file; here it is the resource's name.
use super::super::*;
use std::path::PathBuf;

fn resources() -> ResourceFetcherFactory { ResourceFetcherFactory::new().add("test-image.svg", &b"<svg/>"[..]) }

fn url(s: &str) -> Option<ImageData> { Some(ImageData::Url(s.into())) }
fn path(s: &str) -> Option<ImageData> { Some(ImageData::Path(s.into())) }
fn resource(s: &str) -> Option<ImageData> { Some(ImageData::Resource(s.into())) }

/// An absolute path on this platform, from a Unix one: on Windows, `/a` has no drive, so it is not
/// absolute, and `C:/a` parses as a URI; `C:\a` is neither.
fn abs(unix: &str) -> String { if cfg!(windows) { format!("C:{}", unix.replace('/', "\\")) } else { unix.to_owned() } }

#[test]
fn jewels_cases() {
    let default = DefaultImageSourceResolver::default().with_resources(&resources());
    let only = |c: ResolveCapability| DefaultImageSourceResolver::new(vec![c], false).with_resources(&resources());
    let in_resources = only(ResolveCapability::Resources(Default::default()));
    let plain = only(ResolveCapability::PlainUri);
    let absolute = abs("/absolute/path/to/image.png");
    let cases: [(&str, &DefaultImageSourceResolver, &str, Option<ImageData>); 8] = [
        ("resolves full URI as raw destination", &default, "https://example.com/image.png", url("https://example.com/image.png")),
        ("resolves full file URI as raw destination", &default, "file:///image.png", url("file:///image.png")),
        ("resolves existing classpath resource", &default, "test-image.svg", resource("test-image.svg")),
        ("resolves existing classpath resource with slash prefix", &default, "/test-image.svg", resource("test-image.svg")),
        ("resolves absolute paths", &default, &absolute, path(&absolute)),
        ("doesn't resolve non-existent resource", &default, "this_file_does_not_exist.jpg", None),
        ("doesn't resolve URIs without capability", &in_resources, "https://example.com/image.png", None),
        ("doesn't resolve existing classpath resource without capability", &plain, "/test-image.svg", None),
    ];
    for (name, resolver, raw, want) in cases {
        assert_eq!(resolver.resolve(raw), want, "{name}");
    }
}

/// `RelativePath`, which Jewel's tests leave out: Java's `Path.resolve` and `normalize`.
#[test]
fn relative_paths_resolve_against_the_root() {
    let resolver = DefaultImageSourceResolver::with_root(abs("/docs/guide/./"), false);
    let cases = [
        ("images/a.png".to_owned(), path(&abs("/docs/guide/images/a.png"))),
        ("./a.png".to_owned(), path(&abs("/docs/guide/a.png"))),
        ("../img/a.png".to_owned(), path(&abs("/docs/img/a.png"))),
        ("../../../../a.png".to_owned(), path(&abs("/a.png"))),
        (String::new(), path(&abs("/docs/guide"))),
        // The other capabilities come first.
        (abs("/abs/a.png"), path(&abs("/abs/a.png"))),
        ("https://example.com/a.png".to_owned(), url("https://example.com/a.png")),
    ];
    for (raw, want) in cases {
        assert_eq!(resolver.resolve(&raw), want, "{raw}");
    }
    let relative_root = DefaultImageSourceResolver::new(vec![ResolveCapability::RelativePath("docs".into())], false);
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(relative_root.resolve("a.png"), Some(ImageData::Path(cwd.join("docs/a.png"))));
    assert_eq!(DefaultImageSourceResolver::new(vec![ResolveCapability::RelativePath(PathBuf::from(abs("/r")))], false).resolve(&abs("/a.png")), None, "an absolute path is not its job");
}

/// `PlainUri` takes what Java's `URI.create` parses as absolute.
#[test]
fn plain_uris_are_absolute_uris_that_parse() {
    let plain = DefaultImageSourceResolver::new(vec![ResolveCapability::PlainUri], false);
    let cases = [
        ("data:image/png;base64,AAAA", true),
        ("app+x.y-z:thing", true),
        ("https://example.com/a%20b.png", true),
        ("https://example.com/ü.png", true),
        ("https://example.com/a.png#one", true),
        ("relative/a.png", false),
        ("/a.png", false),
        ("1http://a", false),
        ("https://example.com/a b.png", false),
        ("https://example.com/a%2.png", false),
        ("https://example.com/a{b}.png", false),
        ("https://example.com/a#b#c", false),
        ("mailto:", false),
        ("C:/x.png", true),
        ("http://[::1]/a.png", true),
        ("http://[::1]:8080/a.png", true),
        ("http://user@[::1]/a.png", true),
        ("http://[::1]x/a.png", false),
        ("http://[example.com]/a.png", false),
        ("http://[::1/a.png", false),
        // Java 25's URI, measured: a scope after `%` is one or more letters, digits, `_` or `.`.
        ("http://[fe80::1%25eth0]/a.png", true),
        ("http://[fe80::1%eth0]/a.png", true),
        ("http://[fe80::1%25eth_0.1]:80/a.png", true),
        ("http://[fe80::1%2]/a.png", true),
        ("http://[fe80::1%]/a.png", false),
        ("http://[fe80::1%25eth-0]/a.png", false),
        ("http://[1.2.3.4%25x]/a.png", false),
        ("http://[::1%x%y]/a.png", false),
        ("http://[::1%é]/a.png", false),
        ("http://x/a%eth.png", false),
        ("http://x/a.png?v=[1%zz]", false),
        ("https://x/a[1].png", false),
        ("https://x/a.png?v=[1]", true),
        ("https://x/a.png#[1]", true),
        ("urn:a[1]", true),
        ("http://", false),
        ("http:///a.png", true),
        ("http://?q", true),
        ("http://#f", true),
        ("file:///a.png", true),
        ("", false),
    ];
    for (raw, absolute) in cases {
        assert_eq!(plain.resolve(raw).is_some(), absolute, "{raw}");
    }
}
