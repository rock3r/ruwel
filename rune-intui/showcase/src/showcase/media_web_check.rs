//! Paused clips in a browser (#781). The web build runs this page instead of the showcase when the
//! URL's hash is `#media-check`. `tests/web/media.mjs` opens it in Chromium and looks at its pixels:
//! a paused clip on the left and, from a second later, another player's paused clip on the right.
//! Both must show the clip's first frame, which is red.
use super::media::video_source;
use rune::{App, AppSpec, Cx, El, Player, SurfaceFit, Waker, el, row};
use std::time::Duration;

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "
export function showcaseNow() { return performance.now(); }
export function showcaseHash() { return location.hash.slice(1); }
")]
extern "C" {
    #[wasm_bindgen(js_name = showcaseNow)]
    fn now() -> f64;
    #[wasm_bindgen(js_name = showcaseHash)]
    fn hash() -> String;
}

#[derive(Default)]
struct St {
    waker: Option<Waker>,
    players: Vec<Player>,
    /// When the first player was made, in milliseconds.
    start: f64,
}

impl St {
    fn add_player(&mut self) {
        let player = Player::new(video_source());
        player.set_waker(self.waker.clone().expect("set up"));
        self.players.push(player);
    }
}

fn view(s: &St, _: &mut Cx<St>) -> El {
    row().w_full().h_full().items_start().children(s.players.iter().map(|p| el().size(160.0, 120.0).video(p, SurfaceFit::Fit)))
}

/// Whether the URL asks for this page.
pub fn wanted() -> bool { hash() == "media-check" }

/// Runs the page.
pub fn run() {
    let spec = AppSpec::<St> {
        setup: Some(|s, waker| {
            s.waker = Some(waker);
            s.start = now();
            s.add_player();
        }),
        poll: Some(|s, _, tx| {
            if s.players.len() > 1 { return false; }
            if now() - s.start < 1000.0 {
                tx.wake_after(Duration::from_millis(100));
                return false;
            }
            s.add_player();
            true
        }),
        ..AppSpec::new("web_media", (400.0, 300.0), St::default, view)
    };
    App::new(spec).run();
}
