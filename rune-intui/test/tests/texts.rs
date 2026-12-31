//! The fixed texts of the components, in the language of the app.
use rune::{Cx, El, TextEdit, col, row};
use ruwel::banner::{BannerKind, BannerLink, BannerMore, default_banner};
use ruwel::lazy_tree::{LazyTree, TreeAccess, lazy_tree};
use ruwel::menu::{MenuEntry, MenuItem, MenuProps, MenuState, menu_state, menu_state_mut};
use ruwel::menu_position::HorizontalAlignment;
use ruwel::search_text_field::{SearchKeys, SearchTextField};
use ruwel::split_button::{SplitButton, SplitButtonKind, split_button};
use ruwel::tab_strip::{TabActions, TabItem, TabKind, TabStripKeys, tab_strip};
use ruwel::text_context_menu::{HasTextMenu, OpenTextMenu, TextMenuKeys, TextMenuState, TextMenuTarget, text_context_menu};
use ruwel::theme::Texts;
use ruwel::{HasIx, HasScrolls, Icons, Ix, MarkdownDocument, MarkdownExtension, Scrolls, Theme, UiKey, markdown};
use ruwel::tree::TreeItem;
use ruwel_test::{TestWindow, Ui};
use std::cell::Cell;
use std::rc::Rc;

struct App { ix: Ix, theme: Theme, icons: Icons, scrolls: Scrolls, menu: MenuState, text_menu: TextMenuState<App>, query: TextEdit, empty: TextEdit, tree: LazyTree, doc: MarkdownDocument }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for App { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
impl HasTextMenu for App {
    fn text_menu(&self) -> &TextMenuState<App> { &self.text_menu }
    fn text_menu_mut(&mut self) -> &mut TextMenuState<App> { &mut self.text_menu }
}

const ALERTS: &str = "> [!NOTE]\n> a\n\n> [!TIP]\n> a\n\n> [!IMPORTANT]\n> a\n\n> [!WARNING]\n> a\n\n> [!CAUTION]\n> a";

fn menu_of(anchor: &'static str) -> MenuProps<App> {
    MenuProps { key: format!("{anchor}_menu").into(), anchor: anchor.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
                state: menu_state(|s: &App| &s.menu), state_mut: menu_state_mut(|s: &mut App| &mut s.menu), on_dismiss: Rc::new(|_: &mut App, _, _| {}) }
}

/// Every component that has a text of its own.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    let (t, icons, scale, scrollbar) = (&s.theme, &s.icons, cx.env().scale, s.theme.scrollbar.system_style(cx));
    let mut root = col().w_full().h_full().gap(6.0).fill(t.global_colors.panel_background);
    for (i, kind) in [BannerKind::Information, BannerKind::Success, BannerKind::Warning, BannerKind::Error].into_iter().enumerate() {
        let links: Vec<_> = (0..4).map(|n| BannerLink::new(format!("link_{i}_{n}"), "A", |_: &mut App| {})).collect();
        root = root.child(default_banner(s, t, icons, scale, kind, "B", &links, Some(&BannerMore::new(format!("more_{i}"), |_: &App| false, |_| {}, menu_of("more_0"))), &[]));
    }
    root = root.child(SearchTextField::new(SearchKeys { field: "query", history: "query_history", clear: "query_clear" }).label("Q").history(true).on_edit(|s: &mut App| &mut s.query).view(s, t, icons, scale, &s.query).w(200.0));
    root = root.child(SearchTextField::new(SearchKeys { field: "empty", history: "empty_history", clear: "empty_clear" }).on_edit(|s: &mut App| &mut s.empty).view(s, t, icons, scale, &s.empty).w(200.0));
    let split = SplitButton { key: "split".into(), chevron_key: "arrow".into(), label: "R".into(), kind: SplitButtonKind::Default, enabled: true,
                              on_click: Rc::new(|_: &mut App| {}), on_chevron: Rc::new(|_| {}), open: Rc::new(|_| false), on_open: Rc::new(|_| {}) };
    root = root.child(row().child(split_button(cx, s, t, icons, &split, &menu_of("split"), vec![MenuEntry::Item(MenuItem::new("again", "R", |_: &mut App| {}))])));
    let tabs = [TabItem { key: "tab".into(), close_key: "tab_close".into(), label: "T".into(), icon: None, closable: true }];
    let keys = TabStripKeys { strip: "strip".into(), area: "area".into(), content: "content".into(), scrollbar: "bar".into() };
    let actions: TabActions<App> = TabActions::new(|_, _| {}, |_, _| {});
    root = root.child(tab_strip(s, cx, t, icons, scale, keys, TabKind::Default, &t.tab.default, &scrollbar, &tabs, 0, actions).w_full());
    let link = |_: &mut App, _: &str| {};
    root = root.child(markdown(s, cx, t, "doc", &s.doc, 300.0, true, &scrollbar, link));
    const TREE: TreeAccess<App> = TreeAccess::new(|s| &s.tree, |s| &mut s.tree, |_, _| {}, |_, _| {});
    root = root.child(col().w(200.0).h(100.0).child(lazy_tree(s, t, icons, scale, "tree", TREE)));
    root.children(text_context_menu(cx, s, t, icons))
}

