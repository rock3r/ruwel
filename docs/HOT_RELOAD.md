# Hot reload for the showcase

`./hot.sh` runs the showcase with Rune's stateful hot reload. You save an edit to a function body
under `rune-intui/src/ruwel/` or `rune-intui/showcase/src/showcase/`, and the open window shows the change in about 1.5 seconds. The
window, its state (the selected page, the click counters, the text in the fields, focus and scroll
offsets) and its icon and GPU caches stay as they were.

Hot reload is for development only. It is off in every other build: `cargo build`, `cargo test`,
`./web.sh` and `./run_parity.sh` do not compile the hot-reload crates.

## Start it

```sh
./setup.sh      # once per checkout
./hot.sh        # opens the showcase; arguments go to the showcase, for example --theme dark
```

The first run downloads Dioxus CLI (`dx`) 0.7.10 into `vendor/dx/` and checks its SHA-256. It then
builds the showcase, which took about 2 minutes on an Apple-silicon Mac with a cold cache. Later starts
take about 5 seconds. Stop it with Ctrl+C.

You need Python 3.13 or later, because Rune's `scripts/rune-dev` uses `PurePath.full_match`. You do
not need to install `dx` yourself. `hot.sh` never uses a `dx` from your `PATH`: on macOS,
Homebrew's Deno also installs a command called `dx`, and Rune needs exactly `dx` 0.7.10 to match
its `subsecond` crate.

## What patches in place, and what does not

Rune checks every saved file before it patches anything. The check compares the file with the
running version, with the bodies of free functions removed.

| You edit | What happens |
| --- | --- |
| The body of a free `fn` in `rune-intui/src/ruwel/` or `rune-intui/showcase/src/showcase/`, such as `showcase::demo`, `button` or `checkbox` | Patched in place, with the state kept. |
| A view that now panics | The window shows the view as it was at startup, against the live state. The terminal prints `rune-hot: view panicked; rendering the original view`. Your next save that fixes the panic patches in place again. |
| A `struct` or `enum`, a `const`, a `use`, a function signature, an `impl` method body (for example `ButtonColors::background_for` or `impl Default for App`), or a macro other than `format!`, `vec!`, `matches!`, `assert!`, `panic!` and a few others | Rebuilds and relaunches the showcase, in about 8 seconds. The terminal prints `restart needed: …` and then `hot.sh: that edit cannot patch in place; restarting the showcase`. The state is lost. |
| Any file outside those two folders, such as `src/lib.rs`, `src/bin/showcase_hot.rs`, `Cargo.toml` or `icons.txt` | Rebuilds and relaunches the showcase, in about 6 seconds. The state is lost. |

Two programs do the restarts. Rune's `rune-dev` restarts after an edit outside those folders. For an
edit inside them that fails the check, `rune-dev` at the pinned revision (781e2b6) only
prints the `restart needed` line and keeps the old code: its `publish` function returns when the
check fails. `hot.sh` runs `rune-dev` under `tools/hot_reload.py`, which watches for that line,
stops `rune-dev` (which stops `dx` and the showcase), and starts it again. `rune-dev` then copies
the current sources and builds incrementally.

Hot reload replaces the app's view function, so `ruwel::fonts::app` cannot wrap that function as in other builds. A
view that runs under `./hot.sh` calls `ruwel::app_view::run(s, cx, |s, cx| …)` around what it shows, as the showcase's
does. Without it, focus moves to the next control when its own control leaves, and animated images play under reduced
motion. The call can stay in other builds: inside the function that `ruwel::fonts::app` adds, `run` does nothing more.

Keep logic you want to change often in free functions. Theme token methods are `impl` methods, so
an edit to one needs a restart.

## Linux

On Linux, a body edit does not patch. The showcase starts and takes clicks, but when `dx` links the
patch, the linker stops with `R_X86_64_TPOFF32 … cannot be used with -shared`: it does not accept
thread-local variables in a patch that is a shared library. Measured on x86-64 Linux with Rune
e216ae82. To see an edit there, stop `hot.sh` and start it again. The nightly runs the smoke test only
on macOS.

## Measured on this Mac

These numbers come from one session on an Apple-silicon Mac (arm64), with the showcase built in Rune's
`rune-hot` profile.

| Step | Time |
| --- | --- |
| First build, cold cache | 122 s |
| Restart after an edit outside `src/ruwel/` | 4 to 6 s |
| Restart after an incompatible edit inside `src/ruwel/`, from saving the file to new pixels, headless | 8.0 to 8.2 s (a signature, `impl Default for App`, an `impl` method body) |
| Patch, as `dx` reports it (`Hot-patching: … took`) | 1.10 to 1.24 s, seven patches |
| From saving the file to new pixels, headless | 1.7 to 1.8 s |

State was checked headless, with the tooling below. The session clicked OK three times, patched the
"Clicked" caption, opened "Radio buttons", picked "Large", and patched that label. After each patch
the process ID and the address of the app state were unchanged, the caption read "3 times", the
"Radio buttons" page stayed selected and "Large" kept its selection and focus ring. In the native
window, the patched caption appeared without a new window and with the same process ID.

