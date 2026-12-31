//! What a labelled component hands its content slot (#440): Jewel's components give their content
//! the colour and the text style of their state through `LocalContentColor` and `LocalTextStyle`,
//! and Rune has no inherited colour, so a slot is a function of a [`Content`]. The text functions
//! (`button`, ...) are a slot that shows the label with [`Content::text`].
use super::Theme;
use super::interaction::ComponentState;
use rune::{Color, El, TextStyle, text};

/// A label, a title or a message a component shows or names itself by (#523): a string literal, or
/// a `String` built at run time, such as a row's name. Every component takes `impl Into<Label>`,
/// so `"OK"` and `format!("Row {i}")` both work.
pub type Label = std::borrow::Cow<'static, str>;

/// The content colour and the text style a component gives its content in its current state, the
/// state itself, and the theme, for content that picks other tokens.
#[derive(Clone, Copy, Debug)]
pub struct Content<'a> {
    /// The content colour for the state, as `LocalContentColor` gives it.
    pub color: Color,
    /// The text style, as `LocalTextStyle` gives it: the theme's body text.
    pub font: TextStyle,
    pub state: ComponentState,
    pub theme: &'a Theme,
}

impl Content<'_> {
    /// A one-line label in the content's colour and text style, as the component's text function
    /// draws its label.
    pub fn text(&self, label: impl Into<String>) -> El {
        text(label.into()).font(self.font).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(self.color)
    }

    /// A one-line label in the content's colour with each byte range in `matches` highlighted, as
    /// Jewel's speed search highlights a match (`ruwel::search::matched_text`, #552): a settings
    /// search's match in a checkbox's or a radio button's label.
    pub fn matched_text(&self, label: &str, matches: &[std::ops::Range<usize>]) -> El {
        super::selectable_list::matched_label(self.theme, label, self.color, matches, super::selectable_list::MatchLine::Text)
    }
}

#[cfg(test)]
mod tests {
    use crate::ruwel::{ButtonKind, HasIx, Ix, Theme, badge, button, default_banner, link, BannerKind, BannerLink};
    use rune::{Cx, El, Env, col};

    /// Labels built at run time, from a row's data, name and show the components that take them
    /// (#523): a button, a link, a badge, a banner's message and its link action.
    #[test]
    fn components_take_labels_built_at_run_time() {
        #[derive(Default)]
        struct Rows { ix: Ix, names: Vec<String> }
        impl HasIx for Rows {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let icons = crate::ruwel::Icons::new(std::sync::Arc::new(|| {}));
            let name = s.names[0].clone();
            col().padding(8.0).gap(8.0)
                .child(button(s, &t, "open", format!("Open {name}"), ButtonKind::Default, true, |_: &mut Rows| {}))
                .child(rune::row().child(link(s, &t, 2.0, "show", format!("Show {name}"), true, |_: &mut Rows| {})))
                .child(badge(s, cx, &t, "count", format!("{} rows", s.names.len()), &t.badge.blue_secondary, true))
                .child(default_banner(s, &t, &icons, 2.0, BannerKind::Information, format!("{name} changed."),
                    &[BannerLink::new("reload", format!("Reload {name}"), |_: &mut Rows| {})], None, &[]).w(300.0))
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows { ix: Ix::default(), names: vec!["notes.md".into(), "todo.md".into()] },
            view, (320.0, 260.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let name = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.label.clone()).unwrap_or_default();
        assert_eq!(name("open"), "Open notes.md");
        assert_eq!(name("show"), "Show notes.md");
        assert!(els.iter().any(|e| e.text.as_deref() == Some("2 rows")), "a badge without an action shows its label");
        assert_eq!(name("reload"), "Reload notes.md");
        assert!(els.iter().any(|e| e.text.as_deref() == Some("notes.md changed.")));
    }
}
