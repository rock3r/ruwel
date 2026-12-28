//! Settings that the developers of an app and its advanced users can change without a new build. See
//! `docs/feature-flags.md`.
use std::{collections::BTreeSet, ffi::{OsStr, OsString}, fmt, fs, io, marker::PhantomData, path::{Path, PathBuf}};

use crate::file::write_whole;

/// What starts an argument that sets a flag, such as `--flag=editor.tab-size=8`.
const ARGUMENT: &str = "--flag=";

/// A flag that the app declares, with the type of its value: `bool`, `i64`, or `str` for a text or a choice.
pub struct Flag<T: ?Sized> { info: Info, value: PhantomData<fn() -> *const T> }

/// What the app says about a flag.
#[derive(Clone, Copy, Debug)]
pub struct Info {
    /// Letters, digits, `.`, `-` and `_`. It stays the same between versions of the app, because files name the flag by it.
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub group: &'static str,
    /// A change acts only after the next start of the app.
    pub restart: bool,
    pub kind: Kind,
}

/// The type of a flag, with its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bool(bool),
    Integer { default: i64, min: i64, max: i64 },
    Text(&'static str),
    Choice { default: &'static str, choices: &'static [&'static str] },
}

impl<T: ?Sized> Flag<T> {
    const fn new(id: &'static str, kind: Kind) -> Self {
        Self { info: Info { id, title: id, description: "", group: "", restart: false, kind }, value: PhantomData }
    }

    /// A name for people. Without it, the title is the id.
    pub const fn title(mut self, title: &'static str) -> Self { self.info.title = title; self }

    pub const fn description(mut self, description: &'static str) -> Self { self.info.description = description; self }

    pub const fn group(mut self, group: &'static str) -> Self { self.info.group = group; self }

    /// The flag keeps the value that it has at the start of the app. A change acts after the next start.
    pub const fn needs_restart(mut self) -> Self { self.info.restart = true; self }

    /// For the list that [`Flags::load`] gets.
    pub const fn info(&self) -> Info { self.info }
}

impl Flag<bool> {
    pub const fn bool(id: &'static str, default: bool) -> Self { Self::new(id, Kind::Bool(default)) }

    pub fn get(&self, flags: &Flags) -> bool {
        match (flags.value(self.info.id), self.info.kind) { (Some(&Value::Bool(on)), _) | (_, Kind::Bool(on)) => on, _ => false }
    }
}

impl Flag<i64> {
    /// A whole number from `min` to `max`.
    pub const fn integer(id: &'static str, default: i64, min: i64, max: i64) -> Self { Self::new(id, Kind::Integer { default, min, max }) }

    pub fn get(&self, flags: &Flags) -> i64 {
        match (flags.value(self.info.id), self.info.kind) { (Some(&Value::Integer(n)), _) | (_, Kind::Integer { default: n, .. }) => n, _ => 0 }
    }
}

impl Flag<str> {
    /// One line of text. It has no spaces at its ends.
    pub const fn text(id: &'static str, default: &'static str) -> Self { Self::new(id, Kind::Text(default)) }

    /// One of `choices`.
    pub const fn choice(id: &'static str, default: &'static str, choices: &'static [&'static str]) -> Self { Self::new(id, Kind::Choice { default, choices }) }

    pub fn get<'a>(&self, flags: &'a Flags) -> &'a str {
        match (flags.value(self.info.id), self.info.kind) {
            (Some(Value::Text(text)), _) => text,
            (_, Kind::Text(text) | Kind::Choice { default: text, .. }) => text,
            _ => "",
        }
    }
}

/// The value of a flag. A choice is a text. The text form is the one in the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value { Bool(bool), Integer(i64), Text(String) }

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self { Self::Bool(on) => on.fmt(f), Self::Integer(n) => n.fmt(f), Self::Text(text) => f.write_str(text) }
    }
}

impl Kind {
    pub fn default(&self) -> Value {
        match *self {
            Self::Bool(on) => Value::Bool(on),
            Self::Integer { default, .. } => Value::Integer(default),
            Self::Text(text) | Self::Choice { default: text, .. } => Value::Text(text.to_owned()),
        }
    }

    /// Reads a value, or says what it must be, such as "a whole number from 1 to 16".
    pub fn parse(&self, text: &str) -> Result<Value, String> {
        let text = text.trim();
        match *self {
            Self::Bool(_) => match text {
                "true" | "1" => Ok(Value::Bool(true)),
                "false" | "0" => Ok(Value::Bool(false)),
                _ => Err("true or false".to_owned()),
            },
            Self::Integer { min, max, .. } => match text.parse() {
                Ok(n) if (min..=max).contains(&n) => Ok(Value::Integer(n)),
                _ if (min, max) == (i64::MIN, i64::MAX) => Err("a whole number".to_owned()),
                _ => Err(format!("a whole number from {min} to {max}")),
            },
            // A line of a file must hold it.
            Self::Text(_) if text.contains(char::is_control) => Err("one line of text".to_owned()),
            Self::Text(_) => Ok(Value::Text(text.to_owned())),
            Self::Choice { choices, .. } if choices.contains(&text) => Ok(Value::Text(text.to_owned())),
            Self::Choice { choices, .. } => Err(format!("one of: {}", choices.join(", "))),
        }
    }
}

/// Where a value comes from. The first source that has a value wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source { CommandLine, Environment, User, OverridesFile, Default }

/// Where [`Flags::load`] looks for values. The default is nowhere.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    /// Without the name of the program: `env::args_os().skip(1)`.
    pub arguments: Vec<OsString>,
    /// `env::vars_os()`.
    pub variables: Vec<(OsString, OsString)>,
    /// What the name of a variable starts with, such as `MY_APP_`. `MY_APP_EDITOR_TAB_SIZE` sets `editor.tab-size`.
    pub prefix: String,
    /// The file with the values that the user changed. Without it, a change lasts until the app ends.
    pub saved: Option<PathBuf>,
    /// A file with values that go before the defaults, such as one that a team or an installer gives. Nothing writes to it.
    pub overrides: Option<PathBuf>,
}

/// A value that can't be used, for the log. It changes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub source: Source,
    /// Where it is, such as "line 3 of /etc/my-app/flags".
    place: String,
    reason: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}: {}", self.place, self.reason) }
}

