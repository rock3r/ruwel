//! The fonts Ruwel draws with: the Inter faces that Jewel's Int UI standalone ships, so Ruwel's
//! text has Jewel's advances and kerning (#172), and the JetBrains Mono of its editor text style. Rune bundles a later Inter (4.001) whose advances
//! are the same but which lacks some of the kerning pairs of Jewel's (4.000): "Settings" at Inter 13
//! is 50.09 points in it and 49.78 in Jewel's, a device pixel wider at 2x. build.rs extracts the
//! faces from the Jewel JAR that setup.sh fetches.
//!
//! Give every Rune app and runtime these fonts: an `AppSpec` takes `fonts: JEWEL_INTER`, and a
//! headless runtime comes from [`runtime`].
//!
//! Both families are under the SIL Open Font License 1.1: `rune-intui/fonts/Inter-LICENSE.txt` and
//! `rune-intui/fonts/JetBrainsMono-LICENSE.txt`, which go with any build that embeds them. Rune's text measuring follows the last text system made
//! in the process, so a runtime with the built-in fonts would move the others' measurements.
use rune::text::TextSystem;
use rune::{Cx, El, Env, Runtime};

include!(concat!(env!("OUT_DIR"), "/fonts_gen.rs"));

/// The version string of the Inter that Jewel 0.42.0-263.7307.200 ships (its `name` table, ID 5).
pub const JEWEL_INTER_VERSION: &str = "Version 4.000;git-a52131595";

/// A font's version string: its `name` table record 5 for the Windows platform (UTF-16BE), or None
/// when the file has none.
pub fn version(font: &[u8]) -> Option<String> {
    let u16_at = |i: usize| font.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let u32_at = |i: usize| font.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let tables = u16_at(4)? as usize;
    let name = (0..tables).map(|t| 12 + 16 * t).find(|&r| font.get(r..r + 4) == Some(b"name"))?;
    let base = u32_at(name + 8)? as usize;
    let (count, strings) = (u16_at(base + 2)? as usize, base + u16_at(base + 4)? as usize);
    (0..count).map(|i| base + 6 + 12 * i).find_map(|r| {
        (u16_at(r)? == 3 && u16_at(r + 6)? == 5).then_some(())?;
        let (len, off) = (u16_at(r + 8)? as usize, u16_at(r + 10)? as usize);
        let units: Vec<u16> = font.get(strings + off..strings + off + len)?.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16(&units).ok()
    })
}

/// Rune's sans and mono families: Jewel's Inter, and the JetBrains Mono of its editor text style.
pub const FAMILIES: (&str, &str) = ("Inter", "JetBrains Mono");

/// A text system with Jewel's Inter and JetBrains Mono faces.
pub fn text_system() -> TextSystem { TextSystem::new(JEWEL_FONTS, FAMILIES) }

/// `Runtime::new` with Jewel's faces instead of Rune's built-in fonts.
pub fn runtime<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El, viewport: (f32, f32), env: Env) -> Runtime<S> {
    Runtime::with_text(state, view, viewport, env, text_system())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jewel's Inter kerns "Settings" as Compose draws it: 100 device pixels at 2x for Inter 13,
    /// where Rune's built-in Inter gives 101.
    /// Every face is the Inter release Jewel ships.
    #[test]
    fn the_faces_are_jewels_inter() {
        for face in JEWEL_INTER { assert_eq!(version(face).as_deref(), Some(JEWEL_INTER_VERSION)); }
    }

    #[test]
    fn settings_is_as_wide_as_in_compose() {
        let _families = rune::text::with_families(FAMILIES.0, FAMILIES.1);
        let _text = text_system();
        let (w, _) = rune::text::measure("Settings", &[], rune::TextStyle::new(26.0, 400.0), None);
        assert_eq!(w, 100.0, "Inter 13 at 2x");
    }
}
