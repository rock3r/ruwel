//! Buttons for actions, and the toolbar they are in. See `docs/actions.md`.
use std::{cell::RefCell, collections::{BTreeMap, HashMap}, hash::{BuildHasher, BuildHasherDefault, DefaultHasher}, rc::Rc};

use ruwel::ruwel::{HasIx, Icons, Theme, icon_button::{IconButton, IconButtonKind}, icons::{AllIconsKeys, IconKey}, popup};
use ruwel::ruwel::menu::{MenuEntry, MenuItem, MenuProps, MenuState, menu_state, menu_state_mut, popup_menu};
use ruwel::ruwel::menu_position::HorizontalAlignment;
use ruwel::ruwel::{icon_button::icon_action_tooltip_placement, tooltip::{TooltipState, tooltip_area, tooltip_popup, tooltip_text}};
use ruwel::ruwel::{text_field, theme::TooltipStyle};
use ruwel_app_core::{actions::Actions, keymap::Keymap, scope::CanRun};
use rune::{Cx, El, ElementInfo, Tx, row};

/// What a toolbar knows of its actions. The app keeps one for each toolbar in its state.
///
/// A press on a button leaves the focus where it is, so the action runs for the pane the user is in. The keyboard moves
/// the focus onto the button, where the pane's bindings are out of reach. So the toolbar keeps what it knew of the
/// pane while the focus is on a button, and gives the focus back before it runs the action.
pub struct ActionToolbar {
    key: String,
    pane: Rc<RefCell<Pane>>,
    /// The buttons' tooltips, by the hash of the button's key: `tooltip_area` takes only a closure that is `Copy`.
    tooltips: BTreeMap<u64, TooltipState>,
    /// The key of the button whose menu is open.
    open: Option<String>,
    /// The key of the button whose menu closed last, and the commit in which it did.
    closed: Option<(String, u64)>,
    menu: MenuState,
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
    pub fn new(key: impl Into<String>) -> Self { Self { key: key.into(), pane: Rc::default(), tooltips: BTreeMap::new(), open: None, closed: None, menu: MenuState::default() } }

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

    /// Makes the buttons for this draw. `this` and `this_mut` give this toolbar from the app's state.
    #[allow(clippy::too_many_arguments)]
    pub fn buttons<'a, S: HasIx>(&'a self, s: &'a S, cx: &'a Cx<S>, theme: &'a Theme, icons: &'a Icons, actions: &'a Actions, keymap: &'a Keymap,
                                 this: fn(&S) -> &ActionToolbar, this_mut: fn(&mut S) -> &mut ActionToolbar) -> ActionButtons<'a, S> {
        // Also while the focus is in another toolbar, in a field of this one, or in a menu.
        if !cx.has_key_context(text_field::TOOLBAR) && !popup::menu_has_focus(s) {
            let mut pane = self.pane.borrow_mut();
            pane.focus = text_field::focused_field(cx).or_else(|| s.ix().focused.as_ref().map(|f| f.as_str().to_owned()));
            pane.can_run = actions.iter().map(|a| (a.id().to_owned(), cx.can_run(a.id()))).collect();
        }
        ActionButtons { bar: self, s, cx, theme, icons, actions, keymap, this, this_mut, hints: RefCell::default(), menu: RefCell::default() }
    }
}

/// What the tooltip of the button keyed `key` shows.
struct Hint { key: String, title: String, shortcut: Option<String> }

/// Makes a toolbar's buttons from ids of actions. An id that isn't registered is a mistake in the app, and panics.
pub struct ActionButtons<'a, S> {
    bar: &'a ActionToolbar,
    s: &'a S,
    cx: &'a Cx<S>,
    theme: &'a Theme,
    icons: &'a Icons,
    actions: &'a Actions,
    keymap: &'a Keymap,
    this: fn(&S) -> &ActionToolbar,
    this_mut: fn(&mut S) -> &mut ActionToolbar,
    /// Each button made so far, by the hash of its key.
    hints: RefCell<HashMap<u64, Hint>>,
    /// The open menu, once its button is made.
    menu: RefCell<Option<El>>,
}

