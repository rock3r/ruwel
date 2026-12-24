//! The part of Java's regular expressions that Jewel's grammars use, with Java's meaning: `\w`, `\d`, `\s`
//! and `\b` are ASCII, `(?i)` folds ASCII letters only, `.`, `^` and `$` know all of Java's line ends, and a
//! lookbehind can have any length. So the patterns are Jewel's, word for word.
//!
//! A pattern becomes a program for a backtracking machine with a stack of its own, so a long match takes no
//! stack of the thread. A machine counts its steps and gives up at a limit, as it can take exponential time.
//! It also knows how far it read, so whoever adds to a text knows which matches still hold.

use std::ops::Range;

/// Why a pattern can't be used: what is wrong, and the byte where.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternError { pub message: &'static str, pub at: usize }

/// The longest count in `{n,m}`: each is a copy of what it repeats.
const COUNT: u32 = 1000;

/// The most room that a pattern can take, in steps. Counts inside counts multiply, so `COUNT` alone doesn't
/// keep it small. Jewel's longest pattern takes some 25,000.
const ROOM: usize = 200_000;

/// A set of characters, as sorted ranges that don't touch, and the ASCII ones as bits.
#[derive(Clone, Debug, Default, PartialEq)]
struct Set { ranges: Vec<(u32, u32)>, ascii: u128 }

impl Set {
    fn new(mut ranges: Vec<(u32, u32)>) -> Set {
        ranges.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for (from, to) in ranges {
            match out.last_mut() {
                Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
                _ => out.push((from, to)),
            }
        }
        let ascii = out.iter().flat_map(|r| r.0..=r.1.min(127)).fold(0, |bits, c| bits | 1 << c);
        Set { ranges: out, ascii }
    }

    fn not(&self) -> Set {
        let (mut out, mut from) = (Vec::new(), 0);
        for &(start, end) in &self.ranges {
            if from < start { out.push((from, start - 1)) }
            from = end + 1;
        }
        if from <= 0x10FFFF { out.push((from, 0x10FFFF)) }
        Set::new(out)
    }

    /// With both cases of its ASCII letters.
    fn folded(&self) -> Set {
        let mut ranges = self.ranges.clone();
        for c in (0..128u8).filter(|c| c.is_ascii_alphabetic() && self.ascii >> c & 1 == 1) {
            ranges.push(((c ^ 0x20).into(), (c ^ 0x20).into()));
        }
        Set::new(ranges)
    }

    /// The same characters in less room, for `has` alone: the bits have the ASCII ones.
    fn packed(&self) -> Set { Set { ranges: self.ranges.iter().copied().filter(|r| r.1 > 127).collect(), ascii: self.ascii } }

    fn has(&self, c: char) -> bool {
        if c.is_ascii() { return self.ascii >> c as u32 & 1 == 1 }
        let c = c as u32;
        let at = self.ranges.partition_point(|r| r.1 < c);
        self.ranges.get(at).is_some_and(|r| r.0 <= c)
    }
}

fn word() -> Set { Set::new(vec![(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)]) }
fn is_word(c: Option<char>) -> bool { c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') }
fn is_line_end(c: char) -> bool { matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}') }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place { Start, End, LineStart, LineEnd, LastLineEnd, Word, NotWord }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Greed { Greedy, Lazy, Possessive }

#[derive(Clone, Debug)]
enum Node {
    Set(Set),
    Place(Place),
    /// What a group matched, again. True when the case of ASCII letters doesn't matter.
    Same(usize, bool),
    Row(Vec<Node>),
    Any(Vec<Node>),
    Group(usize, Box<Node>),
    Repeat { what: Box<Node>, min: u32, max: Option<u32>, greed: Greed },
    Atomic(Box<Node>),
    Look { what: Box<Node>, behind: bool, not: bool },
}

#[derive(Clone, Copy, Default)]
struct Flags { fold: bool, lines: bool, all: bool, spaced: bool }

struct Parser<'a> { text: &'a str, at: usize, flags: Flags, groups: usize }

