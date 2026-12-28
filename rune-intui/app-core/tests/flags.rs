//! The flags of an app: which value wins, and what is in the files. No test reads the real environment.
use ruwel_app_core::flags::{Flag, Flags, Info, Source, Sources, State, Value};
use std::{ffi::OsString, fs, path::PathBuf, process};

const WRAP: Flag<bool> = Flag::bool("editor.wrap", true).title("Wrap lines").description("Long lines continue below.").group("Editor");
const TAB: Flag<i64> = Flag::integer("editor.tab-size", 4, 1, 16);
const SERVER: Flag<str> = Flag::text("server.address", "https://example.com");
const RENDERER: Flag<str> = Flag::choice("ui.renderer", "auto", &["auto", "gpu", "cpu"]).needs_restart();
const LIST: &[Info] = &[WRAP.info(), TAB.info(), SERVER.info(), RENDERER.info()];

/// A folder that goes when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ruwel-flags-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn saved(&self) -> PathBuf { self.0.join("flags") }
    fn sources(&self) -> Sources { Sources { saved: Some(self.saved()), overrides: Some(self.0.join("overrides")), prefix: "APP_".into(), ..Sources::default() } }
    fn text(&self) -> String { fs::read_to_string(self.saved()).unwrap() }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn load(sources: Sources) -> Flags { Flags::load(LIST, sources).0 }
fn arguments(list: &[&str]) -> Vec<OsString> { list.iter().map(OsString::from).collect() }
fn variables(list: &[(&str, &str)]) -> Vec<(OsString, OsString)> { list.iter().map(|(name, value)| (name.into(), value.into())).collect() }
fn problems(flags: &Flags) -> Vec<String> { flags.problems().iter().map(ToString::to_string).collect() }
#[track_caller]
fn state<'a>(flags: &'a Flags, id: &str) -> &'a State { flags.state(id).unwrap() }

#[test]
fn a_flag_has_the_type_and_the_default_of_its_declaration() {
    let flags = load(Sources::default());
    assert_eq!((WRAP.get(&flags), TAB.get(&flags), SERVER.get(&flags), RENDERER.get(&flags)), (true, 4, "https://example.com", "auto"));
    let wrap = state(&flags, "editor.wrap");
    assert_eq!((wrap.info().title, wrap.info().description, wrap.info().group, wrap.info().restart), ("Wrap lines", "Long lines continue below.", "Editor", false));
    assert_eq!(state(&flags, "editor.tab-size").info().title, "editor.tab-size");
    assert!(flags.iter().all(|state| state.source() == Source::Default && !state.is_changed()));
    assert_eq!(flags.iter().map(|state| state.info().id).collect::<Vec<_>>(), ["editor.wrap", "editor.tab-size", "server.address", "ui.renderer"]);
}

#[test]
fn a_flag_that_is_not_in_the_list_has_its_default() {
    let (flags, _) = Flags::load(&[], Sources::default());
    assert_eq!((WRAP.get(&flags), TAB.get(&flags), SERVER.get(&flags)), (true, 4, "https://example.com"));
}

/// Each source is taken away in turn, from the strongest one.
#[test]
fn the_first_source_that_has_a_value_wins() {
    let folder = Folder::new("order");
    let mut sources = Sources { arguments: arguments(&["--flag=editor.tab-size=1"]), variables: variables(&[("APP_EDITOR_TAB_SIZE", "2")]), ..folder.sources() };
    fs::write(folder.saved(), "editor.tab-size = 3").unwrap();
    fs::write(folder.0.join("overrides"), "editor.tab-size = 5").unwrap();
    let now = |sources: &Sources| { let flags = load(sources.clone()); (TAB.get(&flags), state(&flags, "editor.tab-size").source()) };
    assert_eq!(now(&sources), (1, Source::CommandLine));
    sources.arguments.clear();
    assert_eq!(now(&sources), (2, Source::Environment));
    sources.variables.clear();
    assert_eq!(now(&sources), (3, Source::User));
    fs::remove_file(folder.saved()).unwrap();
    assert_eq!(now(&sources), (5, Source::OverridesFile));
    fs::remove_file(folder.0.join("overrides")).unwrap();
    assert_eq!(now(&sources), (4, Source::Default));
}

#[test]
fn the_arguments_of_the_app_stay_with_the_app() {
    let given = ["file.txt", "--flag=editor.wrap=0", "--flag", "--flags=x", "--flag=server.address=http://a?b=c", "--", "--flag=editor.tab-size=8"];
    let (flags, rest) = Flags::load(LIST, Sources { arguments: arguments(&given), ..Sources::default() });
    assert_eq!(rest, arguments(&["file.txt", "--flag", "--flags=x", "--", "--flag=editor.tab-size=8"]));
    assert_eq!((WRAP.get(&flags), SERVER.get(&flags), TAB.get(&flags)), (false, "http://a?b=c", 4));
    assert!(flags.problems().is_empty());
}

