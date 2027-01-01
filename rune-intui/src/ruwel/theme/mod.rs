//! Ruwel's Int UI themes: light, dark, and light with a light header.
//!
//! A [`Theme`] holds every value that Jewel's Int UI standalone theme gives an app: the palette,
//! global colours and metrics, disabled appearance, typography, and the component styles. Each value
//! has the key of the same value in Jewel's styling dump (see [`tokens`]), and `cargo test` and the
//! parity run compare them all with the dump (see [`compare`]). Components read every colour and
//! metric from the theme.
//!
//! An app can change any single value, as in Jewel:
//!
//! ```
//! let mut t = ruwel::Theme::light();
//! t.button.default.colors.background_hovered = Some(t.palette.blue(5));
//! t.touch(); // a new generation, so memoized subtrees that show the theme build again
//! ```
//!
//! A theme's [`Theme::generation`] names its values, and its `Hash` uses only the generation, so a
//! theme can be part of a [`memo_pure`](crate::memo_pure)'s props. Two themes with the same
//! generation must hold the same values: call [`Theme::touch`] after every change.
pub mod combo_box;
pub mod menu;
pub mod on_off_button;
pub mod search;
pub mod compare;
pub mod components;
pub mod global;
pub mod lists;
pub mod palette;
pub mod scrollbar;
pub mod skeleton;
pub mod tabs;
pub mod texts;
pub mod got_it;
pub mod tooltip;
pub mod native_popup;
#[cfg(test)]
mod state_table;
pub mod tokens;
pub mod window;

pub use texts::{AboutTexts, AppTexts, BugReportErrorTexts, BugReportTexts, FlagTexts, InternalErrorTexts, KeymapTexts, LogViewerTexts, NotificationTexts, PaletteTexts, Plural, ProfilerTexts, RegistryTexts, SafeModeTexts, ScreenshotTexts, SettingsTexts, SharedAppTexts, ShortcutFieldTexts, TaskTexts, UpdateErrorTexts, UpdateTexts, Texts, UsageTexts};
pub use on_off_button::{OnOffButtonIcons, OnOffButtonMetrics, OnOffButtonStyle};
pub use menu::{MenuColors, MenuIcons, MenuItemColors, MenuItemMetrics, MenuMetrics, MenuStyle, SubmenuMetrics};
pub use combo_box::{ComboBoxColors, ComboBoxIcons, ComboBoxMetrics, ComboBoxStyle, PopupContainerColors, PopupContainerMetrics, PopupContainerStyle};
pub use search::{SearchMatchColors, SearchMatchMetrics, SearchMatchStyle, SearchTextFieldColors, SearchTextFieldIcons, SearchTextFieldMetrics,
    SearchTextFieldStyle, SpeedSearchColors, SpeedSearchIcons, SpeedSearchMetrics, SpeedSearchStyle};
pub use components::*;
pub use global::*;
pub use lists::{LazyTreeIcons, LazyTreeMetrics, LazyTreeStyle, SimpleListItemColors, SimpleListItemMetrics, SimpleListItemStyle};
pub use palette::Palette;
pub use tabs::{TabStyle, TabStyles};
pub use got_it::{GotItColors, GotItMetrics, GotItTooltipStyle};
pub use skeleton::{SkeletonColors, SkeletonMetrics, SkeletonStyle};
pub use tooltip::{BiasAlignment, FixedCursorPoint, TooltipAutoHideBehavior, TooltipColors, TooltipMetrics, TooltipStyle};
pub use scrollbar::{ScrollbarPlatform, ScrollbarStyle, ScrollbarStyles, SystemScrollbars, TrackClickBehavior, Visibility, VisibilityKind};
pub use tokens::{CornerSize, FontStyle, IconKey, MinSize, Offset, Padding, RoundedShape, Size, StrokeAlignment, TokenMut, Tokens, UnderlineBehavior};
pub use window::*;

use rune::Color;
use serde_json::Value;
use tokens::tokens;

