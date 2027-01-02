//! Jewel-style interaction state for Rune elements: one [`ComponentState`] per component, and the two
//! rules that turn it into colours.
//!
//! Rune keeps hover and press as paint overlays and draws a keyboard-only focus ring; Jewel
//! resolves every colour from a state struct. So Ruwel components keep the flags in app state
//! (`Ix`, reached through `HasIx`) and re-run the view when they change. Focus needs
//! `El::on_focus_change`. Window activation comes from
//! Rune's `El::on_window_focus` on the root (see [`track_window_activation`]).
//!
//! Int UI does not animate state changes, so every Ruwel handler commits with `Tx::instant()`:
//! Rune would otherwise move layout on springs and cross-fade content that mounts or unmounts.
//!
//! See `docs/STATE.md` for the state model and how it maps to Jewel's.
use super::ChainHandlers;
use super::app_view::Run;
use super::ui_key::UiKey;
use rune::El;

/// The state of one component: Jewel's `CommonStateBitMask` (`foundation/.../state/`) as a struct.
///
/// `active` is the window activation that Jewel's `Modifier.trackWindowActivation` provides
/// (`foundation/.../modifier/Activation.kt`). As in Jewel, it is true only in an app that tracks
/// activation (see [`track_window_activation`]) while its window is active. `selected` and `indeterminate` are set by the
/// component (a checkbox's toggle state, a radio button's selection), not by `Ix`.
///
/// The default is Jewel's `ButtonState.of()`: enabled and active, nothing else.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ComponentState {
    pub enabled: bool,
    pub focused: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub active: bool,
    pub selected: bool,
    pub indeterminate: bool,
}

impl Default for ComponentState {
    fn default() -> Self {
        ComponentState { enabled: true, focused: false, hovered: false, pressed: false, active: true, selected: false, indeterminate: false }
    }
}

impl ComponentState {
    /// Rule 1, for backgrounds, content and most other values: Jewel's
    /// `FocusableComponentState.chooseValue`. Priority: disabled, pressed, hovered, focused, active,
    /// normal. Ruwel has no Swing compatibility mode, so pressed and hovered always count.
    pub fn choose<T>(self, normal: T, disabled: T, focused: T, pressed: T, hovered: T, active: T) -> T {
        if !self.enabled { disabled }
        else if self.pressed { pressed }
        else if self.hovered { hovered }
        else if self.focused { focused }
        else if self.active { active }
        else { normal }
    }

    /// Rule 2, for button borders: Jewel's `ButtonColors.borderFor` outside Swing compatibility mode.
    /// Priority: disabled, focused, pressed, hovered, normal. Focus wins over press and hover here,
    /// so a focused button keeps its focused border while the pointer is on it. Window activation
    /// does not take part.
    pub fn choose_border<T>(self, normal: T, disabled: T, focused: T, pressed: T, hovered: T) -> T {
        if !self.enabled { disabled }
        else if self.focused { focused }
        else if self.pressed { pressed }
        else if self.hovered { hovered }
        else { normal }
    }

    /// Jewel's `isSelectedOrIndeterminate`, which picks the checkbox's selected outline.
    pub fn is_selected_or_indeterminate(self) -> bool { self.selected || self.indeterminate }

    /// This state with `selected` set, as a checkbox or radio button reports it.
    pub fn with_selected(self, selected: bool) -> Self { ComponentState { selected, ..self } }
}

/// A control that lost the focus ([`Ix::focus_left`]).
#[derive(Debug, Clone, PartialEq)]
pub struct FocusLeft {
    pub key: UiKey,
    /// The popup it was built in, or none for a control behind every popup.
    pub popup: Option<UiKey>,
    /// The commit it lost the focus in (`rune::commit_generation`).
    pub at: u64,
}

/// A link's visit.
#[derive(Debug, Clone, Default)]
struct Visit {
    /// The last run of the view before it, in the tree of the link.
    run: Option<Run>,
    /// Rune tells no handler of an element that goes, but it drops the element's handlers. The link's hold this token too, in every
    /// window and in a memoized view, so once only `Ix` has it the link is gone.
    token: std::rc::Rc<()>,
}

