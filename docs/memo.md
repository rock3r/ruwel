# Memoized subtrees and Rune's performance warnings

Ruwel code reuses a subtree with `ruwel::memo_pure`. It never calls Rune's `memo` directly. Tests
check every memoized subtree against a fresh build, and every test and parity run fails on Rune
performance warnings that are not expected.

This guide covers:

- how to use `memo_pure` and `view_pass`;
- the theme's `generation`;
- the shadow check that tests run;
- how runs read Rune's performance warnings.

## Why not `rune::memo::memo`

Rune runs `view` from the root on every commit. `rune::memo::memo(id, version, || ...)` reuses
the subtree that the closure built while `version` stays the same. Rune does not call the closure
again, so it does not check what the closure reads. Two mistakes then fail without any message:

| Mistake | What Rune does |
| --- | --- |
| The closure reads a value that is not in `version`. | It keeps the old subtree. The screen shows stale values. |
| Two memos in one view build use the same id. | It builds the second one again on every commit, without the cache. |

Clippy rejects direct calls (`rune-intui/clippy.toml` lists `rune::memo::memo`, its re-export
`rune::memo`, and `rune::memo::cached`). `memo_pure` is the one place that allows the call.
`tests/clippy_ban.rs` runs Clippy on a small crate to check that the ban works.

## Use `memo_pure`

```rust
use ruwel::{Theme, memo_pure, view_pass};

#[derive(Hash)]
struct NavRow<'a> { t: &'a Theme, i: usize, selected: bool, hovered: bool }

fn nav_item(s: &App, t: &Theme, i: usize) -> El {
    let key = NAV_KEYS[i];
    memo_pure(key, NavRow { t, i, selected: s.section == i, hovered: s.ix.hovered == Some(key) }, nav_row)
}

fn nav_row(p: &NavRow) -> El { /* builds the row from p only */ }
```

The signature is `memo_pure<P: Hash>(id, props: P, render: fn(&P) -> El) -> El`.

- **`render` is a function, not a closure.** A function cannot capture variables, so it can read
  only `props`. If it needs a value, the value must be in `props`, and so in the hash. The compiler
  rejects a `render` that reads anything else.
- **`props` is the version.** Rune builds the subtree again when the hash of `props` changes.
  Derive `Hash` on a small struct, as above.
- **Put the theme in `props`.** `Theme` implements `Hash` (see the next section).
- **Handlers capture only ids or messages.** A reused subtree keeps the handlers of its last build.
  A handler that captured a value keeps the old value. In the example, the row's handlers capture
  only `i` and `key`. For the same reason, a component that takes an `on_click` closure cannot go
  inside `memo_pure`. Closures are not `Hash`. Pass a `fn` pointer or a message instead.

The showcase's navigation rows use `memo_pure` (`rune-intui/showcase/src/showcase/mod.rs`). When the
pointer hovers a row, the view commits, but only that row builds again.

### Ids and `view_pass`

Each id must be unique among the `memo_pure` calls of one view build. Rune names a memo inside
another memo's build by its parent: `memo_pure("child", ..)` inside `memo_pure("a", ..)` is
`a/child`. So the same id under two different parents is fine.

In debug builds, `memo_pure` panics when a full id is used twice in one pass. The message names
both call sites. The check needs to know where a pass starts, so wrap the body of each `view`
function:

```rust
fn view(s: &App, cx: &mut Cx<App>) -> El { view_pass(|| page(s, cx)) }
```

Rows that `El::virtual_rows` builds are built after `view` returns. Wrap each row's build in a
`view_pass` of its own, and put the row's key in its memo ids. Outside any `view_pass`,
`memo_pure` checks nothing. Release builds check nothing.

## The theme's `generation`

Theme values are floats, and floats are not `Hash`. So `Theme` has a `generation: u64` that names
its values, and its `Hash` uses only that field.

