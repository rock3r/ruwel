//! The showcase's Animated section page (#667): a checkbox that opens a section, as Compose's
//! `AnimatedVisibility` opens one with `expandVertically(tween()) + fadeIn(tween())`, over a
//! button that the section pushes down, and one whose content is taller. The window's poll steps
//! both sections ([`AnimatedSectionState::poll`]).
use crate::ruwel::{AnimatedSectionState, ButtonKind, HasIx, Icons, Theme, animated_section, button, checkbox, group_header};
use rune::{Cx, El, col, row, text};

/// The page's two sections, and what their checkboxes hold.
#[derive(Default)]
pub struct AnimatedSections {
    pub advanced: AnimatedSectionState,
    pub logs: bool,
    pub details: AnimatedSectionState,
}

impl AnimatedSections {
    /// Steps both sections to `clock`: whether either changed, and when to poll next.
    pub fn poll(&mut self, clock: f64) -> (bool, Option<f64>) {
        let (a, a_next) = self.advanced.poll(clock);
        let (d, d_next) = self.details.poll(clock);
        (a || d, a_next.into_iter().chain(d_next).reduce(f64::min))
    }
}

/// The page, for an app state `S` that holds the sections where `sections` finds them.
pub fn page<S: HasIx + 'static>(
    s: &S,
    cx: &Cx<S>,
    t: &Theme,
    icons: &Icons,
    scale: f32,
    sections: impl Fn(&mut S) -> &mut AnimatedSections + Copy + 'static,
    state: &AnimatedSections,
) -> El {
    let caption = |words: &str| text(words.to_owned()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info);
    let height = |key: &str| cx.layout_size(key).map_or(0.0, |[_, h]| h);
    let advanced = col().key("as_page_advanced_content").pl(24.0)
        .child(row().child(checkbox(s, t, icons, scale, "as_page_logs", "Write verbose logs", state.logs, true,
            move |s: &mut S| { let st = sections(s); st.logs = !st.logs })));
    let details = col().key("as_page_details_content").pl(24.0).gap(4.0)
        .child(caption("Build 254.1234, from the main branch"))
        .child(caption("Signed by the release key"))
        .child(caption("Installed in the user's applications folder"));
    col().gap(8.0).items_start()
        .child(group_header(t, "Animated section", true, None, None).w(460.0))
        .child(caption("Grows, clips and fades on a 300 ms tween, as AnimatedVisibility"))
        .child(row().child(checkbox(s, t, icons, scale, "as_page_toggle", "Show advanced settings", state.advanced.is_open(), true,
            move |s: &mut S| { let st = &mut sections(s).advanced; let open = !st.is_open(); st.set(open) })))
        .child(col().gap(8.0).items_start()
            .children(animated_section(&state.advanced, "as_page_advanced", scale, height("as_page_advanced_content"), advanced))
            .child(button(s, t, "as_page_apply", "Apply", ButtonKind::Outlined, true, |_: &mut S| {})))
        .child(row().child(checkbox(s, t, icons, scale, "as_page_details_toggle", "Show details", state.details.is_open(), true,
            move |s: &mut S| { let st = &mut sections(s).details; let open = !st.is_open(); st.set(open) })))
        .children(animated_section(&state.details, "as_page_details", scale, height("as_page_details_content"), details))
        .child(caption("The content's bottom shows first; what follows moves with it"))
}