/// What the controls' interaction is now: which control is hovered, pressed and focused, by its
/// key (a [`UiKey`], a literal or a key built at run time, #524), and the window's activation.
#[derive(Debug, Clone)]
pub struct Ix {
    pub hovered: Option<UiKey>,
    pub pressed: Option<UiKey>,
    pub focused: Option<UiKey>,
    /// A held press whose pointer has left the element. Rune keeps hover until release;
    /// Compose drops it when the pointer leaves, so hover is masked while this is set.
    pub press_left: Option<UiKey>,
    /// The text field or area that the pointer is over. A button in the field, or the area's scrollbar, is `hovered` at the
    /// same time, as in Jewel.
    pub field_hovered: Option<UiKey>,
    /// The text field or area that is pressed. Its press ends as a selection begins, so it isn't `pressed`.
    pub field_pressed: Option<UiKey>,
    /// The links that were activated. A link that goes or is disabled
    /// is dropped, as Jewel remembers the visit in the composition, for one value of `enabled`.
    visited: std::collections::BTreeMap<UiKey, Visit>,
    /// Of the control with the focus and the one that keeps its focus look behind a popup, those that didn't get the focus from the
    /// keyboard.
    focused_by_press: Vec<UiKey>,
    /// Whether the window is the active (key) window. True until the platform says otherwise, so
    /// headless runs, which never report window focus, draw an active window.
    pub window_active: bool,
    /// Whether the app tracks window activation, as a Jewel app does with
    /// `Modifier.trackWindowActivation` on its root. Without it, Jewel's `onActivated` never reports
    /// an active component, so `ComponentState::active` stays false whatever the window does. A
    /// selected icon button then draws its selected colours, not its selected-and-activated ones.
    pub tracks_activation: bool,
    /// Forces one element's state, for fixtures that check colour resolution alone.
    pub forced: Option<(UiKey, ComponentState)>,
    /// The focusable popup that is open (`ruwel::popup`), by its key. A native popup (every Ruwel
    /// component's) is a window of its own, as Jewel's are: the content behind it keeps its hover
    /// and takes its presses while the pointer is outside the popup (`popup_in_window` false). Behind
    /// an in-window popup (`ruwel::in_window_popup`), the content isn't interactive, as under
    /// Compose's focusable popup layer: only the controls built inside the popup take hover.
    pub popup: Option<UiKey>,
    /// Whether the open popup is an in-window one (`ruwel::in_window_popup::opened`).
    pub popup_in_window: bool,
    /// The control the pointer is over behind the open popup: Rune's hover. Behind an in-window
    /// popup Ruwel doesn't show it while the popup is open, and gives it back when it closes. Behind
    /// a native popup it is `hovered` while the pointer is outside every open popup.
    pub hover_behind: Option<UiKey>,
    /// The control built inside an open native popup that the pointer is over: `hovered` while the
    /// pointer is on a popup.
    pub hover_in_popup: Option<UiKey>,
    /// How many of the open native popups' panels the pointer is over (`popup::native_root`). While
    /// it is over one, the content behind has no hover, as Jewel's main window gets `MOUSE_EXITED`
    /// when the pointer moves onto a popup window.
    pub on_popup: u8,
    /// The control that had focus when the popup opened. Compose's popup has a focus of its own,
    /// so the window's focused control keeps its focus look while a control in the popup takes
    /// Rune's focus; `ruwel::popup` gives Rune's focus back to it when the popup closes.
    pub focused_behind: Option<UiKey>,
    /// The popup that isn't focusable whose control has the focus, if one has: a press on a Got It
    /// tooltip's button focuses it, as in Jewel. Compose's popup has a focus of its own, so the
    /// control that had the focus before, in `focused_behind`, keeps its focus look meanwhile.
    pub focused_in: Option<UiKey>,
    /// The control that lost the focus last: Rune reports the loss before the gain, so the gain
    /// reads where the focus came from. It counts only for a gain before the next commit, as Rune
    /// reports both of one move together; a loss to nothing is over once the view runs again. A
    /// commit count, not the clock: a fixture with a paused clock runs many commits at one time.
    pub focus_left: Option<FocusLeft>,
    /// The popup that the control in `focused` was built in.
    pub(super) focus_scope: Option<UiKey>,
    /// The control in a popup that the pointer entered last, and that popup.
    pub(super) hover_scope: Option<(UiKey, UiKey)>,
    /// A focus a Ruwel handler asked Rune for (`tx.focus`) that Rune hasn't reported yet: a menu
    /// item focuses itself as the pointer enters it, and a click on it in the same frame closes the
    /// menu before Rune moves the focus there. `ix.focused` mirrors only what Rune reports, so
    /// `popup::closed` reads this too, to give the focus back to the control behind the popup.
    /// [`focus_change`] clears it as the focus arrives anywhere, and `popup::closed` as it closes.
    pub focus_requested: Option<UiKey>,
    /// How many presses began on a Ruwel control so far ([`note_press`]). Compose lets an
    /// ancestor see a press before the control under it takes it (`PointerEventPass.Initial`), and
    /// Rune doesn't: a component that reacts to any press inside it, as a tooltip hides on one,
    /// sees the count change.
    pub presses: u32,
    /// The control the pointer left last, the commit it left in (`rune::commit_generation`), and
    /// the frame of the window it left in (`Tx::frame_id`).
    /// Rune ends hover when the window loses its focus, and reports that leave before the focus
    /// change, in the same frame; Compose keeps hover in an inactive window. [`track_window_activation`] reads this to
    /// give the hover back to a leave that the same blur caused.
    pub hover_left: Option<(UiKey, u64, u64)>,
    /// Whether `hovered` is a hover kept through the window's loss of focus. Rune hears no more of
    /// it, so the next hover, pointer move or window activation ends it.
    pub hover_kept: bool,
    /// Each key that [`Ix::state`] found held (focused, hovered or pressed) when it last read it, and
    /// `Ix` still holds,
    /// with the run of the view whose read first found it so (#555). Rune
    /// runs an element's `on_mount` as the element first carries one, which for a control already
    /// on screen is the commit that first finds it held, not a mount: [`forget_unmounted`] reads
    /// this to tell the two apart. A view reads `Ix` through `&self`, hence the cell.
    held_since: std::cell::RefCell<Vec<(UiKey, Run)>>,
    /// Where the content of each popup that is higher than its limit is scrolled to.
    pub(super) popup_scrolls: super::scrollable_container::PopupScrolls,
    /// The popups that Rune's own host shows (`ruwel::shared_popup`).
    pub popups: super::shared_popup::Popups,
}

impl Default for Ix {
    fn default() -> Self {
        Ix { hovered: None, pressed: None, focused: None, press_left: None, field_hovered: None, field_pressed: None, visited: Default::default(), focused_by_press: Vec::new(), window_active: true, tracks_activation: false, forced: None,
             popup: None, popup_in_window: false, hover_behind: None, hover_in_popup: None, on_popup: 0, focused_behind: None, focused_in: None, focus_left: None, focus_scope: None, hover_scope: None, focus_requested: None, presses: 0,
             hover_left: None, hover_kept: false, held_since: Default::default(), popup_scrolls: Default::default(), popups: Default::default() }
    }
}

/// Runs `build` with one control in a state that it isn't in, for the inspector. Only its look changes: its handlers stay.
pub(super) fn shown_in<R>(state: Option<(UiKey, ComponentState)>, build: impl FnOnce() -> R) -> R {
    struct Before(Option<(UiKey, ComponentState)>);
    impl Drop for Before { fn drop(&mut self) { SHOWN_IN.set(self.0.take()) } }
    let _before = Before(SHOWN_IN.replace(state));
    build()
}

/// The control that [`shown_in`] shows in another state, and that state. A cached view depends on it.
pub(super) fn shown() -> Option<(UiKey, ComponentState)> { SHOWN_IN.with_borrow(Clone::clone) }

/// Whether the inspector shows the control `key` in another state. Then the look comes from that state only, also where an open menu
/// would keep the control's focus look.
pub(super) fn is_shown(key: &UiKey) -> bool { SHOWN_IN.with_borrow(|shown| shown.as_ref().is_some_and(|(k, _)| k == key)) }

