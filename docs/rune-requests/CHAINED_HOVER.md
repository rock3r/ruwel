# Request: hover handlers that add up

Withdrawn on 2026-12-30, never filed. Rune now has `El::chain_on_hover_change_handler` and
`El::chain_on_focus_change`, which add a handler and keep the one before. Ruwel uses them, and the
patch `rune-on_focus_change.patch`, which prototyped this request, is gone
([RUNE_PATCHES.md](../RUNE_PATCHES.md), "Removed patches"). The rest of this page is the old draft.

## Goal

Two pieces of code that each set a hover handler on the same element both hear the hover. A
component library tracks the hover of every control it builds, and an app adds its own handler to
one of those controls: today one of the two handlers is lost with no warning.

## The gap, read in source and measured at Rune `ba5e7c80`, unchanged at `a987187b`

`El::on_hover_change` and `El::on_hover_change_any` (`crates/rune/src/el/layout.rs`) assign the
element's one hover handler, so a second call replaces the first. Rune already chains in one place:
the hidden `El::chain_hover_change_any`, which `rune-kit`'s scroll bar uses to follow the hover of
an element it doesn't build. An app can't use it to keep a component's handler, because it reads no
state, and nothing protects a component's handler from an app's later `on_hover_change`.

Measured in Ruwel, which sets a hover handler in `ruwel::interactive` and records the hover in its
state (`Ix`), with an app handler on the same element:

| App handler set | Before the change |
| --- | --- |
| before `interactive` | The app's handler never ran: it heard nothing for an enter and a leave. |
| after `interactive` | `Ix` recorded no hover after the pointer moved onto the element. |

With the prototype, both handlers run in both orders.

## Request

What the prototype has:

- `on_hover_change` and `on_hover_change_any` run the new handler after the hover handler the
  element already has, which keeps running. Both see the same `Tx`.
- The change is live-only when both handlers say so, as `chain_hover_change_any` does it now.
- The debug call site for the performance warnings stays the last one set.

`chain_hover_change_any` then does the same as `on_hover_change_any`. Ruwel also makes its own
`on_focus_change` (from the same patch) add up the same way.

The prototype, the hover part of the patch, against Rune `a987187b`:

```diff
--- a/crates/rune/src/el/layout.rs
+++ b/crates/rune/src/el/layout.rs
@@ pub fn on_hover_change
     #[track_caller]
     pub fn on_hover_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
-        self.handlers.on_hover_change = Some(Rc::new(move |s, inside, tx| f(downcast::<S>(s), inside, tx)));
+        let prev = self.handlers.get_mut_if_some().and_then(|h| h.on_hover_change.take());
+        self.handlers.on_hover_change = Some(chain_observer(prev, Rc::new(move |s, inside, tx| f(downcast::<S>(s), inside, tx))));
@@ pub fn on_hover_change_any
     pub fn on_hover_change_any(mut self, f: impl Fn(bool, &mut Tx) + 'static) -> Self {
-        self.handlers.on_hover_change = Some(Rc::new(move |_, inside, tx| f(inside, tx)));
+        let prev = self.handlers.get_mut_if_some().and_then(|h| h.on_hover_change.take());
+        self.handlers.on_hover_change = Some(chain_observer(prev, Rc::new(move |_, inside, tx| f(inside, tx))));
@@ end of file
+fn chain_observer(prev: Option<WindowFocusFn>, next: WindowFocusFn) -> WindowFocusFn {
+    let Some(prev) = prev else { return next };
+    Rc::new(move |mut s, on, tx| {
+        prev(s.reborrow(), on, tx);
+        let prev_live = std::mem::take(&mut tx.live_only);
+        next(s, on, tx);
+        tx.live_only &= prev_live;
+    })
+}
```

## Evidence

| Test | What it shows |
| --- | --- |
| `crates/rune/src/el/observer_chain_tests.rs`: `both_hover_and_both_focus_handlers_run_in_order` | Two hover handlers on one element both hear the enter and the leave, first then second. |
| `crates/rune/src/el/observer_chain_tests.rs`: `a_hover_handler_that_reads_no_state_runs_after_the_one_set_before_it` | `on_hover_change_any` keeps the `on_hover_change` set before it. |
| Ruwel, `rune-intui/src/ruwel/interaction.rs`: `an_app_hover_and_focus_handler_set_before_interactive_runs_with_it` and `..._after_interactive_runs_with_it` | The two failures in the table above. Both pass with the patch. |

Run the Rune tests with `cargo test -p rune --lib observer_chain` in `vendor/rune` after
`./setup.sh`.

## What it does not cover

- A way to remove or replace a hover handler on purpose. No code in Ruwel or in Rune's own crates
  needs that: none of them sets two hover handlers on one element and expects only the last.
- Other handlers, such as `on_drag` or `on_press`, which take an event rather than observe one.
  Two of those on one element would need a rule for which one takes the event.