tokens! {
    /// Values that Ruwel needs and Jewel's styling dump has no key for. The comparison skips them.
    pub struct Extras {
        /// Rune's text selection colour. Jewel standalone keeps Compose's default selection colours.
        text_selection_background: Color,
        /// The grey shapes that stand for content that loads. Jewel has none.
        skeleton: SkeletonStyle,
    }
}

/// Compose desktop's `DefaultTextSelectionColors.backgroundColor`, which Jewel standalone keeps in
/// both themes: `Color(0xFF4286F4).copy(alpha = 0.4f)` (foundation-desktop 1.12.1,
/// `DefaultTextSelectionColors.desktop.kt`). Over a white field it draws #B3CFFB, as the oracle's
/// text field shows.
fn compose_selection() -> Color { rune::color::hex("#4286F4").expect("a hex colour").alpha(0.4) }

/// A dump theme id and the constructor of that theme.
pub type Variant = (&'static str, fn() -> Theme);

/// The Int UI theme in use.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Names this theme's values: it changes whenever a value changes. The built-in themes each
    /// have a fixed generation, so building `Theme::light()` again gives the same one.
    /// [`Theme::touch`] gives a new one after a change. Floats cannot be hashed, so `Hash` uses
    /// only this field.
    pub generation: u64,
    /// `theme.name`.
    pub name: &'static str,
    /// `theme.isDark`.
    pub is_dark: bool,
    /// Jewel's `ThemeColorPalette`. Not in the dump: the dump has the values the palette resolves to.
    pub palette: &'static Palette,
    pub global_colors: GlobalColors,
    pub global_metrics: GlobalMetrics,
    pub disabled_appearance_values: DisabledAppearanceValues,
    /// `JewelTheme.contentColor`: the colour of text and icons that set none.
    pub content_color: Color,
    pub default_text_style: TextStyle,
    pub editor_text_style: TextStyle,
    pub console_text_style: TextStyle,
    pub typography: Typography,
    pub button: ButtonStyles,
    /// `JewelTheme.defaultSplitButtonStyle` and `JewelTheme.outlinedSplitButtonStyle`.
    pub split_button: SplitButtonStyles,
    /// `JewelTheme.iconButtonStyle`: the standalone `IconButton`'s style. The title bar and the
    /// text field keep icon button styles of their own.
    pub icon_button: IconButtonStyle,
    pub checkbox: CheckboxStyle,
    /// `JewelTheme.onOffButtonStyle` (Jewel 0.43).
    pub on_off_button: OnOffButtonStyle,
    /// `JewelTheme.chipStyle`.
    pub chip: ChipStyle,
    pub radio_button: RadioButtonStyle,
    /// `JewelTheme.segmentedControlStyle`.
    pub segmented_control: SegmentedControlStyle,
    /// `JewelTheme.segmentedControlButtonStyle`.
    pub segmented_control_button: SegmentedControlButtonStyle,
    /// `JewelTheme.sliderStyle`.
    pub slider: SliderStyle,
    pub link: LinkStyle,
    /// `JewelTheme.dividerStyle`.
    pub divider: DividerStyle,
    /// `JewelTheme.defaultBannerStyle`.
    pub default_banner: BannerStyles,
    /// `JewelTheme.inlineBannerStyle`.
    pub inline_banner: BannerStyles,
    /// `JewelTheme.horizontalProgressBarStyle`.
    pub horizontal_progress_bar: HorizontalProgressBarStyle,
    /// `JewelTheme.circularProgressStyle`.
    pub circular_progress: CircularProgressStyle,
    /// `JewelTheme.groupHeaderStyle`.
    pub group_header: GroupHeaderStyle,
    /// `JewelTheme.badgeStyle`.
    pub badge: BadgeStyles,
    /// The pieces of `JewelTheme.scrollbarStyle` for every platform (see [`scrollbar`]).
    pub scrollbar: ScrollbarStyles,
    /// `JewelTheme.defaultTabStyle` and `JewelTheme.editorTabStyle`, without their scrollbar style.
    pub tab: TabStyles,
    /// `JewelTheme.simpleListItemStyle`: the rows of a selectable list.
    pub simple_list_item: SimpleListItemStyle,
    /// `JewelTheme.treeStyle`: the rows of a lazy tree.
    pub lazy_tree: LazyTreeStyle,
    /// `JewelTheme.comboBoxStyle`: the default, decorated combo box.
    pub combo_box: ComboBoxStyle,
    /// `JewelTheme.popupContainerStyle`: a popup's container, such as a combo box's list.
    pub popup_container: PopupContainerStyle,
    /// The border of a native popup window, as the IntelliJ Platform draws it (not Jewel's, which
    /// draws none; not in Jewel's styling dump).
    pub native_popup_border: native_popup::NativePopupBorder,
    /// `JewelTheme.menuStyle`.
    pub menu: MenuStyle,
    /// `JewelTheme.tooltipStyle`.
    pub tooltip: TooltipStyle,
    /// `JewelTheme.gotItTooltipStyle`.
    pub got_it_tooltip: GotItTooltipStyle,
    /// `JewelTheme.gotItButtonStyle`: the Got It tooltip's primary button.
    pub got_it_button: ButtonStyle,
    /// `JewelTheme.searchTextFieldStyle`: the search field.
    pub search_text_field: SearchTextFieldStyle,
    /// `JewelTheme.speedSearchStyle`: the input a speed search shows over its list or tree.
    pub speed_search: SpeedSearchStyle,
    /// `JewelTheme.searchMatchStyle`: the highlight of a speed search's match.
    pub search_match: SearchMatchStyle,
    pub text_field: TextFieldStyle,
    /// `JewelTheme.textAreaStyle`: the multi-line text field.
    pub text_area: TextAreaStyle,
    pub decorated_window: DecoratedWindowStyle,
    pub title_bar: TitleBarStyle,
    pub extras: Extras,
    /// The components' fixed texts, not in Jewel's styling dump. To translate them, see [`Theme::with_texts`].
    pub texts: Texts,
}

