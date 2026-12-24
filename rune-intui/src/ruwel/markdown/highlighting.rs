//! [`MarkdownHighlighting`] (#424): the colours of a document's code, which a [`CodeHighlighter`] finds off
//! the UI thread, as Jewel's does.
//!
//! - Code shows plain until its colours are there. Until an edit has its own, the part before it keeps the
//!   ones it had. Jewel shows the old code in that time.
//! - A result for code that has changed since is dropped.
//! - Code keeps its colours when an edit elsewhere in the document moves it.
use super::{MarkdownCode, MarkdownDocument};
use crate::ruwel::carry_over::carry_over;
use crate::ruwel::code::{CodeHighlighter, HighlightedCode};
use rune::{Latest, Waker};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

type Highlighter = Arc<dyn CodeHighlighter + Send + Sync>;

/// The colours of one document's code. Keep it in the app's state, next to the document, and give it the
/// document with [`set`](Self::set) each time that changes. See the module docs.
pub struct MarkdownHighlighting { highlighter: Highlighter, blocks: Vec<Block>, window: Arc<Window> }

/// What the workers tell when code has its colours.
#[derive(Default)]
struct Window { waker: Mutex<Option<Waker>>, revision: AtomicU64 }

/// The code between two fences.
struct Block { code: Arc<str>, language: Arc<str>, colors: Arc<Mutex<Colors>>, work: Latest<()> }

#[derive(Default)]
struct Colors {
    /// The number of the last work. Only its result counts.
    work: u64,
    /// The last result, which the next work can go on from.
    last: Option<Arc<HighlightedCode>>,
    shown: Option<Arc<HighlightedCode>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> { mutex.lock().unwrap_or_else(|e| e.into_inner()) }

impl Block {
    fn new(code: &str, language: &str) -> Block { Block { code: code.into(), language: language.into(), colors: Arc::default(), work: Latest::default() } }

    /// Its code now, with the colours of the part that is the same.
    fn edit(&mut self, code: &str, language: &str) {
        let mut colors = lock(&self.colors);
        colors.shown = colors.shown.take().filter(|_| *self.language == *language).map(|shown| Arc::new(start_of(&shown, code)));
        drop(colors);
        (self.code, self.language) = (code.into(), language.into());
    }

    /// Starts the work. The last result has to be from the same `highlighter`, or `anew`.
    fn highlight(&self, highlighter: &Highlighter, window: &Arc<Window>, anew: bool) {
        let (work, last) = {
            let mut colors = lock(&self.colors);
            colors.work += 1;
            if anew { colors.last = None }
            (colors.work, colors.last.clone())
        };
        let (highlighter, window) = (highlighter.clone(), window.clone());
        self.work.request_opt((self.code.clone(), self.language.clone(), self.colors.clone()), move |(code, language, colors)| {
            let found = Arc::new(highlighter.highlight(&code, &language, last.as_deref()));
            {
                let mut colors = lock(&colors);
                if colors.work != work { return None }
                (colors.last, colors.shown) = (Some(found.clone()), Some(found));
            }
            window.revision.fetch_add(1, Ordering::AcqRel);
            let waker = lock(&window.waker).clone();
            if let Some(wake) = waker { wake() }
            None
        });
    }
}

/// The colours that `before` has in the part that `code` starts with too.
fn start_of(before: &HighlightedCode, code: &str) -> HighlightedCode {
    let same = before.code().bytes().zip(code.bytes()).take_while(|(a, b)| a == b).count();
    HighlightedCode::new(code, before.spans().iter().take_while(|s| s.range.end <= same).cloned().collect())
}

impl MarkdownHighlighting {
    /// Colours from `highlighter`, such as [`SimpleCodeHighlighter`](crate::ruwel::code::SimpleCodeHighlighter).
    pub fn new(highlighter: impl CodeHighlighter + Send + Sync + 'static) -> Self {
        MarkdownHighlighting { highlighter: Arc::new(highlighter), blocks: Vec::new(), window: Arc::default() }
    }

    /// Takes the colours from `highlighter` from now on, such as when the theme changes. Code keeps the ones
    /// it has until it has the new ones.
    pub fn set_highlighter(&mut self, highlighter: impl CodeHighlighter + Send + Sync + 'static) {
        self.highlighter = Arc::new(highlighter);
        for block in &self.blocks {
            block.highlight(&self.highlighter, &self.window, true);
        }
    }

