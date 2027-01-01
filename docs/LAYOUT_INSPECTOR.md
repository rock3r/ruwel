# Layout inspector

`rune-intui/src/ruwel/inspector.rs` inspects a live Ruwel tree in place. Hold `Ctrl+Alt`
(`Control+Option` on macOS) and click any control, or press `F12` (`Ctrl+Shift+I` / `Cmd+Option+I`),
to open an Int UI tool window next to the app, below it, or in a separate OS window.

When closed and not picking, `inspector::wrap` returns the app's root `El` untouched. No wrapper
box, event handler, or metadata allocation runs, so tree and pixel parity tests see the exact same
output (`closed_inspector_leaves_tree_and_rects_identical`).

| Dark (`DefaultButton #ok`, Box Model & Layout) | Light (`TriStateCheckbox #cb_all`, State & Paint) |
| --- | --- |
| ![Buttons page with DefaultButton #ok selected in Dark theme](img/inspector-spike-box-dark.png) | ![Checkboxes page with TriStateCheckbox #cb_all inspected in Light theme](img/inspector-spike-state-light.png) |

| Open cascading submenu (`#sc_edit_find_text`) | Bottom-docked lint audit (`:lint`) |
| --- | --- |
| ![Menus page with cascading Find submenu kept open during Ctrl+Alt+Click](img/inspector-spike-popup-dark.png) | ![Bottom-docked inspector filtered to :lint problems](img/inspector-spike-lint-dark.png) |

## Opening and gating

Whether the inspector exists depends on the build. One function, `inspector::inspector_enabled`,
makes the decision from five inputs: the build kind, the `inspector` Cargo feature, the app's
opt-in, the `--inspector` flag and `RUWEL_INSPECTOR`.

| Build | How to have the inspector |
| --- | --- |
| Debug | Always available. Nothing to do. |
| Release, with the feature | Build with `--features inspector`. |
| Release, with the app's choice | Call `inspector::enable_in_release()` once at start-up, before `attach`. |
| Release, with neither | No inspector. `--inspector` and `RUWEL_INSPECTOR=1` do nothing. |

When the inspector is available, the flag and the variable below change how it starts:

| Input | Effect |
| --- | --- |
| `Ctrl+Alt+Click` (`Control+Option+Click`) | Picks the control under the pointer without activating it or closing open popups, opens the tool window, and scrolls the tree to the picked row. |
| `F12` or `Ctrl+Shift+I` (`Cmd+Option+I`) | Opens or hides the inspector. |
| `Ctrl+Shift+C` (`Cmd+Shift+C`) | While the inspector is open, toggles persistent pick mode (same as the header Locate button). `Escape` cancels it, and closes the More menu, before the app sees the key: with a modal of the app open, the first `Escape` cancels pick mode and the modal stays open. While it is closed, the key goes to the app. |
| `--inspector` | Starts the app with the inspector open. |
| `--inspect <key-or-path>` | Starts the app with `<key-or-path>` selected and revealed. |
| `RUWEL_INSPECTOR=1` / `RUWEL_INSPECTOR=0` | `0` turns the inspector off. `1` keeps it on. It works only when the inspector is available, so it cannot turn the inspector on in a release build that has not opted in. |

An app can remap or turn off each of these shortcuts with `Inspector::shortcuts`, an
`InspectorShortcuts` (#553). Each list holds `rune::Chord`s, and an empty list turns that shortcut
off; `click_pick` holds the modifiers of the click that picks, or `None` to turn it off:

```rust
state.inspector_mut().shortcuts = InspectorShortcuts {
    toggle: vec![Chord::parse("mod+alt+d").unwrap()],
    pick: vec![],
    ..InspectorShortcuts::default()
};
```

## The inspector's own window

"Window" in the menu moves the inspector to its own window. `attach_with` says how this window behaves:

```rust
use ruwel::inspector::{self, InspectorWindow};

let window = InspectorWindow::default().remember_in(state_folder.join("inspector-window.json"));
inspector::attach_with(spec, |s| s.dark, window).run();
```

![The showcase and the inspector in its own window. The menu of the inspector has "Follow App Window".](img/inspector-window.png)

- `remember_in` keeps the place and the size of the window, for the next start of the app. If the screen of that place is gone, the
  window opens where a new window would, with the same size.
- "Follow App Window" in the menu makes the window move with the window of the app. If the user moves the inspector, it keeps the
  new distance. It is off at first; `follow(true)` turns it on. With a file, the choice of the user stays too.
- `attach` alone does neither, until the user turns "Follow App Window" on.

On Wayland no app can know or choose where its windows are. So there the window only keeps its size, and the menu has no
"Follow App Window".

`attach` uses `App::on_placement`. An app that sets its own after `attach` must also call `inspector().app_window_placed(&placement)`
there.

## The components of your app

Ruwel's components tell the inspector their name, the line that made them, and what they were made with. A component of your app
does the same with one call:

```rust
#[track_caller]
fn guest_row(app: &Guests, theme: &Theme, i: usize) -> El {
    let person = &app.people[i];
    let key = format!("guest{i}");
    inspector::component(&key, "GuestRow", || vec![("name", person.name.to_owned()), ("invited", person.invited.to_string())]);
    row().key(key) // …
}
```

- The element needs a key, and the call takes the same one.
- **`#[track_caller]` on your function** gives the line that called it. Without it, the inspector shows the line of `inspector::component`.
- While the inspector collects nothing, the call costs one check, and the closure doesn't run.

![The inspector with a component of the app. It has the name GuestRow, its properties, and the line that made it.](img/inspector-own-component.png)

`rune-intui/test/examples/inspected.rs` is the whole app. `cargo run -p ruwel-test --example inspected` opens it, and with
`-- --watch` it prints each change as a line of JSON.

## Animations

The clock button in the header shows the animations in place of the tree.

![An animation in the showcase is recorded, played again, and slowed down.](img/inspector-animations.webp)

1. Click **Record Animations**, and use the app.
2. Click **Stop Recording**. The list has each value that moved: which element, which property, when, and for how long.
3. Select one. The chart shows its curve, and the lines below it show the first and the last value.
4. Drag the slider, or click **Play**. The panel shows the value at that time, and a blue box in the app shows where the element was.

The recording has the place, the size, the opacity, the scale, the corner radius, and the colors of the fill, the border and the text.

**Speed** slows the animations of the app down, or holds them where they are. A closed inspector always leaves the app at full speed.
The recording has the times at full speed, so you can record in slow motion too.

| To know | |
| --- | --- |
| What counts | A value that changes in at least two frames, with less than a quarter of a second between them. A jump in one frame doesn't count. A value that the user drags does. |
| The place | It is the place inside the parent. The children of a moving element don't count as moving. |
| Boxes around it | A box that has no key, and that only grows with an element inside it, isn't in the list. |
| The blue box | It shows while the element is in the window. For an element that is gone, it shows only during **Play**. |
| Play and the slider | They move the recording. The app itself stays as it is, since Rune can't move an animation back. |
| The curve | It is what was measured, frame by frame. Rune doesn't tell which easing or spring an animation has. |
| Animations that the app moves itself, in its poll hook | They are recorded, but **Speed** doesn't slow them. `AnimatedSectionState` is one. Record these at 100%. |
| Scrolling | It isn't recorded, and it keeps its speed. |
| The end | A recording stops by itself after 200,000 values. |

A test or an agent has the same recording:

```rust
let bridge = state.inspector().bridge.clone();
bridge.start_recording_animations();
// Use the app.
let recording = bridge.stop_recording_animations();
for animation in &recording.animations {
    println!("{} {}: {:.0} ms", animation.element, animation.property.name(), animation.duration() * 1000.0);
}
println!("{}", recording.to_json());
```

`animation.at(time)` gives the value and the place at a time of the recording. As for the rest of the data, the inspector must be
open, or `collect` must be on.

## Show a control in another state

Select a control. Under **State**, **Show as** gives it another look: **Hovered**, **Pressed**, **Focused** or **Disabled**. You can
combine them. So you can look at a hovered button while the pointer is somewhere else.

![A button in the showcase shows as hovered, pressed, focused and disabled.](img/inspector-states.webp)

- Only the look changes. A button that shows as disabled still does its job.
- One control at a time has another look. It keeps it until you turn it off, choose this for another control, or close the inspector.
- **Selected** and **Active** stay as they are, because they come from the app and from its window.
- **Show as** is there only for controls that take their look from Ruwel's `Ix::state`. The rows of lists and trees don't.
- The frame around the selected element is away while that element has another look.

To see how a control of your own gets to a state, start an [animation recording](#animations) first. A Ruwel button changes its look in
one frame, as in Jewel, so there is nothing to record.

A test does the same with `inspector.hold(Some((key.into(), ComponentState { hovered: true, ..Default::default() })))`.

## The same data for a test or an agent

All that the panel shows is also there as data, as values in Rust or as JSON. The panel draws its rows from the same function,
so the two can't differ.

**Turn it on.** The data comes while the inspector is open. To have it without the panel, set `collect`. It adds no element to the app:

```rust
state.inspector_mut().collect = true;
```

As for the panel, the app must use `HasInspector`, `inspector::wrap` and `inspector::attach`, and the inspector must be available
in the build.

**Read it.** `Inspector::bridge` has the last frame, and a clone of it works on each thread:

```rust
use ruwel::inspector::Query;

let snapshot = bridge.snapshot();
let frame = snapshot.to_json();
for button in snapshot.query(&Query::role("button")) {
    println!("{}", snapshot.node_json(button));
}
```

| To find | Use |
| --- | --- |
| One element by its key or path | `snapshot.find("save")` |
| By the whole key, or the whole role | `Query::key`, `Query::role` |
| By a part of the text or of the accessible name | `Query::text` |
| By what the filter of the panel takes, such as `:lint` or `:focused` | `Query::filter` |

The parts of a `Query` can be set together. Then each must fit.

- `to_json` has the frame: its size, the focused key, the number of problems, and each element in short.
- `node_json` has all about one element: the place in the code, its parent and children, layout, state, properties, paint, text,
  accessibility and problems. `sections` has the rows of the panel, with the same names and texts.

**Wait for a change.** `changed` waits until the app is different, so call it on a thread that is not the UI thread. The number
that it gives goes into the next call:

```rust
let (mut last, mut before) = (0, bridge.snapshot());
while let Some((number, now)) = bridge.changed(last, Duration::from_secs(5)) {
    println!("{}", now.changes_since(&before).to_json());
    (last, before) = (number, now);
}
```

`changes_since` gives the paths of the elements that are new, gone or different. The counters of `memo_pure` alone are no change.

**The data has all text on the screen**, also what the user typed. So an app must ask the user before it sends the data to another computer.

## Architecture

The inspector runs on unpatched Rune by combining Rune's settled `Runtime::elements()` and
`Runtime::instances` slices with a thread-local pass collector that runs only while the inspector
is open or picking.

```mermaid
flowchart LR
    view["inspector::wrap(s, cx, t, build)"] --> pass["run_tracked_pass<br/>record_component (#[track_caller])<br/>note_memo_visit / note_memo_rebuilt"]
    pass --> rt["Rune Runtime<br/>elements() + instances + Ix"]
    rt --> lint["layout_lint<br/>lint + lint_runtime"]
    lint --> bridge["InspectorBridge::capture_if_changed<br/>strips __insp_* chrome<br/>hashes tree + state + meta"]
    rt --> bridge
    bridge --> snap["Arc&lt;InspectorSnapshot&gt;"]
    snap --> docked["Docked tool window<br/>Right or Bottom"]
    snap --> win["Detached OS window<br/>InspectorWindowApp"]
    win -- "RemoteCmd (pick, live, guides, select, dock)" --> rt
```

1. **Zero-cost idle path.** `record_component` accepts a lazy closure and returns after a single
   thread-local `Cell<bool>` (`TRACKING`) check when the inspector is closed, and `on_frame_drawn`
   returns before building a snapshot or running `layout_lint` unless the inspector is open or
   picking.
2. **Call-site source location.** Public Ruwel widgets carry `#[track_caller]` and pass
   `Location::caller()` to `record_component`, so the `Source` row names the caller in the app
   (such as `showcase/mod.rs:186`) rather than the widget helper inside `button.rs`.
3. **Popup-preserving pick.** While `Ctrl+Alt` or pick mode is active, `render_pick_veil` mounts a
   transparent raised overlay with `preserve_focus_on_press(true)` and `keeps_text_selection()`,
   and `popup_layer` checks `inspector::is_picking_active()` before dismissing on outside presses.
   Both primary clicks and macOS `Control+Click` secondary presses pick inside or outside open
   cascading menus without closing them.
4. **Chrome stripping and digest.** `build_snapshot` removes `__insp_*` nodes, strips the docked
   stage prefix (`__insp_workspace/__insp_stage/`) so paths match the app's canonical paths, runs
   [layout_lint](LAYOUT_LINT.md) against the stage viewport, and hashes geometry, state, and
   `InspectMeta` (`props` included) so live frames redraw only when the inspected app changes.
5. **Escape before the app.** While pick mode or the More menu is on, `wrap` adds an element with a Rune key
   layer that a modal leaves alone (`window_keys.rs`: `El::key_layer` with `modal_exempt(true)`). It hears
   every key-down before an open popup's key layer, a modal's `Escape` and the focused control, and it takes
   only `Escape` (#560). `AppSpec::on_key` alone is not enough: with a control
   inside a modal focused, Rune dismisses the modal on `Escape` before the window's `on_key` runs.
6. **Detached window sync.** `DockMode::Window` opens a secondary Rune window sharing the same
   `InspectorBridge`, syncing selection and hover independently of the tree digest and forwarding
   toolbar, tree selection, hover, and dock actions back to the inspected `AppHandle` via
   `RemoteCmd`.

7. **Animations.** While a recording runs, `inspector/animations.rs` compares each snapshot with the one before. The speed is
   `El::time_scale` on the root of the app, so the panel itself keeps its speed. The recording, the speed and the time that shows are
   in the `InspectorBridge`, so the app and the detached window have the same ones. While it plays, the view asks for its next frame
   with `Cx::wake_at_unix`.
8. **Popups of Rune's own host.** In an app that uses `shared_popup::connect` ([popups.md](popups.md)), each popup is a tree of its
   own. `build_snapshot` adds these trees after the window's, at their places in the window. Their paths begin with `popup <key>/`.
   `layout_lint::lint` checks each popup in its own points. The rules that need what Rune drew, or the accessibility tree, run only for
   the window (#1104). `wrap` gives the popup host a cover (`shared_popup::cover`), which goes over the content of each popup: the
   veil that takes the pick, and the outlines. The name tag can be wider than a popup, so it is in the window, beside the popup.
   While a control in such a popup has the focus, `Ctrl+Alt+Click` doesn't pick, and a click outside closes the popup as usual: Rune
   calls `App::on_modifiers` one event late then (anomalyco/rune#13969, #1104).

## Tool window layout

The inspector uses Ruwel's own Int UI components and theme tokens (`icon_action_button`,
`toggleable_icon_action_button`, `group_header`, `divider`, `vertical_split_layout`,
`horizontal_split_layout`, `t.lazy_tree`, `t.text_field`, `t.menu`, and `t.tooltip`):

- **Header bar.** Shows `Inspector`, the problem status widget (`error.svg` and `warning.svg`
  counts ordered highest severity first, hidden when `lint_count == 0`), `Animations`, `Locate` (pick mode),
  `RefreshAuto` (live updates vs paused), `More` (layout guides, layout-only nodes, memo counters,
  and `Dock Right` / `Dock Bottom` / `Window`), and `Hide`.
- **Filter row.** Filters the tree or the selected node's property rows, separated from the tree by
  a `1 pt` `borders.normal` line. Prefix queries filter the tree directly: `:lint` (nodes with lint
  problems), `:focused`, `:hovered`, `:clipped`, `:memo`, and `#key`. The trailing `Filter` toggle
  switches between Ruwel/semantic components and all layout boxes.
- **Component tree.** Uses `t.lazy_tree` row metrics and selection colours, preserves named
  containers in the hierarchy, pins expanded container ancestors at the top as sticky rows while
  scrolling, reveals picked elements with their parent chain visible above them, shows chevrons
  only on nodes with visible children, and marks rows that have lint problems with `warning.svg` or
  `error.svg`.
- **Scrolling property sheet.** Groups properties under collapsible `group_header` sections:
  `Lint` (shown when the node has violations), `Layout` (with the neutral concentric `bounds` /
  `inset` / accent-outlined content Box Model diagram), `State` (`ComponentState` flags, `choose`
  fill and border rule winners, component props, source location, and `memo_pure` rebuild/skip
  counts), `Paint` (`12 pt` bordered colour swatches and `#RRGGBB` / `#RRGGBBAA` hex codes),
  `Text`, and `Accessibility`. Long paths and asset names use middle ellipsis and copy their full
  text to the clipboard when clicked.
- **Viewport overlay.** Hover draws a `1 pt` selection-blue outline; selection adds a subtle `10%`
  fill, quiet `1 pt` dashed alignment guides stopped at the enclosing parent container's bounds,
  and a `t.tooltip`-styled floating tag placed `4 pt` above or below the element.
- **Ancestor breadcrumbs.** Sit at the bottom of the tool window, collapse runs of unkeyed layout
  boxes and middle segments into `…` when space is tight, and truncate with `…` instead of clipping
  at the right edge.