- `Theme::light()`, `Theme::light_with_light_header()` and `Theme::dark()` each have a fixed
  generation. Building one again gives an equal theme with the same hash.
- After you change a value, call `t.touch()`. It gives the theme a new generation, unique in the
  process, so memoized subtrees that show the theme build again.

If you forget `touch()`, memoized subtrees keep the old values. The shadow check finds this when a
test covers the change.

## The shadow check

`ruwel::memo::Shadow` is a test helper. `shadow.check(&mut rt)` takes a `Runtime` in a settled
state and does this:

1. It records `Runtime::elements()` and renders the pixels headless.
2. It builds the view again with every `memo_pure` bypassed, so every subtree is fresh.
3. It compares the elements and the pixels, also of the native popups. Any difference is an error.
4. It builds the view once more with the memos, so the runtime continues as before.

When only some pixels differ, the check does all steps once more. It reports an error only when the
pixels differ again. On a busy computer Rune at times draws the same content with a few other pixels,
and that is not a stale memo ([#1124](https://github.com/rock3r/ruwel/issues/1124)). A stale memo is
still stale the second time. An empty picture is an error at once.

The scenario runner (`rune-intui/parity/src/tests.rs`) runs the check after every step of every
scenario. The showcase tests run it on every scene and while they hover and click each navigation
row and change the theme.

A unit test in `rune-intui/src/ruwel/memo.rs` shows that the check works: a `Hash` that leaves out
the label's text makes the check fail after the text changes.

**The check cannot find stale handlers.** A handler keeps what it captured when its subtree was
built. The elements and pixels can match while a handler still acts on old data. That is why
handlers in memoized subtrees must capture only ids or messages.

## Rune's performance warnings

Debug builds of Rune print a line that starts with `rune:` on stderr when app code runs slowly.
`ruwel::perf_warn` sorts these lines:

| Kind | Examples | The run |
| --- | --- | --- |
| Unexpected | hover rows, repeated commits during a scroll, a memo root with another key, an idle window that draws | fails |
| Known | the hover-rows warning for `on_hover_change`; the warning that `on_key` or `on_key_up` re-ran the view and nothing changed | reports it |
| Timing | `RUNE_COMMIT_BUDGET_MS` overruns, a blocked main thread, a slow first frame | reports it |
| Canary | a warning that the check causes on purpose | proves that the check ran |

The hover-rows warning for `on_hover_change` is known because Ruwel keeps hover in app state
(`docs/STATE.md`). It stays known until Rune can paint hover without a commit. The two key
warnings are known because a held key repeats without changing a button, and because a slider calls the
app's `on_finished` when a key comes up. Ruwel does not use Rune's `Tx::live_only` for these keys. It
would also hide what the app's own `on_key_preview` changed for the same key before the control got it.
The warnings do not name the control, so this covers every `on_key` and `on_key_up`. Timing warnings
depend on how busy the machine is, so they never fail a run.

Rune prints warnings only in debug builds, and `RUNE_PERF_WARN=0` turns them off. The check
causes one warning on purpose, the canary. A run without the canary fails, because the check did
not see Rune's warnings.

Where the check runs:

- `cargo test`: `tests::scenarios_record_per_step_observations` and the showcase test
  `the_showcase_walk_matches_a_fresh_build_and_prints_no_unexpected_warnings`. The test harness hides what a test prints,
  so each of these runs its body in a child process and reads the child's stderr.
- `./run_parity.sh`: every headless run of the `rune-intui` binary appends its stderr to
  `out/rune/perf_warn.log`. At the end, `rune-intui --check-perf-warnings` reads that log.

### `#[track_caller]` on controls

Rune names the code that set a hover handler in its warning. `ruwel::interactive` sets the
handlers, and it has `#[track_caller]`. Each public control that calls it (`button`, `link`,
`checkbox`, `radio`) has `#[track_caller]` too. So the warning names the line in the app that
built the control, not a line in Ruwel. A new control that calls `interactive` needs the
attribute as well.
