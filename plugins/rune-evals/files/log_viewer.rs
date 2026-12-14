use std::time::Duration;

use rune::{Cx, El, ScrollSpec, Tx, col, row, text};

pub struct LogState {
    pub files: Vec<String>,
    pub matches: Vec<String>,
    pub active_match: usize,
    pub copied_banner: bool,
    pub copied_until: Option<f64>,
}

pub fn poll_log(s: &mut LogState, _clock: f64, _tx: &mut Tx) -> bool {
    let _ = s;
    false
}

pub fn log_view(s: &LogState, cx: &mut Cx<LogState>) -> El {
    let wide = cx.window_layout("log_panel").is_some_and(|r| r[2] >= 500.0);

    let toolbar = row()
        .gap(8.0)
        .child(
            row()
                .key("center_match_btn")
                .role("button")
                .label("Center active match")
                .focusable(true)
                .px(8.0)
                .py(4.0)
                .on_press(|s: &mut LogState, tx: &mut Tx| {
                    tx.scroll_into_view(format!("row-{}", s.active_match));
                })
                .child(text("Center active match")),
        )
        .child(
            row()
                .key("copy_btn")
                .role("button")
                .label("Copy line")
                .focusable(true)
                .px(8.0)
                .py(4.0)
                .on_press(|s: &mut LogState, _tx: &mut Tx| {
                    s.copied_banner = true;
                    std::thread::spawn(|| {
                        std::thread::sleep(Duration::from_secs(2));
                    });
                })
                .child(text("Copy line")),
        );

    let mut files_col = col().gap(2.0);
    for (i, f) in s.files.iter().enumerate() {
        files_col = files_col.child(row().key(format!("row-{i}")).child(text(f)));
    }

    let mut matches_col = col().gap(2.0);
    for (i, m) in s.matches.iter().enumerate() {
        matches_col = matches_col.child(row().key(format!("row-{i}")).child(text(m)));
    }

    let panes = if wide {
        row()
            .grow(1.0)
            .min_h(0.0)
            .gap(8.0)
            .child(
                col()
                    .key("files_list")
                    .w(180.0)
                    .h_full()
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(files_col),
            )
            .child(
                col()
                    .key("matches_list")
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(matches_col),
            )
    } else {
        col()
            .key("matches_list")
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(matches_col)
    };

    col()
        .key("log_panel")
        .w_full()
        .h(360.0)
        .padding(8.0)
        .gap(8.0)
        .child(toolbar)
        .child(if s.copied_banner { text("Copied!") } else { row() })
        .child(panes)
}
