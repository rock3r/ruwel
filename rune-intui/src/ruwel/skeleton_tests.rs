use super::*;
use crate::ruwel::{AccessibilityValue, fonts};
use rune::{Env, Runtime, Tx, render::KIND_RECT, text};

type Page = fn(&App, &Cx<App>) -> El;

struct App { theme: Theme, loading: LoadingState, page: Page, clicks: u32, shimmer: bool }

type Rt = Runtime<App>;

fn open(theme: Theme, page: Page) -> Box<Rt> {
    let app = App { theme, loading: LoadingState::new(true), page, clicks: 0, shimmer: true };
    fn view(s: &App, cx: &mut Cx<App>) -> El { col().key("window").w_full().h_full().items_start().fill(s.theme.global_colors.panel_background).child(col().w(200.0).child((s.page)(s, cx))) }
    fn poll(s: &mut App, clock: f64, tx: &mut Tx) -> bool {
        let (changed, next) = s.loading.poll(clock);
        if let Some(at) = next { tx.wake_at(at) }
        if changed { tx.instant() }
        changed
    }
    let mut rt = Box::new(fonts::runtime(app, view, (300.0, 400.0), Env::new(false, 2.0)));
    rt.poll = Some(poll);
    frames(&mut rt, 3);
    rt
}

fn frames(rt: &mut Rt, count: usize) { for _ in 0..count { rt.frame(0.01); } }

fn bytes(c: Color) -> [u8; 4] {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| (rune::color::srgb_encode(v) * 255.0).round() as u8);
    [r, g, b, (c.a * 255.0).round() as u8]
}

/// The place of each block, in points, from the top.
fn blocks(rt: &Rt) -> Vec<[f32; 4]> {
    let color = bytes(rt.state.theme.extras.skeleton.colors.background);
    let mut found: Vec<_> = rt.instances.iter()
        .filter(|i| i.params[1] == KIND_RECT && i.fill.map(|v| (v * 255.0).round() as u8) == color)
        .map(|i| i.rect.map(|v| v / 2.0)).collect();
    found.sort_by(|a, b| (a[1], a[0]).partial_cmp(&(b[1], b[0])).unwrap());
    found
}

fn rect(rt: &Rt, key: &str) -> [f32; 4] { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect }
fn has(rt: &Rt, key: &str) -> bool { rt.elements().iter().any(|e| e.key.as_deref() == Some(key)) }
fn click(rt: &mut Rt, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    // The handler runs with the next frame.
    frames(rt, 1);
}
fn sweeps(rt: &Rt) -> usize { rt.elements().iter().filter(|e| e.loop_phase.is_some()).count() }
fn opacity(rt: &Rt, key: &str) -> f32 { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).opacity }

fn row_content(s: &App) -> El {
    let words = |words: &'static str| text(words).font(s.theme.body()).color(s.theme.content_color);
    row().w_full().gap(8.0).padding(4.0).center_y()
        .child(el().key("avatar").size(24.0, 24.0).radius(12.0).fill(Color::WHITE))
        .child(el().key("space").w(10.0).h(10.0))
        .child(col().grow(1.0).min_w(0.0).child(words("Ada").key("name")).child(words("Some words that need more than one line here").wrap().key("words")))
        .child(row().key("open").padding(6.0).border(1.0, Color::WHITE).on_press(|s: &mut App| s.clicks += 1).child(words("Go")))
}

fn loading(s: &App, cx: &Cx<App>) -> El {
    Loading::new("people", &s.loading).shimmer(s.shimmer).view(cx, &s.theme, || skeleton(&s.theme, SkeletonShape::Block { height: 40.0 }), || col().w_full().h(100.0).child(row_content(s)))
}

fn below(s: &App, cx: &Cx<App>) -> El { col().w_full().child(loading(s, cx)).child(el().key("below").h(10.0)) }

