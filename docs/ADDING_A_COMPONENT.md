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

Then add one line to `Registry.kt`:

```kotlin
val FIXTURES: List<Fixture> = listOf(
    ButtonsFixture,
    CheckboxesFixture,   // new
)
```

## 2. The Rune fixture

Add `rune-intui/src/fixtures/<name>.rs` with a `State` that implements `Spec` (see
`fixtures/mod.rs`):

- `NAME`: the same name as the Jewel fixture.
- `SIZE`: the same size in points, if it is not 240 × 112.
- `SCENES`: the same scene names as the Jewel side. Here a scene forces a control's state, for
  example `force(s, "ok", Flags { hovered: true, ..Default::default() })`. A Jewel press also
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
`move`, `down`, `up`, `click` (each at a `key` or at a point `at: [x, y]`) and `key` (`Tab`,
`Space`, `Enter`). A step with `"snap": "<frame>"` is also captured as an image on both sides and
compared. See `scenarios/buttons/press_and_hover.json`.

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

The comparator (`rune-intui/src/bin/parity.rs`) still reads only the buttons fixture, with its
scene names written in the file. Until it reads the fixtures itself, a new fixture's renders and
observations are written but not compared.
