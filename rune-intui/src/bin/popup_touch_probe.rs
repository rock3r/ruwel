//! The app that `tools/wayland/touch_check.py` drives with touches, to check on a real compositor
//! that a tap on a native popup picks its item and a cancelled touch picks nothing (#436). See
//! "Checking touch on a Linux host" in `docs/POPUP_HOSTS.md`.
//!
//! A 400x300 pt window. A tap or click on "open" (20, 20, 120x30 pt) opens a menu of three
//! 160x40 pt rows as a native popup below it; the menu grabs when the press gave a token, unless
//! `PROBE_NO_GRAB` is set. A tap on a row prints `PICK n` and closes the menu. A tap on the
//! window's background prints the 10 pt cell it hit (`CELL x y`), so the script can find where the
//! compositor put the window. It also prints `OPEN`, `PLACED` and `DISMISSED` lines.
use rune::runtime::popup_api::{self as api, Anchor, PopupEvent, PopupInput, PopupPosition, PopupRequest};
use rune::{App as RuneApp, AppSpec, Cx, El, Tx, el};

#[derive(Default)]
struct St {
    open: Option<PopupInput>,
}

fn on_popup(s: &mut St, name: &str, e: PopupEvent, _: &mut Tx) {
    match e {
        PopupEvent::Dismissed(r) => {
            println!("DISMISSED {name} {r:?}");
            s.open = None;
        }
        PopupEvent::Placed(p) => println!("PLACED {name} rect={:?}", p.rect),
        PopupEvent::InWindow => println!("INWINDOW {name}"),
    }
}

fn view(s: &St, cx: &mut Cx<St>) -> El {
    let mut root = el().w_full().h_full();
    for y in 0..30 {
        for x in 0..40 {
            root = root.child(el().absolute(x as f32 * 10.0, y as f32 * 10.0).size(10.0, 10.0)
                .on_press(move |_: &mut St| println!("CELL {x} {y}")));
        }
    }
    root = root.child(el().absolute(20.0, 20.0).size(120.0, 30.0).key("open").fill(rune::oklch(0.6, 0.15, 260.0))
        .on_press(|s: &mut St| {
            let grab = std::env::var_os("PROBE_NO_GRAB").is_none();
            let input = api::input_token().filter(|_| grab).map_or(PopupInput::None, PopupInput::Grab);
            println!("OPEN grab={}", matches!(input, PopupInput::Grab(_)));
            s.open = Some(input);
        }));
    if let Some(input) = s.open {
        let req = PopupRequest::new(Anchor::Rect([20.0, 20.0, 120.0, 30.0]), PopupPosition::below(2.0), [160.0, 120.0]).input(input);
        if let Some(p) = api::place(cx, "menu", &req, Some(on_popup)) {
            let mut menu = el().absolute(p.rect[0], p.rect[1]).size(p.rect[2], p.rect[3]).fill(rune::oklch(0.9, 0.0, 0.0));
            for i in 0..3 {
                menu = menu.child(el().absolute(0.0, i as f32 * 40.0).size(160.0, 40.0)
                    .on_press(move |s: &mut St| {
                        println!("PICK {i}");
                        s.open = None;
                    }));
            }
            root = root.child(menu.native_popup("menu"));
        }
    }
    root
}

fn main() {
    let spec = AppSpec::<St>::new("popup_touch_probe", (400.0, 300.0), St::default, view);
    RuneApp::new(spec).run();
}