#[test]
fn the_generic_shapes_have_the_colour_and_the_places_of_the_theme() {
    for theme in [Theme::light(), Theme::dark()] {
        let line = theme.default_text_style.line_height;
        let bar = |x: f32, y: f32, w: f32| { let h = (line * 0.6 * 2.0).round() / 2.0; [x, ((y + (line - h) / 2.0) * 2.0).round() / 2.0, w, h] };
        let rt = open(theme.clone(), |s, _| skeleton(&s.theme, SkeletonShape::Text { lines: 3 }));
        assert_eq!(blocks(&rt), [bar(0.0, 0.0, 200.0), bar(0.0, line, 200.0), bar(0.0, 2.0 * line, 120.0)], "the last line is shorter");
        let rt = open(theme.clone(), |s, _| skeleton(&s.theme, SkeletonShape::Text { lines: 1 }));
        assert_eq!(blocks(&rt), [bar(0.0, 0.0, 200.0)], "a single line is not");
        let rt = open(theme.clone(), |s, _| skeleton(&s.theme, SkeletonShape::Circle { diameter: 32.0 }));
        assert_eq!(blocks(&rt), [[0.0, 0.0, 32.0, 32.0]]);
        let rt = open(theme.clone(), |s, _| skeleton(&s.theme, SkeletonShape::Block { height: 50.0 }));
        assert_eq!(blocks(&rt), [[0.0, 0.0, 200.0, 50.0]]);
        let rt = open(theme.clone(), |s, _| skeleton(&s.theme, SkeletonShape::Row { diameter: 40.0, lines: 2 }));
        let top = 20.0 - line;
        assert_eq!(blocks(&rt).len(), 3);
        for place in [[0.0, 0.0, 40.0, 40.0], bar(48.0, top, 152.0), bar(48.0, top + line, 91.0)] {
            assert!(blocks(&rt).iter().any(|b| b.iter().zip(place).all(|(a, b)| (a - b).abs() <= 0.5)), "{place:?} in {:?}", blocks(&rt));
        }
    }
}

#[test]
fn the_blocks_of_an_apps_layout_are_where_its_parts_are() {
    let mut real = open(Theme::light(), |s, _| row_content(s));
    let mut rt = open(Theme::light(), |s, _| skeleton_like(&s.theme, row_content(s)));
    let found = blocks(&rt);
    let (name, words) = (rect(&real, "name"), rect(&real, "words"));
    let line = Theme::light().default_text_style.line_height;
    let lines = (words[3] / line).round() as usize;
    assert!(lines > 1, "{words:?}");
    assert_eq!(found.len(), 1 + 1 + lines + 1, "the avatar, the name, each line of the words, and the button as one: {found:?}");
    assert!(found.contains(&rect(&real, "avatar")) && found.contains(&rect(&real, "open")), "{found:?}");
    let within = |b: &[f32; 4], r: [f32; 4]| b[0] >= r[0] - 0.5 && b[1] >= r[1] - 0.5 && b[0] + b[2] <= r[0] + r[2] + 0.5 && b[1] + b[3] <= r[1] + r[3] + 0.5;
    assert_eq!(found.iter().filter(|b| within(b, name)).count(), 1);
    assert_eq!(found.iter().filter(|b| within(b, words)).count(), lines);
    for key in ["avatar", "name", "words", "open"] { assert!(!has(&rt, key), "the real content can have the key {key} at the same time") }
    let [x, y, w, h] = rect(&real, "open");
    click(&mut rt, x + w / 2.0, y + h / 2.0);
    click(&mut real, x + w / 2.0, y + h / 2.0);
    assert_eq!((rt.state.clicks, real.state.clicks), (0, 1), "only the real button takes a click");
    assert!(rt.instances.iter().all(|i| i.params[1] != rune::render::KIND_GLYPH), "no words are drawn");
}