/// A flag with its values.
#[derive(Clone, Debug)]
pub struct State {
    info: Info,
    /// By [`Source`]. The last one, the default, is always there.
    values: [Option<Value>; 5],
    at_start: Value,
    /// The app started without the values that others gave.
    unused: bool,
}

impl State {
    pub fn info(&self) -> &Info { &self.info }

    fn from(&self, first: Source) -> (Source, &Value) {
        use Source::*;
        let found = [CommandLine, Environment, User, OverridesFile, Default].into_iter().filter(|source| *source >= first)
            .find_map(|source| Some((source, self.values[source as usize].as_ref()?)));
        found.unwrap_or((Default, &self.at_start))
    }

    /// The value that the app gets now.
    pub fn value(&self) -> &Value { if self.keeps_start() { &self.at_start } else { self.next() } }

    fn keeps_start(&self) -> bool { self.info.restart || self.unused }

    /// The value after a restart with the same arguments and variables.
    pub fn next(&self) -> &Value { self.from(Source::CommandLine).1 }

    /// Where the value comes from. After a change that waits for a restart, it is where the next value comes from.
    pub fn source(&self) -> Source { self.from(Source::CommandLine).0 }

    /// The value without the command line and the environment. This is what the user can change.
    pub fn setting(&self) -> &Value { self.from(Source::User).1 }

    /// The value that the flag has after a reset, without the command line and the environment.
    pub fn without_user(&self) -> &Value { self.from(Source::OverridesFile).1 }

    /// Whether the command line or the environment sets the flag, so that a change by the user must wait.
    pub fn is_overridden(&self) -> bool { self.source() < Source::User }

    /// Whether the user changed it.
    pub fn is_changed(&self) -> bool { self.values[Source::User as usize].is_some() }

    /// Whether a change waits for the next start of the app.
    pub fn waits_for_restart(&self) -> bool { self.keeps_start() && *self.next() != self.at_start }
}

/// The flags of an app, with their values.
#[derive(Clone, Debug, Default)]
pub struct Flags {
    list: Vec<State>,
    saved: Option<PathBuf>,
    /// The flags whose last change is not in the file yet.
    unsaved: BTreeSet<&'static str>,
    problems: Vec<Problem>,
}