#[test]
fn a_bad_override_is_reported_and_the_next_source_wins() {
    let folder = Folder::new("bad");
    fs::write(folder.saved(), "# mine\n\neditor.tab-size = 3\nwhat is this\nfrom.a.newer.version = 1\n").unwrap();
    fs::write(folder.0.join("overrides"), "ui.renderer = vulkan\nui.rendrer = gpu\n").unwrap();
    let flags = load(Sources {
        arguments: arguments(&["--flag=editor.tab-size=17", "--flag=editor.wrap", "--flag=nothing=1"]),
        variables: variables(&[("APP_EDITOR_TAB_SIZE", "many"), ("APP_EDITOR_WRAP", "yes"), ("APP_SERVER_ADDRESS", "a\nb"), ("APP_OTHER", "1"), ("EDITOR_WRAP", "0")]),
        ..folder.sources()
    });
    assert_eq!((WRAP.get(&flags), TAB.get(&flags), SERVER.get(&flags), RENDERER.get(&flags)), (true, 3, "https://example.com", "auto"));
    let (saved, overrides) = (folder.saved(), folder.0.join("overrides"));
    assert_eq!(problems(&flags), [
        "the argument \"--flag=editor.tab-size=17\": `editor.tab-size` must be a whole number from 1 to 16".to_owned(),
        "the argument \"--flag=editor.wrap\": it must be --flag=<id>=<value>".to_owned(),
        "the argument \"--flag=nothing=1\": there is no flag `nothing`".to_owned(),
        "the variable APP_EDITOR_TAB_SIZE: `editor.tab-size` must be a whole number from 1 to 16".to_owned(),
        "the variable APP_EDITOR_WRAP: `editor.wrap` must be true or false".to_owned(),
        "the variable APP_SERVER_ADDRESS: `server.address` must be one line of text".to_owned(),
        format!("line 4 of {}: it must be <id> = <value>", saved.display()),
        format!("line 1 of {}: `ui.renderer` must be one of: auto, gpu, cpu", overrides.display()),
        format!("line 2 of {}: there is no flag `ui.rendrer`", overrides.display()),
    ]);
}

#[cfg(unix)]
#[test]
fn a_text_that_is_not_unicode_is_reported() {
    use std::os::unix::ffi::OsStringExt;
    let bytes = |start: &str| { let mut bytes = start.as_bytes().to_vec(); bytes.push(0xFF); OsString::from_vec(bytes) };
    let sources = Sources { arguments: vec![bytes("--flag=server.address="), bytes("a")], variables: vec![("SERVER_ADDRESS".into(), bytes("x"))], ..Sources::default() };
    let (flags, rest) = Flags::load(LIST, sources);
    assert_eq!((SERVER.get(&flags), rest), ("https://example.com", vec![bytes("a")]));
    assert_eq!(flags.problems().iter().map(|problem| problem.source).collect::<Vec<_>>(), [Source::CommandLine, Source::Environment]);
}

#[test]
fn a_file_that_cannot_be_read_is_reported_and_kept() {
    let folder = Folder::new("folder");
    // A folder in the place of the file.
    fs::create_dir(folder.saved()).unwrap();
    let mut flags = load(folder.sources());
    assert_eq!(flags.problems().len(), 1);
    assert!(flags.set("editor.wrap", Value::Bool(false)).is_err());
    assert!(folder.saved().is_dir());
}

#[test]
fn a_mistake_in_the_list_is_reported() {
    let list = [WRAP.info(), Flag::bool("editor-wrap", false).info(), Flag::bool("a b", false).info(), Flag::integer("n", 0, 1, 2).info(), Flag::choice("c", "x", &["y"]).info()];
    let (flags, _) = Flags::load(&list, Sources::default());
    assert_eq!(problems(&flags), [
        "the flag `editor-wrap` of the app: its id is too much like the one of `editor.wrap`",
        "the flag `a b` of the app: its id can have only letters, digits, `.`, `-` and `_`",
        "the flag `n` of the app: its default must be a whole number from 1 to 2",
        "the flag `c` of the app: its default must be one of: y",
    ]);
    assert_eq!(flags.iter().count(), 1);
}