#[test]
fn the_skeleton_fades_to_the_content_and_the_height_goes_with_it() {
    let mut rt = open(Theme::light(), below);
    assert_eq!((rect(&rt, "people")[3], has(&rt, "name"), blocks(&rt).len()), (40.0, false, 1));
    rt.update(|s, tx| { tx.instant(); s.loading.set(false) });
    // Compose's tween starts in the frame after the one that shows the change.
    frames(&mut rt, 1);
    assert_eq!((rect(&rt, "people")[3], opacity(&rt, "people.content")), (40.0, 0.0), "nothing jumps when the content comes");
    let mut last = (40.0, 0.0);
    let mut middle = 0;
    for _ in 0..40 {
        frames(&mut rt, 1);
        if !has(&rt, "people.skeleton") { break }
        let now = (rect(&rt, "people")[3], opacity(&rt, "people.content"));
        assert!(now.0 >= last.0 && now.1 >= last.1, "{last:?} then {now:?}");
        assert!((opacity(&rt, "people.skeleton") - (1.0 - now.1)).abs() < 0.01);
        assert!((now.0 - (40.0 + 60.0 * now.1)).abs() <= 0.5, "{now:?}");
        assert_eq!(rect(&rt, "below")[1], now.0, "what is below goes with it");
        middle += usize::from(now.1 > 0.0 && now.1 < 1.0);
        last = now;
    }
    assert!((26..=31).contains(&middle), "300 ms in frames of 10 ms: {middle}");
    assert_eq!((rect(&rt, "people")[3], rect(&rt, "below")[1], opacity(&rt, "people.content")), (100.0, 100.0, 1.0));
    assert_eq!((has(&rt, "people.skeleton"), sweeps(&rt), rt.state.loading.poll(99.0)), (false, 0, (false, None)), "nothing runs after the fade");
}

#[test]
fn the_content_takes_clicks_during_the_fade_and_the_skeleton_comes_back_at_once() {
    let mut rt = open(Theme::light(), below);
    rt.update(|s, tx| { tx.instant(); s.loading.set(false) });
    frames(&mut rt, 15);
    assert!(has(&rt, "people.skeleton"), "still in the fade");
    let [x, y, w, h] = rect(&rt, "open");
    click(&mut rt, x + w / 2.0, y + h / 2.0);
    assert_eq!(rt.state.clicks, 1);
    rt.update(|s, tx| { tx.instant(); s.loading.set(true) });
    frames(&mut rt, 1);
    assert_eq!((has(&rt, "people.content"), rect(&rt, "people")[3], opacity(&rt, "people.skeleton")), (false, 40.0, 1.0));
}

#[test]
fn content_that_is_there_from_the_start_has_no_fade() {
    let mut rt = open(Theme::light(), below);
    rt.update(|s, tx| { tx.instant(); s.loading = LoadingState::new(false) });
    frames(&mut rt, 1);
    assert_eq!((has(&rt, "people.skeleton"), opacity(&rt, "people.content"), rect(&rt, "people")[3]), (false, 1.0, 100.0));
}

#[test]
fn with_reduced_motion_nothing_moves_and_nothing_fades() {
    let mut rt = open(Theme::light(), below);
    assert_eq!(sweeps(&rt), 1);
    rt.set_system_reduced_motion(true);
    frames(&mut rt, 2);
    assert_eq!((sweeps(&rt), blocks(&rt).len()), (0, 1));
    rt.update(|s, tx| { tx.instant(); s.loading.set(false) });
    frames(&mut rt, 1);
    assert_eq!((has(&rt, "people.skeleton"), opacity(&rt, "people.content"), rect(&rt, "people")[3]), (false, 1.0, 100.0));
}

#[test]
fn one_shimmer_goes_over_the_whole_skeleton_and_the_app_can_turn_it_off() {
    let mut rt = open(Theme::dark(), below);
    let place = |rt: &Rt| rt.elements().into_iter().find(|e| e.loop_phase.is_some()).expect("a shimmer").loop_phase.unwrap();
    let first = place(&rt);
    frames(&mut rt, 30);
    let later = place(&rt);
    assert!((later - first - 0.3 / 1.5).abs() < 0.02, "1.5 seconds for each sweep: {first} then {later}");
    assert_eq!(sweeps(&rt), 1);
    rt.update(|s, _| s.shimmer = false);
    frames(&mut rt, 2);
    assert_eq!((sweeps(&rt), blocks(&rt).len()), (0, 1));
}

