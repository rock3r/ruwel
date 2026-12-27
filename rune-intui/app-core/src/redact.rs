//! Takes the user's name and home folder out of text, before the app keeps or sends it. See `docs/logs.md`, `docs/about.md` and
//! `docs/report-data.md`.
use std::{borrow::Cow, env, ops::Range, path::Path};

/// What to take out of text, and what to write instead.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Redactor(Vec<(String, String)>);

impl Redactor {
    /// Changes nothing.
    pub fn none() -> Self { Self::default() }

    /// The home folder becomes `~`, and the user's name `<user>`.
    pub fn for_this_user() -> Self {
        let name = |key| env::var(key).ok();
        Self::for_user(env::home_dir().as_deref(), [name("USER"), name("USERNAME"), name("LOGNAME")].into_iter().flatten())
    }

    pub(crate) fn for_user(home: Option<&Path>, names: impl IntoIterator<Item = String>) -> Self {
        let mut redactor = Self::none();
        let home = home.filter(|home| home.parent().is_some());
        if let Some(text) = home.and_then(Path::to_str) {
            // `{:?}` of a path doubles its backslashes, and a URL has slashes.
            for text in [text.to_owned(), text.replace('\\', "\\\\"), text.replace('\\', "/")] { redactor.hide(&text, "~"); }
        }
        let folder = home.and_then(Path::file_name).and_then(|name| name.to_str()).map(str::to_owned);
        for name in names.into_iter().chain(folder) { redactor.hide(&name, "<user>"); }
        redactor
    }

    /// Writes `instead` for `text` too, where it is a whole word. Upper and lower case are the same for ASCII.
    pub fn hide(&mut self, text: &str, instead: &str) {
        if text.is_empty() || self.0.iter().any(|(there, _)| there.eq_ignore_ascii_case(text)) { return }
        self.0.push((text.to_owned(), instead.to_owned()));
        // The longest first, for two that start the same, such as a first name and a full name.
        self.0.sort_by_key(|(text, _)| std::cmp::Reverse(text.len()));
    }

    pub fn redact<'a>(&self, text: &'a str) -> Cow<'a, str> { self.redact_part(text, 0..text.len()) }

    /// One part of `text`, without a word that is only partly in it.
    pub(crate) fn redact_part<'a>(&self, text: &'a str, part: Range<usize>) -> Cow<'a, str> {
        let mut out = String::new();
        // `text` from the start of the part up to `copied` is in `out`.
        let (mut copied, mut at) = (part.start, 0);
        while at < part.end && let Some(next) = text[at..].chars().next() {
            let found = self.0.iter().find(|(hidden, instead)| is_word_at(text, at, hidden) && !is_in(text, at, hidden, instead));
            if let Some((hidden, instead)) = found {
                let end = at + hidden.len();
                if end > part.start {
                    out.push_str(&text[copied..at.max(copied)]);
                    out.push_str(instead);
                    copied = end;
                }
                at = end;
            } else {
                at += next.len_utf8();
            }
        }
        if copied == part.start { return Cow::Borrowed(&text[part]) }
        out.push_str(&text[copied..part.end.max(copied)]);
        Cow::Owned(out)
    }

    /// The bytes of the longest text that it hides.
    #[cfg(feature = "report")]
    pub(crate) fn longest(&self) -> usize { self.0.first().map_or(0, |(hidden, _)| hidden.len()) }
}

/// Text that was redacted before stays as it is. If not, the name `user` makes `<<user>>` of `<user>`.
fn is_in(text: &str, at: usize, hidden: &str, instead: &str) -> bool {
    let before = instead.to_ascii_lowercase().find(&hidden.to_ascii_lowercase());
    before.and_then(|before| text.as_bytes().get(at.checked_sub(before)?..)).is_some_and(|there| there.starts_with(instead.as_bytes()))
}

/// `/Users/ann` is not in `/Users/anna`, and `ann` is not in `planner`.
fn is_word_at(text: &str, at: usize, word: &str) -> bool {
    let end = at + word.len();
    let same = text.as_bytes().get(at..end).is_some_and(|there| there.eq_ignore_ascii_case(word.as_bytes()));
    let joins = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let starts_with_letter = joins(word.chars().next());
    same && text.is_char_boundary(end) && !(starts_with_letter && joins(text[..at].chars().next_back())) && !joins(text[end..].chars().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn redactor(home: &str) -> Redactor { Redactor::for_user(Some(Path::new(home)), ["ann".to_owned()]) }

    #[test]
    fn the_home_folder_and_the_name_go() {
        let r = redactor("/Users/ann");
        for (text, clean) in [
            ("open /Users/ann/notes.md", "open ~/notes.md"),
            ("file:///Users/ann/a and /Users/ann", "file://~/a and ~"),
            ("hello Ann, bye ann.", "hello <user>, bye <user>."),
            ("/Volumes/ann/x", "/Volumes/<user>/x"),
            ("ann_backup ann-mac", "<user>_backup <user>-mac"),
        ] {
            assert_eq!(r.redact(text), clean);
        }
    }

    #[test]
    fn a_longer_word_stays() {
        let r = redactor("/Users/ann");
        for text in ["/Users/anna/x", "planner", "anné", "éann", "", "→ nothing"] {
            assert!(matches!(r.redact(text), Cow::Borrowed(same) if same == text), "{text}");
        }
    }

    /// `Path` splits at `\` only on Windows, so the names are given here.
    #[test]
    fn a_windows_path_goes_in_each_way_to_write_it() {
        let r = redactor(r"C:\Users\ann");
        for text in [r"C:\Users\ann\x", r"c:\users\ANN\x", r"C:\\Users\\ann\\x", "C:/Users/ann/x"] {
            let clean = r.redact(text);
            assert!(clean.starts_with('~') && !clean.to_lowercase().contains("ann"), "{text} became {clean}");
        }
    }

    #[test]
    fn a_longer_text_goes_first_whatever_the_order() {
        let mut r = Redactor::none();
        r.hide("ann", "<user>");
        r.hide("ann smith", "<full name>");
        assert_eq!(r.redact("ann smith is ann"), "<full name> is <user>");
    }

    #[test]
    fn text_that_was_redacted_before_stays() {
        let mut r = Redactor::none();
        r.hide("User", "<user>");
        assert_eq!(r.redact("the user of /x/user"), "the <user> of /x/<user>");
        assert_eq!(r.redact("the <user> of /x/<user>"), "the <user> of /x/<user>");
    }

    #[test]
    fn a_part_has_no_piece_of_a_hidden_word() {
        let r = redactor("/Users/ann");
        let text = "a /Users/ann/x ann b";
        for (part, clean) in [(0..20, "a ~/x <user> b"), (0..5, "a ~"), (5..14, "~/x"), (12..16, "/x <user>"), (3..11, "~"), (18..20, " b"), (13..15, "x ")] {
            assert_eq!(r.redact_part(text, part.clone()), clean, "{part:?}");
        }
    }

    #[test]
    fn a_home_that_is_the_root_hides_nothing() {
        assert_eq!(Redactor::for_user(Some(Path::new("/")), []).redact("/etc/hosts"), "/etc/hosts");
    }
}
