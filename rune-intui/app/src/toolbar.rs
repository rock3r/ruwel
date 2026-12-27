//! Buttons for actions, and the toolbar they are in. See `docs/actions.md`.
use std::{cell::RefCell, collections::{BTreeMap, HashMap}, rc::Rc};

use ruwel::ruwel::{HasIx, Icons, Theme, icon_button::{IconButton, IconButtonKind}, icons::IconKey};
use ruwel::ruwel::{icon_button::icon_action_tooltip_placement, tooltip::{TooltipState, tooltip_area, tooltip_popup, tooltip_text}};
use ruwel::ruwel::{text_field, theme::TooltipStyle};
use ruwel_app_core::{actions::Actions, keymap::Keymap, scope::CanRun};
use rune::{Cx, El, ElementInfo, row};

/// What a toolbar knows of its actions. The app keeps one for each toolbar in its state.
///
/// A press on a button leaves the focus where it is, so the action runs for the pane the user is in. The keyboard moves
/// the focus onto the button, where the pane's bindings are out of reach. So the toolbar keeps what it knew of the
/// pane while the focus is on a button, and gives the focus back before it runs the action.
pub struct ActionToolbar {
    key: String,
    pane: Rc<RefCell<Pane>>,
    /// The buttons' tooltips, by the place of the action among all of them.
    tooltips: BTreeMap<usize, TooltipState>,
}

/// The place that the focus came from, as the last draw before the toolbar got the focus saw it.
#[derive(Default)]
struct Pane {
    focus: Option<String>,
    can_run: HashMap<String, bool>,
    /// The action to run once the pane has the focus back, and the commit that asked for the focus. The focus moves in the
    /// next one, or not at all: the action must not run when the user moves it later.
    next: Option<(String, u64)>,
}

impl ActionToolbar {
    /// The buttons' element keys are `key`, a dot and the action's id.
    pub fn new(key: impl Into<String>) -> Self { Self { key: key.into(), pane: Rc::default(), tooltips: BTreeMap::new() } }

    /// Moves the tooltips on to `clock`. Call it from the app's poll, with `s.ix().presses`: it says whether to draw again,
    /// and when to call it next.
    pub fn poll(&mut self, style: &TooltipStyle, clock: f64, presses: u32) -> (bool, Option<f64>) {
        let (mut changed, mut next) = (false, None::<f64>);
        for tooltip in self.tooltips.values_mut() {
            let (c, at) = tooltip.poll(style, clock, presses);
            changed |= c;
            next = next.into_iter().chain(at).reduce(f64::min);
        }
        (changed, next)
    }

    /// Makes the buttons for this draw. `this` gives this toolbar from the app's state.
    #[allow(clippy::too_many_arguments)]
    pub fn buttons<'a, S: HasIx>(&'a self, s: &'a S, cx: &'a Cx<S>, theme: &'a Theme, icons: &'a Icons, actions: &'a Actions, keymap: &'a Keymap,
                                 this: fn(&mut S) -> &mut ActionToolbar) -> ActionButtons<'a, S> {
        // Also while the focus is in another toolbar, or in a field of this one.
        if !cx.has_key_context(text_field::TOOLBAR) {
            let mut pane = self.pane.borrow_mut();
            pane.focus = text_field::focused_field(cx).or_else(|| s.ix().focused.as_ref().map(|f| f.as_str().to_owned()));
            pane.can_run = actions.iter().map(|a| (a.id().to_owned(), cx.can_run(a.id()))).collect();
        }
        ActionButtons { bar: self, s, cx, theme, icons, actions, keymap, this }
    }
}

/// Makes a toolbar's buttons from ids of actions. An id that isn't registered is a mistake in the app, and panics.
pub struct ActionButtons<'a, S> {
    bar: &'a ActionToolbar,
    s: &'a S,
    cx: &'a Cx<S>,
    theme: &'a Theme,
    icons: &'a Icons,
    actions: &'a Actions,
    keymap: &'a Keymap,
    this: fn(&mut S) -> &mut ActionToolbar,
}