#[test]
fn a_screen_reader_hears_that_the_content_loads() {
    let mut rt = open(Theme::light(), below);
    let element = |rt: &Rt, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
    assert!(element(&rt, "people").busy);
    assert_eq!((element(&rt, "people.skeleton").role, element(&rt, "people.skeleton").accessible_name.as_deref()), ("progressbar", Some("Loading")));
    rt.update(|s, tx| { tx.instant(); s.loading.set(false) });
    frames(&mut rt, 5);
    assert!(!element(&rt, "people").busy);
    let tree = rt.accessibility_value().to_string();
    assert!(tree.contains("Ada") && !tree.contains("Loading"), "the content is there from the start of the fade: {tree}");
}

#[test]
fn the_shimmer_lightens_the_blocks_and_not_the_gaps() {
    for theme in [Theme::light(), Theme::dark()] {
        let mut rt = open(theme.clone(), |s, cx| Loading::new("text", &s.loading).view(cx, &s.theme, || skeleton(&s.theme, SkeletonShape::Text { lines: 2 }), el));
        let phase = |rt: &Rt| rt.elements().into_iter().find_map(|e| e.loop_phase).expect("a shimmer");
        while (phase(&rt) - 0.5).abs() > 0.004 { frames(&mut rt, 1) }
        let (width, _, picture) = rt.capture_subtree_pixels("window").unwrap().to_rgba().unwrap();
        let at = |x: f32, y: f32| { let i = ((y * 2.0) as usize * width as usize + (x * 2.0) as usize) * 4; [0, 1, 2].map(|c| i32::from(picture[i + c])) };
        let color = |c: Color| { let [r, g, b, _] = bytes(c); [r, g, b].map(i32::from) };
        let (block, panel) = (color(theme.extras.skeleton.colors.background), color(theme.global_colors.panel_background));
        let near = |a: [i32; 3], b: [i32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 3);
        let line = theme.default_text_style.line_height;
        let middle = [0, 1, 2].map(|c| (f64::from(block[c]) + f64::from(panel[c] - block[c]) * 0.6).round() as i32);
        assert!(near(at(1.0, line / 2.0), block), "at the band's edge: {:?}", at(1.0, line / 2.0));
        assert!(near(at(100.0, line / 2.0), middle), "in its middle: {:?}, not {middle:?}", at(100.0, line / 2.0));
        // Rune dithers a gradient, which changes a colour by one step at most.
        let gap: Vec<_> = (0..200).map(|x| at(x as f32, line)).filter(|c| c.iter().zip(panel).any(|(a, b)| (a - b).abs() > 1)).collect();
        assert_eq!(gap, Vec::<[i32; 3]>::new(), "between the lines, where the panel is {panel:?}");
    }
}

/// `text_box_trim` takes the space above the first line and below the last one off (Codex, on #989).
#[test]
fn a_text_with_wide_lines_gives_a_block_in_the_middle_of_each_line() {
    fn both(s: &App, trim: bool, words: &'static str) -> El {
        let page = || { let t = text(words).font(rune::TextStyle { line_height: 40.0, ..s.theme.body() }).wrap(); if trim { t.text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content) } else { t } };
        col().w_full().child(page().key("words")).child(skeleton_like(&s.theme, page()))
    }
    const ONE: &str = "One line";
    const TWO: &str = "Some words that need two lines here";
    let pages: [(Page, bool, usize); 4] = [
        (|s, _| both(s, true, ONE), true, 1), (|s, _| both(s, true, TWO), true, 2),
        (|s, _| both(s, false, ONE), false, 1), (|s, _| both(s, false, TWO), false, 2),
    ];
    for (page, trim, lines) in pages {
        let rt = open(Theme::light(), page);
        let height = rect(&rt, "words")[3];
        let first = height - 40.0 * (lines - 1) as f32;
        assert_eq!(first < 20.0, trim, "the text has {lines} lines: {height}");
        let found: Vec<_> = blocks(&rt).iter().map(|[_, y, _, h]| (y - height + h / 2.0, *h)).collect();
        assert_eq!(found.len(), lines, "trim {trim}: {found:?}");
        for (i, (middle, h)) in found.into_iter().enumerate() {
            assert!((middle - (first / 2.0 + 40.0 * i as f32)).abs() <= 0.5, "trim {trim}, line {i}: {middle}");
            assert_eq!(h, 10.0, "as high as in a text without the space between the lines");
        }
    }
}