    /// The window that shows the document, which `waker` wakes when code has its colours: the one that
    /// `AppSpec::setup` gives.
    pub fn set_waker(&mut self, waker: Waker) { *lock(&self.window.waker) = Some(waker) }

    /// Goes up when code gets its colours. An app with a poll hook compares it with the last one there, to
    /// know that its view has to run.
    pub fn revision(&self) -> u64 { self.window.revision.load(Ordering::Acquire) }

    /// The document now.
    pub fn set(&mut self, document: &MarkdownDocument) {
        let new: Vec<(&str, &str)> = document.code_blocks().map(|c| (c.code, c.language)).collect();
        let from = carry_over(&self.blocks.iter().map(|b| (&*b.code, &*b.language)).collect::<Vec<_>>(), &new);
        let mut old: Vec<Option<Block>> = std::mem::take(&mut self.blocks).into_iter().map(Some).collect();
        self.blocks = new.into_iter().zip(from).map(|((code, language), from)| {
            let mut block = from.and_then(|i| old[i].take()).unwrap_or_else(|| Block::new("", ""));
            // Without a result or work yet, it is new.
            if (&*block.code, &*block.language) == (code, language) && lock(&block.colors).work > 0 { return block }
            block.edit(code, language);
            block.highlight(&self.highlighter, &self.window, false);
            block
        }).collect();
    }