impl<S: HasIx> ActionButtons<'_, S> {
    /// A button that runs an action.
    #[track_caller]
    pub fn button(&self, id: &str, icon: IconKey) -> El { self.make(id, icon, IconButtonKind::Plain) }

    /// A button for an action that turns something on and off. The app says whether it is on.
    #[track_caller]
    pub fn toggle(&self, id: &str, icon: IconKey, on: bool) -> El { self.make(id, icon, IconButtonKind::ToggleableAction(on)) }

    /// The toolbar, with these buttons and any other content.
    #[track_caller]
    pub fn bar(&self, content: Vec<El>) -> El {
        let pane = self.bar.pane.clone();
        row().key(self.bar.key.as_str()).role("toolbar").key_context(text_field::TOOLBAR).children(content).on_focus_within_change(move |s: &mut S, within, tx| {
            let next = pane.borrow_mut().next.take();
            if within { return }
            text_field::leave_toolbar(s, tx);
            if let Some((action, at)) = next && rune::commit_generation() <= at + 1 { tx.dispatch_action(action) }
        })
    }

    /// The tooltip of the button under the pointer, with the action's title and shortcut. Put it at the window's root.
    pub fn tooltip(&self) -> Option<El> {
        let (t, scale, presses) = (self.theme, self.cx.env().scale, self.s.ix().presses);
        let (&i, state) = self.bar.tooltips.iter().find(|(_, tooltip)| tooltip.visible(presses))?;
        let action = self.actions.iter().nth(i)?;
        let key = self.key(action.id());
        tooltip_popup(self.s, self.cx, &t.tooltip, &icon_action_tooltip_placement(), key.clone(), format!("{key}.tooltip"), state, || {
            let shortcut = self.keymap.label(action.id()).map(|label| tooltip_text(t, &t.tooltip, scale, &label).color(t.global_colors.text.info));
            row().shrink().gap(8.0).child(tooltip_text(t, &t.tooltip, scale, action.title())).children(shortcut)
        })
    }

    fn key(&self, id: &str) -> String { format!("{}.{id}", self.bar.key) }

    #[track_caller]
    fn make(&self, id: &str, icon: IconKey, kind: IconButtonKind) -> El {
        let (i, action) = self.actions.iter().enumerate().find(|(_, a)| a.id() == id).unwrap_or_else(|| panic!("no action has the id {id:?}"));
        let this = self.this;
        let (run, pane) = (id.to_owned(), self.bar.pane.clone());
        let key = self.key(id);
        let button = IconButton::new(key.clone(), action.title().to_owned()).icon(icon).kind(kind).enabled(self.bar.pane.borrow().can_run.get(id).is_some_and(|can| *can))
            .on_click_tx(move |_: &mut S, tx| {
                let from = pane.borrow().focus.clone().filter(|_| tx.has_key_context(text_field::TOOLBAR));
                let Some(from) = from else { return tx.dispatch_action(run.as_str()) };
                let (run, pane) = (run.clone(), pane.clone());
                tx.read_elements(move |_: &mut S, elements, tx| {
                    // The pane may be gone, or disabled, since the focus left it. In a text field, an element inside takes it.
                    let is_pane = |e: &ElementInfo| e.key.as_deref() == Some(from.as_str()) || e.path.split('/').any(|part| part == from);
                    if elements.iter().any(|e| e.focusable && !e.disabled && is_pane(e)) {
                        pane.borrow_mut().next = Some((run, rune::commit_generation()));
                        tx.focus(from, false);
                    } else {
                        tx.dispatch_action(run);
                    }
                });
            })
            .view(self.s, self.theme, self.icons, self.cx.env().scale).preserve_focus_on_press(true);
        // The tooltip's area keeps the focus on a press on a disabled button, which takes no presses itself.
        tooltip_area(&self.theme.tooltip, move |s: &mut S| this(s).tooltips.entry(i).or_default(), button)
    }
}