impl Parser<'_> {
    fn peek(&self) -> Option<char> { self.text[self.at..].chars().next() }
    fn next(&mut self) -> Option<char> { let c = self.peek()?; self.at += c.len_utf8(); Some(c) }
    fn eat(&mut self, what: &str) -> bool { let found = self.text[self.at..].starts_with(what); if found { self.at += what.len() } found }
    fn fail<T>(&self, message: &'static str) -> Result<T, PatternError> { Err(PatternError { message, at: self.at }) }

    /// What `(?x)` leaves out: spaces, and from a `#` to the end of the line.
    fn skip(&mut self) {
        while self.flags.spaced {
            match self.peek() {
                Some(c) if c.is_ascii_whitespace() || c == '\u{B}' => { self.next(); }
                Some('#') => while self.peek().is_some_and(|c| !is_line_end(c)) { self.next(); },
                _ => break,
            }
        }
    }

    /// Alternatives, up to a `)` or the end. A flag set in them, such as `(?i)`, ends with them.
    fn any(&mut self) -> Result<Node, PatternError> {
        let flags = self.flags;
        let mut all = vec![self.row()?];
        while self.eat("|") { all.push(self.row()?) }
        self.flags = flags;
        Ok(if all.len() == 1 { all.remove(0) } else { Node::Any(all) })
    }

    fn row(&mut self) -> Result<Node, PatternError> {
        let mut out = Vec::new();
        loop {
            self.skip();
            let Some(c) = self.peek().filter(|c| !matches!(c, '|' | ')')) else { return Ok(Node::Row(out)) };
            self.next();
            let node = match c {
                '(' => match self.group()? { Some(node) => node, None => continue },
                '[' => { let set = self.set()?; self.of(set) }
                '\\' => self.escape()?,
                '.' if self.flags.all => self.of(Set::default().not()),
                '.' => self.of(Set::new(vec![(0xA, 0xA), (0xD, 0xD), (0x85, 0x85), (0x2028, 0x2029)]).not()),
                '^' => Node::Place(if self.flags.lines { Place::LineStart } else { Place::Start }),
                '$' => Node::Place(if self.flags.lines { Place::LineEnd } else { Place::LastLineEnd }),
                '*' | '+' | '?' | '{' => return self.fail("nothing to repeat"),
                c => self.letter(c),
            };
            let node = self.repeat(node)?;
            out.push(node);
        }
    }

    fn of(&self, set: Set) -> Node { Node::Set(if self.flags.fold { set.folded().packed() } else { set.packed() }) }

    /// One character. Most of a grammar is these, so this makes no ranges for an ASCII one.
    fn letter(&self, c: char) -> Node {
        if !c.is_ascii() { return self.of(one(c)) }
        let other = if self.flags.fold && c.is_ascii_alphabetic() { c as u8 ^ 0x20 } else { c as u8 };
        Node::Set(Set { ranges: Vec::new(), ascii: 1 << c as u8 | 1 << other })
    }

    fn repeat(&mut self, mut node: Node) -> Result<Node, PatternError> {
        loop {
            self.skip();
            let (min, max) = match self.peek() {
                Some('*') => (0, None),
                Some('+') => (1, None),
                Some('?') => (0, Some(1)),
                Some('{') => {
                    self.next();
                    let min = self.number()?;
                    let max = if !self.eat(",") { Some(min) } else if self.peek() == Some('}') { None } else { Some(self.number()?) };
                    if self.peek() != Some('}') || max.is_some_and(|max| max < min) { return self.fail("not a count") }
                    (min, max)
                }
                _ => return Ok(node),
            };
            self.next();
            let greed = if self.eat("?") { Greed::Lazy } else if self.eat("+") { Greed::Possessive } else { Greed::Greedy };
            node = Node::Repeat { what: Box::new(node), min, max, greed };
        }
    }

    fn number(&mut self) -> Result<u32, PatternError> {
        let digits: String = self.text[self.at..].chars().take_while(char::is_ascii_digit).collect();
        self.at += digits.len();
        digits.parse().ok().filter(|&n| n <= COUNT).map_or_else(|| self.fail("not a count"), Ok)
    }

    /// What is after a `(`. None for flags alone, which hold for the rest of the group they are in.
    fn group(&mut self) -> Result<Option<Node>, PatternError> {
        let number = if self.peek() == Some('?') { None } else { self.groups += 1; Some(self.groups) };
        let before = self.flags;
        let look = |behind, not| move |what| Node::Look { what: Box::new(what), behind, not };
        let wrap: Box<dyn Fn(Node) -> Node> = if let Some(n) = number { Box::new(move |node| Node::Group(n, Box::new(node))) }
            else if self.eat("?=") { Box::new(look(false, false)) }
            else if self.eat("?!") { Box::new(look(false, true)) }
            else if self.eat("?<=") { Box::new(look(true, false)) }
            else if self.eat("?<!") { Box::new(look(true, true)) }
            else if self.eat("?>") { Box::new(|node| Node::Atomic(Box::new(node))) }
            else {
                self.next();
                let mut on = true;
                loop {
                    match self.next() {
                        Some('-') => on = false,
                        Some('i') => self.flags.fold = on,
                        Some('m') => self.flags.lines = on,
                        Some('s') => self.flags.all = on,
                        Some('x') => self.flags.spaced = on,
                        Some(':') => break,
                        Some(')') => return Ok(None),
                        _ => return self.fail("not a group that Ruwel knows"),
                    }
                }
                Box::new(|node| node)
            };
        let node = self.any()?;
        self.flags = before;
        if !self.eat(")") { return self.fail("a group without its end") }
        Ok(Some(wrap(node)))
    }

    fn escape(&mut self) -> Result<Node, PatternError> {
        let place = match self.peek() {
            Some('b') => Place::Word,
            Some('B') => Place::NotWord,
            Some('A') => Place::Start,
            Some('z') => Place::End,
            Some('Z') => Place::LastLineEnd,
            Some(c @ '1'..='9') => {
                let n = c as usize - '0' as usize;
                if n > self.groups { return self.fail("a group that isn't there yet") }
                self.next();
                if self.peek().is_some_and(|c| c.is_ascii_digit()) { return self.fail("a group's number with two digits") }
                return Ok(Node::Same(n, self.flags.fold));
            }
            _ => { let set = self.escaped()?; return Ok(self.of(set)) }
        };
        self.next();
        Ok(Node::Place(place))
    }

    /// The characters that an escape stands for, in a set or out of it.
    fn escaped(&mut self) -> Result<Set, PatternError> {
        let digit = || Set::new(vec![(0x30, 0x39)]);
        let space = || Set::new(vec![(9, 13), (32, 32)]);
        let Some(c) = self.next() else { return self.fail("an escape without its character") };
        Ok(match c {
            'w' => word(), 'W' => word().not(),
            'd' => digit(), 'D' => digit().not(),
            's' => space(), 'S' => space().not(),
            'p' if self.eat("{Cntrl}") => Set::new(vec![(0, 0x1F), (0x7F, 0x7F)]),
            'p' if self.eat("{Cs}") => Set::new(vec![(0xD800, 0xDFFF)]),
            'x' | 'u' => {
                let rest = &self.text[self.at..];
                let (digits, length) = match rest.strip_prefix('{').filter(|_| c == 'x') {
                    Some(rest) => { let n = rest.find('}').unwrap_or(0); (rest.get(..n), n + 2) }
                    None => { let n = if c == 'x' { 2 } else { 4 }; (rest.get(..n), n) }
                };
                let Some(c) = digits.filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|d| u32::from_str_radix(d, 16).ok()).filter(|&c| c <= 0x10FFFF) else { return self.fail("not a character's number") };
                self.at += length;
                Set::new(vec![(c, c)])
            }
            'n' => one('\n'), 'r' => one('\r'), 't' => one('\t'), 'f' => one('\u{C}'), 'e' => one('\u{1B}'), 'a' => one('\u{7}'),
            c if c.is_ascii_alphanumeric() => return self.fail("not an escape that Ruwel knows"),
            c => one(c),
        })
    }

    /// The set after a `[`. One in another adds to it.
    fn set(&mut self) -> Result<Set, PatternError> {
        let not = self.eat("^");
        let (mut ranges, mut first) = (Vec::new(), true);
        loop {
            if self.eat("&&") { return self.fail("sets that Ruwel can't intersect") }
            let Some(c) = self.next() else { return self.fail("a set without its end") };
            let set = match c {
                ']' if !first => break,
                '[' if not => return self.fail("a set in one with a ^"),
                '[' => self.set()?,
                '\\' => self.escaped()?,
                c if self.flags.spaced && (c.is_ascii_whitespace() || c == '\u{B}') => continue,
                '#' if self.flags.spaced => return self.fail("a # to escape"),
                c => one(c),
            };
            first = false;
            let single = c != '[' && set.ranges.len() == 1 && set.ranges[0].0 == set.ranges[0].1;
            let rest = &self.text[self.at..];
            if single && rest.starts_with('-') && !rest.starts_with("-]") && !rest.starts_with("-[") {
                self.next();
                let end = if self.eat("\\") { self.escaped()? } else { let Some(c) = self.next() else { return self.fail("a set without its end") }; one(c) };
                let (from, to) = (set.ranges[0].0, end.ranges[0].0);
                if end.ranges.len() != 1 || end.ranges[0].1 != to || to < from { return self.fail("not a range") }
                ranges.push((from, to));
            } else {
                ranges.extend(set.ranges);
            }
        }
        let set = Set::new(ranges);
        // The case goes first: `(?i)[^a]` leaves out both.
        let set = if self.flags.fold { set.folded() } else { set };
        Ok(if not { set.not() } else { set })
    }
}