/// Rune's focus ring on the control `key`, whose state is `state`, just outside it. While the inspector shows the control in another state, the control draws
/// the ring of that state itself, because Rune draws its ring for the element that has the focus and for no other.
pub(super) fn focus_ring(el: rune::El, key: &UiKey, state: ComponentState, width: f32, color: rune::Color) -> rune::El {
    match (is_shown(key), state.focused) {
        (false, _) => el.focus_ring(width, 0.0, color),
        (true, false) => el.no_focus_ring(),
        (true, true) => el.no_focus_ring().outline(width, 0.0, color),
    }
}

impl Ix {
    /// An `Ix` for an app whose root calls [`track_window_activation`]: its components are active
    /// from the first frame. Rune reports the window's focus only when it changes, so an app that
    /// tracks activation starts here rather than waiting for the first report.
    pub fn tracking_activation() -> Ix { Ix { tracks_activation: true, ..Ix::default() } }

    /// Whether components are active: the app tracks activation and its window is active, as
    /// Jewel's `onActivated` reports it. A control that draws an active look of its own reads it.
    pub fn active(&self) -> bool { self.tracks_activation && self.window_active }

    /// The state of the element `key`. `selected` and `indeterminate` are left false: the component sets them.
    /// `key` may be a literal or a key built at run time, as the control's key is.
    pub fn state(&self, key: &str, enabled: bool) -> ComponentState {
        let is = |k: &Option<UiKey>| k.as_deref() == Some(key);
        // What `interactive` reads for the same key next (#555): whether this `Ix` holds anything
        // for it that would outlive the control's unmounting.
        let kept = [&self.focused, &self.hovered, &self.pressed, &self.press_left, &self.field_hovered, &self.field_pressed];
        let held = kept.into_iter().any(is);
        HELD.with(|h| *h.borrow_mut() = (held || self.is_visited(key)).then(|| key.to_owned()));
        let mut since = self.held_since.borrow_mut();
        // Only keys `Ix` still holds: one control may hold each of the six, so at most six
        // entries, and a control that went for good or lost its state while gone drops out.
        let holds = |k: &UiKey| kept.into_iter().any(|h| h.as_ref() == Some(k));
        since.retain(|(k, _)| holds(k));
        let known = since.iter().position(|(k, _)| k.as_str() == key);
        match (held, known) {
            (true, None) => since.extend(Run::current().map(|run| (UiKey::from(key.to_owned()), run))),
            (false, Some(i)) => { since.swap_remove(i); }
            _ => {}
        }
        drop(since);
        super::inspector::note_state(key);
        let shown = SHOWN_IN.with_borrow(|shown| shown.as_ref().filter(|(k, _)| k.as_str() == key).map(|(_, state)| *state));
        if let Some(f) = shown {
            let enabled = enabled && f.enabled;
            // A disabled control has no other look.
            return ComponentState { enabled, focused: enabled && f.focused, hovered: enabled && f.hovered, pressed: enabled && f.pressed, active: self.active(), ..f };
        }
        // A field behind an in-window popup has no hover, nor one behind a native popup that the pointer is on ([`track_hover`]).
        let covered = self.popup.is_some() && self.popup != current_popup_scope() && (self.popup_in_window || self.on_popup > 0);
        match &self.forced {
            Some((k, f)) if k == key => ComponentState { enabled, active: f.active && self.active(), ..*f },
            _ => ComponentState {
                enabled,
                // A disabled control is neither hovered nor pressed, as Jewel's `hoverable` and
                // `clickable` end both when `enabled` turns false (#443).
                hovered: enabled && (is(&self.hovered) && !is(&self.press_left) || is(&self.field_hovered) && !covered),
                pressed: enabled && (is(&self.pressed) || is(&self.field_pressed)),
                focused: is(&self.focused)
                    || ((self.popup.is_some() || self.focused_in.is_some()) && is(&self.focused_behind))
                    // A modal popup's opener while a popup over the modal is open (`popup::OUTER`).
                    || (self.popup.is_some() && super::popup::retained_focus(key)),
                active: self.active(),
                selected: false,
                indeterminate: false,
            },
        }
    }
}

impl Ix {
    /// Whether the link `key` was activated since it is on screen and enabled.
    pub(super) fn is_visited(&self, key: &str) -> bool { self.visited.contains_key(key) }

    /// What the handlers of the link `key` hold while it is visited, so that [`Ix::visit`] can tell whether the link is still there.
    pub(super) fn visit_token(&self, key: &UiKey) -> Option<std::rc::Rc<()>> { self.visited.get(key).map(|v| v.token.clone()) }

    /// The link `key`, which the view built in `run`, is activated. The visits of links that went are dropped here, as their keys may never come back.
    pub(super) fn visit(&mut self, key: &UiKey, run: Option<&Run>) {
        // A link takes its token in the view after the visit, so a visit since the last run of the view has none yet.
        self.visited.retain(|_, v| std::rc::Rc::strong_count(&v.token) > 1 || v.run.as_ref().is_some_and(|run| !run.is_old()));
        self.visited.entry(key.clone()).or_default().run = run.map(Run::last);
    }

    /// Whether the control `key`, if it has the focus, got it from the keyboard.
    pub(super) fn focus_is_by_keyboard(&self, key: &UiKey) -> bool { !self.focused_by_press.contains(key) }
}

pub trait HasIx: 'static { fn ix(&self) -> &Ix; fn ix_mut(&mut self) -> &mut Ix; }

thread_local! {
    /// The key that the last [`Ix::state`] read on this thread found held in `Ix` (focused, hovered
    /// or pressed), if it did (#555). `interactive` gets no state, only the element and its key, so
    /// this is how it learns that the control it wires has state that would outlive an unmount: a
    /// Ruwel control reads its state with `Ix::state` just before it calls `interactive`. Only then
    /// does `interactive` give the element a mount handler, since Rune commits again after a frame
    /// that mounts any element with one, and a handler on every row of a list would cost a commit
    /// each time a row scrolls into view.
    static HELD: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The state that the inspector shows a control in, while the view of the app builds ([`shown_in`]).
    static SHOWN_IN: std::cell::RefCell<Option<(UiKey, ComponentState)>> = const { std::cell::RefCell::new(None) };
    /// How many mount handlers `interactive` gave on this thread, for the tests.
    #[cfg(test)]
    static MOUNT_HANDLERS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The popup whose content is being built, if any ([`in_popup_scope`]).
    static POPUP_SCOPE: std::cell::RefCell<Option<UiKey>> = const { std::cell::RefCell::new(None) };
}

