//! The app that `tools/wayland/touch_check.py` drives with touches, to check on a real compositor
//! that a tap on a native popup picks its item and a cancelled touch picks nothing (#436). See
//! "Checking touch on a Linux host" in `docs/POPUP_HOSTS.md`.
//!
//! A 400x300 pt window. A tap or click on "open" (20, 20, 120x30 pt) opens a menu of three
//! 160x40 pt rows as a native popup 2 pt below it; the menu grabs when the press gave a token, unless
//! `PROBE_NO_GRAB` is set. With `PROBE_OPEN_ON_DOWN` a finger opens it as it comes down, not as it
//! lifts. A tap on a row prints `PICK n` and closes the menu. A tap on the
//! window's background prints the 10 pt cell it hit (`CELL x y`), so the script can find where the
//! compositor put the window. It also prints `OPEN`, `PLACED` and `DISMISSED` lines.
use rune::runtime::popup_api::{self as api, Anchor, PopupEvent, PopupInput, PopupPosition, PopupRequest};
use rune::{App as RuneApp, AppSpec, Cx, El, TouchPhase, Tx, el};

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

fn open(s: &mut St) {
    let grab = std::env::var_os("PROBE_NO_GRAB").is_none();
    let input = api::input_token().filter(|_| grab).map_or(PopupInput::None, PopupInput::Grab);
    println!("OPEN grab={}", matches!(input, PopupInput::Grab(_)));
    s.open = Some(input);
}

fn view(s: &St, cx: &mut Cx<St>) -> El {
    let mut root = el().w_full().h_full().key("root");
    for y in 0..30 {
        for x in 0..40 {
            root = root.child(el().absolute(x as f32 * 10.0, y as f32 * 10.0).size(10.0, 10.0)
                .on_press(move |_: &mut St| println!("CELL {x} {y}")));
        }
    }
    let button = el().absolute(20.0, 20.0).size(120.0, 30.0).key("open").fill(rune::oklch(0.6, 0.15, 260.0));
    root = root.child(if std::env::var_os("PROBE_OPEN_ON_DOWN").is_some() {
        button.on_touch(|s: &mut St, touch, _| {
            // Rune gives a grab's token only to the handlers of a whole press.
            let _handling = api::handling(true);
            if touch.phase == TouchPhase::Started { open(s); }
            true
        })
    } else {
        button.on_press(open)
    });
    if let Some(input) = s.open {
        let req = PopupRequest::new(Anchor::Key("open".into()), PopupPosition::below(2.0), [160.0, 120.0]).input(input);
        if let Some(p) = api::place(cx, "menu", &req, Some(on_popup)) {
            // The place counts from the window's corner, and the root starts below the title bar that
            // Rune draws on GNOME.
            let from = cx.layout("root").unwrap_or_default();
            let mut menu = el().absolute(p.rect[0] - from[0], p.rect[1] - from[1]).size(p.rect[2], p.rect[3]).fill(rune::oklch(0.9, 0.0, 0.0));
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
