//! What an action does in each part of the window. See `docs/actions.md`.
//!
//! Elements bind actions, and the nearest enabled binding on the way from the focus to the root runs. Rune
//! finds it, but it only knows whether a handler is there. So each binding also writes a value to its
//! element's key context, where the nearest value of a key hides the others. [`CanRun`] reads that. It also
//! asks Rune for a handler, because Rune skips the handlers of a disabled element but not its key context.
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
    fn bind_action<S: 'static>(self, id: &str, binding: Binding, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self;
}

impl BindAction for El {
    fn bind_action<S: 'static>(self, id: &str, binding: Binding, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        match binding {
            Binding::Enabled => self.key_context_kv(context_key(id), ENABLED).on_action_id(id, move |s: &mut S, tx| {
                run(s, tx);
                true
            }),
            Binding::Disabled => self,
            Binding::Blocking => self.key_context_kv(context_key(id), "blocked").on_action_any(id, |_| true),
        }
    }
}

const ENABLED: &str = "enabled";

fn context_key(id: &str) -> String { format!("action:{id}") }

/// Whether dispatching an action would run a binding now, for a menu or a button that shows it.
///
/// It knows the bindings of [`BindAction`], and not a handler added with `El::on_action_id`. The answer can be
/// wrong when the focus is in a disabled element and that element or one around it has a [`Binding::Blocking`].
pub trait CanRun {
    fn can_run(&self, id: &str) -> bool;
}

/// The view is built again when the answer changes.
impl<S> CanRun for Cx<S> {
    fn can_run(&self, id: &str) -> bool {
        self.key_context_value(&context_key(id)).as_deref() == Some(ENABLED) && self.is_action_available(id)
    }
}

impl CanRun for Tx {
    fn can_run(&self, id: &str) -> bool {
        self.key_context_value(&context_key(id)) == Some(ENABLED) && self.is_action_available(id)
    }
}