impl Flags {
    /// Reads the values of all flags. Also returns the arguments that are for the app itself.
    pub fn load(list: &[Info], sources: Sources) -> (Self, Vec<OsString>) {
        let mut flags = Self::default();
        for info in list { flags.declare(info) }
        let mut rest = Vec::new();
        let mut arguments = sources.arguments.into_iter();
        for argument in arguments.by_ref() {
            // What comes after it is for the app, whatever it looks like.
            if argument == "--" { rest.push(argument); break }
            match argument.to_string_lossy().strip_prefix(ARGUMENT) {
                Some(text) => {
                    let place = format!("the argument {argument:?}");
                    match text.split_once('=') {
                        _ if argument.to_str().is_none() => flags.problem(Source::CommandLine, place, "it is not Unicode"),
                        Some((id, value)) => flags.read(Source::CommandLine, place, id.trim(), value),
                        None => flags.problem(Source::CommandLine, place, format!("it must be {ARGUMENT}<id>=<value>")),
                    }
                }
                None => rest.push(argument),
            }
        }
        rest.extend(arguments);
        for (name, value) in &sources.variables {
            let Some(id) = flags.list.iter().map(|state| state.info.id).find(|id| is_variable(name, &sources.prefix, id)) else { continue };
            let place = format!("the variable {}", name.display());
            match value.to_str() {
                Some(value) => flags.read(Source::Environment, place, id, value),
                None => flags.problem(Source::Environment, place, "it is not Unicode"),
            }
        }
        if let Some(path) = &sources.saved { flags.read_file(Source::User, path) }
        if let Some(path) = &sources.overrides { flags.read_file(Source::OverridesFile, path) }
        flags.saved = sources.saved;
        for state in &mut flags.list { state.at_start = state.from(Source::CommandLine).1.clone() }
        (flags, rest)
    }

    /// Every flag has its default until the app ends, for a start in safe mode. The other values stay, and the
    /// user can change theirs. All of them act after the next start.
    pub fn use_defaults(&mut self) {
        for state in &mut self.list { (state.at_start, state.unused) = (state.info.kind.default(), true) }
    }

