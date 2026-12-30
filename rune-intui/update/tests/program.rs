//! The program that signs a feed.
use ruwel_update::{Feed, PublicKey};
use std::{fs, path::Path, process::Command};

fn run(folder: &Path, arguments: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ruwel-update")).current_dir(folder).args(arguments).output().unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap().trim().to_owned(), String::from_utf8(out.stderr).unwrap().trim().to_owned())
}

#[test]
fn it_makes_a_key_and_signs_with_it() {
    let folder = std::env::temp_dir().join(format!("ruwel-update-program-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let run = |arguments: &[&str]| run(&folder, arguments);
    let (code, public, _) = run(&["new-key", "key"]);
    assert_eq!(code, Some(0));
    let private = fs::read_to_string(folder.join("key")).unwrap();
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(folder.join("key")).unwrap().permissions()) & 0o777, 0o600);
    assert_eq!(run(&["public-key", "key"]).1, public);
    let again = run(&["new-key", "key"]);
    assert_eq!((again.0, fs::read_to_string(folder.join("key")).unwrap()), (Some(1), private.clone()), "it writes over no key");

    let feed = |number: u32, page: &str| fs::write(folder.join("feed.json"),
        format!(r#"{{"app":"dev.notes","number":{number},"expires":"2027-12-31","releases":[{{"version":"1.5.0","date":"2026-12-29","page":"{page}"}}]}}"#)).unwrap();
    let sign = || run(&["sign", "key", "feed.json", "feed"]);
    let number = || Feed::open(&fs::read(folder.join("feed")).unwrap(), &[PublicKey::parse(&public).unwrap()]).unwrap().number;
    feed(2, "https://notes.example");
    assert_eq!(sign(), (Some(0), String::new(), String::new()));
    assert_eq!(sign().2, "the number must be larger than 2, which is in feed");
    feed(3, "http://notes.example");
    assert_eq!(sign().2, "the list of versions has an error: the page of 1.5.0 must be an https address");
    assert_eq!(number(), 2);
    feed(3, "https://notes.example");
    assert_eq!((sign().0, number()), (Some(0), 3));
    let (code, out, error) = run(&["sign", "feed.json", "feed"]);
    assert!(code == Some(2) && out.is_empty() && error.starts_with("ruwel-update new-key"), "{error}");
    let wrong = run(&["sign", "feed.json", "feed.json", "feed"]);
    assert_eq!((wrong.0, wrong.2.as_str()), (Some(1), "feed.json: the text is not a key"));
    assert!(!format!("{again:?}{wrong:?}").contains(private.trim()));
    fs::write(folder.join("app"), "abc").unwrap();
    assert_eq!(run(&["package", "app"]).1, r#""size": 3, "sha256": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad""#);
    assert_eq!(run(&["package", "none"]).0, Some(1));
    fs::remove_dir_all(&folder).unwrap();
}