/// The popup whose content is being built: [`in_popup_scope`]'s `popup`, or none.
pub(crate) fn current_popup_scope() -> Option<UiKey> { POPUP_SCOPE.with(|c| c.borrow().clone()) }

/// Builds `f` as the content of the popup keyed `popup`: the controls it makes take hover while
/// that popup is open. Content built later, such as virtual rows, must be built inside it too.
pub fn in_popup_scope<R>(popup: impl Into<UiKey>, f: impl FnOnce() -> R) -> R {
    let before = POPUP_SCOPE.with(|c| c.replace(Some(popup.into())));
    let r = f();
    POPUP_SCOPE.with(|c| *c.borrow_mut() = before);
    r
}

/// Jewel's `Modifier.trackWindowActivation`: put this on the root element, and `Ix::window_active`
/// follows the native window's activation. Start the app's state with [`Ix::tracking_activation`],
/// so its components are active before the window first reports its focus.
///
/// It runs after the app's own `on_window_focus` and `on_pointer_move_local`, when the element has them already. After this,
/// the app adds its own with [`ChainHandlers`].
pub fn track_window_activation<S: HasIx>(root: El) -> El {
    root.chain_on_window_focus(|s: &mut S, active, tx| {
        tx.instant();
        let ix = s.ix_mut();
        ix.window_active = active;
        ix.tracks_activation = true;
        keep_hover_on_blur(ix, active, rune::commit_generation(), tx.frame_id());
    })
    // A move ends a kept hover: Rune hovers what is under the pointer again from here on.
    .chain_on_pointer_move_local(|s: &mut S, _, tx| {
        let ix = s.ix_mut();
        if ix.hover_kept { tx.instant(); ix.hover_kept = false; ix.hovered = None } else { tx.live_only() }
    })
}

/// Keeps the hover of an inactive window, as Compose does: the window lost its focus (`active`
/// false) in the commit `now` of its frame `frame`, and Rune ended the hover of the
/// control under the pointer for that same loss, so that control stays hovered. As the window
/// becomes active again, a kept hover ends; Rune hovers the control under the pointer again on its
/// own.
fn keep_hover_on_blur(ix: &mut Ix, active: bool, now: u64, frame: u64) {
    if active {
        if ix.hover_kept { ix.hover_kept = false; ix.hovered = None }
    // Since Rune 4918969f, the blur ends the hover (`cancel_pointer`) in its own commit, the one
    // just before the focus change reaches the view; before, both came in one commit. The two
    // commits are in one frame, so a leave of the pointer a commit before the blur is in an earlier
    // frame, and stays a leave.
    } else if let Some((key, _, _)) = ix.hover_left.clone()
        .filter(|(_, at, f)| (*at == now || *at + 1 == now) && *f == frame && ix.hovered.is_none() && ix.popup.is_none())
    {
        ix.hovered = Some(key);
        ix.hover_kept = true;
    }
}

/// Wires hover, press (pointer down inside; leaving cancels) and focus into `Ix` for `key`.
///
/// A disabled element gets none of them. In Jewel a disabled control's `hoverable` is off, so it
/// is never hovered (the scenarios observe `hovered` on both sides). A control disabled while `Ix`
/// still holds its hover or press (#443) drops both in the commit that disables it, through a child
/// with a mount handler, and Rune takes the focus away, which `focus_change` hears.
///
/// An app may set its own `on_hover_change` or `on_focus_change` on the same element before this:
/// Ruwel's run after them (#488). After this, it adds its own with `chain_on_hover_change`
/// ([`ChainHandlers`]) or `El::chain_on_focus_change`, as `on_hover_change` and `on_focus_change`
/// replace Ruwel's. Other handlers, such as `on_drag`, replace too.
///
/// As the element mounts again after it unmounted, `Ix` drops the focus, the hover and the press it
/// still holds for `key`, as a Compose node coming back to the composition has none (#555). The
/// element gets an `on_mount` for that only while `Ix` holds `key`, which a later `on_mount` on the
/// same element replaces.
///
/// `#[track_caller]`, so Rune's debug warnings about these handlers name the code that built the
/// control, not this file. Every public control that calls it carries `#[track_caller]` too.
#[track_caller]
pub fn interactive<S: HasIx>(el: El, key: impl Into<UiKey>, enabled: bool) -> El {
    let key = key.into();
    let popup = current_popup_scope();
    let focus_key = key.clone();
    let focus = move |s: &mut S, focused, tx: &mut rune::Tx| focus_change(s, &focus_key, popup.as_ref(), focused, tx);
    let held = take_held(&key);
    let el = forgets::<S>(el, &key, enabled, held);
    if !enabled { return el.chain_on_focus_change(focus) }
    let press_key = key.clone();
    track_hover::<S>(el, key)
        .on_drag(move |s: &mut S, d, tx| track_press(s, &press_key, d, tx))
        .chain_on_focus_change(focus)
}

/// Whether `Ix` holds something for the control `key`, by the last [`Ix::state`] (see `HELD`). Ask before another control reads its
/// state.
pub(super) fn take_held(key: &UiKey) -> bool { HELD.with(|h| h.borrow_mut().take()).is_some_and(|k| k == key.as_str()) }

