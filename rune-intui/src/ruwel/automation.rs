//! The sign that a program can drive this app. `docs/automation.md` tells how that works.
use std::borrow::Cow;
use std::ffi::{OsStr, OsString};

/// Whether the app was started so that a program can look at it and use it, with Rune's `--inspect-socket`.
///
/// A release build has no such server, but this looks only at how the app was started: a sign too many does no harm.
pub fn is_driven() -> bool { asked(std::env::args_os(), std::env::var_os("RUNE_INSPECT_SOCKET").as_deref()) }

fn asked(mut args: impl Iterator<Item = OsString>, variable: Option<&OsStr>) -> bool {
    variable.is_some_and(|path| !path.is_empty()) || args.any(|arg| matches!(arg.to_string_lossy().split('=').next(), Some("--inspect-socket" | "--rune-inspect-socket")))
}

/// The title of a window, with the sign while a program can drive the app. [`fonts::app`](super::fonts::app) does this for the main
/// window. A title bar that draws its own title must call it.
pub fn title(title: impl Into<Cow<'static, str>>) -> Cow<'static, str> { with_sign(title.into(), is_driven()) }

fn with_sign(title: Cow<'static, str>, driven: bool) -> Cow<'static, str> {
    if driven { format!("{title} (driven by a program)").into() } else { title }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_is_there_for_each_way_to_start_the_server_and_else_not() {
        let args = |all: &[&str]| all.iter().map(OsString::from).collect::<Vec<_>>().into_iter();
        for all in [&["app", "--inspect-socket", "stdin"][..], &["app", "--inspect-socket=/tmp/a"], &["app", "--rune-inspect-socket", "/tmp/a"]] { assert!(asked(args(all), None), "{all:?}") }
        assert!(asked(args(&["app"]), Some(OsStr::new("/tmp/a"))));
        assert!(!asked(args(&["app", "inspect-socket"]), Some(OsStr::new(""))) && !asked(args(&["app"]), None));
        assert_eq!(with_sign("Notes".into(), true), "Notes (driven by a program)");
        assert_eq!(with_sign("Notes".into(), false), "Notes");
    }
}