fn open(theme: Theme) -> Ui<App> {
    let node = |key: &str| TreeItem::node(key.to_owned(), "N", vec![TreeItem::leaf(format!("{key}_leaf"), "N")]);
    let app = App { ix: Ix::default(), theme, icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), scrolls: Scrolls::default(), menu: MenuState::default(),
                    text_menu: TextMenuState::default(), query: TextEdit::new("q"), empty: TextEdit::default(), tree: LazyTree::new(vec![node("open"), node("closed")], &["open"]), doc: MarkdownDocument::parse_with(ALERTS, &[MarkdownExtension::Alerts]) };
    TestWindow::new(600.0, 900.0).without_lint().open(app, view)
}

/// What a screen reader gets from the window, then with each of the two text menus open.
fn everything(ui: &mut Ui<App>) -> String {
    let mut all = ui.tree();
    let targets = [TextMenuTarget::Field { edit: Rc::new(|s: &mut App| &mut s.query), focused: false }, TextMenuTarget::Selection { text: "q".into(), markdown: Some("q".into()) }];
    for target in targets {
        ui.update(|s, _| s.text_menu.open = Some(OpenTextMenu { keys: TextMenuKeys::derived(UiKey::lit("query")), at: (20.0, 200.0), selected: true, target }));
        ui.settle();
        all += &ui.tree();
        ui.update(|s, _| s.text_menu.open = None);
        ui.settle();
    }
    all
}

/// Each text with the name of its field.
macro_rules! texts {
    ($($field:ident),*) => {
        ([$(Texts::ENGLISH.$field.into_owned()),*], [$(concat!("<", stringify!($field), ">")),*], Texts { $($field: concat!("<", stringify!($field), ">").into()),*, app: Default::default() })
    };
}

#[test]
fn every_component_has_the_apps_texts_also_after_a_change_of_theme() {
    let (english, translated, texts) = texts!(cut, copy, copy_as_markdown, paste, select_all, banner_more, banner_information, banner_success, banner_warning, banner_error,
        search_placeholder, search_history, search_clear, close_tab, show_menu, expand, collapse, alert_note, alert_tip, alert_important, alert_warning, alert_caution);
    let mut ui = open(Theme::light());
    let shown = everything(&mut ui);
    let missing: Vec<_> = english.iter().filter(|text| !shown.contains(&format!("\"{text}\""))).collect();
    assert!(missing.is_empty(), "not in English: {missing:?} in\n{shown}");

    for theme in [Theme::light, Theme::dark, Theme::light_with_light_header] {
        ui.update(|s, _| s.theme = theme().with_texts(texts.clone()));
        ui.settle();
        let shown = everything(&mut ui);
        let missing: Vec<_> = translated.iter().filter(|text| !shown.contains(*text)).collect();
        let left: Vec<_> = english.iter().filter(|text| shown.contains(&format!("\"{text}\""))).collect();
        assert!(missing.is_empty() && left.is_empty(), "missing: {missing:?}, still in English: {left:?} in\n{shown}");
    }
}

/// A subtree with `memo_pure` builds again when the texts change, and not in every frame of an app that makes its theme in the view.
#[test]
fn a_memoized_subtree_follows_the_texts() {
    thread_local! { static BUILT: Cell<u32> = const { Cell::new(0) }; }
    fn view(texts: &Texts, _: &mut Cx<Texts>) -> El {
        col().w_full().h_full().child(ruwel::memo_pure("memo", Theme::light().with_texts(texts.clone()), |t: &Theme| {
            BUILT.set(BUILT.get() + 1);
            rune::text(t.texts.cut.to_string())
        }))
    }
    let mut ui = TestWindow::new(200.0, 100.0).without_lint().open(Texts::default(), view);
    ui.update(|texts, _| texts.cut = "Taglia".into());
    ui.settle();
    assert!(ui.tree().contains("\"Taglia\""), "{}", ui.tree());
    let before = BUILT.get();
    ui.update(|_, _| {});
    ui.settle();
    assert_eq!(BUILT.get(), before, "the same texts build it again");
}