/// The control `el`, keyed `key`, which drops the state that `Ix` holds for it if it mounts again, or is disabled. `held` is
/// [`take_held`]'s.
#[track_caller]
pub(super) fn forgets<S: HasIx>(el: El, key: &UiKey, enabled: bool, held: bool) -> El {
    let el = if held {
        #[cfg(test)]
        MOUNT_HANDLERS.with(|n| n.set(n.get() + 1));
        let mount_key = key.clone();
        el.on_mount(move |s: &mut S, tx| {
            // The look it comes back with is its first: nothing to animate from.
            tx.instant();
            forget_unmounted(s.ix_mut(), &mount_key, tx.focused())
        })
    } else { el };
    if enabled || !held { return el }
    // Disabled while `Ix` holds its hover or press (#443): Jewel's `hoverable` and `clickable`
    // end both as `enabled` turns false. Rune tells the element nothing, so a child that exists
    // only while that lasts mounts in the commit that disables the control, and its mount
    // handler drops them in that commit's frame. The focus goes through `focus_change`.
    let drop_key = key.clone();
    el.child(rune::el().absolute(0.0, 0.0).size(0.0, 0.0).role("none")
        .on_mount(move |s: &mut S, tx| { tx.instant(); drop_disabled(s.ix_mut(), &drop_key) }))
}

/// The control keyed `key` was disabled while `Ix` held its hover or press (#443): both end, as
/// Jewel's `hoverable` and `clickable` end them when `enabled` turns false. The pointer may still be
/// on it: a hover kept through the window's loss of focus ends too.
fn drop_disabled(ix: &mut Ix, key: &UiKey) {
    let is = |k: &Option<UiKey>| k.as_ref() == Some(key);
    if is(&ix.hovered) { ix.hovered = None; ix.hover_kept = false }
    if is(&ix.pressed) { ix.pressed = None }
    if is(&ix.press_left) { ix.press_left = None }
    if is(&ix.field_hovered) { ix.field_hovered = None }
    if is(&ix.field_pressed) { ix.field_pressed = None }
    ix.visited.remove(key);
}

/// A control keyed `key` mounts (#555): what `Ix` still holds for it is from before it unmounted, as
/// Rune tells no handler of the element that goes. In Compose a node that leaves the composition
/// loses its focus, and comes back unfocused, unhovered and unpressed, so the control drops the
/// hover and the press it had, and the focus too unless Rune has given it the focus again
/// (`rune_focus`, the key Rune has focused). A control mounting for the first time has nothing to drop.
fn forget_unmounted(ix: &mut Ix, key: &UiKey, rune_focus: Option<&str>) {
    // Rune runs the handler as the element first carries one: for a control that stays on screen,
    // that is the commit whose view first found it held. A control that went and came back was first
    // found held two runs of the view ago at the latest, since one run at least built the view without it.
    // Other trees commit in between (#1161), so only the runs of the control's own tree count.
    if ix.visited.get(key).is_some_and(|v| v.run.as_ref().is_some_and(Run::is_old)) { ix.visited.remove(key); }
    let since = ix.held_since.borrow().iter().find(|(k, _)| k == key).map(|(_, run)| run.is_old());
    if since != Some(true) { return }
    let is = |k: &Option<UiKey>| k.as_ref() == Some(key);
    if is(&ix.focused) && rune_focus != Some(key.as_str()) { ix.focused = None }
    if is(&ix.hovered) { ix.hovered = None; ix.hover_kept = false }
    if is(&ix.pressed) { ix.pressed = None }
    if is(&ix.press_left) { ix.press_left = None }
    if is(&ix.field_hovered) { ix.field_hovered = None }
    if is(&ix.field_pressed) { ix.field_pressed = None }
}

/// Notes a press of any button that begins (`Down`) on a Ruwel control, in [`Ix::presses`]. Every
/// Ruwel handler that takes a press calls it: [`track_press`] does, for the controls built with
/// [`interactive`], and so does each control's own drag handler (a slider, a split's handle, a
/// scrollbar, a list's or tree's rows, the in-window popups' layers, a tooltip's area). A Ruwel
/// control that takes a press without noting it would leave a tooltip around it shown.
pub fn note_press<S: HasIx>(s: &mut S, phase: rune::Phase) {
    if matches!(phase, rune::Phase::Down) {
        let ix = s.ix_mut();
        ix.presses = ix.presses.wrapping_add(1);
    }
}

/// The press part of [`interactive`]: the element keyed `key` is pressed while a press that began on
/// it stays inside it. A control that needs its own drag handler, such as a combo box's field, which
/// opens its list on the press, calls this from it.
pub(crate) fn track_press<S: HasIx>(s: &mut S, key: &UiKey, d: &rune::Drag, tx: &mut rune::Tx) {
    tx.instant();
    let inside = d.x >= 0.0 && d.y >= 0.0 && d.x <= d.w && d.y <= d.h;
    note_press(s, d.phase);
    let ix = s.ix_mut();
    ix.pressed = match d.phase { rune::Phase::Up => None, _ if inside => Some(key.clone()), _ => None };
    ix.press_left = (d.phase != rune::Phase::Up && !inside).then(|| key.clone());
}

/// Records the hover of the element keyed `key` in `Ix::hovered`, for a control or row that styles
/// itself from it. Every hover handler that writes `Ix` goes through here, the ones written by hand
/// too, such as a sidebar row's: Rune gives hover to every element under the pointer, whatever is
/// drawn over it, so this is where an open popup takes it from the content behind.
///
/// Behind an open in-window popup, the content isn't interactive (Compose's
/// `CanvasLayersComposeScene.isInteractive`): its hover is kept aside in `Ix::hover_behind` for
/// when the popup closes. An element built inside the popup's content (`in_popup_scope`) is hovered
/// as usual. Behind an open native popup, the content keeps its hover while the pointer is outside
/// the popup, and has none while it is on the popup ([`settle_native_hover`]).
#[track_caller]
pub fn track_hover<S: HasIx>(el: El, key: impl Into<UiKey>) -> El {
    let key = key.into();
    let popup = current_popup_scope();
    el.chain_on_hover_change(move |s: &mut S, inside, tx| {
        tx.instant();
        let ix = s.ix_mut();
        let behind = ix.popup.is_some() && ix.popup != popup;
        if inside { ix.hover_kept = false; ix.hover_scope = popup.clone().map(|popup| (key.clone(), popup)) }
        if ix.popup.is_some() && !ix.popup_in_window {
            let slot = if behind { &mut ix.hover_behind } else { &mut ix.hover_in_popup };
            if inside { *slot = Some(key.clone()) } else if slot.as_ref() == Some(&key) { *slot = None }
            settle_native_hover(ix);
            return;
        }
        let slot = if behind { &mut ix.hover_behind } else { &mut ix.hovered };
        if inside { *slot = Some(key.clone()) } else if slot.as_ref() == Some(&key) {
            *slot = None;
            if !behind { ix.hover_left = Some((key.clone(), rune::commit_generation(), tx.frame_id())) }
        }
    })
}

