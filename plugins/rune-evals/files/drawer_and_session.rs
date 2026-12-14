use rune::{Cx, El, ScrollSpec, Spring, col, row, text};

pub struct WorkspaceState {
    pub drawer_open: bool,
    pub filter: String,
    pub session_id: u32,
    pub results: Vec<String>,
    pub messages: Vec<String>,
}

pub fn workspace_view(s: &WorkspaceState, _cx: &mut Cx<WorkspaceState>) -> El {
    let toolbar = row()
        .gap(8.0)
        .child(
            row()
                .key("toggle_drawer")
                .role("button")
                .label("Toggle details")
                .focusable(true)
                .px(8.0)
                .py(4.0)
                .on_press(|s: &mut WorkspaceState, tx: &mut Tx| {
                    tx.instant();
                    s.drawer_open = !s.drawer_open;
                })
                .child(text("Toggle details")),
        )
        .child(
            row()
                .key("clear_filter")
                .role("button")
                .label("Clear filter")
                .focusable(true)
                .px(8.0)
                .py(4.0)
                .on_press(|s: &mut WorkspaceState, tx: &mut Tx| {
                    tx.instant();
                    s.filter.clear();
                })
                .child(text("Clear filter")),
        )
        .child(
            row()
                .key("switch_session")
                .role("button")
                .label("Next session")
                .focusable(true)
                .px(8.0)
                .py(4.0)
                .on_press(|s: &mut WorkspaceState, tx: &mut Tx| {
                    tx.instant();
                    s.session_id += 1;
                })
                .child(text("Next session")),
        );

    let drawer = col()
        .key("details_drawer")
        .w_full()
        .h(if s.drawer_open { 96.0 } else { 0.0 })
        .motion(Spring::snappy(0.25, 0.0))
        .child(text(format!("Session #{}", s.session_id)));

    let mut popup = col().key("results_popup").padding(6.0).gap(2.0);
    for (i, item) in s.results.iter().enumerate() {
        popup = popup.child(row().key(format!("results_popup.row.{i}")).child(text(item)));
    }

    let mut transcript = col().gap(4.0);
    for (i, msg) in s.messages.iter().enumerate() {
        transcript = transcript.child(row().key(format!("messages.row.{i}")).child(text(msg)));
    }

    col()
        .w_full()
        .h(400.0)
        .gap(8.0)
        .child(toolbar)
        .child(drawer)
        .child(popup)
        .child(
            col()
                .key("messages_scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: true })
                .child(transcript),
        )
}