fn one(c: char) -> Set { Set::new(vec![(c as u32, c as u32)]) }

#[derive(Clone, Debug)]
enum Step {
    Set(Set),
    /// Characters of a set, as many as there are up to `max`, or as few as go with `Greed::Lazy`.
    Run { set: Set, min: usize, max: usize, greed: Greed },
    Place(Place),
    Same(usize, bool),
    /// Goes on at the first place, and at the second when that fails.
    Split(usize, usize),
    /// As `Split`, for alternatives: each place only when the next character can start what is there.
    Choose(Vec<(usize, Start)>),
    Jump(usize),
    /// The group is from the mark to here. Until then it is what it was the time before, also in itself.
    Group(usize, usize),
    /// Keeps the place in the text, for the start of a group, and for a repeat that must not go around
    /// without a character.
    Mark(usize),
    /// Goes on at the place given when nothing was read since the mark.
    Moved(usize, usize),
    /// What is up to the place given matches in one way or not at all.
    Atomic(usize),
    /// As `Atomic`, over and over until it doesn't match.
    Atoms(usize),
    /// `behind` is the characters it can have, at least and at most, and what they start with.
    Look { end: usize, behind: Option<(usize, Option<usize>, Start)>, not: bool },
    Done,
}

/// What a match can start with: these ASCII characters, whether others, and whether it can be empty.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Start { ascii: u128, other: bool, empty: bool }