/// Runs `$do!(field, key)` for every field of [`Theme`] that has tokens.
macro_rules! each_token_field {
    ($do:ident) => {
        $do!(name, "theme.name");
        $do!(is_dark, "theme.is_dark");
        $do!(global_colors, "global_colors");
        $do!(global_metrics, "global_metrics");
        $do!(disabled_appearance_values, "disabled_appearance_values");
        $do!(content_color, "content_color");
        $do!(default_text_style, "default_text_style");
        $do!(editor_text_style, "editor_text_style");
        $do!(console_text_style, "console_text_style");
        $do!(typography, "typography");
        $do!(button, "button");
        $do!(split_button, "splitButton");
        $do!(icon_button, "icon_button");
        $do!(checkbox, "checkbox");
        $do!(on_off_button, "on_off_button");
        $do!(chip, "chip");
        $do!(radio_button, "radio_button");
        $do!(segmented_control, "segmented_control");
        $do!(segmented_control_button, "segmented_control_button");
        $do!(slider, "slider");
        $do!(link, "link");
        $do!(divider, "divider");
        $do!(default_banner, "default_banner");
        $do!(inline_banner, "inline_banner");
        $do!(horizontal_progress_bar, "horizontal_progress_bar");
        $do!(circular_progress, "circular_progress");
        $do!(group_header, "group_header");
        $do!(badge, "badge");
        $do!(scrollbar, "scrollbar");
        $do!(tab, "tab");
        $do!(simple_list_item, "simple_list_item");
        $do!(lazy_tree, "lazy_tree");
        $do!(combo_box, "combo_box");
        $do!(popup_container, "popup_container");
        $do!(menu, "menu");
        $do!(tooltip, "tooltip");
        $do!(got_it_tooltip, "got_it_tooltip");
        $do!(got_it_button, "got_it_button");
        $do!(search_text_field, "search_text_field");
        $do!(speed_search, "speed_search");
        $do!(search_match, "search_match");
        $do!(text_field, "text_field");
        $do!(text_area, "text_area");
        $do!(decorated_window, "decorated_window");
        $do!(title_bar, "title_bar");
    };
}

