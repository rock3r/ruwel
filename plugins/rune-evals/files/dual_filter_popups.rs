use rune::{Cx, El, col, el, row, text};

pub struct FilterBarState {
    pub status_open: bool,
    pub owner_open: bool,
    pub status_idx: Option<usize>,
    pub owner_idx: Option<usize>,
}

pub fn filter_dropdown(
    key: &str,
    label: &str,
    options: &[&str],
    selected: Option<usize>,
    open: bool,
    on_toggle: impl Fn(&mut FilterBarState) + 'static,
    on_clear: impl Fn(&mut FilterBarState) + 'static,
    on_pick: impl Fn(&mut FilterBarState, usize) + Clone + 'static,
) -> El {
    let summary = selected.and_then(|i| options.get(i).copied()).unwrap_or("All");
    let trigger = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .gap(6.0)
        .px(8.0)
        .py(4.0)
        .on_press(on_toggle)
        .child(text(format!("{label}: {summary}")));

    let mut container = col().gap(4.0).child(trigger);
    if open {
        let mut popup = col()
            .key("Jewel.ComboBox.Popup")
            .role("listbox")
            .label(label)
            .padding(6.0)
            .gap(2.0);
        for (i, &opt) in options.iter().enumerate() {
            let pick = on_pick.clone();
            popup = popup.child(
                row()
                    .key(format!("option_{i}"))
                    .role("option")
                    .label(opt)
                    .focusable(true)
                    .px(6.0)
                    .py(3.0)
                    .on_press(move |s: &mut FilterBarState| pick(s, i))
                    .child(text(opt)),
            );
        }
        popup = popup.child(
            el().key("clear_btn")
                .role("button")
                .label("Clear filter")
                .focusable(true)
                .px(6.0)
                .py(3.0)
                .on_press(on_clear)
                .child(text("Clear")),
        );
        container = container.child(popup);
    }
    container
}

pub fn filter_bar_view(s: &FilterBarState, _cx: &mut Cx<FilterBarState>) -> El {
    row()
        .padding(12.0)
        .gap(12.0)
        .child(filter_dropdown(
            "status_filter",
            "Status",
            &["Open", "Merged", "Closed"],
            s.status_idx,
            s.status_open,
            |s| s.status_open = !s.status_open,
            |s| s.status_idx = None,
            |s, i| s.status_idx = Some(i),
        ))
        .child(filter_dropdown(
            "owner_filter",
            "Owner",
            &["Ada", "Grace", "Linus"],
            s.owner_idx,
            s.owner_open,
            |s| s.owner_open = !s.owner_open,
            |s| s.owner_idx = None,
            |s, i| s.owner_idx = Some(i),
        ))
}