impl Start {
    fn or(self, more: Start) -> Start { Start { ascii: self.ascii | more.ascii, other: self.other || more.other, empty: self.empty || more.empty } }
    fn takes(&self, c: Option<char>) -> bool {
        self.empty || c.is_some_and(|c| if c.is_ascii() { self.ascii >> c as u32 & 1 == 1 } else { self.other })
    }
}

fn start(node: &Node) -> Start {
    match node {
        Node::Set(set) => Start { ascii: set.ascii, other: set.ranges.last().is_some_and(|r| r.1 > 127), empty: false },
        Node::Place(_) | Node::Look { .. } => Start { empty: true, ..Start::default() },
        Node::Same(..) => Start { ascii: !0, other: true, empty: true },
        Node::Row(row) => {
            let mut all = Start { empty: true, ..Start::default() };
            for node in row {
                if !all.empty { break }
                all = Start { empty: false, ..all }.or(start(node));
            }
            all
        }
        Node::Any(any) => any.iter().map(start).fold(Start::default(), Start::or),
        Node::Group(_, node) | Node::Atomic(node) => start(node),
        Node::Repeat { what, min, .. } => { let start = start(what); Start { empty: start.empty || *min == 0, ..start } }
    }
}

/// The room that a pattern takes, in steps or a little more.
fn room(node: &Node) -> usize {
    let inside = match node {
        Node::Set(_) | Node::Place(_) | Node::Same(..) => 0,
        Node::Row(all) | Node::Any(all) => all.iter().map(|node| room(node).saturating_add(1)).fold(0, usize::saturating_add),
        Node::Group(_, what) | Node::Atomic(what) | Node::Look { what, .. } => room(what).saturating_add(1),
        Node::Repeat { what, .. } if matches!(**what, Node::Set(_)) => 0,
        Node::Repeat { what, min, max, .. } => room(what).saturating_add(3).saturating_mul(max.unwrap_or(min + 1) as usize),
    };
    inside.saturating_add(1)
}

