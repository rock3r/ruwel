//! The showcase's Registry page (#397): the flags of a pretend app. Jewel has no registry. The web build and hot reload have
//! `registry_missing.rs` in its place.
use ruwel::{HasIx, HasScrolls, Icons, Theme};
use ruwel_app::registry::{self, Registry};
use ruwel_app_core::{crash::crash_dir, flags::{Flag, Flags, Info, Sources, Value}};
use rune::{Cx, El, Tx, col, text};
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

/// Lets the arguments, the environment and the files of this computer change the flags. Only the program does this, not a
/// test or a picture of a scene.
pub fn read_flags() {
    if env::args().any(|arg| arg == "--snap") { return }
    let file = |name: &str| Some(crash_dir("dev.ruwel.showcase")?.with_file_name(name));
    let _ = GIVEN.set(Sources {
        arguments: env::args_os().skip(1).collect(),
        variables: env::vars_os().collect(),
        prefix: "RUWEL_SHOWCASE_".to_owned(),
        saved: file("flags"),
        overrides: file("flags-for-all"),
    });
}

pub struct RegistryPage(Registry);

impl Default for RegistryPage {
    fn default() -> Self { Self(Registry::new(Flags::load(FLAGS, GIVEN.get().cloned().unwrap_or_default()).0)) }
}

impl RegistryPage {
    /// With an argument, and changes that nothing saves.
    pub fn sample() -> Self {
        let (mut flags, _) = Flags::load(FLAGS, Sources { arguments: vec!["--flag=sync.interval=5".into()], ..Sources::default() });
        for (id, value) in [("editor.tab-size", Value::Integer(8)), ("sync.enabled", Value::Bool(false)), ("ui.renderer", Value::Text("software".into()))] { let _ = flags.set(id, value); }
        Self(Registry::new(flags))
    }

    pub fn poll(&mut self, tx: &mut Tx) -> bool { self.0.poll(tx) }
}

pub fn page<S: HasIx + HasScrolls + 'static>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, get: impl Fn(&S) -> &RegistryPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut RegistryPage + Copy + 'static) -> El {
    let caption = |label: String| text(label).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info).wrap();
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
}

pub fn popup<S: HasIx + 'static>(s: &S, cx: &Cx<S>, t: &Theme, get: impl Fn(&S) -> &RegistryPage + Copy + 'static, get_mut: impl Fn(&mut S) -> &mut RegistryPage + Copy + 'static) -> Option<El> {
    registry::registry_popup(s, cx, t, move |s: &S| &get(s).0, move |s: &mut S| &mut get_mut(s).0)
}