    fn declare(&mut self, info: &Info) {
        let Info { id, kind, .. } = *info;
        let reason = if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) {
            "its id can have only letters, digits, `.`, `-` and `_`".to_owned()
        } else if let Some(other) = self.list.iter().find(|other| variable(other.info.id) == variable(id)) {
            format!("its id is too much like the one of `{}`", other.info.id)
        } else if let Err(reason) = kind.parse(&kind.default().to_string()) {
            format!("its default must be {reason}")
        } else {
            return self.list.push(State { info: *info, values: [None, None, None, None, Some(kind.default())], at_start: kind.default(), unused: false });
        };
        self.problem(Source::Default, format!("the flag `{id}` of the app"), reason);
    }

    fn problem(&mut self, source: Source, place: String, reason: impl Into<String>) { self.problems.push(Problem { source, place, reason: reason.into() }) }

    fn read(&mut self, source: Source, place: String, id: &str, text: &str) {
        let Some(state) = self.list.iter_mut().find(|state| state.info.id == id) else {
            // Another version of the app may know what the user saved.
            if source != Source::User { self.problem(source, place, format!("there is no flag `{id}`")) }
            return;
        };
        match state.info.kind.parse(text) {
            Ok(value) => state.values[source as usize] = Some(value),
            Err(reason) => self.problem(source, place, format!("`{id}` must be {reason}")),
        }
    }

    fn read_file(&mut self, source: Source, path: &Path) {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => return self.problem(source, path.display().to_string(), error.to_string()),
        };
        for (i, line) in bytes.split(|&byte| byte == b'\n').enumerate() {
            let place = format!("line {} of {}", i + 1, path.display());
            match entry(line) {
                Some((id, value)) => self.read(source, place, id, value),
                None if line.trim_ascii().is_empty() || line.trim_ascii().starts_with(b"#") => {}
                None => self.problem(source, place, "it must be <id> = <value>"),
            }
        }
    }

    /// The flags in the order of the list.
    pub fn iter(&self) -> impl Iterator<Item = &State> { self.list.iter() }

    pub fn state(&self, id: &str) -> Option<&State> { self.list.iter().find(|state| state.info.id == id) }

    fn value(&self, id: &str) -> Option<&Value> { self.state(id).map(State::value) }

    /// What [`load`](Self::load) could not use, for the log.
    pub fn problems(&self) -> &[Problem] { &self.problems }

    /// Changes a flag for the user, and saves it. After an error the change acts too, but only until the app ends. The next
    /// change tries again to save it.
    pub fn set(&mut self, id: &str, value: Value) -> io::Result<()> {
        self.change(id, value)?;
        self.save()
    }

    /// Changes flags for the user, and saves them with one write. After an error nothing has changed, so the app can try again
    /// with the same changes.
    pub fn set_all<'a>(&mut self, changes: impl IntoIterator<Item = (&'a str, Value)>) -> io::Result<()> {
        let mut new = self.clone();
        for (id, value) in changes { new.change(id, value)? }
        new.save()?;
        *self = new;
        Ok(())
    }

    fn change(&mut self, id: &str, value: Value) -> io::Result<()> {
        let Some(state) = self.list.iter_mut().find(|state| state.info.id == id) else {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("there is no flag `{id}`")));
        };
        match state.info.kind.parse(&value.to_string()) {
            Ok(read) if read == value => {}
            Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("`{id}` can't be {value:?}"))),
            Err(reason) => return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("`{id}` must be {reason}"))),
        }
        // What the flag has without the user is not a change.
        let changed = *state.without_user() != value;
        state.values[Source::User as usize] = changed.then_some(value);
        self.unsaved.insert(state.info.id);
        Ok(())
    }

    /// Forgets the user's change of a flag, and saves that.
    pub fn reset(&mut self, id: &str) -> io::Result<()> { self.forget(|state| state.info.id == id) }

    /// Forgets the user's change of every flag, and saves that.
    pub fn reset_all(&mut self) -> io::Result<()> { self.forget(|_| true) }

    fn forget(&mut self, which: impl Fn(&State) -> bool) -> io::Result<()> {
        for state in self.list.iter_mut().filter(|state| which(state)) {
            state.values[Source::User as usize] = None;
            self.unsaved.insert(state.info.id);
        }
        self.save()
    }

    /// Changes only the lines of the unsaved flags. The other ones can be from another version of the app, or from another
    /// window of it.
    fn save(&mut self) -> io::Result<()> {
        let Some(path) = &self.saved else { return Ok(()) };
        // A rename would replace a link to the file.
        let path = behind_links(path);
        let old = match fs::read(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            read => read?,
        };
        let mut lines: Vec<Vec<u8>> = old.split(|&byte| byte == b'\n').map(<[u8]>::to_vec).collect();
        if lines.last().is_some_and(Vec::is_empty) { lines.pop(); }
        for id in &self.unsaved {
            let is_it = |line: &Vec<u8>| entry(line).is_some_and(|(other, _)| other == *id);
            let place = lines.iter().position(is_it);
            lines.retain(|line| !is_it(line));
            if let Some(value) = self.state(id).and_then(|state| state.values[Source::User as usize].as_ref()) {
                lines.insert(place.unwrap_or(lines.len()), format!("{id} = {value}").into_bytes());
            }
        }
        let new: Vec<u8> = lines.into_iter().flat_map(|mut line| { line.push(b'\n'); line }).collect();
        if new != old {
            if let Some(folder) = path.parent() { fs::create_dir_all(folder)? }
            write_whole(&path, &new, |from, to| fs::rename(from, to))?;
        }
        self.unsaved.clear();
        Ok(())
    }
}

/// The file that a link gives, also when that file is not there yet. A circle of links is an error when the file is read.
fn behind_links(path: &Path) -> PathBuf {
    let mut path = path.to_owned();
    for _ in 0..40 {
        let Ok(to) = fs::read_link(&path) else { break };
        path = path.parent().unwrap_or(Path::new("")).join(to);
    }
    path
}

/// `editor.tab-size` is `EDITOR_TAB_SIZE`.
fn variable(id: &str) -> String { id.replace(['.', '-'], "_").to_ascii_uppercase() }

fn is_variable(name: &OsStr, prefix: &str, id: &str) -> bool {
    let wanted = format!("{prefix}{}", variable(id));
    // On Windows, the names of variables have no upper and lower case.
    if cfg!(windows) { name.eq_ignore_ascii_case(&wanted) } else { name == &*wanted }
}

/// The id and the value in a line of a file.
fn entry(line: &[u8]) -> Option<(&str, &str)> {
    let line = str::from_utf8(line).ok()?.trim();
    let (id, value) = line.split_once('=').filter(|_| !line.starts_with('#'))?;
    Some((id.trim(), value.trim()))
}
