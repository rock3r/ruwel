# Adding a component fixture

Each component has one fixture on each side and one scenario directory. The two sides use the same
fixture name, the same control keys and the same scene names. The buttons fixture is the example
here; copy it.

| What | Jewel side (the oracle) | Rune side (Ruwel) |
| --- | --- | --- |
| Fixture | `jewel-oracle/src/main/kotlin/fixtures/ButtonsFixture.kt` | `rune-intui/parity/src/fixtures/buttons.rs` |
| Registry (one line) | `jewel-oracle/src/main/kotlin/fixtures/Registry.kt` | `rune-intui/parity/src/fixtures/mod.rs` |
| Scenarios | `scenarios/buttons/*.json`, read by both sides | |
| Outputs | `out/jewel/buttons/`, `out/jewel_screen/buttons/` | `out/rune/buttons/` |

You do not edit `Main.kt`, `ring/OnScreenOracle.kt`, `parity/src/main.rs`, `parity/src/tests.rs` or
`run_parity.sh`. They find every fixture through the registries.

## The completeness check

`python3 tools/check_complete.py` fails when a fixture lacks one of its parts. It prints each
failure with the file path and exits with 1. The quality gate in `AGENTS.md` runs it, and so does
CI. For every fixture it requires:

1. an entry in both registries (`Registry.kt` and `fixtures/mod.rs`);
2. at least one `.json` file in `scenarios/<fixture>/`;
3. a showcase page or section that names the component, in `rune-intui/showcase/src/showcase/`;
4. a docs section whose heading names the component, in `docs/*.md`, and an image in that section
   (with its subsections) that exists. Pages about the harness, Jewel bugs and Rune patches do not
   count.

A name matches by its words. The check splits names and text into lower-case words, so `IconButton`,
`icon_button` and "Icon buttons" are the same name. The singular and the plural both match. A
fixture that is a variant of a bigger component, such as `got_it_balloon`, lists that component's
name under `aliases` in `tools/complete_allowed.json`. Do not use an alias to hide a missing part.

The same file lists what may be missing. `harness_only` holds fixtures that are not components.
`gaps` holds known missing parts. Each gap names its part (`oracle`, `rune`, `scenarios`,
`showcase`, `docs` or `image`) and an open issue, such as `"#376"`. The check fails when a gap's
part exists now, so remove the entry when you add the part. The nightly run also fails when a
gap's issue is closed.

## 1. The Jewel fixture

Add `jewel-oracle/src/main/kotlin/fixtures/<Name>Fixture.kt` with an `object` that implements
`Fixture` (see `Fixture.kt`):

- `name`: the directory name in `scenarios/` and `out/`, for example `"buttons"`.
- `width`, `height`: the window size in dp. The default is 240 × 112.
- `scenes`: the forced-state scenes. One must be `Scene("normal")`, because the semantics tree is
  dumped from it. `Scene("ok_hovered", "ok")` rests the pointer on the control with key `ok`;
  `Scene("ok_pressed", "ok", press = true)` also presses it.
- `Content()`: the Jewel controls inside `IntUiTheme`. Give every control the harness checks a
  key with `Modifier.testTag("<key>")`.
- `reset()` and `observe()`: the counters that scenarios check, such as clicks. The runner adds
  `focused` itself.
- `states`: give the fixture `override val states = ControlStates()`, and pass
  `interactionSource = states.source("<key>")` to every interactive control. The on-screen oracle
  reads these states before each capture (see "The state check" below).
  Jewel builds the items of its menus and takes no interaction source for them. The headless oracle
  reads their hover from the semantics, so a fixture with a menu needs nothing for it. An item that
  opens a submenu is not reported.

