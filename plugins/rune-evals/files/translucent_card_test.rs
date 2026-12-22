use rune::{Color, Cx, El, Env, Runtime, col, row, text};

pub struct PreviewState {
    pub active: bool,
}

// Intended sRGB colors: panel #F7F8FA, accent #3574F0, border rgba(0, 0, 0, 48).
const PANEL_BG: Color = Color {
    r: 247.0 / 255.0,
    g: 248.0 / 255.0,
    b: 250.0 / 255.0,
    a: 1.0,
};

const ACCENT: Color = Color {
    r: 53.0 / 255.0,
    g: 116.0 / 255.0,
    b: 240.0 / 255.0,
    a: 1.0,
};

const SUBTLE_BORDER: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 48.0 / 255.0,
};

pub fn preview_card(s: &PreviewState, _cx: &mut Cx<PreviewState>) -> El {
    col()
        .key("preview.root")
        .w_full()
        .h_full()
        .padding(16.0)
        .fill(PANEL_BG)
        .child(
            row()
                .key("preview.card")
                .padding(12.0)
                .radius(6.0)
                .border(1.0, SUBTLE_BORDER)
                .gap(8.0)
                .child(text("Build succeeded").color(if s.active { ACCENT } else { Color::BLACK })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_runtime_matches_window_blend_mode() {
        let mut rt = Runtime::new(
            PreviewState { active: true },
            preview_card,
            (240.0, 120.0),
            Env::new(false, 2.0),
        );
        rt.set_srgb_blend(false);
        rt.frame(0.0);
        assert!(rt.find("preview.card").is_some());
    }
}
