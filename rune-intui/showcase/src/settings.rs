//! The showcase's Settings page (#411): the settings dialog of a pretend app. Jewel has no settings dialog. The web build and
//! hot reload have `settings_missing.rs` in its place.
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, ScrollKeys, Theme, button::button_tx, text_field::TextArea, wrapping::wrapping_text};
use ruwel_app::settings::{self, OwnPage, PageUi, Settings};
use ruwel_app_core::{flags::{Flag, Flags, Info, Sources}, settings::{Page, PageOption, Pages}};
use rune::{Cx, El, TextEdit, Tx, col, row, text};

const DENSITY: Flag<str> = Flag::choice("look.density", "Comfortable", &["Comfortable", "Compact"]).title("Lists")
    .description("How much space there is between the lines of a list.");
const ANIMATIONS: Flag<bool> = Flag::bool("look.animations", true).title("Animations").description("Lists and dialogs move when they open and close.");
const RENDERER: Flag<str> = Flag::choice("look.renderer", "Automatic", &["Automatic", "Graphics card", "Processor"]).title("Draw with").needs_restart();
const WRAP: Flag<bool> = Flag::bool("editor.wrap", true).title("Wrap long lines").description("Text that is wider than the window continues on the next row.");
const SPELLING: Flag<bool> = Flag::bool("editor.spelling", true).title("Check the spelling");
const FONT: Flag<str> = Flag::choice("editor.font.name", "Inter", &["Inter", "JetBrains Mono"]).title("Font");
const SIZE: Flag<i64> = Flag::integer("editor.font.size", 13, 8, 40).title("Size").description("The height of the text, in points.");
const TAB: Flag<i64> = Flag::integer("editor.tabs.size", 4, 1, 16).title("Tab size").description("How many spaces a tab is as wide as.");
const SPACES: Flag<bool> = Flag::bool("editor.tabs.spaces", false).title("The Tab key writes spaces");
const SYNC: Flag<bool> = Flag::bool("sync.enabled", true).title("Sync notes").description("Sends each change to the server, and gets the changes of the other computers.");
const SERVER: Flag<str> = Flag::text("sync.server", "https://notes.example.com").title("Server");
const INTERVAL: Flag<i64> = Flag::integer("sync.interval", 30, 5, 3600).title("Check every").description("The seconds between two checks. A short time uses more of the battery.");
const FLAGS: &[Info] = &[
    DENSITY.info(), ANIMATIONS.info(), RENDERER.info(), WRAP.info(), SPELLING.info(), FONT.info(), SIZE.info(), TAB.info(), SPACES.info(), SYNC.info(), SERVER.info(), INTERVAL.info(),
];
/// The page with state of its own, which is not a flag.
const SIGNATURE: &str = "signature";

fn pages() -> Pages {
    Pages::new([
        Page::new("look", "Appearance").keywords("look theme").option(DENSITY.info()).option(ANIMATIONS.info()).option(RENDERER.info()),
        Page::new("editor", "Editor").option(WRAP.info()).option(SPELLING.info()),
        Page::new("editor.font", "Font").parent("editor").option(FONT.info()).option(SIZE.info()),
        Page::new("editor.tabs", "Tabs").parent("editor").option(PageOption::from(TAB.info()).keywords("indent")).option(SPACES.info()),
        Page::new("sync", "Sync").option(SYNC.info()).option(SERVER.info()).option(INTERVAL.info()),
        Page::new(SIGNATURE, "Signature").option(PageOption::new(SIGNATURE, "The text under each shared note")),
    ])
}

/// What the page keeps: the dialog, and the signature with the text that the user edits.
pub struct SettingsPage<S> { dialog: Settings<S>, saved: String, signature: TextEdit }

/// An app with the page.
pub trait HasSettingsPage: HasIx + HasScrolls + Sized + 'static {
    fn settings_page(&self) -> &SettingsPage<Self>;
    fn settings_page_mut(&mut self) -> &mut SettingsPage<Self>;
}