- `derivedKeys`: keys for controls you cannot tag. Some Jewel components build controls from a
  small DSL that takes no modifier, such as a banner's link actions (`action(text, onClick)`). Give
  each one a key by the tagged node it sits under, its role and its accessible name (its text, or
  its content description when it has no text):
  `DerivedKey("info_resume", parent = "banner_info", role = "button", name = "Resume")`. The
  oracle finds that node in the merged semantics tree and treats the key as its test tag: in the
  tree dump, in the focus it reports, and in the steps and scenes that name it. A key that matches
  no node, or more than one, fails the run (`DerivedKeys.kt`, #170). A node with no accessible
  name, such as a link in a text (Compose gives each `LinkAnnotation` a node with no text), is
  named by its place instead: `DerivedKey("tip_link", parent = "tip_body", role = "", name = "",
  unnamed = 0)` names the first node under `tip_body` with no role and no name.

Where Jewel's component tags a node of its own, such as `Jewel.ComboBox.Popup` on every combo box
popup or `SpeedSearchArea.Input` on every speed search input, don't copy the tag as a Rune key: a
Rune key is an element's identity and must be unique in a frame, while a test tag may repeat. Derive
the key from the component's key with `ruwel::derived_keys` (`<popup_key>.container`,
`<popup_key>.list`, `<list_key>.search_input`), and add its suffix and the tag it stands for to the
harness's table (`rune-intui/parity/src/bin/parity/jewel_tags.rs`). Only the harness knows Jewel's tags: it
reads those keys as the tags, in Rune's trees and in the keys its steps name (#494).

