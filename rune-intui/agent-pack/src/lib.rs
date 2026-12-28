//! Compiles each Rust example of the agent pack, opens it in a window, and checks its layout. `build.rs` takes the
//! examples from the Markdown files.
#![cfg(test)]

mod prelude {
    pub use ruwel::text_context_menu::{HasTextMenu, TextMenuState};
    pub use ruwel::{HasIx, HasScrolls, Icons, Ix, Scrolls, Theme};
    pub use rune::{Cx, El};

    /// What an example can give: its elements, in any of these forms.
    pub trait Els { fn els(self) -> Vec<El>; }
    impl Els for El { fn els(self) -> Vec<El> { vec![self] } }
    impl Els for Option<El> { fn els(self) -> Vec<El> { self.into_iter().collect() } }
    impl Els for Vec<El> { fn els(self) -> Vec<El> { self } }
    impl<A: Els, B: Els> Els for (A, B) { fn els(self) -> Vec<El> { [self.0.els(), self.1.els()].concat() } }
    impl<A: Els, B: Els, C: Els> Els for (A, B, C) { fn els(self) -> Vec<El> { (self.0, (self.1, self.2)).els() } }
    impl<A: Els, B: Els, C: Els, D: Els> Els for (A, B, C, D) { fn els(self) -> Vec<El> { (self.0, (self.1, self.2, self.3)).els() } }
}

/// A test that opens each example of a file by itself, in the light and the dark theme, and clicks its buttons.
macro_rules! open_each {
    ($app:ty, $examples:expr) => {
        thread_local! { static NOW: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) } }

        fn view(s: &$app, cx: &mut Cx<$app>) -> El {
            let env = cx.env();
            let (t, icons) = (if env.system_dark { Theme::dark() } else { Theme::light() }, super::icons());
            let els = NOW.get().map(|i| $examples[i].1(s, cx, &t, &icons, env.scale)).unwrap_or_default();
            assert!(icons.missing().is_empty(), "not in the program: {:?}", icons.missing());
            ruwel::track_window_activation::<$app>(rune::col().w_full().h_full().padding(16.0).gap(12.0).items_start().fill(t.global_colors.panel_background).children(els))
        }

        #[test]
        fn each_example_opens() {
            for (i, (name, _)) in $examples.iter().enumerate() {
                println!("{name}"); // a failed test shows it
                for window in [ruwel_test::TestWindow::new(700.0, 500.0), ruwel_test::TestWindow::new(700.0, 500.0).dark()] {
                    // The window opens empty, because a spinner never lets it rest.
                    NOW.set(None);
                    let mut ui = window.open(<$app>::default(), view);
                    ui.allow_endless_motion(true);
                    NOW.set(Some(i));
                    ui.update(|_, _| {});
                    // Opens what the example can open.
                    for control in ui.all(ruwel_test::key("*")).into_iter().filter(|control| ["button", "combo-box", "check-box"].contains(&control.role.as_str()) && !control.is("disabled")) {
                        if !ui.has(control.key.as_str()) { continue }
                        println!("  {}", control.key);
                        ui.click(control.key.as_str());
                        ui.press("escape");
                    }
                }
            }
        }
    };
}
use open_each;

fn icons() -> ruwel::Icons { ruwel::Icons::with_sources(std::sync::Arc::new(|| {}), vec![Box::new(ruwel::icons::Embedded)]).blocking() }

include!(concat!(env!("OUT_DIR"), "/examples.rs"));