/// How many characters a match has: at least, and at most.
fn length(node: &Node) -> (usize, Option<usize>) {
    match node {
        Node::Set(_) => (1, Some(1)),
        Node::Place(_) | Node::Look { .. } => (0, Some(0)),
        Node::Same(..) => (0, None),
        Node::Row(row) => row.iter().map(length).fold((0, Some(0)), |a, b| (a.0 + b.0, a.1.zip(b.1).map(|(a, b)| a + b))),
        Node::Any(any) => any.iter().map(length).reduce(|a, b| (a.0.min(b.0), a.1.zip(b.1).map(|(a, b)| a.max(b)))).unwrap_or((0, Some(0))),
        Node::Group(_, node) | Node::Atomic(node) => length(node),
        Node::Repeat { what, min, max, .. } => { let (least, most) = length(what); (least * *min as usize, most.zip(*max).map(|(most, max)| most * max as usize)) }
    }
}

/// Whether it has a group with a number, or one again.
fn groups(node: &Node) -> bool {
    match node {
        Node::Group(..) | Node::Same(..) => true,
        Node::Set(_) | Node::Place(_) => false,
        Node::Row(all) | Node::Any(all) => all.iter().any(groups),
        Node::Atomic(what) | Node::Look { what, .. } | Node::Repeat { what, .. } => groups(what),
    }
}

#[derive(Default)]
struct Compiler { steps: Vec<Step>, marks: usize }

impl Compiler {
    fn add(&mut self, step: Step) -> usize { self.steps.push(step); self.steps.len() - 1 }

    /// Marks the place in the text.
    fn mark(&mut self) -> usize {
        self.add(Step::Mark(self.marks));
        self.marks += 1;
        self.marks - 1
    }

    /// One time around a repeat, and the step that leaves the repeat when nothing was read.
    fn round(&mut self, node: &Node) -> Option<(usize, usize)> {
        let mark = start(node).empty.then(|| self.mark());
        self.node(node);
        mark.map(|mark| (self.add(Step::Done), mark))
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Set(set) => { self.add(Step::Set(set.clone())); }
            Node::Place(place) => { self.add(Step::Place(*place)); }
            Node::Same(n, fold) => { self.add(Step::Same(*n, *fold)); }
            Node::Row(row) => for node in row { self.node(node) },
            Node::Any(any) => {
                let choose = self.add(Step::Choose(Vec::new()));
                let mut ways = Vec::new();
                let ends: Vec<usize> = any.iter().map(|node| {
                    ways.push((self.steps.len(), start(node)));
                    self.node(node);
                    self.add(Step::Jump(0))
                }).collect();
                self.steps[choose] = Step::Choose(ways);
                for end in ends { self.steps[end] = Step::Jump(self.steps.len()) }
            }
            Node::Group(n, node) => { let mark = self.mark(); self.node(node); self.add(Step::Group(*n, mark)); }
            Node::Atomic(node) => {
                let at = self.add(Step::Atomic(0));
                self.node(node);
                self.add(Step::Done);
                self.steps[at] = Step::Atomic(self.steps.len());
            }
            Node::Look { what, behind, not } => {
                let at = self.add(Step::Done);
                self.node(what);
                self.add(Step::Done);
                self.steps[at] = Step::Look { end: self.steps.len(), behind: behind.then(|| { let (least, most) = length(what); (least, most, start(what)) }), not: *not };
            }
            Node::Repeat { what, min, max, greed } if matches!(**what, Node::Set(_)) => {
                let Node::Set(set) = &**what else { return };
                self.add(Step::Run { set: set.clone(), min: *min as usize, max: max.map_or(usize::MAX, |max| max as usize), greed: *greed });
            }
            // Each time around holds on its own: the repeat can always stop, so nothing goes back into one.
            Node::Repeat { what, min: min @ (0 | 1), max: None, greed: Greed::Possessive } if !start(what).empty => {
                if *min == 1 { self.node(&Node::Atomic(what.clone())) }
                let at = self.add(Step::Done);
                self.node(what);
                self.add(Step::Done);
                self.steps[at] = Step::Atoms(self.steps.len());
            }
            Node::Repeat { what, min, max, greed: Greed::Possessive } =>
                self.node(&Node::Atomic(Box::new(Node::Repeat { what: Box::new(Node::Atomic(what.clone())), min: *min, max: *max, greed: Greed::Greedy }))),
            Node::Repeat { what, min, max, greed } => {
                let split = |on: usize, out: usize| if *greed == Greed::Lazy { Step::Split(out, on) } else { Step::Split(on, out) };
                // As in Java, a time around that reads nothing is the last, also before the least number of them.
                let mut empty: Vec<(usize, usize)> = (0..*min).filter_map(|_| self.round(what)).collect();
                match max {
                    None => {
                        let around = self.add(Step::Done);
                        empty.extend(self.round(what));
                        self.add(Step::Jump(around));
                        self.steps[around] = split(around + 1, self.steps.len());
                    }
                    Some(max) => {
                        let splits: Vec<usize> = (*min..*max).map(|_| { let at = self.add(Step::Done); empty.extend(self.round(what)); at }).collect();
                        for at in splits { self.steps[at] = split(at + 1, self.steps.len()) }
                    }
                }
                for (at, mark) in empty { self.steps[at] = Step::Moved(mark, self.steps.len()) }
            }
        }
    }
}