    /// The colours of `code`, for [`markdown_with`](crate::ruwel::markdown_with), or none yet.
    pub fn content(&self, code: MarkdownCode) -> Option<Arc<HighlightedCode>> {
        let block = self.blocks.get(code.number).filter(|b| (&*b.code, &*b.language) == (code.code, code.language))?;
        lock(&block.colors).shown.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::code::{CodeSpan, CodeStyle};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// A highlighter that makes each word italic, or bold, once the test opens its code. It notes the codes it starts.
    #[derive(Clone, Default)]
    struct Words { open: Arc<Mutex<Vec<String>>>, started: Arc<Mutex<Vec<String>>>, ended: Arc<Mutex<Vec<String>>>, bold: bool }

    impl Words {
        fn open(&self, code: &str) { self.open.lock().unwrap().push(code.into()) }
        fn started(&self) -> Vec<String> { self.started.lock().unwrap().clone() }
    }

    impl CodeHighlighter for Words {
        fn highlight(&self, code: &str, _: &str, _: Option<&HighlightedCode>) -> HighlightedCode {
            self.started.lock().unwrap().push(code.into());
            eventually("the code to open", || self.open.lock().unwrap().iter().any(|c| c == code));
            let mut at = 0;
            let spans = code.split_inclusive(' ').map(|word| {
                at += word.len();
                CodeSpan { range: at - word.len()..at - word.len() + word.trim_end().len(), style: CodeStyle { italic: !self.bold, bold: self.bold, color: None } }
            }).collect();
            self.ended.lock().unwrap().push(code.into());
            HighlightedCode::new(code, spans)
        }
    }

    fn eventually(what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn fenced(codes: &[&str]) -> MarkdownDocument {
        MarkdownDocument::parse(&codes.iter().map(|code| format!("```words\n{code}\n```\n")).collect::<String>())
    }

    /// The words with a style in each code of `document`.
    fn styled(colors: &MarkdownHighlighting, document: &MarkdownDocument) -> Vec<Vec<String>> {
        document.code_blocks().map(|code| {
            let Some(found) = colors.content(code) else { return Vec::new() };
            assert_eq!(found.code(), code.code);
            found.spans().iter().map(|s| code.code[s.range.clone()].to_owned()).collect()
        }).collect()
    }

    #[test]
    fn code_is_plain_until_a_worker_has_its_colours() {
        let (words, woken) = (Words::default(), Arc::new(AtomicUsize::new(0)));
        let mut colors = MarkdownHighlighting::new(words.clone());
        let count = woken.clone();
        colors.set_waker(Arc::new(move || { count.fetch_add(1, Ordering::SeqCst); }));
        let document = fenced(&["one two"]);
        // It would wait for ten seconds here if it did the work itself.
        colors.set(&document);
        eventually("the work", || words.started() == ["one two"]);
        assert_eq!((styled(&colors, &document), colors.revision(), woken.load(Ordering::SeqCst)), (vec![vec![]], 0, 0));
        words.open("one two");
        eventually("the window to wake", || woken.load(Ordering::SeqCst) == 1);
        assert_eq!((styled(&colors, &document), colors.revision()), (vec![vec!["one".to_owned(), "two".to_owned()]], 1));
    }

    #[test]
    fn a_result_for_older_code_does_not_replace_a_newer_one() {
        let words = Words::default();
        let mut colors = MarkdownHighlighting::new(words.clone());
        colors.set(&fenced(&["one"]));
        eventually("the first work", || words.started() == ["one"]);
        let document = fenced(&["two three"]);
        colors.set(&document);
        words.open("two three");
        eventually("the newer colours", || colors.revision() == 1);
        words.open("one");
        eventually("the older work to end", || words.ended.lock().unwrap().len() == 2);
        // Its result would land right after.
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!((styled(&colors, &document), colors.revision()), (vec![vec!["two".to_owned(), "three".to_owned()]], 1));
    }

    #[test]
    fn code_keeps_its_colours_when_the_document_around_it_or_its_end_changes() {
        let words = Words::default();
        let mut colors = MarkdownHighlighting::new(words.clone());
        for code in ["one two", "three"] { words.open(code) }
        colors.set(&fenced(&["one two", "three"]));
        eventually("the colours", || colors.revision() == 2);
        let document = fenced(&["new", "one two", "three"]);
        colors.set(&document);
        assert_eq!(styled(&colors, &document), [vec![], vec!["one", "two"], vec!["three"]]);
        let document = fenced(&["new", "one twenty", "three"]);
        colors.set(&document);
        assert_eq!(styled(&colors, &document), [vec![], vec!["one"], vec!["three"]]);
        for code in ["new", "one twenty"] { words.open(code) }
        eventually("the new colours", || colors.revision() == 4);
        assert_eq!(styled(&colors, &document), [vec!["new"], vec!["one", "twenty"], vec!["three"]]);
        assert_eq!(words.started().iter().filter(|c| *c == "three").count(), 1);
    }

    #[test]
    fn another_highlighter_replaces_the_colours_when_it_has_its_own() {
        let (words, bold) = (Words::default(), Words { bold: true, ..Words::default() });
        let mut colors = MarkdownHighlighting::new(words.clone());
        words.open("one");
        let document = fenced(&["one"]);
        colors.set(&document);
        eventually("the colours", || colors.revision() == 1);
        let style = |colors: &MarkdownHighlighting| colors.content(document.code_blocks().next().unwrap()).unwrap().spans()[0].style;
        colors.set_highlighter(bold.clone());
        eventually("the other work", || bold.started() == ["one"]);
        assert!(style(&colors).italic);
        bold.open("one");
        eventually("the other colours", || colors.revision() == 2);
        assert!(style(&colors).bold);
    }

    /// Work of the highlighter before can end at any time while another one takes over.
    #[test]
    fn a_highlighter_never_goes_on_from_the_result_of_another() {
        struct Own { bold: bool, mixed: Arc<AtomicUsize> }
        impl CodeHighlighter for Own {
            fn highlight(&self, code: &str, _: &str, before: Option<&HighlightedCode>) -> HighlightedCode {
                if before.is_some_and(|b| b.spans()[0].style.bold != self.bold) { self.mixed.fetch_add(1, Ordering::SeqCst); }
                HighlightedCode::new(code, vec![CodeSpan { range: 0..code.len(), style: CodeStyle { bold: self.bold, ..CodeStyle::default() } }])
            }
        }
        let mixed = Arc::new(AtomicUsize::new(0));
        let own = |bold| Own { bold, mixed: mixed.clone() };
        let mut colors = MarkdownHighlighting::new(own(false));
        colors.set(&fenced(&["one"; 8]));
        for n in 0..20_000 {
            colors.set_highlighter(own(n % 2 == 0));
            for _ in 0..n % 64 * 16 { std::hint::spin_loop() }
        }
        assert_eq!(mixed.load(Ordering::SeqCst), 0);
    }
}
