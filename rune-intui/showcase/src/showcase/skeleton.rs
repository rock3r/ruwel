//! The showcase's Skeleton loading page (#430): content that takes two seconds to come. One skeleton has the generic shapes, and the
//! other has the blocks of the content's own layout.
use crate::ruwel::{ButtonKind, HasIx, Loading, LoadingState, SkeletonShape, Theme, button, group_header, skeleton, skeleton_like};
use rune::{Cx, El, Tx, col, el, row, text};

/// How long the content takes to come, in seconds.
const DELAY: f64 = 2.0;
const PEOPLE: [(&str, &str); 3] = [("Ada Lovelace", "Wrote the first program"), ("Grace Hopper", "Made the first compiler"), ("Alan Turing", "Asked if machines can think")];
const ARTICLE: &str = "A skeleton shows where the content will be, so the page doesn't jump when it comes. The blocks fade away while the content fades in, and the height follows.";

/// The page's content, which the page loads when it is first shown.
pub struct SkeletonPage {
    pub loading: LoadingState,
    /// When the content comes. `None` before the page is shown, and after the content came.
    due: Option<f64>,
    /// The content never comes, so that a picture always shows the skeleton.
    pub wait: bool,
}

impl Default for SkeletonPage {
    fn default() -> Self { SkeletonPage { loading: LoadingState::new(true), due: None, wait: false } }
}

impl SkeletonPage {
    /// Brings the content when it is due, and steps the fade. Returns whether the page changed.
    pub fn poll(&mut self, clock: f64, visible: bool, tx: &mut Tx) -> bool {
        if visible && !self.wait && self.loading.is_loading() {
            let due = *self.due.get_or_insert(clock + DELAY);
            if clock >= due {
                self.due = None;
                self.loading.set(false);
                tx.instant();
            } else { tx.wake_at(due) }
        }
        let started = !self.loading.is_loading() && self.loading.shown() == 0.0;
        let (moved, next) = self.loading.poll(clock);
        if let Some(at) = next { tx.wake_at(at) }
        if moved { tx.instant() }
        moved || started
    }
}

pub fn page<S: HasIx + 'static>(s: &S, cx: &Cx<S>, t: &Theme, page: &SkeletonPage, page_mut: impl Fn(&mut S) -> &mut SkeletonPage + Copy + 'static) -> El {
    let words = |words: &'static str, info: bool| text(words).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(if info { t.global_colors.text.info } else { t.content_color });
    let person = |&(name, what): &(&'static str, &'static str)| row().w_full().gap(8.0).py(4.0).center_y()
        .child(el().size(32.0, 32.0).radius(16.0).fill(t.palette.blue(4)))
        .child(col().grow(1.0).min_w(0.0).gap(4.0).items_start().child(words(name, false)).child(words(what, true)));
    let people = || col().w_full().children(PEOPLE.iter().map(person));
    let article = || col().w_full().gap(8.0)
        .child(el().w_full().h(72.0).radius(4.0).fill(t.palette.purple(4)))
        .child(words(ARTICLE, false).wrap());
    col().w(360.0).gap(12.0)
        .child(row().child(button(s, t, "sk_again", "Load Again", ButtonKind::Outlined, !page.loading.is_loading(), move |s: &mut S| page_mut(s).loading.set(true))))
        .child(group_header(t, "Generic shapes", true, None, None).w_full())
        .child(Loading::new("sk_article", &page.loading).label("Loading the article").view(cx, t,
            || col().w_full().gap(8.0).child(skeleton(t, SkeletonShape::Block { height: 72.0 })).child(skeleton(t, SkeletonShape::Text { lines: 2 })), article))
        .child(group_header(t, "Blocks from the content's layout", true, None, None).w_full())
        .child(Loading::new("sk_people", &page.loading).label("Loading the people").view(cx, t, || skeleton_like(t, people()), people))
}