impl Tokens for Theme {
    fn visit(&self, path: &str, out: &mut dyn FnMut(String, Value)) {
        macro_rules! visit { ($field:ident, $key:literal) => { self.$field.visit(&tokens::key(path, $key), out) } }
        each_token_field!(visit);
    }
    fn change(&mut self, path: &str, change: &mut dyn FnMut(&str, TokenMut<'_>)) {
        macro_rules! change { ($field:ident, $key:literal) => { self.$field.change(&tokens::key(path, $key), change) } }
        each_token_field!(change);
    }
}

#[cfg(any(debug_assertions, test))]
type Change = std::rc::Rc<dyn Fn(&mut Theme)>;
#[cfg(any(debug_assertions, test))]
thread_local! {
    static CHANGE: std::cell::RefCell<Option<Change>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` with every built-in theme changed by `change` on this thread, to test which values the parity fixtures draw. Only in
/// debug builds, and in the tests of this crate.
#[doc(hidden)]
#[cfg(any(debug_assertions, test))]
pub fn with_changed_themes<R>(change: impl Fn(&mut Theme) + 'static, f: impl FnOnce() -> R) -> R {
    struct Before(Option<Change>);
    impl Drop for Before { fn drop(&mut self) { CHANGE.set(self.0.take()) } }
    let _before = Before(CHANGE.replace(Some(std::rc::Rc::new(change))));
    f()
}

#[cfg_attr(not(any(debug_assertions, test)), allow(unused_mut))]
fn changed(mut theme: Theme) -> Theme {
    #[cfg(any(debug_assertions, test))]
    if let Some(change) = CHANGE.with_borrow(Clone::clone) { change(&mut theme) }
    theme
}

impl Theme {
    /// Jewel's light theme, with the dark header of `TitleBarStyle.light()`.
    pub fn light() -> Theme { changed(Theme::int_ui_light()) }

    fn int_ui_light() -> Theme {
        let p = &palette::LIGHT;
        let global_colors = GlobalColors::light(p);
        let skeleton = SkeletonStyle::from_borders(&global_colors.borders);
        // The split buttons' button styles are these, so the two can't drift apart.
        let button = ButtonStyles::light(p);
        Theme {
            generation: Theme::LIGHT_GENERATION,
            name: "IntUI Light", is_dark: false, palette: p,
            content_color: global_colors.text.normal,
            global_colors,
            global_metrics: GlobalMetrics::defaults(),
            disabled_appearance_values: DisabledAppearanceValues::light(),
            default_text_style: DEFAULT_TEXT_STYLE, editor_text_style: EDITOR_TEXT_STYLE, console_text_style: EDITOR_TEXT_STYLE,
            typography: Typography::defaults(),
            split_button: SplitButtonStyles::light(p, &button),
            button,
            icon_button: IconButtonStyle::light(p),
            checkbox: CheckboxStyle::light(p),
            on_off_button: OnOffButtonStyle::int_ui(),
            chip: ChipStyle::light(p),
            radio_button: RadioButtonStyle::light(p),
            segmented_control: SegmentedControlStyle::light(p),
            segmented_control_button: SegmentedControlButtonStyle::light(p),
            slider: SliderStyle::light(p),
            link: LinkStyle::light(p),
            divider: DividerStyle::light(p),
            default_banner: BannerStyles::light(p),
            inline_banner: BannerStyles::light(p),
            horizontal_progress_bar: HorizontalProgressBarStyle::light(p),
            circular_progress: CircularProgressStyle::light(p),
            group_header: GroupHeaderStyle::light(p),
            badge: BadgeStyles::light(p),
            scrollbar: ScrollbarStyles::light(p),
            tab: TabStyles::light(p),
            simple_list_item: SimpleListItemStyle::light(p),
            lazy_tree: LazyTreeStyle::light(p),
            combo_box: ComboBoxStyle::light(p),
            popup_container: PopupContainerStyle::light(p),
            native_popup_border: native_popup::NativePopupBorder::light(),
            tooltip: TooltipStyle::light(p),
            got_it_tooltip: GotItTooltipStyle::light(p),
            got_it_button: got_it::got_it_button_light(p),
            menu: MenuStyle::light(p),
            search_text_field: SearchTextFieldStyle::light(p),
            speed_search: SpeedSearchStyle::light(p),
            search_match: SearchMatchStyle::light(p),
            text_field: TextFieldStyle::light(p),
            text_area: TextAreaStyle::light(p),
            decorated_window: DecoratedWindowStyle::light(),
            title_bar: TitleBarStyle::light(p),
            extras: Extras {
                text_selection_background: compose_selection(),
                skeleton,
            },
            texts: Texts::ENGLISH,
        }
    }

    /// Jewel's light theme with `TitleBarStyle.lightWithLightHeader()`.
    pub fn light_with_light_header() -> Theme {
        changed(Theme { generation: Theme::LIGHT_HEADER_GENERATION, title_bar: TitleBarStyle::light_with_light_header(&palette::LIGHT), ..Theme::int_ui_light() })
    }

    /// Jewel's dark theme.
    pub fn dark() -> Theme { changed(Theme::int_ui_dark()) }

    fn int_ui_dark() -> Theme {
        let p = &palette::DARK;
        let global_colors = GlobalColors::dark(p);
        let skeleton = SkeletonStyle::from_borders(&global_colors.borders);
        // The split buttons' button styles are these, so the two can't drift apart.
        let button = ButtonStyles::dark(p);
        Theme {
            generation: Theme::DARK_GENERATION,
            name: "IntUI Dark", is_dark: true, palette: p,
            content_color: global_colors.text.normal,
            global_colors,
            global_metrics: GlobalMetrics::defaults(),
            disabled_appearance_values: DisabledAppearanceValues::dark(),
            default_text_style: DEFAULT_TEXT_STYLE, editor_text_style: EDITOR_TEXT_STYLE, console_text_style: EDITOR_TEXT_STYLE,
            typography: Typography::defaults(),
            split_button: SplitButtonStyles::dark(p, &button),
            button,
            icon_button: IconButtonStyle::dark(p),
            checkbox: CheckboxStyle::dark(p),
            on_off_button: OnOffButtonStyle::int_ui(),
            chip: ChipStyle::dark(p),
            radio_button: RadioButtonStyle::dark(p),
            segmented_control: SegmentedControlStyle::dark(p),
            segmented_control_button: SegmentedControlButtonStyle::dark(p),
            slider: SliderStyle::dark(p),
            link: LinkStyle::dark(p),
            divider: DividerStyle::dark(p),
            default_banner: BannerStyles::dark(p),
            inline_banner: BannerStyles::dark(p),
            horizontal_progress_bar: HorizontalProgressBarStyle::dark(p),
            circular_progress: CircularProgressStyle::dark(p),
            group_header: GroupHeaderStyle::dark(p),
            badge: BadgeStyles::dark(p),
            scrollbar: ScrollbarStyles::dark(p),
            tab: TabStyles::dark(p),
            simple_list_item: SimpleListItemStyle::dark(p),
            lazy_tree: LazyTreeStyle::dark(p),
            combo_box: ComboBoxStyle::dark(p),
            popup_container: PopupContainerStyle::dark(p),
            native_popup_border: native_popup::NativePopupBorder::dark(),
            tooltip: TooltipStyle::dark(p),
            got_it_tooltip: GotItTooltipStyle::dark(p),
            got_it_button: got_it::got_it_button_dark(p),
            menu: MenuStyle::dark(p),
            search_text_field: SearchTextFieldStyle::dark(p),
            speed_search: SpeedSearchStyle::dark(p),
            search_match: SearchMatchStyle::dark(p),
            text_field: TextFieldStyle::dark(p),
            text_area: TextAreaStyle::dark(p),
            decorated_window: DecoratedWindowStyle::dark(),
            title_bar: TitleBarStyle::dark(p),
            extras: Extras {
                text_selection_background: compose_selection(),
                skeleton,
            },
            texts: Texts::ENGLISH,
        }
    }

    const LIGHT_GENERATION: u64 = 1;
    const LIGHT_HEADER_GENERATION: u64 = 2;
    const DARK_GENERATION: u64 = 3;

    /// Gives this theme a new [`Theme::generation`], unique in the process. Call it after
    /// changing any value, so memoized subtrees that show the theme build again.
    pub fn touch(&mut self) {
        // Above the built-in themes' fixed generations.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 32);
        self.generation = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// This theme with the components' fixed texts in another language. A theme that replaces this one has English texts again, so
    /// give them to each theme that the app builds:
    ///
    /// ```
    /// use ruwel::theme::{Texts, Theme};
    /// fn theme(dark: bool) -> Theme {
    ///     let italian = Texts { cut: "Taglia".into(), copy: "Copia".into(), ..Texts::default() };
    ///     if dark { Theme::dark() } else { Theme::light() }.with_texts(italian)
    /// }
    /// assert_eq!(theme(true).texts, theme(false).texts);
    /// ```
    ///
    /// The same theme with the same texts has the same [`Theme::generation`], so a view may call this in every frame.
    pub fn with_texts(mut self, texts: Texts) -> Theme {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        (self.generation, &texts).hash(&mut hash);
        // The top bit keeps it apart from the built-in themes' generations and the ones of `touch`.
        self.generation = hash.finish() | 1 << 63;
        self.texts = texts;
        self
    }

    /// The themes the styling dump covers, by the dump's theme id.
    pub const VARIANTS: [Variant; 3] =
        [("light", Theme::light), ("dark", Theme::dark), ("light_header", Theme::light_with_light_header)];

    /// The theme for a dump theme id: `light`, `dark` or `light_header`.
    pub fn variant(id: &str) -> Option<Theme> { Theme::VARIANTS.iter().find(|(v, _)| *v == id).map(|(_, f)| f()) }

    /// Every token with its dump key, sorted by key.
    pub fn tokens(&self) -> std::collections::BTreeMap<String, Value> { tokens::flatten(self) }

    /// Calls `change` with the dump key and the value of every token, to change many of them at once, then gives the theme a new
    /// [`Theme::generation`]. For a value or two, set the field and call [`Theme::touch`].
    ///
    /// ```
    /// use ruwel::theme::{Theme, TokenMut};
    /// let mut t = Theme::light();
    /// let (blue, teal) = (t.palette.blue(4), t.palette.teal(4));
    /// t.change_tokens(|_, token| match token {
    ///     TokenMut::Color(c) | TokenMut::OptionalColor(Some(c)) if *c == blue => *c = teal,
    ///     _ => {}
    /// });
    /// assert_eq!(t.button.default.colors.background, Some(teal));
    /// ```
    pub fn change_tokens(&mut self, mut change: impl FnMut(&str, TokenMut<'_>)) {
        self.change("", &mut change);
        self.touch();
    }

    /// The default text style, as Rune draws it.
    pub fn body(&self) -> rune::TextStyle { self.default_text_style.to_rune() }
}

/// Only the generation: it names the values, and floats cannot be hashed. Equal themes have
/// equal generations, so equal themes hash the same.
impl std::hash::Hash for Theme {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) { self.generation.hash(h) }
}

impl Default for Theme {
    fn default() -> Theme { Theme::light() }
}

#[cfg(test)]
mod generation_tests {
    use super::*;
    use std::hash::{BuildHasher, RandomState};

    #[test]
    fn each_built_in_theme_has_its_own_fixed_generation() {
        let hash = RandomState::new();
        let all: Vec<Theme> = Theme::VARIANTS.iter().map(|(_, f)| f()).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] { assert_ne!(a.generation, b.generation, "{} and {}", a.name, b.name); }
        }
        for (_, f) in Theme::VARIANTS {
            assert_eq!(f(), f(), "building a theme again gives an equal theme");
            assert_eq!(hash.hash_one(f()), hash.hash_one(f()));
        }
    }

    #[test]
    fn touch_gives_a_new_generation_and_hash() {
        let hash = RandomState::new();
        let mut t = Theme::light();
        t.button.default.colors.background_hovered = Some(t.palette.blue(5));
        let before = (t.generation, hash.hash_one(&t));
        t.touch();
        assert_ne!(t.generation, before.0);
        assert_ne!(hash.hash_one(&t), before.1);
        let mut u = t.clone();
        u.touch();
        assert_ne!(u.generation, t.generation, "every touch is unique");
    }
}