/// A pattern to search with.
#[derive(Clone, Debug)]
pub(super) struct Regex {
    steps: Vec<Step>, slots: usize, marks: usize, start: Start,
    /// The step of a lookbehind of any length that the pattern begins with. It can read all the text before,
    /// so it goes last.
    before: Option<usize>,
}

/// Where a pattern matched: the whole match, and then its groups, in bytes.
pub(super) type Match = Vec<Option<Range<usize>>>;

/// What a search needs to run, kept between searches.
#[derive(Default)]
pub(super) struct Machine {
    slots: Vec<Option<usize>>, marks: Vec<usize>, back: Vec<Back>,
    /// The steps that are left, for all the searches to come.
    pub steps: usize,
    /// How far into the text the searches read. One more than the text's length when one asked for the end.
    pub read: usize,
}

impl Machine {
    pub fn new(steps: usize) -> Machine { Machine { steps, ..Machine::default() } }
}

/// What to go back to when a match fails.
enum Back {
    Go(usize, usize), Slot(usize, Option<usize>), Mark(usize, usize),
    /// A run that can give characters back: goes on at the step, from the second place down to the first.
    Fewer(usize, usize, usize),
    /// A lazy run at the step and the place, that can take so many characters more.
    More(usize, usize, usize),
}

/// The steps ran out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TooLong;

impl Regex {
    pub fn new(pattern: &str) -> Result<Regex, PatternError> {
        let mut parser = Parser { text: pattern, at: 0, flags: Flags::default(), groups: 0 };
        let mut node = parser.any()?;
        if parser.at < pattern.len() { return parser.fail("a ) without its group") }
        if room(&node) > ROOM { return parser.fail("counts that make the pattern too long") }
        let first = match &mut node {
            Node::Row(row) if row.first().is_some_and(|node| matches!(node, Node::Look { what, behind: true, .. } if length(what).1.is_none() && !groups(what))) => Some(row.remove(0)),
            _ => None,
        };
        let mut compiler = Compiler::default();
        compiler.node(&node);
        compiler.add(Step::Done);
        let before = first.map(|look| {
            let at = compiler.steps.len();
            compiler.node(&look);
            compiler.add(Step::Done);
            at
        });
        Ok(Regex { steps: compiler.steps, slots: parser.groups * 2 + 2, marks: compiler.marks, start: start(&node), before })
    }

    /// Whether a match can start with `c`. All characters that aren't ASCII give the same answer.
    pub fn can_start(&self, c: char) -> bool { self.start.takes(Some(c)) }

