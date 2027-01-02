# Repository layout

This page says where things are in the repository. The [README](../README.md) lists the guides.

## Code

`rune-intui/` is a Cargo workspace. It has eight packages. They all build into
`rune-intui/target/`, and a plain `cargo test` or `cargo clippy` in `rune-intui/` covers them all.

- The library is the package in the folder itself.
- The showcase is `ruwel-showcase`, in `rune-intui/showcase/`. It uses only what the library makes public, and
  `ruwel-app` and `ruwel-app-core` for its Actions page and, on the desktop, its Log viewer and About pages.
- The parity harness is `ruwel-parity`, in `rune-intui/parity/`. It uses only what the library and the showcase
  make public: two fixtures draw a page or an icon of the showcase.
- `ruwel-app-core`, in `rune-intui/app-core/`, is for the parts of an app that draw nothing, such as its list of
  actions. It must not depend on Ruwel, so that any Rune app can use it. `tools/test_app_crates.py` checks this.
- `ruwel-app`, in `rune-intui/app/`, is for the parts of an app that draw with Ruwel's components. It uses the
  library and `ruwel-app-core`.
- `ruwel-test`, in `rune-intui/test/`, is the test driver for apps that use Ruwel. An app takes it as a
  dev-dependency, and so does `ruwel-app`. See [testing-apps.md](testing-apps.md).
- `ruwel-drive`, in `rune-intui/drive/`, is a program: the MCP server for an agent that drives an app. It uses neither Rune nor Ruwel.
  See [automation.md](automation.md).
- `ruwel-update`, in `rune-intui/update/`, tells an app that a new version exists, and has the program that signs the list of versions. It uses
  neither Rune nor Ruwel, and `ruwel-app` shows the result. See [updates.md](updates.md).
- `ruwel-agent-pack`, in `rune-intui/agent-pack/`, has only tests. It compiles and opens the examples of the
  agent plugin. See [AGENT_PLUGIN.md](AGENT_PLUGIN.md).

An app outside this repository needs no `setup.sh`: the library has its icons and fonts in `rune-intui/embedded/`, and
it gets the patched Rune from a fork. See "The fork" in [RUNE_PATCHES.md](RUNE_PATCHES.md).

