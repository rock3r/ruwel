# Adding a component fixture

Each component has one fixture on each side and one scenario directory. The two sides use the same
fixture name, the same control keys and the same scene names. The buttons fixture is the example
here; copy it.

| What | Jewel side (the oracle) | Rune side (Ruwel) |
| --- | --- | --- |
| Fixture | `jewel-oracle/src/main/kotlin/fixtures/ButtonsFixture.kt` | `rune-intui/src/fixtures/buttons.rs` |
| Registry (one line) | `jewel-oracle/src/main/kotlin/fixtures/Registry.kt` | `rune-intui/src/fixtures/mod.rs` |
| Scenarios | `scenarios/buttons/*.json`, read by both sides | |
| Outputs | `out/jewel/buttons/`, `out/jewel_screen/buttons/` | `out/rune/buttons/` |

You do not edit `Main.kt`, `ring/OnScreenOracle.kt`, `src/main.rs`, `src/tests.rs` or
`run_parity.sh`. They find every fixture through the registries.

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

Then add one line to `Registry.kt`:

```kotlin
val FIXTURES: List<Fixture> = listOf(
    ButtonsFixture,
    CheckboxesFixture,   // new
)
```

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

Add `rune-intui/src/fixtures/<name>.rs` with a `State` that implements `Spec` (see
`fixtures/mod.rs`):

- `NAME`: the same name as the Jewel fixture.
- `SIZE`: the same size in points, if it is not 240 × 112.
- `SCENES`: the same scene names as the Jewel side. Here a scene forces a control's state, for
  example `force(s, "ok", ComponentState { hovered: true, ..Default::default() })`. A Jewel press also
  focuses, so a pressed scene sets `hovered`, `pressed` and `focused`.
- `view`: the Ruwel controls, in the same layout, with the same keys.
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
`move`, `down`, `up`, `click` (each at a `key` or at a point `at: [x, y]`), `key` (`Tab`,
`Space`, `Enter`) and `window` (`"state": "inactive"` or `"active"`). A step with
`"snap": "<frame>"` is also captured as an image on both sides and compared. See
`scenarios/buttons/press_and_hover.json`, and `scenarios/buttons/inactive_window.json` for
`window` steps.

A `window` step makes the window inactive, as when another window takes focus, or active again:

| Runner | Inactive | Active |
| --- | --- | --- |
| Headless Jewel oracle | `LocalWindowInfo.isWindowFocused` is false | It is true again |
| On-screen Jewel oracle | A separate helper app (`ring/FocusHelper.kt`) comes to the front | The helper quits, and the oracle asks macOS to bring it to the front again |
| Rune | `Runtime::window_focus(false)`, or `{"focus": false}` in a script | `window_focus(true)` |

On screen, every scenario first makes the oracle window active, which brings the oracle to the
front. Before each capture the oracle checks that the window is as active as the scenario start or
the last `window` step left it. If a person switched to another app meanwhile, the oracle brings
itself to the front again (`Desktop.requestForeground`), and fails with "bad golden" only when that
does not work after a few attempts. `toFront()` alone is not enough: macOS gives the front back to
the oracle only when the oracle was the app in front before the other app (issue #88).

Two checks keep this working:

- `./gradlew onScreenTest` in `jewel-oracle` runs `WindowFocusDriverTest`. The test opens a real
  window and starts an intruder app (`ring/Intruder.kt`) three times. It checks that the window
  becomes active again each time, and that the focus owner inside the window lost the focus only
  temporarily. `./run_parity.sh` runs it before the golden capture. The normal `./gradlew test`
  skips it, because it needs a display.
- `./run_parity.sh --interfere` captures the goldens while intruder apps come to the front. One comes
  at random times, every 2 to 6 seconds. One comes right before and right after each snap of a
  scenario with a `window` step. The capture logs (`out/capture_a.log`, `out/capture_b.log`) show
  each intrusion and each time the oracle took the front back. The goldens and the state checks
  must be the same as in a run without `--interfere`. Use this mode after a change to
  `WindowFocusDriver`, `FocusHelper.kt` or the snap loop.

The helper must be another app. AWT reports a focus move to another window of the same app as a
permanent focus loss, and Compose then clears its focus. When the whole app goes to the back, AWT
reports a temporary loss, and Compose keeps its focus, as when a person switches to another app.
For the same reason, the oracle never calls `requestFocus()` on its window: that moves the AWT focus
away from Compose's canvas, which is also a permanent loss.

After every step both runners also observe `window_active` and, for fixtures that track their
controls, `hovered`: the enabled control under the pointer that Jewel shows hovered.

Both runners check the layout: a directory in `scenarios/` with no fixture of that name, or a
scenario file directly in `scenarios/`, is an error.

## 4. Run it

```sh
cd rune-intui && cargo test                      # the Rune scenario runner and the registry checks
cargo run -- --list-fixtures                     # the new fixture is listed
cargo run -- --fixture <name> --list-scenes      # its scenes
cargo run -- --fixture <name> --snap out.png --scene normal --scale 2
cd ../jewel-oracle && ./gradlew -q run --args="$PWD/../out/jewel $PWD/../scenarios <name>"
```

The last argument of the Gradle `run` is optional: without it the oracle runs every fixture.
`./run_parity.sh` (macOS with a display) runs everything, on-screen goldens included.

The comparator (`rune-intui/src/bin/parity.rs`) compares every fixture for which the oracle wrote a
`fixture.json`. A fixture that only one side produced fails.

A keyed control that is a plain container, such as the title bar, has no role in Compose. Rune's
tree gives it the role `group`. The comparator treats these two as the same role, and no other
pair.