    /// The match that starts at the byte `at` of `text`.
    pub fn match_at(&self, text: &str, at: usize, m: &mut Machine) -> Result<Option<Match>, TooLong> {
        m.slots.clear();
        m.slots.resize(self.slots, None);
        m.marks.clear();
        m.marks.resize(self.marks, usize::MAX);
        m.back.clear();
        let Some(end) = self.run(text, 0, at, None, m)? else { return Ok(None) };
        if let Some(before) = self.before && self.run(text, before, at, None, m)?.is_none() { return Ok(None) }
        (m.slots[0], m.slots[1]) = (Some(at), Some(end));
        Ok(Some(m.slots.chunks(2).map(|s| Some(s[0]?..s[1]?)).collect()))
    }

    /// Runs the steps from `pc` at the byte `at`, and gives where they end. `end` is where they have to.
    fn run(&self, text: &str, mut pc: usize, mut at: usize, end: Option<usize>, m: &mut Machine) -> Result<Option<usize>, TooLong> {
        let base = m.back.len();
        loop {
            m.steps = m.steps.checked_sub(1).ok_or(TooLong)?;
            let on = match &self.steps[pc] {
                Step::Set(set) => match char_at(text, at, m) {
                    Some(c) if set.has(c) => { at += c.len_utf8(); pc += 1; true }
                    _ => false,
                },
                Step::Run { set, min, max, greed } => {
                    let most = if *greed == Greed::Lazy { *min } else { *max };
                    let (mut n, mut least) = (0, at);
                    while n < most {
                        if n == *min { least = at }
                        match char_at(text, at, m) { Some(c) if set.has(c) => at += c.len_utf8(), _ => break }
                        n += 1;
                    }
                    m.steps = m.steps.checked_sub(n).ok_or(TooLong)?;
                    match greed {
                        Greed::Greedy if n > *min => m.back.push(Back::Fewer(pc + 1, least, at)),
                        Greed::Lazy if n == *min && max > min => m.back.push(Back::More(pc, at, max - min)),
                        _ => {}
                    }
                    pc += 1;
                    n >= *min
                }
                Step::Same(n, fold) => match (m.slots[n * 2], m.slots[n * 2 + 1]) {
                    (Some(from), Some(to)) => {
                        let (what, there) = (&text.as_bytes()[from..to], &text.as_bytes()[at..]);
                        let same = what.iter().zip(there).take_while(|(a, b)| a == b || *fold && a.eq_ignore_ascii_case(b)).count();
                        m.read = m.read.max(at + same + usize::from(same < what.len()));
                        m.steps = m.steps.checked_sub(same).ok_or(TooLong)?;
                        at += what.len();
                        pc += 1;
                        same == what.len()
                    }
                    _ => false,
                },
                Step::Place(place) => { pc += 1; is_at(*place, text, at, m) }
                Step::Split(first, second) => { m.back.push(Back::Go(*second, at)); pc = *first; true }
                Step::Choose(ways) => {
                    let c = char_at(text, at, m);
                    let mut open = ways.iter().filter(|way| way.1.takes(c)).map(|way| way.0);
                    let first = open.next();
                    let from = m.back.len();
                    m.back.extend(open.map(|pc| Back::Go(pc, at)));
                    m.back[from..].reverse();
                    if let Some(first) = first { pc = first }
                    first.is_some()
                }
                Step::Jump(to) => { pc = *to; true }
                Step::Group(n, mark) => {
                    for (slot, at) in [(n * 2, m.marks[*mark]), (n * 2 + 1, at)] {
                        m.back.push(Back::Slot(slot, m.slots[slot]));
                        m.slots[slot] = Some(at);
                    }
                    pc += 1;
                    true
                }
                Step::Mark(n) => { m.back.push(Back::Mark(*n, m.marks[*n])); m.marks[*n] = at; pc += 1; true }
                Step::Moved(n, out) => { pc = if m.marks[*n] == at { *out } else { pc + 1 }; true }
                Step::Atomic(next) => match self.inner(text, pc + 1, at, None, m)? {
                    Some(to) => { (pc, at) = (*next, to); true }
                    None => false,
                },
                Step::Atoms(next) => {
                    while let Some(to) = self.inner(text, pc + 1, at, None, m)? { at = to }
                    pc = *next;
                    true
                }
                Step::Look { end, behind, not } => {
                    let found = match behind {
                        None => self.inner(text, pc + 1, at, None, m)?.is_some(),
                        Some((least, most, start)) => {
                            let starts = text[..at].char_indices().rev().map(|(i, _)| i);
                            let starts = std::iter::once(at).chain(starts).enumerate().skip(*least);
                            let mut found = false;
                            for (_, from) in starts.take_while(|(n, _)| most.is_none_or(|most| *n <= most)) {
                                m.steps = m.steps.checked_sub(1).ok_or(TooLong)?;
                                if !start.takes(char_at(text, from, m)) { continue }
                                if self.inner(text, pc + 1, from, Some(at), m)?.is_some() { found = true; break }
                            }
                            found
                        }
                    };
                    pc = *end;
                    found != *not
                }
                Step::Done if end.is_none_or(|end| end == at) => return Ok(Some(at)),
                Step::Done => false,
            };
            if on { continue }
            loop {
                if m.back.len() == base { return Ok(None) }
                match m.back.pop() {
                    Some(Back::Go(to, from)) => { (pc, at) = (to, from); break }
                    Some(Back::Fewer(to, least, from)) => {
                        let before = from - text[..from].chars().next_back().map_or(0, char::len_utf8);
                        if before > least { m.back.push(Back::Fewer(to, least, before)) }
                        (pc, at) = (to, before);
                        break;
                    }
                    Some(Back::More(step, from, more)) => {
                        let Step::Run { set, .. } = &self.steps[step] else { continue };
                        m.steps = m.steps.checked_sub(1).ok_or(TooLong)?;
                        let Some(c) = char_at(text, from, m).filter(|c| set.has(*c)) else { continue };
                        (pc, at) = (step + 1, from + c.len_utf8());
                        if more > 1 { m.back.push(Back::More(step, at, more - 1)) }
                        break;
                    }
                    Some(Back::Slot(n, old)) => m.slots[n] = old,
                    Some(Back::Mark(n, old)) => m.marks[n] = old,
                    None => return Ok(None),
                }
            }
        }
    }

