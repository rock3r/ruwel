use std::time::Duration;

use rune::{Cx, Drag, El, Env, Key, KeyEvent, Mods, Phase, Runtime, TextEdit, TextStyle, col, el, row, text, text_input};

pub struct SearchPopupState {
    pub banner_open: bool,
    pub filter_menu_open: bool,
    pub query: TextEdit,
    pub panel_w: f32,
    pub drag_start_w: f32,
    pub committed_w: f32,
    pub hint_visible: bool,
    pub input_focused: bool,
    pub hint_due: Option<f64>,
}

pub fn poll_popup(s: &mut SearchPopupState, clock: f64, _tx: &mut rune::Tx) -> bool {
    if let Some(due) = s.hint_due
        && clock >= due
    {
        s.hint_due = None;
        s.hint_visible = true;
        return true;
    }
    false
}

pub fn search_popup_view(s: &SearchPopupState, _cx: &mut Cx<SearchPopupState>) -> El {
    let style = TextStyle::new(13.0, 400.0);

    let open_btn = row()
        .key("open_btn")
        .role("button")
        .label("Open search")
        .focusable(true)
        .px(8.0)
        .py(4.0)
        .on_press(|s: &mut SearchPopupState, tx: &mut Tx| {
            s.banner_open = true;
            s.hint_due = Some(tx.clock() + 0.25);
            tx.wake_after(Duration::from_millis(250));
        })
        .child(text("Open search").text_box_trim(rune::TextBoxTrim::Both));

    let filter_chip = row()
        .key("search.filter_chip")
        .role("button")
        .label("Filter")
        .focusable(true)
        .on_key(|s: &mut SearchPopupState, ev: &KeyEvent, _tx| {
            if matches!(ev.key, Key::Escape) && s.filter_menu_open {
                s.filter_menu_open = false;
                return true;
            }
            false
        })
        .child(text("Filter").text_box_trim(rune::TextBoxTrim::Both));

    let input = text_input(&s.query, style)
        .key("search.input")
        .single_line()
        .compose_caret(17.0)
        .on_edit(|s: &mut SearchPopupState| &mut s.query)
        .on_focus_change(|s: &mut SearchPopupState, focused, _tx| {
            s.input_focused = focused;
        });

    let resize_grip = el()
        .key("search.grip")
        .size(8.0, 24.0)
        .on_drag(|s: &mut SearchPopupState, d: &mut Drag, _tx| match d.phase {
            Phase::Down => s.drag_start_w = s.panel_w,
            Phase::Move => s.panel_w = (s.drag_start_w + d.dx).max(160.0),
            Phase::Up => s.committed_w = s.panel_w,
        });

    // Outer container wants the first Escape to dismiss `banner_open` even while `filter_chip`
    // has `filter_menu_open == true` and holds focus inside it.
    let container = col()
        .key("search.container")
        .w(s.panel_w)
        .gap(6.0)
        .on_key(|s: &mut SearchPopupState, ev: &KeyEvent, _tx| {
            if matches!(ev.key, Key::Escape) && s.banner_open {
                s.banner_open = false;
                return true;
            }
            false
        })
        .child(open_btn)
        .child(row().gap(6.0).child(input).child(filter_chip).child(resize_grip))
        .child(if s.hint_visible {
            text("Type to search").text_box_trim(rune::TextBoxTrim::Both)
        } else {
            row()
        });

    let _ = (KeyEvent { key: Key::Escape, mods: Mods::default() });
    container
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_shows_delayed_hint() {
        let mut rt = Runtime::new(
            SearchPopupState {
                banner_open: false,
                filter_menu_open: true,
                query: TextEdit::new(""),
                panel_w: 240.0,
                drag_start_w: 240.0,
                committed_w: 240.0,
                hint_visible: false,
                input_focused: false,
                hint_due: None,
            },
            search_popup_view,
            (360.0, 160.0),
            Env::new(false, 1.0),
        );
        rt.poll = Some(poll_popup);

        let (x, y) = rt.find("open_btn").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.hint_visible);
    }
}