The restarts were checked headless too. Three edits inside `src/ruwel/` each restarted the
showcase with a new process ID and showed the new code: a new parameter on `times` (the caption
gained its new text), `clicks: 7` in `impl Default for App` (the caption read "7 times"), and a
swapped branch in the title bar's `background_for` (the title bar took its other colour). A body
edit right after the third restart patched in place again.

![The showcase after two patches, with the click count kept](img/hot-reload-kept-state.png)

## The automated check

`tools/hot_smoke.py` runs `./hot.sh` headless and checks the two paths end to end:

1. It taps OK three times, then changes the "Clicked" caption in `demo`, a free function. The
   check passes when the patched caption reads "Hot smoke clicked 3 times" and the process ID and
   the address of the app state have not changed.
2. It then changes `impl Default for App`, which cannot patch. The check passes when a new process
   starts and its caption reads "Hot smoke clicked 5 times".

```sh
python3 tools/hot_smoke.py     # about 20 s with a warm cache; a cold build adds about 2 minutes
```

The script edits `rune-intui/showcase/src/showcase/mod.rs` in place, because `rune-dev` watches the
checkout, and writes the original file back before it exits. It writes `hot.sh`'s output to
`out/hot-smoke.log`. It is not part of `python3 -m unittest discover -s tools`, because it needs
`dx` and a build. The nightly macOS job runs it (see [CI.md](CI.md)).

It fails when the wrapper does not restart: with `needs_restart` in `tools/hot_reload.py` changed
to return `False`, the run stopped with `FAIL: timed out after 60.0 s waiting for a restart after
the impl edit`. It also fails when the `hot` feature is missing, because `hot.sh` then exits before
the first frame.

## Check it by hand without a window

Rune's headless hot tooling renders to a PNG after each patch and after each control request:

```sh
echo '{"id":0}' > /tmp/ctl.json
./hot.sh --snap-on-patch /tmp/hot.png --hot-control /tmp/ctl.json
```

Replace `/tmp/ctl.json` with one request at a time, each with a new `id`:
`{"id":1,"tap":"ok"}` taps the element with key `ok`, `{"id":2,"step":0.5}` advances the clock by
0.5 seconds so springs settle, and `{"id":3,"quit":true}` stops. Each frame writes `/tmp/hot.png`
and the element tree to `/tmp/hot.json`, and prints a `rune-hot-pixels` line with the patch
generation and the process ID.

## How it works

Rune's hot reload uses `subsecond`, which patches only the crate that holds `main`. The `showcase`
program links two libraries: the showcase's pages and the components. So hot reload uses a program of
its own, `showcase_hot` (`rune-intui/src/bin/showcase_hot.rs`), which only the `hot` feature builds. It
compiles `src/ruwel/` and `showcase/src/showcase/` as its own modules, so both are part of the patched
crate. The modules name each other with `crate::ruwel::…` paths, which work in the libraries and in this
program.

The Log viewer, About, Actions, Bug report, Background tasks, Registry and Notifications pages are not in this program, which shows a line of text in their place. They need
`ruwel-app`, and that crate is built with the library's own `Theme`, not with this program's copy.

The copy that `rune-dev` builds must hold only the `ruwel` package, the one in `rune-intui` itself. Dioxus CLI patches the package
of the edited file and every workspace member that depends on it. It stops with "Missing rustc args for
replay" for a member that it has not built. So `rune-intui/Cargo.toml` names each member in
`exclude` too. Cargo ignores that, because `members` wins, and `rune-dev` leaves the package out of its
copy. Add a new member to both lists; `tools/test_hot_reload.py` checks it.

`rune-dev` builds a copy of the crate and its Cargo path dependencies under
`~/.cache/rune-dev/`. The icons JAR and `assets/` are not Cargo dependencies, so the copy has no
`../vendor` and no `../assets`. `hot.sh` sets two variables to the files in this checkout:

| Variable | File | Read by |
| --- | --- | --- |
| `RUWEL_ICONS_JAR` | `vendor/icons/icons-263.7307.200.jar` | `Icons::new`, to open the JAR at run time |
| `RUWEL_GOT_IT_IMAGE` | `assets/got_it_image.png` | `build.rs`, for the Got It page |

An empty variable counts as not set. Other builds do not set them and use the paths relative to the
crate.

The copy is outside this repository. This does not matter for Cargo: Rune no longer vendors crates
that an app must patch, and the repository has no `.cargo/config.toml` and no `[patch]` table, so the
copy resolves the same crates as a build in the repository. `tools/hot_reload.py` only watches
`rune-dev`'s output and restarts it after an edit that cannot patch in place. It does not change any
Cargo command. `tools/test_hot_reload.py` checks that a copy laid out as `rune-dev` lays it out
resolves to the same `Cargo.lock` as `rune-intui` (measured: the test passes on this checkout).

Before Rune 8d5f8571, Rune vendored crates such as `winit` and `parley_engine`, and the wrapper
passed the repository's `.cargo/config.toml` to every Cargo command with `--config`. That is gone.

The nightly CI run checks that `cargo check --bin showcase_hot --features hot` still builds (see
[CI.md](CI.md)).