#[test]
fn the_file_has_only_what_the_user_changed() {
    let folder = Folder::new("changes");
    fs::write(folder.0.join("overrides"), "server.address = https://team.example.com\n").unwrap();
    let mut flags = load(folder.sources());
    flags.set("editor.tab-size", Value::Integer(8)).unwrap();
    // The default is a change when a file has another value.
    flags.set("server.address", Value::Text("https://example.com".into())).unwrap();
    assert_eq!(folder.text(), "editor.tab-size = 8\nserver.address = https://example.com\n");
    let again = load(folder.sources());
    assert_eq!((TAB.get(&again), SERVER.get(&again), WRAP.get(&again)), (8, "https://example.com", true));
    assert_eq!(again.iter().filter(|state| state.is_changed()).count(), 2);
    // Back by hand to what it is without the user.
    flags.set("editor.tab-size", Value::Integer(4)).unwrap();
    flags.set("server.address", Value::Text("https://team.example.com".into())).unwrap();
    assert_eq!(folder.text(), "");
    assert!(flags.iter().all(|state| !state.is_changed()));
}

#[test]
fn a_reset_gives_the_value_back_that_the_flag_has_without_the_user() {
    let folder = Folder::new("reset");
    fs::write(folder.0.join("overrides"), "editor.tab-size = 2\n").unwrap();
    fs::write(folder.saved(), "editor.tab-size = 8\neditor.wrap = false\nnewer = 1\n").unwrap();
    let mut flags = load(folder.sources());
    flags.reset("editor.tab-size").unwrap();
    assert_eq!((TAB.get(&flags), WRAP.get(&flags)), (2, false));
    assert_eq!(folder.text(), "editor.wrap = false\nnewer = 1\n");
    flags.reset_all().unwrap();
    assert!(WRAP.get(&flags));
    assert_eq!(folder.text(), "newer = 1\n");
}

#[test]
fn a_save_keeps_the_lines_that_it_does_not_know() {
    let folder = Folder::new("keep");
    let mut old = b"# for the demo\neditor.tab-size = lots\n\nnewer.flag = 1\r\nnot a flag\n".to_vec();
    old.extend(b"\xFF\xFE = 1\neditor.tab-size = 9\nlast = line");
    fs::write(folder.saved(), &old).unwrap();
    let mut flags = load(folder.sources());
    // Another window of the app saves too.
    let mut other = load(folder.sources());
    other.set("editor.wrap", Value::Bool(false)).unwrap();
    flags.set("editor.tab-size", Value::Integer(8)).unwrap();
    let new = b"# for the demo\neditor.tab-size = 8\n\nnewer.flag = 1\r\nnot a flag\n\xFF\xFE = 1\nlast = line\neditor.wrap = false\n";
    assert_eq!(String::from_utf8_lossy(&fs::read(folder.saved()).unwrap()), String::from_utf8_lossy(new));
    assert_eq!(fs::read(folder.saved()).unwrap(), new);
}

#[test]
fn a_change_waits_while_the_command_line_or_the_environment_sets_the_flag() {
    let folder = Folder::new("wait");
    for sources in [Sources { arguments: arguments(&["--flag=editor.tab-size=1"]), ..folder.sources() }, Sources { variables: variables(&[("APP_EDITOR_TAB_SIZE", "1")]), ..folder.sources() }] {
        let mut flags = load(sources);
        flags.set("editor.tab-size", Value::Integer(8)).unwrap();
        let tab = state(&flags, "editor.tab-size");
        assert_eq!((TAB.get(&flags), tab.setting(), tab.is_overridden(), tab.is_changed()), (1, &Value::Integer(8), true, true));
        assert_eq!(TAB.get(&load(folder.sources())), 8);
        flags.reset_all().unwrap();
    }
}

#[test]
fn a_flag_that_needs_a_restart_keeps_its_value() {
    let folder = Folder::new("restart");
    let mut flags = load(folder.sources());
    flags.set("ui.renderer", Value::Text("cpu".into())).unwrap();
    let renderer = state(&flags, "ui.renderer");
    assert_eq!((RENDERER.get(&flags), renderer.setting().to_string().as_str(), renderer.waits_for_restart()), ("auto", "cpu", true));
    let next = load(folder.sources());
    assert_eq!((RENDERER.get(&next), state(&next, "ui.renderer").waits_for_restart()), ("cpu", false));
    flags.reset("ui.renderer").unwrap();
    assert!(!state(&flags, "ui.renderer").waits_for_restart(), "nothing is different from the start");
    // While the command line sets it, a restart alone changes nothing.
    let mut flags = load(Sources { arguments: arguments(&["--flag=ui.renderer=gpu"]), ..folder.sources() });
    flags.set("ui.renderer", Value::Text("cpu".into())).unwrap();
    assert!(!state(&flags, "ui.renderer").waits_for_restart());
}

