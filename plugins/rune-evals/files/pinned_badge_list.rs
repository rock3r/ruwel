use rune::{Color, Cx, El, ScrollSpec, col, el, row, text};

pub struct InboxItem {
    pub id: u32,
    pub subject: String,
    pub replies: u32,
}

pub struct InboxState {
    pub unread_total: u32,
    pub items: Vec<InboxItem>,
}

pub fn inbox_card_view(s: &InboxState, _cx: &mut Cx<InboxState>) -> El {
    let border = rune::color::hex("#D1D5DB").unwrap();
    let badge_bg = rune::color::hex("#2563EB").unwrap();

    // Unread badge intended to sit 6 pt from the top edge and 8 pt from the right edge.
    let badge = el()
        .key("inbox.unread_badge")
        .px(6.0)
        .py(2.0)
        .radius(8.0)
        .fill(badge_bg)
        .pin(Some(6.0), Some(8.0), None, None)
        .child(text(s.unread_total.to_string()).color(Color::WHITE));

    let header = row()
        .w_full()
        .h(32.0)
        .center_y()
        .child(text("Notifications"))
        .child(badge);

    let mut list = col().gap(4.0).padding(8.0);
    for item in &s.items {
        list = list.child(
            row()
                .key(format!("inbox.row.{}", item.id))
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text(&item.subject).grow(1.0).truncate())
                .child(text(format!("({})", item.replies))),
        );
    }

    col()
        .key("inbox.card")
        .w(280.0)
        .h(240.0)
        .radius(6.0)
        .border(1.0, border)
        .child(header)
        .child(
            col().grow(1.0).child(
                col()
                    .key("inbox.scroll")
                    .grow(1.0)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(list),
            ),
        )
}
