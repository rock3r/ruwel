//! The settings of an app as its user sees them: the pages, the search in them, and the changes that are not applied yet.
//! The values are [`flags`](crate::flags). `ruwel_app::settings` draws all of it. See `docs/settings.md`.
use std::{collections::{BTreeMap, HashSet}, io};

use crate::flags::{Flags, Info, Kind, State, Value};

/// A page in the tree of the settings.
#[derive(Clone, Debug)]
pub struct Page { id: String, title: String, parent: Option<String>, keywords: String, options: Vec<PageOption> }

impl Page {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), parent: None, keywords: String::new(), options: Vec::new() }
    }

    /// The id of the page that this one is under. That page comes before this one in the list.
    pub fn parent(mut self, id: impl Into<String>) -> Self { self.parent = Some(id.into()); self }

    /// More words that find the page, with spaces between them.
    pub fn keywords(mut self, words: impl Into<String>) -> Self { self.keywords = words.into(); self }

    /// Adds an option, in the order of the page: `.option(TAB_SIZE.info())`, or a [`PageOption`].
    pub fn option(mut self, option: impl Into<PageOption>) -> Self { self.options.push(option.into()); self }

    pub fn id(&self) -> &str { &self.id }
    pub fn title(&self) -> &str { &self.title }
    pub fn options(&self) -> &[PageOption] { &self.options }
}

/// An option on a page, as the search knows it. One that is not a flag is for a page that the app draws.
#[derive(Clone, Debug)]
pub struct PageOption { id: String, label: String, description: String, keywords: String }

impl PageOption {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), description: String::new(), keywords: String::new() }
    }

    pub fn description(mut self, text: impl Into<String>) -> Self { self.description = text.into(); self }

    /// More words that find the option, with spaces between them.
    pub fn keywords(mut self, words: impl AsRef<str>) -> Self { self.keywords = format!("{} {}", self.keywords, words.as_ref()); self }

    pub fn id(&self) -> &str { &self.id }
}

/// The title and the description of the flag, and what it lets the user choose from.
impl From<Info> for PageOption {
    fn from(info: Info) -> Self {
        let option = Self::new(info.id, info.title).description(info.description);
        match info.kind { Kind::Choice { choices, .. } => option.keywords(choices.join(" ")), _ => option }
    }
}

/// The pages in the order of the tree, and the words that find them.
#[derive(Clone, Debug, Default)]
pub struct Pages { list: Vec<Node> }

#[derive(Clone, Debug)]
struct Node {
    page: Page,
    /// The places in the list of the pages above it, from the top.
    above: Vec<usize>,
    /// The words of its title and its keywords.
    words: Vec<String>,
    /// The words of each option.
    options: Vec<Vec<String>>,
}

impl Pages {
    /// The pages under the same parent keep their order.
    ///
    /// # Panics
    /// When two pages have the same id, or when a page comes before its parent.
    pub fn new(pages: impl IntoIterator<Item = Page>) -> Self {
        let mut list: Vec<Node> = Vec::new();
        for page in pages {
            assert!(list.iter().all(|node| node.page.id != page.id), "two pages of the settings have the id `{}`", page.id);
            let mut above = Vec::new();
            let mut place = list.len();
            if let Some(parent) = &page.parent {
                let i = list.iter().position(|node| node.page.id == *parent).unwrap_or_else(|| panic!("the settings page `{}` must come after its parent `{parent}`", page.id));
                above = [&list[i].above[..], &[i]].concat();
                // After everything that is under the parent.
                place = (i + 1..list.len()).find(|&other| !list[other].above.contains(&i)).unwrap_or(list.len());
            }
            for node in &mut list { for i in node.above.iter_mut().filter(|i| **i >= place) { *i += 1 } }
            let node = Node { words: words(&[&page.title, &page.keywords]), options: page.options.iter().map(|o| words(&[&o.label, &o.description, &o.keywords])).collect(), above, page };
            list.insert(place, node);
        }
        Self { list }
    }

    /// The pages in the order of the tree: a page, and then what is under it.
    pub fn iter(&self) -> impl Iterator<Item = &Page> { self.list.iter().map(|node| &node.page) }

    pub fn get(&self, id: &str) -> Option<&Page> { self.node(id).map(|node| &node.page) }

    fn node(&self, id: &str) -> Option<&Node> { self.list.iter().find(|node| node.page.id == id) }

    /// The pages above a page, from the top.
    pub fn above(&self, id: &str) -> impl Iterator<Item = &Page> { self.node(id).into_iter().flat_map(|node| &node.above).map(|&i| &self.list[i].page) }

    /// The pages directly under a page, or the ones at the top.
    pub fn under(&self, id: Option<&str>) -> impl Iterator<Item = &Page> { self.iter().filter(move |page| page.parent.as_deref() == id) }

