use rune::{Cx, El, col, row, text};

pub struct MenuDemoState {
    pub menu_open: bool,
    pub opened_by_keys: bool,
    pub highlighted: Option<usize>,
    pub confirm_delete_open: bool,
}

pub fn menu_demo_view(s: &MenuDemoState, _cx: &mut Cx<MenuDemoState>) -> El {
    let trigger = row()
        .key("menu_trigger")
        .role("button")
        .label("Actions")
        .focusable(true)
        .px(10.0)
        .py(5.0)
        .on_press(|s: &mut MenuDemoState, _tx: &mut Tx| {
            s.menu_open = true;
            s.highlighted = Some(0);
        })
        .child(text("Actions"));

    let mut root = col().padding(16.0).gap(8.0).child(trigger);

    if s.menu_open {
        let menu = col()
            .key("actions_menu")
            .role("menu")
            .label("Actions")
            .padding(4.0)
            .gap(2.0)
            .child(
                row()
                    .key("actions_menu.rename")
                    .role("menuitem")
                    .label("Rename")
                    .focusable(true)
                    .px(8.0)
                    .py(4.0)
                    .on_press(|s: &mut MenuDemoState, tx: &mut Tx| {
                        s.menu_open = false;
                        tx.focus("menu_trigger", true);
                    })
                    .child(text("Rename")),
            )
            .child(
                row()
                    .key("actions_menu.delete")
                    .role("menuitem")
                    .label("Delete...")
                    .focusable(true)
                    .px(8.0)
                    .py(4.0)
                    .on_press(|s: &mut MenuDemoState, tx: &mut Tx| {
                        s.menu_open = false;
                        s.confirm_delete_open = true;
                        tx.focus("menu_trigger", true);
                    })
                    .child(text("Delete...")),
            );
        root = root.child(menu);
    }

    if s.confirm_delete_open {
        root = root.child(
            col()
                .key("confirm_dialog")
                .role("dialog")
                .label("Confirm delete")
                .padding(12.0)
                .modal_tx(true, |s: &mut MenuDemoState, tx| {
                    tx.instant();
                    s.confirm_delete_open = false;
                })
                .child(
                    row()
                        .key("confirm_dialog.cancel")
                        .role("button")
                        .label("Cancel")
                        .focusable(true)
                        .autofocus()
                        .on_press(|s: &mut MenuDemoState, tx: &mut Tx| {
                            tx.instant();
                            s.confirm_delete_open = false;
                        })
                        .child(text("Cancel")),
                ),
        );
    }

    root
}