A node inside a scroll viewport has its bounds clipped to the viewport in both trees, to an empty
rect when it is wholly out of view (#181), so a fixture can key the rows that the viewport hides, as
the `scroll_containers` fixture does.

The pixel check judges each control at its place in the frame it compares. For a forced-state scene,
that place comes from `normal.tree.json`. For a snap of a scenario, both oracles also write the tree
of that frame, `<snap>.tree.json`, and the check uses it, because a step can move rows: a scroll, or
a tree node that opens or closes (#214). Jewel's tree gives the box; Rune's tree gives the labels and
icons inside it, as for `normal`. A control that is out of view on both sides is not judged. A
control that one side shows and the other does not, in a snap, fails as `presence` and is not
judged. When a snap's tree is missing on either side, as in outputs from older runs, the check uses
`normal.tree.json` and says so in the report (`"geometry"` of the frame) and in the log
(`GEOMETRY ...`).

A node that a derived key names by its place (`unnamed`), such as a link in a text, is left to the
tree check: the oracle lists those keys as `tree_only` in `fixture.json`, and the pixel check
reports them as `tree_only` without judging them. Jewel's node has no text, so the check couldn't
tell its glyphs from its chrome, and its glyphs are judged already, as the text of its parent. So a
link's underline, or its hover colour, shows only in its parent text's text mean.

Then add one line to `Registry.kt`:

```kotlin
val FIXTURES: List<Fixture> = listOf(
    ButtonsFixture,
    CheckboxesFixture,   // new
)
```

### Waiting for animations to end

The on-screen oracle captures a step only when the window has stopped changing. After each step it
waits 500 ms. Then it captures the window every 100 ms until two captures in a row are identical,
for up to 3 seconds. Some Jewel animations run longer than 500 ms. For example, the tab strip's
scrollbar fades out 700 ms after a scroll. Without this wait, a golden could catch such an
animation at a different point in each run. If the window still changes after 3 seconds, the
oracle keeps the last capture. The comparison of the two golden runs then reports the frame as
`UNSTABLE`.

A `wheel` step with a `snap` waits 200 ms, not 500 ms. An overlay scrollbar stays for 700 ms after
a scroll and does not change in that time, so two captures can be identical before it starts to
fade. After a wait of 500 ms, some runs captured the frame with the scrollbar and some without it.
With the shorter wait, the golden shows the scrollbar, as the headless frame does. A `wheel` step
without a `snap` waits 1200 ms, so its scrollbar is gone in the next golden.

### The state check

The on-screen oracle checks that Jewel really reached the state that a step intends before it
captures the step. A capture of the wrong state would be a wrong golden, so the check fails the
capture with `bad golden <frame>` and says which control is in the wrong state.

Each tracked control records its hover, press and focus from the interactions that Jewel emits.
The oracle reduces them as Jewel's `ButtonState` does. The code is in
`jewel-oracle/src/main/kotlin/fixtures/ControlStates.kt` and `ring/StateCheck.kt`.

| State | What the step intends |
| --- | --- |
| Hovered | The enabled controls under the pointer. A step at a `key` puts the pointer on the centre of that control, so the control must be hovered. A step at a point outside every control leaves no control hovered. |
| Pressed | After `down`, the enabled controls under the pointer. After `up` and `click`, none. After `move` or `key` with no button held, none. While the button is still held, the oracle does not check the press. |
| Focused | For a scenario step, the control that the headless oracle saw focused after the same step (`steps_<scenario>.json`). For a forced-state scene, the pressed control, because a Jewel press also focuses; for any other scene, none. |

For example, a step `{"op": "move", "key": "ok", "snap": "real_ok_hover"}` fails the capture if
the pointer did not land on `ok`, because Jewel then does not show `ok` as hovered. The tests are
in `jewel-oracle/src/test/kotlin/ring/StateCheckTest.kt`. One of them plays every buttons scenario
and scene against real Jewel, headless.

A fixture without `states`, such as the icons fixture, has no interactive controls and is not checked.

## 2. The Rune fixture

Add `rune-intui/parity/src/fixtures/<name>.rs` with a `State` that implements `Spec` (see
`fixtures/mod.rs`):

- `NAME`: the same name as the Jewel fixture.
- `SIZE`: the same size in points, if it is not 240 × 112.
- `SCENES`: the same scene names as the Jewel side. Here a scene forces a control's state, for
  example `force(s, "ok", ComponentState { hovered: true, ..Default::default() })`. A Jewel press also
  focuses, so a pressed scene sets `hovered`, `pressed` and `focused`.
- `view`: the Ruwel controls, in the same layout, with the same keys. When the root takes inert
  presses to keep focus on empty space (`.on_press(|_| {}).preserve_focus_on_press(true)`), add
  `.role("none")` so Rune does not expose the root box as an unnamed button in the accessibility
  tree.
- `observe`: the same counters, with the same field names, as the Jewel `observe`.

Unit tests for the component's behaviour can live in the same file, in a `#[cfg(test)] mod tests`.
`crate::tests::runtime::<State>()` gives a Rune `Runtime` for the fixture, and
`crate::tests::settle` runs it for half a second.

Then add one line to the `registry!` list in `fixtures/mod.rs`:

```rust
registry! {
    buttons,
    checkboxes,   // new
}
```

## 3. Scenarios

Add `scenarios/<name>/*.json`. Each file has a `name`, a `doc` and `steps`. A step is one of
`move`, `down`, `up`, `click`, `double_click` (each at a `key` or at a point `at: [x, y]`), `key` (`Tab`,
`Space`, `Enter`, the arrows, `Home`, `End`, `PageUp`, `PageDown`, `Escape` and `A`), the held-key steps `key_down`, `key_repeat` and `key_up` (see
[Held keys](#held-keys)), `wheel` (see [The wheel](#the-wheel)), `window`
(`"state": "inactive"` or `"active"`), and `clock`, which only a clocked or timed fixture takes
(see [Clocked fixtures](#clocked-fixtures) and [Timed fixtures](#timed-fixtures)). A `click` uses the primary button, or the middle one with
`"button": "middle"`, as a tab strip's middle click needs (#201). The other steps take no button,
and every runner stops on another value. A `click` or a `key` can also hold modifier keys:
`"mods": ["shift", "ctrl", "meta", "alt"]` (#207). The scenarios are written for macOS, where the
oracle runs, so `"meta"` is ⌘ and Jewel's multi-selection key there. On macOS a primary `click`
with `"ctrl"` is a secondary click, as Compose's window and Rune's make it on screen
(`isMacOsCtrlClick`), so every runner presses it with the secondary button: the oracle's
`clickButton`, Rune's `click_button` in `rune-intui/parity/src/tests.rs` and
`scenarios/to_rune_script.py` share that rule (#483). The on-screen oracle presses and
releases each modifier as a real key around the step, and lets them go also when the step fails.
Every runner stops on another name, or on `mods` in another step. A `double_click` clicks the
primary button twice, 100 ms apart, as a tree's double click needs (#212); it takes no button and
no modifiers. Two separate click steps are never a double click: every runner starts a `click` or
`double_click` at least 600 ms after the last click ended, more than Jewel's 500 ms double-click
delay. While a key from `key_down` is held, the headless oracle cannot wait without repeating the
key, so it stops on a click that would come too soon. A step with `"snap": "<frame>"` is also captured as an image
on both sides and compared. A scenario with `"screen": false` next to its `doc` is not played on
screen: its frames come from the headless oracle. Use it only when where the scenario ends depends on
the time of each frame, so that two on-screen captures differ. An example is
`scenarios/markdown_editor_preview/`: Jewel leaves a pane that is one or two pixels off where it is, so
the wheel's animation decides where the other pane stops. See `scenarios/buttons/press_and_hover.json`, and
`scenarios/buttons/inactive_window.json` for `window` steps.

Every runner takes the same key names. The Jewel oracles list them in
`jewel-oracle/src/main/kotlin/ScenarioKeys.kt`, and tests check that the on-screen oracle, Rune's
runner and `scenarios/to_rune_script.py` take each of them, and that the four runners name the same
keys. The letters `A` to `Z` type their lower-case character (#239), for a field or a speed search,
or their capital while the step holds Shift. While it holds ⌘ or Control, a letter is a shortcut and
types nothing: ⌘A selects all. On screen, a key that types a character also sends AWT's `KEY_TYPED`
event: Tab, Space, Enter, Escape, Backspace and the letters do; the arrows, the paging keys and a
letter with ⌘ or Ctrl don't.

The headless oracle sends keys to the Compose scene as a desktop window does (#233,
`SceneKeys.kt`). The scene gives a key to an open focusable popup, or else to the window's
content. When nothing takes an Escape key, the oracle turns it into a "back" event, as the window
does, and an open popup closes. Pointer steps use Compose's test input, which enters the same
input handler of the scene, so a popup also gets presses. A click outside a focusable popup reaches
what it lands on and then closes the popup, and a press outside any other popup closes it, as
Jewel's native popups do ([NATIVE_POPUPS.md](NATIVE_POPUPS.md)).

### The wheel

`{"op": "wheel", "key": "list", "dy": 3}` turns a mouse wheel three notches down over `list` (or
over a point `at: [x, y]`), and `"dx"` turns it sideways (issue #174). Notches are positive toward
the end, down or right, and negative back toward the start. A step gives one of `dx` and `dy`, not
zero and not both.

One notch scrolls 10 pt on every runner. That is how far Compose scrolls a notch of a mouse wheel
on macOS, where the oracle runs (`MacOSCocoaConfig`). A notched wheel scrolls smoothly in Compose,
and each oracle takes its observation after the scroll ends.

| Runner | Down (`dy`) | Sideways (`dx`) |
| --- | --- | --- |
| Headless Jewel oracle | `scroll(dy, ScrollWheel.Vertical)` in Compose's test input | `scroll(dx, ScrollWheel.Horizontal)` |
| On-screen Jewel oracle | An AWT `MOUSE_WHEEL` event of `dy` line units, dispatched to the window's content like the other synthetic events, so no other app sees it | The same event with the Shift flag, which Compose reads as sideways. The flag is part of the event: no key goes down. |
| Rune | `Runtime::wheel_xy` of `-10 × dy` pt, or `{"type": "wheel", "dy": …}` in a script | `-10 × dx` pt across |

Rune's delta moves the content, so a notch toward the end is negative there.

Each oracle checks the distance. A fixture with scrollable containers implements `ScrollProbe`
(`jewel-oracle/src/main/kotlin/Wheel.kt`) and lists each container's offset and largest offset. After
a wheel step, every container that moved must have moved 10 pt a notch, or to the end it reached
first. If one did not, the run stops with an error that names the container and both distances,
rather than comparing a scroll of another length with Rune's. A fixture's `observe` can add the
offsets too, so the behaviour check compares them with Rune's. `WheelTest` and the Rune runner's
`wheel` tests check both distances and the end.

### Clocked fixtures

An animation that never ends, such as an indeterminate progress bar, looks different at every
moment. The runners can compare it only at the same moment on both sides, so its fixture is
clocked (#168): `override val clocked = true` on the Jewel side and `const CLOCKED: bool = true`
on the Rune side, which also passes the frame clock to `Spec::tick`.

A clocked fixture's runs keep the animation clock paused. Its scenarios take only clock steps:
`{"op": "clock", "ms": 208}` moves the clock on by 208 ms. Any other step would move the clock by
500 ms, so every runner stops on one. Each step's `ms` must be a whole number of 16 ms frames,
because Compose's test clock draws a frame every 16 ms. An animation starts on the first frame, so
a snap shows it at the sum of the clock steps so far. A clocked fixture's forced-state scenes show
that first frame, and they can't hover or press a control.

| Runner | What the clock does |
| --- | --- |
| Headless oracle | `mainClock.autoAdvance = false`, then one frame to start the animations, then `advanceTimeBy(ms, ignoreFrameDuration = true)` for each clock step (`Clock.kt`). |
| Rune | The fixture runs at 62.5 frames a second, one frame every 16 ms, and `scenarios/to_rune_script.py` puts each snap at the sum of the clock steps. `tests/clock_frames.rs` checks the frame times in Rune's trace. |
| On-screen oracle | Runs the fixture as the headless oracle does, in a paused Compose test on a thread of its own, and draws that test's scene on the window's canvas at each snap (#247, `ring/ClockedScene.kt`). |

A Compose window's own clock can't be paused, so the on-screen oracle doesn't show a clocked
fixture's content in the window. It draws the paused test's scene instead, one pixel to one, on
the window's Skia GPU (Metal) canvas, and captures it as it captures every golden. The window's
clock keeps running for the window itself. So these goldens are the test's compositing drawn by
the GPU backend, not a Compose window of their own. `tools/golden_cache.py` records their method
as `on_screen_scene`, each snap's sidecar file says `"golden": "on_screen_scene"`, and the report's
`GOLDENS` line names it. The test draws at density 2, and the run fails unless the window's scale
is 2 too. Each hand-off between the window and the test's thread waits 30 seconds at most, so a
test that fails or hangs fails the capture instead of stopping it. The scene is a private field of
Compose's `SkikoComposeUiTest`, which `ClockedSceneTest` checks on every run of the oracle's tests.

See `scenarios/indeterminate_progress_bars/clock.json`.

A component that animates by itself, as a spinner does, also has a function that draws one given
moment, named with `_at` (`circular_progress_indicator_at`). The Rune side of a clocked fixture
draws that function at the time `Spec::tick` gives, so the picture follows the fixture's clock and
not the component's own loop (see "How spinners and indeterminate bars move" in `docs/layout.md`).

### Timed fixtures

Some behaviour waits on the clock: a tooltip shows 500 ms after the pointer comes to rest and hides
10 s later. An ordinary scenario can't say when its snap falls, because each step moves the clock
on by 500 ms on Jewel's side and 0.4 s on Rune's. Make such a fixture timed (#282):
`override val timed = true` on the Jewel side and `const TIMED: bool = true` on the Rune side. Use
a timed fixture only when a snap must fall at a set time after a step. A fixture that only needs
its animations to end needs nothing (see [Waiting for animations to end](#waiting-for-animations-to-end)),
and one that never stops animating is clocked. A fixture is clocked or timed, not both.

A timed fixture's runs keep the clock paused, as a clocked fixture's do, and its scenarios mix
clock steps with `move`, `down`, `up`, `click` and `window` steps. Each of those moves the clock two
16 ms frames: the input goes in one frame after the step's start, where Compose's mouse input
delivers it, and the second frame shows it. A clock step moves it by its own `ms`. So every step starts at the sum of the steps before it, on every side, and a
snap shows the frame at the step's end. A timed fixture's scenario takes at least one clock step,
which is how `scenarios/to_rune_script.py` knows it is timed. The other steps take time of their
own, so every runner refuses them: a `key` (its tap is held for a while), a `double_click`, a
`wheel` (its smooth scroll), the held keys, and a click with modifiers or the middle button. Two
clicks must be 600 ms apart on the clock, so put a clock step between them; a runner never waits
for them. The headless oracle checks the clock after every step and fails when a step moved it
by anything else.

```json
{"name": "show", "steps": [
  {"op": "move", "key": "tt_button", "snap": "rest"},
  {"op": "clock", "ms": 464, "snap": "before"},
  {"op": "clock", "ms": 48, "snap": "shown"}
]}
```

Here the pointer comes to rest at 16 ms, `before` shows the frame at 496 ms, 480 ms after it, and
`shown` the frame at 544 ms, after the 500 ms delay.

| Runner | What the clock does |
| --- | --- |
| Headless oracle | `mainClock.autoAdvance = false` and a first frame, as for a clocked fixture. Compose's mouse input moves the clock a frame and then delivers its events, so a pointer step's input lands one frame after its start (a `window` step waits that frame first), and one more frame shows it (`ScenarioPlayer.kt`). The oracle checks both times on every step, and `TimedStepTest` checks that a step's change shows at its end. |
| Rune | The fixture runs at 62.5 frames a second, as a clocked one. `scenarios/to_rune_script.py` puts each step's input one frame after its start and each snap's mark at its end, and Rune's in-process runner moves its clock a frame before and a frame after each step that isn't a clock step (`rune-intui/parity/src/tests.rs`). |
| On-screen oracle | A timed fixture's scenario runs in a paused test, as a clocked fixture does (`ring/ClockedScene.kt`), and the test plays every step with the headless oracle's `ScenarioPlayer`. The window gets no input: a `window` step changes the activation the content sees in the test. A popup shows in the drawing with its shadow (`TimedSceneTest`). Its goldens are `on_screen_scene`. A timed fixture's forced-state scenes have no clock step, so they show in the window as any other fixture's. |

### Held keys

Three steps hold a key down, so a scenario can test what a control does while Space or Enter is
held (issue #116):

| Step | What it does |
| --- | --- |
| `{"op": "key_down", "name": "Space"}` | The key goes down and stays down. |
| `{"op": "key_repeat", "name": "Space", "count": 3}` | The held key repeats `count` times, as the OS repeats a key that is held. |
| `{"op": "key_up", "name": "Space"}` | The key comes up. |

A key repeats only at a `key_repeat` step. Each runner checks the steps before it runs them. When
the steps do not fit together, the runner stops with an error that names the step. This happens
when a `key_up` or a `key_repeat` names a key that is not down, or when a `key_down` names a key
that is already down. It also happens when a `key` step taps a key that is held, when a `count` is
below 1, and when a key is still down at the end of the scenario. A `key_repeat` also needs its key
to be the only one held: a keyboard repeats only the last key that went down, and Compose's test
input repeated on one clock that all held keys share.

| Runner | `key_down` | `key_repeat` | `key_up` |
| --- | --- | --- | --- |
| Headless Jewel oracle | A key down sent to the Compose scene | Another key down at each repeat's time: 500 ms after the key went down, then every 50 ms | A key up |
| On-screen Jewel oracle | AWT `KEY_PRESSED` and `KEY_TYPED` | `KEY_PRESSED` and `KEY_TYPED` again, as AWT sends for a held key | `KEY_RELEASED` |
| Rune | `Runtime::key`, or `{"type": "key"}` in a script | `Runtime::repeat_key`, or `{"type": "key", "repeat": true}` | `Runtime::key_up`, or `{"type": "key-up"}` |

Until #233, the headless oracle sent keys through Compose's test input, which repeats a held key by
itself as its clock moves on. So while a key is held, the headless oracle pauses only 10 ms after
each step instead of 500 ms (`HeldKeys` in `jewel-oracle/src/main/kotlin/HeldKeys.kt`). Every event
a step sent also moved that clock on, so a scenario could take only a few steps while a key was
held: about fifteen steps before its first `key_repeat`, and one step after it. The oracle now sends
a repeat only at a `key_repeat` step. It keeps the short pause and the limits, so the timing of the
existing scenarios stays the same.

`HeldKeysTest` checks both limits, and that a held Space activates a Jewel button once.

A `window` step makes the window inactive, as when another window takes focus, or active again:

| Runner | Inactive | Active |
| --- | --- | --- |
| Headless Jewel oracle | `LocalWindowInfo.isWindowFocused` is false | It is true again |
| On-screen Jewel oracle, default | `LocalWindowInfo.isWindowFocused` is false. The real window stays inactive the whole time. | It is true again |
| On-screen Jewel oracle, `--focus-tests` | A separate helper app (`ring/FocusHelper.kt`) comes to the front | The helper quits, and the oracle asks macOS to bring it to the front again |
| Rune | `Runtime::window_focus(false)`, or `{"focus": false}` in a script | `window_focus(true)` |

### The OS focus

People use the Mac while the harness runs. **A default `./run_parity.sh` takes no OS focus**: the
app in front and its key window stay the same for the whole run (issue #97).

- The on-screen oracle runs as an accessory app (`apple.awt.UIElement`), so starting it does not
  activate it. Its windows cannot take the focus, and it never asks macOS to bring it to the front.
  They still show on top of other windows for a few seconds.
- The activation that a scenario intends reaches Compose through `LocalWindowInfo`, as in the
  headless oracle. A `window` step changes only that. Compose keeps its own focus in a window that
  never had the OS focus: `ComposeSceneMediator` accepts a focus request even when the window is not
  active. Keys go to Compose's content component, because AWT has no focus owner.
- The oracle checks itself (`NoFocusGuard` in `ring/FocusMode.kt`). Before every scenario, before
  and after every capture, and at the end, it fails with "bad golden" if one of its windows became
  active, or if macOS reports the oracle app as active or in front.
- The oracle never stays on screen after a failure (`ring/FailFast.kt`). An exception that no code
  catches ends the run with "bad golden" and exit code 2, also when Compose catches it in a window
  (Compose would otherwise show an error dialog). A window that macOS does not draw, for example
  while the person shows another desktop (Space), captures as transparent: the oracle tries the
  capture again for up to 10 seconds, then fails with "bad golden". A run that takes longer than 15 minutes also ends with "bad golden"; a whole run normally
  takes 3 to 4 minutes. To change the limit, pass `-PoracleTimeoutMinutes=N` to
  `./gradlew onScreenOracle`.
- `run_parity.sh` also checks the whole run from outside (`tools/front_app.py`). It records the
  frontmost app at the start, at every change and at the end, in `out/front_app.jsonl`, and prints
  them. The run fails if an app of the run came to the front. A change to another app is only
  noted: that is a person switching apps.
- The headless oracle (`gradlew run`) and the styling dump open no window. Rune's side of the
  harness (`--snap`, `--tree`, `--script`, `cargo test`) is headless too, and so is
  `tools/hot_smoke.py`.

**Focus tests.** Some checks need real OS focus changes. They run only with
`./run_parity.sh --focus-tests` (or `--interfere`, which includes it), and in the nightly run:

- `./gradlew onScreenTest` in `jewel-oracle` runs `WindowFocusDriverTest`. The test opens a real
  window and starts an intruder app (`ring/Intruder.kt`) three times. It checks that the window
  becomes active again each time, and that the focus owner inside the window lost the focus only
  temporarily.
- The second golden capture (run b) changes the real focus: every scenario first makes the oracle
  window active, and `window` steps bring the helper app to the front. Before each capture the
  oracle checks that the window is as active as the scenario start or the last `window` step left
  it. If a person switched to another app meanwhile, the oracle brings itself to the front again
  (`Desktop.requestForeground`), and fails with "bad golden" only when that does not work after a
  few attempts. `toFront()` alone is not enough: macOS gives the front back to the oracle only when
  the oracle was the app in front before the other app (issue #88). Run a takes no focus. The two
  runs must give identical pixels, so the goldens are the same with and without real focus.
- `--interfere` brings intruder apps to the front during run b. One comes at random times, every 2
  to 6 seconds. One comes right before and right after each snap of a scenario with a `window`
  step. The capture log `out/capture_b.log` shows each intrusion and each time the oracle took the
  front back. The goldens and the state checks must be the same as without `--interfere`. Use this
  mode after a change to `WindowFocusDriver`, `FocusHelper.kt` or the snap loop.

`--focus-tests` prints a warning first. In a terminal it asks you to type `yes`. Without a terminal
it refuses unless you pass `--yes` or set `RUWEL_FOCUS_CONSENT=1`; the nightly run passes `--yes`.
The Gradle tasks that take the focus (`onScreenTest`, `ringOnScreen`, and `onScreenOracle` with
`-PoracleFocus=real`) fail unless they get `-PfocusTests=yes`.

**Agents: never run focus tests on a shared desktop without asking.** Tell the person who uses the
Mac what you want to run and for how long, and wait for their OK. Only then pass `--yes`.

The helper must be another app. AWT reports a focus move to another window of the same app as a
permanent focus loss, and Compose then clears its focus. When the whole app goes to the back, AWT
reports a temporary loss, and Compose keeps its focus, as when a person switches to another app.
For the same reason, the oracle never calls `requestFocus()` on its window: that moves the AWT focus
away from Compose's canvas, which is also a permanent loss.

After every step both runners also observe `window_active` and, for fixtures that track their
controls, `hovered`: the enabled control under the pointer that Jewel shows hovered.

Both runners check the layout: a directory in `scenarios/` with no fixture of that name, or a
scenario file directly in `scenarios/`, is an error.

### Popups

A fixture can open a popup, such as Jewel's `PopupContainer` (issue #206). Both sides draw it as
a native popup window ([NATIVE_POPUPS.md](NATIVE_POPUPS.md), [popups.md](popups.md)). In the
headless oracle's Compose test, each open popup is a separate semantics root. The harness compares the nodes of a popup like the other nodes. The `popups`
fixture is the example: a button opens a small popup with one button inside.

**Jewel side.** Declare each popup in `popups`:

```kotlin
override val popups = listOf(oracle.PopupSpec("popup", anchor = "popup_open", shadow = PopupContainerMetrics.defaults().shadowSize.value))
```

- `key` names the popup in both trees. `anchor` is the key of the control that the popup is
  anchored to.
- `shadow` is the size of the popup's shadow in dp. Jewel draws the shadow outside the popup's box.
- `marker` is the test tag of a node inside the popup. It is needed only when a fixture declares
  more than one popup, to tell them apart.

The oracle then dumps every root. Each open popup becomes the last child of the main root: a node
with the popup's key, no role, and the popup's box in the window as its bounds. Its `popup` field
holds the anchor and the shadow. The popup's own nodes are its children, with their bounds in the
window. A popup that opens without a declaration fails the run. A fixture without popups has the
same tree as before.

Inside a popup, everything works as in the main content. A step can name a key inside the popup.
A derived key can have a tagged node inside the popup as its parent, or the popup's key itself.
Declare such a key `lazy` when the popup is closed in some frames. The reported focus also looks
inside popups. A focused node inside a popup comes first, because the popup takes the keys while
it is open, but the control that opened it keeps its focus.

**The content must fill the window.** Steps send their input through the main root, and Compose
refuses a press outside the main root's bounds. A popup can reach past content that does not fill
the window, and a step could then not reach it. So the oracle checks this for every fixture that
declares popups, in every scene and scenario, and fails the run with a message that names the
fixture and the size it found. Give the content `Modifier.fillMaxSize()`.

**Rune side.** Open the popup with `ruwel::popup::popup_layer`, which keys its panel with the
popup's key, with no role, inside the popup's native root (`rune.native_popup/<key>`, which the
comparator does not count as a control). Rune's tree then has the same shape as the oracle's tree.
Each run writes the popup as a frame of its own, listed in `<snap>.popups.json`, and the comparator
checks its rectangle and its pixels.

**Scenarios.** A popup is closed in `normal`, so open it in a scenario step and snap it.
**Forced-state scenes cannot show a popup.** A forced-state scene is judged at `normal.tree.json`,
which has no popup, so its popup would not be checked. The oracle fails the run when a
forced-state scene shows an open popup. Supporting it would need both runners to write a tree for
every forced-state scene. The oracle writes the open popups after each step to
`steps_<scenario>.popups.json`, with the focus that the window's content keeps. The on-screen
oracle reads it to aim at a popup's controls and to check their state. A focusable popup, as
Jewel's `PopupContainer` is by default, takes the pointer from the whole window: while it is open,
only the popup's controls can be hovered. It also takes the keys, but the window's content keeps
its own focus, so the control that opened the popup still shows focus. The check wants both
focuses, and no other.

**Comparison.** In each snap that shows a popup on either side, the tree check compares every node
of the popup, field by field. A popup node that only one side shows fails, in the tree check and
as `presence` in the pixel check. The pixel check judges the popup over its box grown by the
reach of its shadow: `shadow` above and at the sides, and one and a half times `shadow` below.
Jewel offsets the shadow down by half its size (`PopupShadowAndBorder.kt`). The usual
`chrome_and_text` rule applies. The popup's chrome leaves out its own keyed nodes, and also every
other keyed control under the grown box, with the usual margin, such as the button that opened
the popup. Each of those is judged on its own.

## 4. Run it

```sh
cd rune-intui && cargo test                      # the Rune scenario runner and the registry checks
cargo run --bin rune-intui -- --list-fixtures                     # the new fixture is listed
cargo run --bin rune-intui -- --fixture <name> --list-scenes      # its scenes
cargo run --bin rune-intui -- --fixture <name> --snap out.png --scene normal --scale 2
cd ../jewel-oracle && ./gradlew -q run --args="$PWD/../out/jewel $PWD/../scenarios <name>"
```

The last argument of the Gradle `run` is optional: without it the oracle runs every fixture.
`./run_parity.sh` (macOS with a display) runs everything except the focus tests, on-screen goldens
included, and takes no OS focus. `./run_parity.sh --focus-tests` adds the focus tests; see "The OS
focus" above, and ask the person at the desktop first. The on-screen goldens come from a cache,
so the run captures only the new fixture and the fixtures whose oracle files changed (see
[GOLDEN_CACHE.md](GOLDEN_CACHE.md)).

The comparator (`rune-intui/parity/src/bin/parity.rs`) compares every fixture for which the oracle wrote a
`fixture.json`. A fixture that only one side produced fails.

A keyed control that is a plain container, such as the title bar, has no role in Compose. Rune's
tree gives it the role `group`. The comparator treats these two as the same role, and no other
pair.