impl<S: HasSettingsPage> Default for SettingsPage<S> {
    fn default() -> Self {
        let own = OwnPage {
            is_changed: |s: &S| { let page = s.settings_page(); page.signature.text != page.saved },
            apply: |s| { let page = s.settings_page_mut(); page.saved = page.signature.text.clone(); Ok(()) },
            reset: |s| { let page = s.settings_page_mut(); page.signature.replace_text(page.saved.clone()) },
        };
        // The changes last until the showcase ends.
        Self { dialog: Settings::new(Flags::load(FLAGS, Sources::default()).0, pages()).own_page(SIGNATURE, own), saved: "Sent from Notes".to_owned(), signature: TextEdit::default() }
    }
}

/// Opens the dialog for a picture, with a search and a page with a change.
pub fn sample<S: HasSettingsPage>(s: &mut S) {
    settings::open_with_search(s, "text", dialog_mut);
    s.settings_page_mut().signature.replace_text("Sent from my notes");
}

fn dialog<S: HasSettingsPage>(s: &S) -> &Settings<S> { &s.settings_page().dialog }
fn dialog_mut<S: HasSettingsPage>(s: &mut S) -> &mut Settings<S> { &mut s.settings_page_mut().dialog }

pub fn page<S: HasSettingsPage>(s: &S, t: &Theme) -> El {
    let caption = |label: String| text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap();
    let on = |on| if on { "on" } else { "off" };
    let (page, flags) = (s.settings_page(), &dialog(s).flags);
    let used = format!(
        "The app uses now: lists {}, animations {}, drawn with {}, lines wrap {}, spelling {}, {} {}, tab {} {}, sync {} with {} every {} s, signature \"{}\".",
        DENSITY.get(flags), on(ANIMATIONS.get(flags)), RENDERER.get(flags), on(WRAP.get(flags)), on(SPELLING.get(flags)), FONT.get(flags), SIZE.get(flags), TAB.get(flags),
        if SPACES.get(flags) { "as spaces" } else { "as a tab" }, on(SYNC.get(flags)), SERVER.get(flags), INTERVAL.get(flags), page.saved,
    );
    col().w_full().gap(12.0).items_start()
        .child(caption("The settings of a pretend app. Nothing changes before Apply or OK.".to_owned()))
        .child(row().gap(8.0)
            .child(button_tx(s, t, "st_open", "Settings…", ButtonKind::Default, true, |s: &mut S, _: &mut Tx| settings::open(s, dialog_mut)))
            .child(button_tx(s, t, "st_find", "Find the Tab Size…", ButtonKind::Outlined, true, |s: &mut S, _: &mut Tx| settings::open_with_search(s, "tab size", dialog_mut))))
        .child(caption(used).key("st_used"))
}

/// The dialog and its lists, while it is open.
pub fn popup<S: HasSettingsPage>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons) -> Vec<El> {
    let page = |ui: &PageUi<S>, id: &str| if id == SIGNATURE { signature(ui) } else { ui.options(id) };
    let dialog = settings::settings_dialog(s, cx, t, icons, dialog, dialog_mut, page);
    dialog.into_iter().chain(settings::settings_popups(s, cx, t, self::dialog, dialog_mut, Vec::new)).collect()
}

fn signature<S: HasSettingsPage>(ui: &PageUi<S>) -> El {
    let (s, cx, t) = (ui.state(), ui.cx(), ui.theme());
    let keys = ScrollKeys { container: "st_signature".into(), content: "st_signature.content".into(), scrollbar: "st_signature.scrollbar".into() };
    let area = TextArea::new(keys).label("Signature").on_edit(|s: &mut S| &mut s.settings_page_mut().signature).view(s, cx, t, &s.settings_page().signature);
    col().w_full().padding(16.0).child(ui.mark(SIGNATURE, col().w_full().gap(6.0)
        .child(wrapping_text(&t.default_text_style, cx.env().scale, "The text under each shared note:").color(t.content_color))
        .child(area.w_full().h(120.0))))
}