`ruwel-app-core` has the actions ([actions.md](actions.md)), the logs ([logs.md](logs.md)), the system info
([about.md](about.md)), the data of a bug report ([report-data.md](report-data.md)), the marks on a screenshot ([bug-report.md](bug-report.md#add-a-screenshot)), the panic hook that writes crash
reports ([crash-reports.md](crash-reports.md)), the reports of a window that hangs ([freeze-reports.md](freeze-reports.md)), the background tasks ([background-tasks.md](background-tasks.md)), the memory and CPU that the app uses ([usage.md](usage.md)), the times of the frames ([profiler.md](profiler.md)), the recordings for Perfetto ([tracing.md](tracing.md)), the feature flags
([feature-flags.md](feature-flags.md)), the safe mode after failed starts ([safe-mode.md](safe-mode.md)), the pages of the settings and their search ([settings.md](settings.md)), the uploads to the app's own server and their outbox ([uploads.md](uploads.md)), and the notifications ([notifications.md](notifications.md)). `ruwel-app` has the log viewer, the About dialog, and the menus and
toolbar buttons of actions, which the same guides describe, the list of background tasks, the notification and the page after an [internal error](internal-errors.md), the memory and CPU in the status bar, the registry of the feature flags, the banner of the safe mode, the settings dialog, the balloons and the history of the notifications, and the bug report dialog ([bug-report.md](bug-report.md)). Parts that matter for security, such as `ruwel-update`, get packages of their own, so that
an app cannot include them by accident.

| Path | What it holds |
| --- | --- |
| `rune-intui/src/ruwel/` | The `ruwel` component library: one module per component, the theme (`theme/`) and the shared interaction state (`interaction.rs`) |
| `rune-intui/showcase/src/showcase/` | The showcase's pages. `showcase/src/bin/showcase.rs` is its program, and `showcase/src/lib.rs` starts it in a browser |
| `rune-intui/parity/src/fixtures/` | The Rune side of each parity fixture, run by `src/main.rs` there |
| `rune-intui/parity/src/player.rs`, `record.rs` | The scenario player, and what writes the Rune side's pictures and trees |
| `rune-intui/parity/src/tests.rs` | The Rune-side tests |
| `rune-intui/parity/src/bin/parity.rs`, `parity/src/bin/parity/` | The comparator |
| `rune-intui/parity/src/bin/popup_host_probe.rs`, `popup_touch_probe.rs` | Measure the native popups. See [POPUP_HOSTS.md](POPUP_HOSTS.md) |
| `rune-intui/src/bin/showcase_hot.rs` | The showcase for hot reload. See [HOT_RELOAD.md](HOT_RELOAD.md) |
| `rune-intui/icons.txt`, `jewel-icons.txt` | The lists of the icons that the library has built in |
| `rune-intui/embedded/` | Those icons, Jewel's fonts and the icon keys. `tools/embed_assets.py` writes the folder from the JARs that `setup.sh` fetches, and `tools/test_embed_assets.py` checks that it matches them |
| `jewel-oracle/` | The Jewel 0.45 oracle (built from source, `jewel.properties`): the fixtures (`src/main/kotlin/fixtures`), headless renders, semantics and behaviour, and the on-screen oracle (`src/main/kotlin/ring`) |
| `assets/` | Images that both sides load, such as the Got It image. See [FILE_ORIGINS.md](FILE_ORIGINS.md) |
| `plugins/ruwel/` | The Rune and Ruwel skills for coding agents, packaged as one plugin. `.agents/skills/rune` and `.agents/skills/ruwel` link to its skill folders. See [AGENT_PLUGIN.md](AGENT_PLUGIN.md) |
| `plugins/rune-evals/`, `plugins/ruwel-evals/` | The evals of the Rune and Ruwel skills. They do not ship in the plugin |

## Parity data

| Path | What it holds |
| --- | --- |
| `scenarios/<fixture>/*.json` | The shared scenarios, read by both runners |
| `scenarios/to_rune_script.py` | Turns a scenario into a script for Rune's own `--script`, for the browser fixtures' check (`rune-intui/tests/web/fixtures.mjs`) |
| `parity/allowed/` | Known differences from Jewel, with reasons and owners: `<fixture>.json` for each fixture with entries, and `shared.json` for shims and token entries. See [PARITY_HARNESS.md](PARITY_HARNESS.md) |
| `parity/allowed_lint.json` | Intentional layout-linter findings. See [LAYOUT_LINT.md](LAYOUT_LINT.md) |
| `parity/jewel_styling/` | A copy of Jewel's styling dump. `cargo test` compares Ruwel's theme tokens with it. See [THEME.md](THEME.md) |
| `parity/jewel_search/` | Jewel's speed search matches, which the Ruwel matcher is tested against |
| `parity/jewel_code/` | Code samples and the tokens that Jewel's highlighter finds in them, which the Ruwel highlighter is tested against. See [code-highlighting.md](code-highlighting.md) |
| `parity/jewel_markdown_html/` | Markdown with HTML and the blocks that Jewel makes of it, which Ruwel's reader is tested against. See [markdown.md](markdown.md) |
| `parity/jewel_markdown_spec/` | The Markdown in Jewel's own parser tests and the blocks that Jewel makes of it, which Ruwel's parser is tested against. See [markdown.md](markdown.md). Not under Apache 2.0: see its `LICENSE` |

## Scripts and tools

| Path | What it does |
| --- | --- |
| `setup.sh` | Clones Rune into `vendor/rune` at the pinned revision, applies the Rune patches and fetches the icon JARs |
| `run_parity.sh` | Runs both sides and compares them. See [PARITY_HARNESS.md](PARITY_HARNESS.md) |
| `capture_goldens.sh` | Captures the on-screen Jewel goldens twice, and fails unless both captures match |
| `hot.sh` | Runs the showcase with Rune's hot reload. See [HOT_RELOAD.md](HOT_RELOAD.md) |
| `web.sh` | Builds the showcase for the browser. See [SHOWCASE.md](SHOWCASE.md). With `--fixtures`, builds the parity fixtures that run there. See [PARITY_HARNESS.md](PARITY_HARNESS.md). With `--popups`, builds a page that checks popups. See [popups.md](popups.md) |
| `rune-*.patch` | The patches that Ruwel applies to Rune. See [RUNE_PATCHES.md](RUNE_PATCHES.md) |
| `tools/apply_rune_patches.sh` | Applies the Rune patches for `setup.sh` |
| `tools/bump_rune.py` | Moves the vendored Rune to its latest commit and opens the update PR |
| `tools/golden_cache.py` | The cache of on-screen goldens. See [GOLDEN_CACHE.md](GOLDEN_CACHE.md) |
| `tools/provenance.py` | Checks the provenance of reused Jewel outputs. See [PROVENANCE.md](PROVENANCE.md) |
| `tools/check_owners.py` | Fails when an allowed difference has a closed owner issue |
| `tools/check_complete.py` | Fails when a fixture lacks a registry entry, scenarios, a showcase page, or a docs section with an image |
| `tools/check_plugin.py` | Fails when the agent plugin's links, manifests or evals do not agree. See [AGENT_PLUGIN.md](AGENT_PLUGIN.md) |
| `tools/ring_ideal.py` | Scores focus-ring corners against the ring's exact geometry |
| `tools/package.py` | Makes the showcase's packages. See [packaging.md](packaging.md) |
| `tools/drive_smoke.py` | The end-to-end check of `ruwel-drive` ([automation.md](automation.md)) |
| `tools/updater_smoke.py` | Updates a real app from a server on the same computer ([updates.md](updates.md)) |
| `tools/hot_reload.py`, `tools/hot_smoke.py` | Hot reload support and its end-to-end check |
| `tools/focus_consent.sh`, `tools/front_app.py` | Ask before a run takes the OS focus, and fail a default run that changed the app in front |
| `ci/` | The nightly run's summary and the setup of the macOS runner. See [CI.md](CI.md) |

The Python tools have their tests next to them, as `tools/test_*.py`.

## Documents

| Path | What it holds |
| --- | --- |
| `PLAN.md` | The original plan and parity strategy |
| `AGENTS.md` | How agents work on this repository |
| `docs/` | The guides listed in the README |
| `docs/JEWEL_FINDINGS.md`, `docs/jewel-findings/` | Bugs and test gaps found in Jewel itself |
| `docs/FINDING-*.md` | Findings written for co-review |
| `docs/img/`, `docs/media/`, `docs/scripts/` | Screenshots, recordings and the scripts that make them |
