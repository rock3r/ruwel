//! The showcase's Registry page (#397): the flags of a pretend app. Jewel has no registry. The web build and hot reload have
//! `registry_missing.rs` in its place.
use ruwel::{ButtonKind, HasIx, HasScrolls, Icons, Theme, button::button_tx, inspector::InspectorWindow, theme::AppTexts};
use ruwel_app::{registry::{self, Registry}, safe_mode::{SafeMode, safe_mode_banner}};
use ruwel_app_core::{crash::crash_dir, flags::{Flag, Flags, Info, Sources, Value}, safe_mode::{ARGUMENT, Config, Start}};
use rune::{Cx, El, Tx, col, row, text};
use std::{env, sync::OnceLock};

const WRAP: Flag<bool> = Flag::bool("editor.wrap-lines", true).group("Editor").title("Wrap long lines")
    .description("A line that is wider than the window continues on the next row.");
const TAB: Flag<i64> = Flag::integer("editor.tab-size", 4, 1, 16).group("Editor").title("Tab size")
    .description("How many spaces a tab is as wide as.");
const FONT: Flag<str> = Flag::text("editor.font", "JetBrains Mono").group("Editor").title("Font")
    .description("The name of the font for notes. When the computer doesn't have it, the app uses its own font.");
const SYNC: Flag<bool> = Flag::bool("sync.enabled", true).group("Sync").title("Sync notes")
    .description("Sends each change to the server, and gets the changes of the other computers.");
const SERVER: Flag<str> = Flag::text("sync.server", "https://notes.example.com").group("Sync").title("Server")
    .description("The address of the server that keeps the notes.");
const INTERVAL: Flag<i64> = Flag::integer("sync.interval", 30, 5, 3600).group("Sync").title("Seconds between two checks")
    .description("How often the app asks the server for changes. A short time uses more of the battery.");
const RENDERER: Flag<str> = Flag::choice("ui.renderer", "auto", &["auto", "gpu", "software"]).group("Window").title("Renderer").needs_restart()
    .description("What draws the window. Try another one if the window has wrong colours or stays empty.");
const ANIMATIONS: Flag<bool> = Flag::bool("ui.animations", true).group("Window").title("Animations")
    .description("Lists and dialogs move when they open and close.");

const FLAGS: &[Info] = &[WRAP.info(), TAB.info(), FONT.info(), SYNC.info(), SERVER.info(), INTERVAL.info(), RENDERER.info(), ANIMATIONS.info()];

static GIVEN: OnceLock<Sources> = OnceLock::new();
static START: OnceLock<Start> = OnceLock::new();

/// Lets the arguments, the environment and the files of this computer change the flags. Only the program does this, not a
/// test or a picture of a scene.
pub fn read_flags() {
    if env::args().any(|arg| arg == "--snap") { return }
    let file = |name: &str| Some(crash_dir("dev.ruwel.showcase")?.with_file_name(name));
    let mut arguments = env::args_os().skip(1).collect();
    if let Some(file) = file("starts") { START.get_or_init(|| Start::begin(Config::new(file), &mut arguments)); }
    let _ = GIVEN.set(Sources {
        arguments,
        variables: env::vars_os().collect(),
        prefix: "RUWEL_SHOWCASE_".to_owned(),
        saved: file("flags"),
        overrides: file("flags-for-all"),
    });
}

/// The inspector's own window comes back where it was, from a file beside the one of the flags.
pub fn inspector_window() -> InspectorWindow {
    crash_dir("dev.ruwel.showcase").map_or_else(InspectorWindow::default, |folder| InspectorWindow::default().remember_in(folder.with_file_name("inspector-window.json")))
}

/// The user ends the showcase, so its start did not fail.
pub fn ended() { if let Some(start) = START.get() { start.good() } }

pub struct RegistryPage(Registry, Option<SafeMode>);

impl Default for RegistryPage {
    fn default() -> Self { Self::with(GIVEN.get().cloned().unwrap_or_default(), START.get().cloned()) }
}

impl RegistryPage {
    fn with(sources: Sources, start: Option<Start>) -> Self {
        let (mut flags, _) = Flags::load(FLAGS, sources);
        if start.as_ref().is_some_and(Start::is_safe) { flags.use_defaults() }
        Self(Registry::new(flags), start.map(SafeMode::new))
    }

    /// In safe mode. It can't restart, because it has no file.
    pub fn safe_sample() -> Self {
        Self::with(Sources { arguments: vec!["--flag=editor.tab-size=8".into()], ..Sources::default() }, Some(Start::begin(Config::new(""), &mut vec![ARGUMENT.into()])))
    }

    /// With an argument, and changes that nothing saves.
    pub fn sample() -> Self {
        let (mut flags, _) = Flags::load(FLAGS, Sources { arguments: vec!["--flag=sync.interval=5".into()], ..Sources::default() });
        for (id, value) in [("editor.tab-size", Value::Integer(8)), ("sync.enabled", Value::Bool(false)), ("ui.renderer", Value::Text("software".into()))] { let _ = flags.set(id, value); }
        Self(Registry::new(flags), None)
    }

    pub fn poll(&mut self, tx: &mut Tx, app: &AppTexts) -> bool { self.0.poll(tx, app) }

    /// The showcase has a window. This is for each page.
    pub fn shown(&self) { if let Some(safe) = &self.1 { safe.start().shown() } }
}

pub fn page<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &RegistryPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut RegistryPage + Copy + 'static) -> El {
    let caption = |label: String| text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info).wrap();
    let on = |on| if on { "on" } else { "off" };
    let flags = &get(s).0.flags;
    let used = format!(
        "The app uses now: lines wrap {}, tab {}, font {}, sync {} with {} every {} s, renderer {}, animations {}.",
        on(WRAP.get(flags)), TAB.get(flags), FONT.get(flags), on(SYNC.get(flags)), SERVER.get(flags), INTERVAL.get(flags), RENDERER.get(flags), on(ANIMATIONS.get(flags)),
    );
    col().w_full().gap(12.0)
        .child(caption("The advanced settings of a pretend app. Start the showcase with --flag=editor.tab-size=2 or RUWEL_SHOWCASE_EDITOR_TAB_SIZE=2 to set one from outside.".to_owned()))
        .child(col().w_full().h(500.0).child(registry::registry(s, cx, t, icons, move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)))
        .child(caption(used).key("rg_used"))
        .children(get(s).1.as_ref().map(|safe| row().child(button_tx(s, t, "rg_safe", "Restart in Safe Mode", ButtonKind::Outlined, !safe.start().is_safe(), move |s: &mut S, tx: &mut Tx| {
            if let Some(safe) = &mut get_mut(s).1 { safe.restart(true, tx) }
        }))))
}

/// For the top of each page, in safe mode.
pub fn banner<S: HasIx + 'static>(s: &S, t: &Theme, icons: &Icons, scale: f32, get: impl Fn(&S) -> &RegistryPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut RegistryPage + Copy + 'static) -> Option<El> {
    get(s).1.as_ref()?;
    safe_mode_banner(
        s, t, icons, scale, move |s: &S| get(s).1.as_ref().expect("the banner is only there with it"),
        move |s: &mut S| get_mut(s).1.as_mut().expect("the banner is only there with it"), move |s: &mut S| get_mut(s).0.flags.reset_all(),
    )
}

pub fn popup<S: HasIx + 'static>(s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &RegistryPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut RegistryPage + Copy + 'static) -> Option<El> {
    registry::registry_popup(s, cx, t, move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)
}