#[test]
fn a_value_that_the_flag_cannot_have_is_refused() {
    let folder = Folder::new("refuse");
    let mut flags = load(folder.sources());
    for (id, value) in [("editor.tab-size", Value::Integer(17)), ("editor.tab-size", Value::Text("8".into())), ("editor.wrap", Value::Integer(1)), ("server.address", Value::Text("a\nb".into())),
        ("server.address", Value::Text(" a".into())), ("ui.renderer", Value::Text("vulkan".into())), ("nothing", Value::Bool(true))] {
        assert!(flags.set(id, value.clone()).is_err(), "{id} {value:?}");
    }
    assert!(!folder.saved().exists());
    assert!(flags.iter().all(|state| !state.is_changed()));
}

/// The change acts, and the next save has it too.
#[test]
fn a_failed_save_is_told_and_tried_again() {
    let folder = Folder::new("fail");
    let path = folder.0.join("new/flags");
    // A file in the place of the folder.
    fs::write(folder.0.join("new"), "").unwrap();
    let mut flags = load(Sources { saved: Some(path.clone()), ..Sources::default() });
    assert!(flags.set("editor.tab-size", Value::Integer(8)).is_err());
    assert_eq!(TAB.get(&flags), 8);
    fs::remove_file(folder.0.join("new")).unwrap();
    flags.set("editor.wrap", Value::Bool(false)).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), "editor.tab-size = 8\neditor.wrap = false\n");
}

#[test]
fn without_a_file_a_change_lasts_until_the_app_ends() {
    let mut flags = load(Sources::default());
    flags.set("editor.tab-size", Value::Integer(8)).unwrap();
    assert_eq!(TAB.get(&flags), 8);
}

#[cfg(unix)]
#[test]
fn a_link_to_the_file_stays_a_link() {
    use std::os::unix::fs::symlink;
    // The file is there or not, and the link has a full path or one from its own folder, which can be a link too.
    for (name, there, full) in [("link", true, true), ("link-short", true, false), ("link-new", false, true), ("link-new-short", false, false)] {
        let folder = Folder::new(name);
        let real = folder.0.join("real");
        if there { fs::write(&real, "").unwrap() }
        symlink(if full { real.clone() } else { "real".into() }, folder.0.join("other")).unwrap();
        symlink("other", folder.saved()).unwrap();
        load(folder.sources()).set("editor.wrap", Value::Bool(false)).unwrap();
        assert!(fs::symlink_metadata(folder.saved()).unwrap().is_symlink() && fs::symlink_metadata(folder.0.join("other")).unwrap().is_symlink(), "{name}");
        assert_eq!(fs::read_to_string(&real).unwrap(), "editor.wrap = false\n", "{name}");
    }
    let folder = Folder::new("link-circle");
    symlink(folder.saved(), folder.saved()).unwrap();
    assert!(load(folder.sources()).set("editor.wrap", Value::Bool(false)).is_err());
    assert!(fs::symlink_metadata(folder.saved()).unwrap().is_symlink());
}

/// In safe mode no value of the others acts, but the user can still see and change them.
#[test]
fn an_app_in_safe_mode_has_the_defaults() {
    let folder = Folder::new("safe");
    let before = "editor.wrap = false\nserver.address = https://a.example\n";
    fs::write(folder.saved(), before).unwrap();
    fs::write(folder.0.join("overrides"), "ui.renderer = gpu").unwrap();
    let sources = Sources { arguments: arguments(&["--flag=editor.tab-size=1"]), ..folder.sources() };
    let mut flags = load(sources.clone());
    flags.use_defaults();
    let now = |flags: &Flags| (WRAP.get(flags), TAB.get(flags), SERVER.get(flags).to_owned(), RENDERER.get(flags).to_owned());
    let defaults = (true, 4, "https://example.com".to_owned(), "auto".to_owned());
    assert_eq!(now(&flags), defaults);
    assert!(flags.iter().all(State::waits_for_restart));
    assert_eq!((state(&flags, "editor.tab-size").next(), state(&flags, "editor.wrap").setting()), (&Value::Integer(1), &Value::Bool(false)));
    assert_eq!(folder.text(), before, "safe mode deletes nothing");

    flags.set("server.address", Value::Text("https://b.example".into())).unwrap();
    flags.reset("editor.wrap").unwrap();
    assert_eq!(now(&flags), defaults);
    assert_eq!(folder.text(), "server.address = https://b.example\n");
    assert_eq!(now(&load(sources.clone())), (true, 1, "https://b.example".to_owned(), "gpu".to_owned()));

    flags.reset_all().unwrap();
    assert_eq!(SERVER.get(&load(sources)), "https://example.com");
}
