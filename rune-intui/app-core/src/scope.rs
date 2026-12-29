//! What an action does in each part of the window. See `docs/actions.md`.
//!
//! Elements bind actions, and the nearest enabled binding on the way from the focus to the root runs. Rune
//! finds it, but it only knows whether a handler is there. So each binding also writes a value to its
//! element's key context, where the nearest value of a key hides the others. [`CanRun`] reads that. It also
//! asks Rune for a handler, because Rune skips the handlers of a disabled element but not its key context.
use std::{cell::RefCell, panic::Location};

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
            Binding::Enabled => {
                let own = id.to_owned();
                self.key_context_kv(context_key(id), Location::caller().to_string())
                    .on_action_id(BEGIN, |s: &mut S, _| { begin(s); true }).on_action_id(END, |s: &mut S, _| { end(s); true })
                    .on_action_id(id, move |s: &mut S, tx| {
                        if !is_refused(s, &own, tx) { run(s, tx) }
                        true
                    })
            }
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

/// Rune's queue has only the ids of the actions, and delivers them in order. So [`run_only`] puts its action between these two,
/// which tell which start the wish is for.
const BEGIN: &str = "ruwel.only.begin";
const END: &str = "ruwel.only.end";

/// What [`run_only`] asked for.
struct Only {
    /// The runtime, by where its state is: several can be on one thread.
    state: *const (),
    /// The time of its window as it was asked for.
    at: f64,
    action: String,
    binding: String,
    /// Between [`BEGIN`] and [`END`].
    now: bool,
}

thread_local! {
    static ONLY: RefCell<Vec<Only>> = const { RefCell::new(Vec::new()) };
}

fn place<S>(s: &S) -> *const () { std::ptr::from_ref(s).cast() }

/// Dispatches the action `id`, but only the binding that [`CanRun::running_binding`] called `binding` may run. Use it as the
/// focus moves: until the window is drawn for the new focus, nobody knows which binding that is.
pub fn run_only<S>(s: &S, id: &str, binding: String, tx: &mut Tx) {
    let (state, at) = (place(s), tx.clock());
    ONLY.with_borrow_mut(|only| {
        // Without any binding around the focus, nobody took an earlier one.
        only.retain(|o| o.state != state || o.at == at);
        only.push(Only { state, at, action: id.to_owned(), binding, now: false });
    });
    for id in [BEGIN, id, END] { tx.dispatch_action(id) }
}

fn begin<S>(s: &S) {
    ONLY.with_borrow_mut(|only| if let Some(o) = only.iter_mut().find(|o| o.state == place(s)) { o.now = true });
}

fn end<S>(s: &S) { ONLY.with_borrow_mut(|only| only.retain(|o| o.state != place(s) || !o.now)) }

/// Whether the binding that runs now isn't the one that [`run_only`] asked for.
fn is_refused<S>(s: &S, id: &str, tx: &Tx) -> bool {
    let asked = ONLY.with_borrow_mut(|only| only.iter().position(|o| o.now && o.state == place(s) && o.action == id).map(|i| only.remove(i)));
    asked.is_some_and(|o| tx.running_binding(id) != Some(o.binding))
}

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

/// Data about the part of the window that has the focus, for actions that are bound further out: the open file of
/// a pane, or the selected row of a list. Jewel's `Modifier.provideData` does this for the IDE's actions.
///
/// An element says with [`ProvideData::provide_data`] which one it is about, such as the id of its file. `find` gets
/// the data for that from the app's state, and only runs when something asks with [`ReadData::data`].
///
/// ```
/// use ruwel_app_core::scope::DataKey;
///
/// struct App { files: Vec<String> }
/// const FILE: DataKey<App, String> = DataKey::new("file", |s, id| s.files.get(id.parse::<usize>().ok()?).cloned());
/// ```
pub struct DataKey<S, T> {
    name: &'static str,
    find: fn(&S, &str) -> Option<T>,
}

impl<S, T> DataKey<S, T> {
    /// Two keys with the same `name` hide each other, so give each its own.
    pub const fn new(name: &'static str, find: fn(&S, &str) -> Option<T>) -> Self { Self { name, find } }

    fn context_key(&self) -> String { format!("data:{}", self.name) }
}

pub trait ProvideData {
    /// While the focus is in this element, `key` gives the data of `which`, unless an element further in provides the
    /// same key. An element that has nothing to say doesn't call this, and then one further out counts.
    fn provide_data<S, T>(self, key: &DataKey<S, T>, which: impl ToString) -> Self;
}

impl ProvideData for El {
    fn provide_data<S, T>(self, key: &DataKey<S, T>, which: impl ToString) -> Self {
        self.key_context_kv(key.context_key(), which.to_string())
    }
}

pub trait ReadData<S> {
    /// The data of the nearest element that provides `key`, from the one with the focus to the root.
    fn data<T>(&self, key: &DataKey<S, T>, s: &S) -> Option<T>;
}

/// The view is built again when the focus gets to an element with other data.
impl<S> ReadData<S> for Cx<S> {
    fn data<T>(&self, key: &DataKey<S, T>, s: &S) -> Option<T> { (key.find)(s, &self.key_context_value(&key.context_key())?) }
}

impl<S> ReadData<S> for Tx {
    fn data<T>(&self, key: &DataKey<S, T>, s: &S) -> Option<T> { (key.find)(s, self.key_context_value(&key.context_key())?) }
}
