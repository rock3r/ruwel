use rune::{Color, El, row, text};
use ruwel::{HasIx, Ix, Theme, segmented_control};

pub struct SettingsState {
    pub ix: Ix,
    pub theme_idx: usize,
    pub dark: bool,
}

impl HasIx for SettingsState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const MODES: &[(&str, &str)] = &[("mode_sys", "System"), ("mode_light", "Light"), ("mode_dark", "Dark")];

pub fn theme_switcher(s: &SettingsState) -> El {
    let outer_bg = rune::color::hex("#F7F8FA").unwrap();
    let subtle_border = Color::BLACK.alpha(48.0 / 255.0);
    let muted_label = Color::BLACK.alpha(128.0 / 255.0);

    row()
        .padding(4.0)
        .radius(6.0)
        .fill(outer_bg)
        .border(1.0, subtle_border)
        .gap(6.0)
        .child(
            text("Theme")
                .color(muted_label),
        )
        .child(
            row()
                .radius(5.0)
                .border(1.0, subtle_border)
                .fill(rune::color::hex("#EBECF0").unwrap())
                .child(segmented_control::<SettingsState>(
                    s,
                    &Theme::light(),
                    "theme_mode",
                    MODES,
                    s.theme_idx,
                    true,
                    |s, idx| s.theme_idx = idx,
                )),
        )
}