/// The hover while a native popup is open: the control in a popup under the pointer while the
/// pointer is on a popup (`Ix::on_popup`), and the control behind under it otherwise, as Jewel's
/// popup windows and main window each track the pointer over themselves.
pub(crate) fn settle_native_hover(ix: &mut Ix) {
    ix.hovered = if ix.on_popup > 0 { ix.hover_in_popup.clone() } else { ix.hover_behind.clone() };
}

/// Records that the element keyed `key`, built in the popup `popup` or behind any, gained or lost
/// focus. A control behind an open popup that loses its focus to it keeps its focus look. A control
/// that needs its own focus handler, such as a combo box's field, which closes its list when it
/// loses the focus, calls this from it.
pub(crate) fn focus_change<S: HasIx>(s: &mut S, key: &UiKey, popup: Option<&UiKey>, focused: bool, tx: &mut rune::Tx) {
    tx.instant();
    // Rune reports the loss before the gain. But when the focus goes to another tree, to a popup of Rune's own host or from it,
    // the gain can come first. Then this is the loss, and the one that Rune reports later finds nothing to change.
    if focused && super::shared_popup::connected::<S>() && let Some(old) = s.ix().focused.clone().filter(|old| old != key) {
        let scope = s.ix().focus_scope.clone();
        focus_change(s, &old, scope.as_ref(), false, tx);
    }
    let ix = s.ix_mut();
    // It may be losing it to the popup: it keeps its focus look until a control behind the popup
    // takes the focus, which means the focus moved elsewhere behind it.
    let is = |k: &Option<UiKey>| k.as_ref() == Some(key);
    let other_popup = ix.popup.is_some() && ix.popup.as_ref() != popup;
    if !focused && other_popup && is(&ix.focused) { ix.focused_behind = Some(key.clone()) }
    if focused && other_popup { ix.focused_behind = None }
    // With no focusable popup open, a control built in a popup takes the focus in one that isn't
    // focusable. The control it came from behind keeps its focus look, and keeps it while the focus
    // moves between popups' controls; a control behind that takes the focus ends it. After Tab only the
    // control with the focus looks focused: Jewel has no such case, as Tab doesn't get there (#982).
    let now = rune::commit_generation();
    let left = ix.focus_left.clone().filter(|l| l.at == now).map(|l| (l.key, l.popup));
    if focused && ix.popup.is_none() {
        match popup {
            Some(_) => {
                match left {
                    _ if tx.focus_visible() => ix.focused_behind = None,
                    Some((k, None)) => ix.focused_behind = Some(k),
                    Some((_, Some(_))) => {}
                    None => ix.focused_behind = None,
                }
                ix.focused_in = popup.cloned();
            }
            None if matches!(left, Some((_, Some(_)))) => { ix.focused_in = None; ix.focused_behind = None }
            None => {}
        }
    }
    if focused {
        let behind = ix.focused_behind.clone();
        ix.focused_by_press.retain(|k| k != key && Some(k) == behind.as_ref());
        if !tx.focus_visible() { ix.focused_by_press.push(key.clone()) }
    }
    ix.focus_left = (!focused).then(|| FocusLeft { key: key.clone(), popup: popup.cloned(), at: now });
    let is = |k: &Option<UiKey>| k.as_ref() == Some(key);
    if focused { ix.focused = Some(key.clone()); ix.focus_scope = popup.cloned(); ix.focus_requested = None } else if is(&ix.focused) {
        ix.focused = None;
        ix.focused_in = None;
    }
    // Losing focus ends a press this element holds, as Compose cancels a key press when
    // focus moves on: a control does not stay pressed after Tab while Space is down.
    if !focused {
        if is(&ix.pressed) { ix.pressed = None }
        if is(&ix.press_left) { ix.press_left = None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every combination of the five flags that the rules read, in a fixed order.
    fn all() -> impl Iterator<Item = ComponentState> {
        (0..32u8).map(|b| ComponentState {
            enabled: b & 1 != 0, focused: b & 2 != 0, hovered: b & 4 != 0, pressed: b & 8 != 0, active: b & 16 != 0,
            ..ComponentState::default()
        })
    }

    #[test]
    fn choose_follows_jewels_choose_value() {
        for s in all() {
            let want = if !s.enabled { "disabled" } else if s.pressed { "pressed" } else if s.hovered { "hovered" }
                else if s.focused { "focused" } else if s.active { "active" } else { "normal" };
            assert_eq!(s.choose("normal", "disabled", "focused", "pressed", "hovered", "active"), want, "{s:?}");
        }
    }

    #[test]
    fn choose_border_puts_focus_before_press_and_hover() {
        for s in all() {
            let want = if !s.enabled { "disabled" } else if s.focused { "focused" } else if s.pressed { "pressed" }
                else if s.hovered { "hovered" } else { "normal" };
            assert_eq!(s.choose_border("normal", "disabled", "focused", "pressed", "hovered"), want, "{s:?}");
        }
    }

    /// As in Jewel, components are active only in an app that tracks window activation: an active
    /// window alone is not enough.
    #[test]
    fn components_are_active_only_when_the_app_tracks_activation() {
        let mut ix = Ix::default();
        assert!(ix.window_active && !ix.state("a", true).active, "no tracking: inactive, though the window is active");
        ix.forced = Some(("a".into(), ComponentState { active: true, ..Default::default() }));
        assert!(!ix.state("a", true).active, "a forced state is inactive without tracking too");
        let mut ix = Ix::tracking_activation();
        assert!(ix.state("a", true).active, "tracking, in an active window");
        ix.forced = Some(("a".into(), ComponentState { active: true, ..Default::default() }));
        assert!(ix.state("a", true).active);
        ix.window_active = false;
        assert!(!ix.state("a", true).active, "tracking, in an inactive window");
    }

    #[test]
    fn ix_reports_window_activation_and_keeps_it_through_forced_states() {
        let mut ix = Ix::tracking_activation();
        assert!(ix.state("a", true).active, "a new tracking Ix is an active window");
        ix.window_active = false;
        ix.hovered = Some("a".into());
        let s = ix.state("a", true);
        assert!(!s.active && s.hovered && s.enabled);
        ix.forced = Some(("a".into(), ComponentState { pressed: true, ..Default::default() }));
        let s = ix.state("a", false);
        assert!(!s.active && s.pressed && !s.enabled && !s.hovered);
    }

    /// An app's own hover and focus handlers on an element that `interactive` wires, set before
    /// `interactive` (`app_first`), or after it with `chain_on_*`. Both kinds of handler must run (#488).
    #[derive(Default)]
    struct Both { ix: Ix, app_first: bool, hovers: Vec<bool>, focuses: Vec<bool>, seen_hovered: Vec<bool> }
    impl HasIx for Both {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    fn both_view(s: &Both, _: &mut rune::Cx<Both>) -> El {
        let hover = |s: &mut Both, inside: bool, _: &mut rune::Tx| {
            s.hovers.push(inside);
            let seen = s.ix.hovered.as_deref() == Some("b");
            s.seen_hovered.push(seen);
        };
        let focus = |s: &mut Both, focused: bool, _: &mut rune::Tx| s.focuses.push(focused);
        let b = rune::el().key("b").size(100.0, 24.0).focusable(true);
        let b = if s.app_first {
            interactive::<Both>(b.on_hover_change(hover).on_focus_change(focus), "b", true)
        } else {
            interactive::<Both>(b, "b", true).chain_on_hover_change(hover).chain_on_focus_change(focus)
        };
        rune::col().w_full().h_full().items_start()
            .child(b)
            .child(rune::el().key("c").size(100.0, 24.0).focusable(true))
    }

    /// Hovers and focuses "b", then moves the pointer and the focus to "c", and checks what `Ix`
    /// and the app's handlers saw.
    fn hover_and_focus_both_ways(app_first: bool) {
        let mut rt = rune::Runtime::new(Both { app_first, ..Default::default() }, both_view, (200.0, 100.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let at = |rt: &rune::Runtime<Both>, k: &str| rt.find(k).unwrap_or_else(|| panic!("no element {k}"));
        let tab = || rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() };
        let (bx, by) = at(&rt, "b");
        rt.pointer_move(bx, by);
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("b"), "app_first {app_first}: Ix tracks the hover");
        rt.key(tab());
        rt.key_up(tab());
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("b"), "app_first {app_first}: Ix tracks the focus");
        let (cx, cy) = at(&rt, "c");
        rt.pointer_move(cx, cy);
        rt.key(tab());
        rt.key_up(tab());
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        assert_eq!((rt.state.ix.hovered.clone(), rt.state.ix.focused.clone()), (None, None), "app_first {app_first}: Ix sees both end");
        assert_eq!(rt.state.hovers, [true, false], "app_first {app_first}: the app's hover handler runs");
        assert_eq!(rt.state.focuses, [true, false], "app_first {app_first}: the app's focus handler runs");
        // The handlers run in the order they were set: an app handler set after `interactive`
        // already sees the hover in `Ix`, and one set before it does not yet.
        assert_eq!(rt.state.seen_hovered, [!app_first, app_first], "app_first {app_first}: the handlers run in order");
    }

    #[test]
    fn an_app_hover_and_focus_handler_set_before_interactive_runs_with_it() { hover_and_focus_both_ways(true) }

    #[test]
    fn an_app_hover_and_focus_handler_set_after_interactive_runs_with_it() { hover_and_focus_both_ways(false) }
    /// Rows keyed at run time, from the app's data (#524): `Ix` tracks the hover, the press and the
    /// focus of each by its own key, and `Ix::state` reads them with a borrowed key.
    #[derive(Default)]
    struct Rows { ix: Ix, count: usize }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn rows_view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
        let mut c = rune::col().w_full().h_full().items_start();
        for i in 0..s.count {
            let key = UiKey::from(("row", i));
            c = c.child(interactive::<Rows>(rune::el().key(key.as_str()).size(100.0, 24.0).focusable(true), key, true));
        }
        c
    }

    #[test]
    fn ix_tracks_hover_press_and_focus_of_keys_built_at_run_time() {
        let mut rt = rune::Runtime::new(Rows { count: 3, ..Default::default() }, rows_view, (200.0, 120.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("row_1").expect("row_1");
        rt.pointer_move(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("row_1"));
        rt.pointer_down(x, y);
        rt.frame(2.0 / 60.0);
        assert_eq!(rt.state.ix.pressed.as_deref(), Some("row_1"));
        let row = format!("row_{}", 1);
        let st = rt.state.ix.state(&row, true);
        assert!(st.hovered && st.pressed, "a borrowed key built at run time reads the state: {st:?}");
        assert!(!rt.state.ix.state("row_0", true).hovered);
        rt.pointer_up(x, y);
        for i in 0..3 { rt.frame(f64::from(3 + i) / 60.0); }
        assert_eq!(rt.state.ix.pressed, None);
        let tab = rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() };
        rt.key(tab.clone());
        rt.key_up(tab);
        for i in 0..3 { rt.frame(f64::from(6 + i) / 60.0); }
        assert_eq!(rt.state.ix.focused.as_deref(), Some("row_2"), "Tab moves on from the pressed row");
        assert!(rt.state.ix.state("row_2", true).focused);
        let copy = rt.state.ix.clone();
        assert_eq!((copy.hovered, copy.focused), (rt.state.ix.hovered.clone(), rt.state.ix.focused.clone()), "Ix clones");
    }

    /// A control that unmounts and mounts again comes back unfocused, unhovered and unpressed, as a
    /// Compose node leaving the composition does (#555): `Ix` drops what it held for its key, so the
    /// control doesn't draw a focus it doesn't have, and Enter goes nowhere.
    #[test]
    fn a_control_that_mounts_again_forgets_its_focus_hover_and_press() {
        #[derive(Default)]
        struct Remount { ix: Ix, shown: bool, clicks: u32 }
        impl HasIx for Remount {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &Remount, _: &mut rune::Cx<Remount>) -> El {
            let t = crate::ruwel::Theme::light();
            let mut c = rune::col().w_full().h_full().items_start();
            if s.shown { c = c.child(crate::ruwel::button(s, &t, "target", "Target", crate::ruwel::ButtonKind::Default, true, |s: &mut Remount| s.clicks += 1)) }
            c
        }
        let mut rt = crate::ruwel::fonts::runtime(Remount { shown: true, ..Default::default() }, view, (200.0, 100.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("target").expect("target");
        rt.pointer_move(x, y);
        // A click focuses it; a second press holds it pressed.
        rt.pointer_down(x, y);
        rt.frame(0.05);
        rt.pointer_up(x, y);
        rt.frame(0.08);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        let ix = &rt.state.ix;
        assert_eq!((ix.focused.as_deref(), ix.hovered.as_deref(), ix.pressed.as_deref()), (Some("target"), Some("target"), Some("target")));
        // It goes while focused, hovered and pressed, and comes back.
        rt.update(|s, _| s.shown = false);
        rt.frame(0.2);
        rt.update(|s, _| s.shown = true);
        rt.frame(0.3);
        let ix = &rt.state.ix;
        assert_eq!((ix.focused.clone(), ix.hovered.clone(), ix.pressed.clone()), (None, None, None), "it comes back with none of them");
        let st = ix.state("target", true);
        assert!(!st.focused && !st.hovered && !st.pressed, "{st:?}");
        let enter = rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() };
        rt.key(enter.clone());
        rt.key_up(enter);
        rt.frame(0.4);
        assert_eq!(rt.state.clicks, 1, "Enter doesn't reach a control that has no focus: only the first click counts");
    }

    #[test]
    fn rows_that_mount_with_nothing_held_get_no_mount_handler() {
        // Rune commits again after a frame that mounts an element with `on_mount`: rows scrolling
        // into view, with no focus, hover or press in `Ix`, mount without one (#555).
        #[derive(Default)]
        struct Rows { ix: Ix, n: usize }
        impl HasIx for Rows {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &Rows, _: &mut rune::Cx<Rows>) -> El {
            let t = crate::ruwel::Theme::light();
            let mut c = rune::col().w_full().h_full().items_start();
            for i in 0..s.n {
                c = c.child(crate::ruwel::button(s, &t, ("row", i), "Row", crate::ruwel::ButtonKind::Default, true, |_: &mut Rows| {}));
            }
            c
        }
        MOUNT_HANDLERS.with(|n| n.set(0));
        let mut rt = crate::ruwel::fonts::runtime(Rows { n: 3, ..Default::default() }, view, (200.0, 400.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        rt.update(|s, _| s.n = 10);
        rt.frame(0.1);
        assert_eq!(MOUNT_HANDLERS.with(|n| n.get()), 0, "no row holds anything, so none gets a mount handler");
        // The one row the pointer is over gets one; the rows that mount after it don't.
        let (x, y) = rt.find("row_2").expect("row_2");
        rt.pointer_move(x, y);
        rt.frame(0.2);
        let after_hover = MOUNT_HANDLERS.with(|n| n.get());
        assert!(after_hover > 0, "the hovered row gets one");
        rt.update(|s, _| s.n = 14);
        rt.frame(0.3);
        let given = MOUNT_HANDLERS.with(|n| n.get()) - after_hover;
        assert!(given <= 2, "only the hovered row gets one again, {given} given");
    }

    #[test]
    fn held_since_keeps_only_the_keys_ix_holds() {
        // Controls that each take the hover and then go for good leave no entry behind (#555).
        #[derive(Default)]
        struct Many { ix: Ix, shown: usize }
        impl HasIx for Many {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &Many, _: &mut rune::Cx<Many>) -> El {
            let t = crate::ruwel::Theme::light();
            rune::col().w_full().h_full().items_start()
                .child(crate::ruwel::button(s, &t, ("many", s.shown), "Many", crate::ruwel::ButtonKind::Default, true, |_: &mut Many| {}))
        }
        let mut rt = crate::ruwel::fonts::runtime(Many::default(), view, (200.0, 100.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let mut at = 0.1;
        for i in 0..20 {
            let (x, y) = rt.find(&format!("many_{i}")).expect("the control");
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(at);
            rt.pointer_up(x, y);
            rt.frame(at + 0.05);
            // It goes, focused and hovered, and the next one takes its place.
            rt.update(|s, _| s.shown = i + 1);
            rt.frame(at + 0.1);
            at += 0.2;
            let n = rt.state.ix.held_since.borrow().len();
            assert!(n <= 4, "{n} entries after {} controls", i + 1);
        }
    }

    #[test]
    fn visits_are_kept_only_for_the_links_that_are_still_there() {
        // As in a window that stays open while notifications come and go, each with a link of its own.
        #[derive(Default)]
        struct Many { ix: Ix, shown: usize }
        impl HasIx for Many {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &Many, cx: &mut rune::Cx<Many>) -> El {
            let t = crate::ruwel::Theme::light();
            let link = |key: UiKey| crate::ruwel::link::link(s, &t, cx.env().scale, key, "Open", true, |_: &mut Many| {});
            rune::col().w_full().h_full().items_start().gap(8.0).child(link("stays".into())).child(link(("many", s.shown).into()))
        }
        let mut rt = crate::ruwel::fonts::runtime(Many::default(), view, (200.0, 100.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let click = |rt: &mut rune::Runtime<Many>, key: &str, at: f64| {
            let (x, y) = rt.find(key).expect("the link");
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(at);
            rt.pointer_up(x, y);
            rt.frame(at + 0.05);
        };
        click(&mut rt, "stays", 0.1);
        for i in 0..20 {
            let at = 0.2 + i as f64 * 0.2;
            click(&mut rt, &format!("many_{i}"), at);
            assert!(rt.state.ix.is_visited(&format!("many_{i}")), "link {i} was just opened");
            // It goes, and another takes its place.
            rt.update(|s, _| s.shown = i + 1);
            rt.frame(at + 0.1);
            let n = rt.state.ix.visited.len();
            assert!(n <= 4, "{n} visits kept after {} links", i + 1);
            assert!(rt.state.ix.is_visited("stays"), "the link that stays, after {} others", i + 1);
        }
    }
}
