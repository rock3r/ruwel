// Written by tools/embed_assets.py. Don't edit it.
/// Jewel's Inter faces, from its Int UI standalone JAR.
pub static JEWEL_INTER: &[&[u8]] = &[
    include_bytes!("fonts/Inter-Regular.ttf"),
    include_bytes!("fonts/Inter-Italic.ttf"),
    include_bytes!("fonts/Inter-Medium.ttf"),
    include_bytes!("fonts/Inter-SemiBold.ttf"),
    include_bytes!("fonts/Inter-SemiBoldItalic.ttf"),
    include_bytes!("fonts/Inter-Bold.ttf"),
    include_bytes!("fonts/Inter-BoldItalic.ttf"),
];
/// Jewel's JetBrains Mono faces, from the same JAR.
pub static JEWEL_MONO: &[&[u8]] = &[
    include_bytes!("fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("fonts/JetBrainsMono-SemiBold.ttf"),
    include_bytes!("fonts/JetBrainsMono-Bold.ttf"),
];
/// Every face Ruwel draws with: Jewel's Inter, then its JetBrains Mono.
pub static JEWEL_FONTS: &[&[u8]] = &[
    include_bytes!("fonts/Inter-Regular.ttf"),
    include_bytes!("fonts/Inter-Italic.ttf"),
    include_bytes!("fonts/Inter-Medium.ttf"),
    include_bytes!("fonts/Inter-SemiBold.ttf"),
    include_bytes!("fonts/Inter-SemiBoldItalic.ttf"),
    include_bytes!("fonts/Inter-Bold.ttf"),
    include_bytes!("fonts/Inter-BoldItalic.ttf"),
    include_bytes!("fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("fonts/JetBrainsMono-SemiBold.ttf"),
    include_bytes!("fonts/JetBrainsMono-Bold.ttf"),
];
