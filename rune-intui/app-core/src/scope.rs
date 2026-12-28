//! What an action does in each part of the window. See `docs/actions.md`.
//!
//! Elements bind actions, and the nearest enabled binding on the way from the focus to the root runs. Rune
//! finds it, but it only knows whether a handler is there. So each binding also writes a value to its
//! element's key context, where the nearest value of a key hides the others. [`CanRun`] reads that. It also
//! asks Rune for a handler, because Rune skips the handlers of a disabled element but not its key context.
use std::panic::Location;

use rune::{Cx, El, Tx};

/// Whether an element's binding of an action runs now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Enabled,
    /// The next binding outward runs instead, if there is one.
    Disabled,
    /// Nothing runs, not even a binding further out. The key of a shortcut does nothing else either.
    Blocking,
}

pub trait BindAction {
    /// Runs `run` when the action `id` is dispatched while the focus is in this element: from a shortcut, or
    /// with `Tx::dispatch_action`. Bind an action once per element. A disabled element's bindings don't run.
    #[track_caller]
    fn bind_action<S: 'static>(self, id: &str, binding: Binding, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self;
}

impl BindAction for El {
    fn bind_action<S: 'static>(self, id: &str, binding: Binding, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        match binding {
            Binding::Enabled => self.key_context_kv(context_key(id), Location::caller().to_string()).on_action_id(id, move |s: &mut S, tx| {
                run(s, tx);
                true
            }),
            Binding::Disabled => self.key_context_kv(disabled_key(id), Location::caller().to_string()),
            Binding::Blocking => self.key_context_kv(context_key(id), BLOCKED).on_action_any(id, |_| true),
        }
    }
}

const BLOCKED: &str = "blocked";

fn context_key(id: &str) -> String { format!("action:{id}") }

/// A disabled binding lets the next one outward run. That one may come from the same line of code, so the disabled one says
/// that it is there.
fn disabled_key(id: &str) -> String { format!("disabled_action:{id}") }

/// Whether dispatching an action would run a binding now, for a menu or a button that shows it.
///
/// It knows the bindings of [`BindAction`], and not a handler added with `El::on_action_id`. The answer can be
/// wrong when the focus is in a disabled element and that element or one around it has a [`Binding::Blocking`].
pub trait CanRun {
    fn can_run(&self, id: &str) -> bool { self.running_binding(id).is_some() }

    /// Which binding would run, by its place in the app's code. A later answer that differs, with the focus where it was,
    /// says that the action would do something else by then.
    fn running_binding(&self, id: &str) -> Option<String>;
}

fn which(binding: &str, disabled: Option<&str>) -> String { format!("{binding} {}", disabled.unwrap_or_default()) }

/// The view is built again when the answer changes.
impl<S> CanRun for Cx<S> {
    fn running_binding(&self, id: &str) -> Option<String> {
        let binding = self.key_context_value(&context_key(id)).filter(|binding| binding != BLOCKED && self.is_action_available(id))?;
        Some(which(&binding, self.key_context_value(&disabled_key(id)).as_deref()))
    }
}

impl CanRun for Tx {
    fn running_binding(&self, id: &str) -> Option<String> {
        let binding = self.key_context_value(&context_key(id)).filter(|binding| *binding != BLOCKED && self.is_action_available(id))?;
        Some(which(binding, self.key_context_value(&disabled_key(id))))
    }
}