    /// Looks for a text. Each word of it must be the start of a word of the page or the option, without upper and lower
    /// case and without accents. The words can also be in the titles of the pages above, but not all of them: "editor tab"
    /// finds the tab size on the page Editor. `None` when the text has no word.
    pub fn find(&self, text: &str) -> Option<Found> {
        let query = words(&[text]);
        if query.is_empty() { return None }
        let starts = |words: &[String], word: &String| words.iter().any(|other| other.starts_with(word.as_str()));
        let (mut named, mut other, mut found) = (Vec::new(), Vec::new(), Found::default());
        for node in &self.list {
            // The words that something above has already.
            let outside: Vec<bool> = query.iter().map(|word| node.above.iter().any(|&i| starts(&self.list[i].words, word))).collect();
            let matches = |own: &[String], outside: &[bool]| query.iter().any(|word| starts(own, word)) && query.iter().zip(outside).all(|(word, outside)| *outside || starts(own, word));
            let is_named = matches(&node.words, &outside);
            let outside: Vec<bool> = query.iter().zip(outside).map(|(word, outside)| outside || starts(&node.words, word)).collect();
            let options: Vec<_> = node.page.options.iter().zip(&node.options).filter(|(_, own)| matches(own, &outside)).map(|(option, _)| option.id.clone()).collect();
            if is_named { named.push(node) } else if !options.is_empty() { other.push(node) }
            found.options.extend(options);
        }
        let id = |i: usize| self.list[i].page.id.clone();
        for node in named.iter().chain(&other) { found.shown.extend(node.above.iter().map(|&i| id(i)).chain([node.page.id.clone()])) }
        // What the user looks for can be the part of the settings with this name.
        found.shown.extend(self.list.iter().filter(|node| node.above.iter().any(|&i| named.iter().any(|named| named.page.id == self.list[i].page.id))).map(|node| node.page.id.clone()));
        found.pages = named.into_iter().chain(other).map(|node| node.page.id.clone()).collect();
        Some(found)
    }
}

/// What a search found.
#[derive(Clone, Debug, Default)]
pub struct Found { pages: Vec<String>, shown: HashSet<String>, options: HashSet<String> }

impl Found {
    /// The pages that match, the best one first: those with the words in their name, and then those with an option that matches.
    pub fn pages(&self) -> &[String] { &self.pages }

    /// Whether the tree shows the page: it matches, it is above a page that matches, or it is under one with a name that matches.
    pub fn shows(&self, page: &str) -> bool { self.shown.contains(page) }

    pub fn has_option(&self, option: &str) -> bool { self.options.contains(option) }
}

/// The words of the texts, as [`Pages::find`] compares them.
fn words(texts: &[&str]) -> Vec<String> {
    let folded = |text: &&str| {
        let mut folded = String::with_capacity(text.len());
        for c in text.chars().flat_map(char::to_lowercase) { without_accent(c, &mut folded) }
        folded
    };
    texts.iter().map(folded).flat_map(|text| text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_owned).collect::<Vec<_>>()).collect()
}

/// Adds a small letter without its accent. It knows the letters of the European languages with a Latin alphabet, and accents
/// that are characters of their own.
fn without_accent(c: char, to: &mut String) {
    let plain = match c {
        '\u{300}'..='\u{36f}' => return,
        'ß' => return to.push_str("ss"),
        'æ' => return to.push_str("ae"),
        'œ' => return to.push_str("oe"),
        'þ' => return to.push_str("th"),
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ð' | 'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => 's',
        'ţ' | 'ť' | 'ŧ' | 'ț' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    };
    to.push(plain);
}

/// What the user changed in the dialog and did not apply yet, by the id of the flag. It keeps the text, because the user can
/// be in the middle of a number.
#[derive(Clone, Debug, Default)]
pub struct Draft { texts: BTreeMap<&'static str, String> }

impl Draft {
    /// Changes the text of a flag. A text for the value that the flag has already is no change.
    pub fn set(&mut self, flags: &Flags, id: &str, text: &str) {
        let Some(state) = flags.state(id) else { return };
        if state.info().kind.parse(text).as_ref() == Ok(state.setting()) { self.texts.remove(id); } else { self.texts.insert(state.info().id, text.to_owned()); }
    }

    /// The value in the draft, or what it must be. For a flag without a change, it is the value that the user has now.
    pub fn value(&self, state: &State) -> Result<Value, String> {
        self.texts.get(state.info().id).map_or_else(|| Ok(state.setting().clone()), |text| state.info().kind.parse(text))
    }

    /// The text for the control of a flag.
    pub fn text(&self, state: &State) -> String { self.texts.get(state.info().id).cloned().unwrap_or_else(|| state.setting().to_string()) }

    pub fn is_changed(&self, id: &str) -> bool { self.texts.contains_key(id) }

    pub fn is_empty(&self) -> bool { self.texts.is_empty() }

    /// Forgets the change of a flag.
    pub fn reset(&mut self, id: &str) { self.texts.remove(id); }

    /// Gives all changes to the flags and saves them. After an error the flags are as before, and the draft keeps the changes.
    /// Without changes it doesn't touch the file.
    pub fn apply(&mut self, flags: &mut Flags) -> io::Result<()> {
        if self.is_empty() { return Ok(()) }
        let changes = self.texts.iter().filter_map(|(id, text)| Some((*id, flags.state(id)?.info().kind.parse(text))));
        let changes = changes.map(|(id, value)| value.map(|value| (id, value)).map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, format!("`{id}` must be {reason}"))));
        flags.set_all(changes.collect::<io::Result<Vec<_>>>()?)?;
        self.texts.clear();
        Ok(())
    }
}