    /// Runs the steps from `pc` on their own: once they match, there is no going back into them, only the
    /// groups they set are undone when what follows fails.
    fn inner(&self, text: &str, pc: usize, at: usize, end: Option<usize>, m: &mut Machine) -> Result<Option<usize>, TooLong> {
        let base = m.back.len();
        let found = self.run(text, pc, at, end, m)?;
        let mut kept = base;
        for i in base..m.back.len() {
            if matches!(m.back[i], Back::Slot(..) | Back::Mark(..)) { m.back.swap(kept, i); kept += 1 }
        }
        m.back.truncate(kept);
        Ok(found)
    }
}

fn char_at(text: &str, at: usize, m: &mut Machine) -> Option<char> {
    let c = text[at..].chars().next();
    m.read = m.read.max(at + c.map_or(1, char::len_utf8));
    c
}

fn is_at(place: Place, text: &str, at: usize, m: &mut Machine) -> bool {
    let before = text[..at].chars().next_back();
    match place {
        Place::Start => at == 0,
        Place::End => char_at(text, at, m).is_none(),
        Place::Word | Place::NotWord => (is_word(before) != is_word(char_at(text, at, m))) == (place == Place::Word),
        // Not after the line end that ends the text, nor in the middle of one of two characters.
        Place::LineStart => at == 0 || before.is_some_and(is_line_end) && match char_at(text, at, m) {
            None => false,
            Some(c) => before != Some('\r') || c != '\n',
        },
        Place::LineEnd | Place::LastLineEnd => match char_at(text, at, m) {
            None => true,
            Some('\n') if before == Some('\r') => false,
            Some(c) if is_line_end(c) => place == Place::LineEnd || {
                let next = at + c.len_utf8();
                let next = if c == '\r' && char_at(text, next, m) == Some('\n') { next + 1 } else { next };
                char_at(text, next, m).is_none()
            },
            Some(_) => false,
        },
    }
}