impl<S: HasIx> ActionButtons<'_, S> {
    /// A button that runs an action.
    #[track_caller]
    pub fn button(&self, id: &str, icon: IconKey) -> El { self.make(id, icon, IconButtonKind::Plain) }

    /// A button for an action that turns something on and off. The app says whether it is on.
    #[track_caller]
    pub fn toggle(&self, id: &str, icon: IconKey, on: bool) -> El { self.make(id, icon, IconButtonKind::ToggleableAction(on)) }

    /// A button that opens a menu below it. `key` tells it from the toolbar's other menus. Make the menu's items with
    /// [`ActionButtons::item`].
    #[track_caller]
    pub fn menu(&self, key: &str, title: &str, icon: IconKey, entries: Vec<MenuEntry<S>>) -> El { self.menu_button(key, title, Some(icon), entries) }

    /// A button that runs an action, with an arrow beside it that opens a menu of others.
    #[track_caller]
    pub fn split(&self, id: &str, icon: IconKey, menu_title: &str, entries: Vec<MenuEntry<S>>) -> El {
        row().child(self.button(id, icon)).child(self.menu_button(id, menu_title, None, entries))
    }

    /// An item for a menu of this toolbar, also in a submenu. It runs the action where a button does.
    #[track_caller]
    pub fn item(&self, id: &str) -> MenuItem<S> {
        let title = self.action(id);
        MenuItem::with_tx(format!("{}_item.{id}", self.bar.key), title, self.run(id)).keycaps(self.keymap.label(id).into_iter().collect()).enabled(self.can_run(id))
    }

    /// The toolbar, with these buttons and any other content.
    #[track_caller]
    pub fn bar(&self, content: Vec<El>) -> El { self.watch(row().key(self.bar.key.as_str()).role("toolbar").key_context(text_field::TOOLBAR).children(content)) }

    /// What is open over the window: the menu, and the tooltip of the button under the pointer, with the action's title
    /// and shortcut. Put them at the window's root, after the toolbar.
    pub fn popups(&self) -> Vec<El> { self.menu.take().into_iter().chain(self.tooltip()).collect() }

    /// `el`, the toolbar or its menu, which runs the waiting action as the focus goes from it to the pane.
    fn watch(&self, el: El) -> El {
        let pane = self.bar.pane.clone();
        el.on_focus_within_change(move |s: &mut S, within, tx| {
            let next = pane.borrow_mut().next.take();
            if within { return }
            text_field::leave_toolbar(s, tx);
            if let Some((action, at)) = next && rune::commit_generation() <= at + 1 { tx.dispatch_action(action) }
        })
    }

    fn tooltip(&self) -> Option<El> {
        let (t, scale, presses) = (self.theme, self.cx.env().scale, self.s.ix().presses);
        let (hash, state) = self.bar.tooltips.iter().find(|(_, tooltip)| tooltip.visible(presses))?;
        let hints = self.hints.borrow();
        let Hint { key, title, shortcut } = hints.get(hash)?;
        tooltip_popup(self.s, self.cx, &t.tooltip, &icon_action_tooltip_placement(), key.clone(), format!("{key}.tooltip"), state, || {
            let shortcut = shortcut.as_ref().map(|label| tooltip_text(t, &t.tooltip, scale, label).color(t.global_colors.text.info));
            row().shrink().gap(8.0).child(tooltip_text(t, &t.tooltip, scale, title)).children(shortcut)
        })
    }

    /// The action's title.
    #[track_caller]
    fn action(&self, id: &str) -> String { self.actions.get(id).unwrap_or_else(|| panic!("no action has the id {id:?}")).title().to_owned() }

    fn can_run(&self, id: &str) -> bool { self.bar.pane.borrow().can_run.get(id).is_some_and(|can| *can) }

    /// Runs the action in the pane that the user is in, or came from.
    fn run(&self, id: &str) -> impl Fn(&mut S, &mut Tx) + 'static {
        let (run, pane) = (id.to_owned(), self.bar.pane.clone());
        move |s: &mut S, tx| {
            // The focus is on a button, or in a menu, also in one that this click closed.
            let away = |pane: &String| tx.has_key_context(text_field::TOOLBAR) || popup::menu_has_focus(s) && !tx.focus_within(pane);
            let from = pane.borrow().focus.clone().filter(away);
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
        }
    }

    #[track_caller]
    fn make(&self, id: &str, icon: IconKey, kind: IconButtonKind) -> El {
        let title = self.action(id);
        let key = format!("{}.{id}", self.bar.key);
        let button = IconButton::new(key.clone(), title.clone()).icon(icon).kind(kind).enabled(self.can_run(id)).on_click_tx(self.run(id))
            .view(self.s, self.theme, self.icons, self.cx.env().scale);
        self.finish(key, title, self.keymap.label(id), button)
    }

    #[track_caller]
    fn menu_button(&self, key: &str, title: &str, icon: Option<IconKey>, entries: Vec<MenuEntry<S>>) -> El {
        let (this, this_mut, scale) = (self.this, self.this_mut, self.cx.env().scale);
        let key = format!("{}_menu.{key}", self.bar.key);
        let popup_key = format!("{key}.popup");
        let open = self.bar.open.as_deref() == Some(key.as_str());
        if open {
            let (me, gone, gone_popup) = (key.clone(), key.clone(), popup_key.clone());
            let props = MenuProps {
                key: popup_key.clone().into(), anchor: key.clone().into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: false, container_key: None,
                state: menu_state(move |s: &S| &this(s).menu), state_mut: menu_state_mut(move |s: &mut S| &mut this_mut(s).menu),
                on_dismiss: Rc::new(move |s: &mut S, _, tx: &mut Tx| {
                    let bar = this_mut(s);
                    if bar.open.take_if(|open| *open == me).is_some() { bar.closed = Some((me.clone(), rune::commit_generation())) }
                    // The press that closes the menu may have given the focus to a text field, which `Ix` doesn't know.
                    let pressed = text_field::focused(tx).is_some_and(|field| s.ix().focused_behind.as_deref() != Some(field.as_str()));
                    if pressed { s.ix_mut().focused_behind = None }
                    popup::closed(s, tx);
                    if pressed { text_field::leave_toolbar(s, tx) }
                }),
            };
            // The app may take the button away while its menu is open. Then nothing dismisses the menu, and the pane gets the
            // focus, because the button can't have it back.
            let pane = self.bar.pane.clone();
            let menu = popup_menu(self.cx, self.s, self.theme, self.icons, props, entries).on_unmount(move |s: &mut S, tx| {
                if this_mut(s).open.take_if(|open| *open == gone).is_none() { return }
                if s.ix().popup.as_deref() != Some(gone_popup.as_str()) { return }
                s.ix_mut().focused_behind = pane.borrow().focus.clone().map(Into::into);
                popup::closed(s, tx)
            });
            *self.menu.borrow_mut() = Some(self.watch(menu));
        }
        let (me, icons, pane) = (key.clone(), self.icons, self.bar.pane.clone());
        let button = IconButton::new(key.clone(), title.to_owned())
            .content(move |c| row().center_y().children(icon.map(|icon| row().pl(4.0).child(IconButton::<S>::slot_icon(c, icons, icon, 16.0, scale))))
                .child(IconButton::<S>::slot_icon(c, icons, AllIconsKeys::General::ChevronDown, 16.0, scale)))
            .on_click_tx(move |s: &mut S, tx| {
                let bar = this_mut(s);
                // This click closed the menu already, as a click outside it does. A screen reader's press does not.
                if bar.closed == Some((me.clone(), rune::commit_generation())) { return }
                if bar.open.take_if(|open| *open == me).is_some() { return popup::closed(s, tx) }
                (bar.open, bar.menu) = (Some(me.clone()), MenuState::default());
                popup::opened(s, popup_key.clone());
                // The pane has the focus back as the menu closes, also a text field, which `Ix` doesn't know.
                if !tx.has_key_context(text_field::TOOLBAR) { s.ix_mut().focused_behind = pane.borrow().focus.clone().map(Into::into) }
            })
            .view(self.s, self.theme, self.icons, scale);
        let button = if icon.is_none() { button.min_w(16.0) } else { button };
        let button = match self.theme.icon_button.colors.background_pressed { Some(pressed) if open => button.fill(pressed), _ => button };
        self.finish(key, title.to_owned(), None, button)
    }

    #[track_caller]
    fn finish(&self, key: String, title: String, shortcut: Option<String>, button: El) -> El {
        let this_mut = self.this_mut;
        let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(&key);
        self.hints.borrow_mut().insert(hash, Hint { key, title, shortcut });
        // The tooltip's area keeps the focus on a press on a disabled button, which takes no presses itself.
        let button = button.preserve_focus_on_press(true);
        tooltip_area(&self.theme.tooltip, move |s: &mut S| this_mut(s).tooltips.entry(hash).or_default(), button)
    }
}
