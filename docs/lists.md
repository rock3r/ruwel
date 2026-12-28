# Lists, trees and tables

This page covers Ruwel's ports of the components in epic #9: what each one draws, how it is used,
and how it is tested against Jewel. It grows as the epic's sub-issues land.

## Selectable lists

A selectable list shows rows that the user selects with the pointer and the keyboard. Ruwel's
`selectable_lazy_column` is Jewel's `SelectableLazyColumn`, with its rows drawn as Jewel's
`SimpleListItem`:

```rust
let access = ListAccess::new(|s: &App| &s.files, |s: &mut App| &mut s.files);
col().w(220.0).h(240.0).child(selectable_lazy_column(s, t, "files", access))
```

The app keeps each list's state in a `SelectableList`: its rows (`ListItem`, with a key, a text, and
whether it can be selected), its `SelectionMode` (`Single` or `Multiple`), its selection, and what
the list last reported about itself. `SelectableList::selected_keys` gives the selected rows in list
order. The caller sizes the list, and its rows scroll inside it. `ListAccess::new` takes `fn`s, in a
`const`, or closures that capture what they need, such as the row of a table the list is in:
`ListAccess::new(move |s: &App| &s.rows[i].files, move |s: &mut App| &mut s.rows[i].files)`. A
speed search's `SearchAccess::new` takes the same.

The rows are built with Rune's `El::virtual_rows`, so a commit builds only the rows around the
viewport, however long the list is. A unit test checks a list of 10,000 rows.

### What a list draws

Each row is `globalMetrics.rowHeight` tall, 24 points, with one line of text that ends in an
ellipsis when it doesn't fit. Its style is `theme.simple_list_item`, which follows Jewel's
`IntUiSimpleListItemStyling`. A selected row fills a rectangle with 4-point corners inside 7 points
of padding at its sides and 1 point above and below. The fill is gray 11 (`#DFE1E5`) while the list
doesn't have focus, and blue 11 (`#D4E2FF`) while it does. In the dark theme the fills are gray 2 and
blue 2. A row that isn't selected draws no background.

![Two selectable lists in the showcase: a long list with three files selected, and a short list with one branch selected](img/lists.png)

### How a list is used

The rules follow jewel-foundation at the version the oracle runs, quirks included. The selection
model lives in `rune-intui/src/ruwel/list_selection.rs`, with the Jewel file and line for each rule.

**Focus.** The list takes focus, without an outline, and its rows are not Tab stops. When Tab brings
focus to a list with nothing selected, its first row that can be selected becomes the anchor, and
no row is selected until a key or a press acts. When focus comes another way, as with a press, the
list selects that first row. Jewel behaves this way on screen because a Tab on macOS also sends a
typed tab character after the press that moved focus: Jewel's key handler lets only the Tab key
itself through, so the character sets the anchor, and the effect that would select the first row
then finds an anchor and does nothing. This is deduced from the order of the events and seen in the
on-screen oracle; a Tab from a real keyboard is not verified yet.

**Pointer.** A press acts when the pointer goes down. A plain press selects only the pressed row,
which becomes the anchor. While ⌘ is held on macOS, or Ctrl on other systems, a press adds the row
to the selection or takes it out. While Shift is held, a press adds every row from the anchor to the
pressed one, and it never takes a row out. While Shift and Ctrl are both held, a press does nothing. A press on a row that can't be selected
does nothing either, since Jewel gives such a row no pointer handler. Such a press, or a press below
the last row, doesn't focus the list, because Jewel's list takes focus only from a row's pointer
handler. In a single-selection list,
every press selects only the pressed row.

**Keys.** Keys act when they go down. Up and Down select the row before or after the anchor, and
Home and End select the first or the last row. In a multiple-selection list, the same keys with
Shift add rows to the selection instead of replacing it. Page Up and Page Down select the row one
page away, where a page is the number of rows that show, partly shown rows included, and with Shift
they add the rows in between. Ctrl+A, or ⌘A on macOS, selects every row. The page keys and select
all work in multiple-selection lists only.

Every rule skips rows that can't be selected, except Page Up and Page Down, which land on the row a
page away whatever it is, as Jewel's do.

**The anchor.** After the selection changes, an anchor that is no longer selected moves to the
first selected row, in the order the rows were selected. The same happens when the app changes the
rows or the selection, with the first selected row that is still in the list. Shift+Page Down, for example, leaves its
target out of the selection, so the anchor goes back to where the extension started.

**Scrolling.** After a key, the list scrolls only when the anchor moves out of the rows that show,
not counting the top 2 rows and the bottom 4 rows. A list that shows 5 rows or fewer therefore never
scrolls by key, as in Jewel. The list keeps every scrolling key it receives, so the viewport never
scrolls on a key that the list's rules ignore.

### Where Ruwel differs from Jewel

When the rows change and none of the selected rows is left, Jewel leaves the anchor where it was,
even past the end of a list that got shorter, where its key actions would then index out of bounds.
Ruwel drops that anchor instead, and the next key starts from the first row.

On Tab, a list selects nothing, as Jewel does on screen. A real Tab on macOS also types a `'\t'`
after the key press that moves the focus. Jewel's preview key handler lets only `Key.Tab` through,
so the typed character sets the anchor to the first row, and the focus effect then selects nothing.
Both oracles send that typed character, as a desktop window does (`SceneKeys.kt` headless,
`OnScreenOracle.kt` on screen).

Jewel's `LazyColumn` composes only the rows that show. Rune's `virtual_rows` also mounts rows up to
two viewports beyond, so Ruwel's accessibility tree has rows that Jewel's doesn't. The parity check
allows exactly those rows in its fixture. Whether lists should expose rows out of view is #14.

### How lists are tested

The `selectable_lists` parity fixture has, in a light block and a dark block, a multiple-selection
list of 40 rows, 168 points tall so that 7 rows show, whose rows 5 and 9 can't be selected, and a
single-selection list of 10 rows. The parity run compares the trees, the pixels and the behaviour
with Jewel's.

Its `keyboard` scenario focuses the first list with Tab and moves through it with the arrows, Home,
End and the page keys. It then uses the Shift forms of those keys and ⌘A, and moves to the second
list with Tab. Its `pointer` scenario presses rows with no modifier, with Shift, with ⌘, and with
Shift and Ctrl, in both lists and both themes. After every step, both scenarios compare each list's selection, anchor and first visible row, and
the focus.

The theme comparison checks `theme.simple_list_item` against Jewel's styling dump. Unit tests in
`rune-intui/src/ruwel/list_selection.rs` check every selection rule in both modes, including the
quirks. Unit tests in `rune-intui/src/ruwel/selectable_list.rs` check focus, presses with modifier
keys, the scrolling margins and the virtual rows.

The showcase's Lists page has a list of 500 rows that selects many, and a list that selects one.

## Trees

A tree shows nested rows that the user opens, closes and selects. Ruwel's `lazy_tree` is Jewel's
`LazyTree`, on the selectable list's machinery:

```rust
let access = TreeAccess::new(|s: &App| &s.project, |s: &mut App| &mut s.project, |_, _| {}, |s: &mut App, key| s.open_file(key));
col().w(220.0).h(240.0).child(lazy_tree(s, t, &s.icons, scale, "project", access))
```

`TreeAccess::new` takes where the tree's state lives, then `on_click` and `on_double_click`: `fn`s,
in a `const`, or closures. A tree in each row of a table captures the row's index in all four, which
keeps the access `Copy`:

```rust
let access = TreeAccess::new(
    move |s: &App| &s.rows[i].tree, move |s: &mut App| &mut s.rows[i].tree,
    move |s: &mut App, key: &str| s.rows[i].select(key), move |s: &mut App, key: &str| s.rows[i].open(key),
);
```

The app gives the tree its elements as `TreeItem`s: a leaf has no children, and a node has a list of
them, which may be empty. It keeps the tree's state in a `LazyTree`, made with
`LazyTree::new(roots, open)`, where `open` names the nodes that start open. `LazyTree::toggle` opens
or closes a node, `set_roots` gives the tree new elements, and `selected_keys` gives the selected
rows that show, in row order. `on_click` and `on_double_click` get the key of the row, as Jewel's
`onElementClick` and `onElementDoubleClick` do.

The rows that show come from the elements and the open nodes, depth first. Ruwel finds them in one
walk of those rows, where Jewel's flatten takes time quadratic in the elements. The result is the
same, including which open nodes Jewel forgets, and a unit test opens every node of a tree of
100,000 elements. The rows are built with `El::virtual_rows`, as a list's are.

### What a tree draws

Its style is `theme.lazy_tree`, which follows Jewel's `IntUiLazyTreeStyling`. A row is at least 24
points tall and only as wide as its content. Inside 12 points of padding at its sides is its
background, which holds 4 points of padding and an indent of 23 points for each level. A node then
has its chevron, `General.ChevronRight` while closed and `General.ChevronDown` while open, and a gap
of 2 points before its text. A leaf has neither, so its text starts where a node's chevron would.

A selected row fills its background with rounded corners of 2 points. When the row above or below
it is also selected, the corners on that side are square, so the two backgrounds join. The fill is
gray 11 (`#DFE1E5`) while the tree doesn't have focus, and blue 11 (`#D4E2FF`) while it does. In the
dark theme the fills are gray 4 and blue 2. A list uses gray 2 there, so a tree and a list differ in
that one colour.

![The showcase's tree: src and main open, App.kt and Main.kt selected with their backgrounds joined, and test closed](img/trees.png)

### How a tree is used

The rules are in `rune-intui/src/ruwel/tree.rs`, with the Jewel file and line for each one, and
the list's rules apply to everything else. Jewel's `LazyTree` always selects in multiple mode, and
so does Ruwel's.

**Keys.** When the anchor is on an open node, Left closes that node. Otherwise Left selects the
row before the anchor. That row is not always the parent, because Jewel has no key that selects a
parent. When the anchor is on a closed node, Right opens it. Otherwise Right selects the next row,
which is the first child when the node is open. The selection doesn't change when a node opens or
closes. Shift+Left and Shift+Right do nothing. All other keys work as in a list.

**Pointer.** A press anywhere on a row selects it as a press on a list's row does. A press beside
the rows or below them does nothing, and doesn't focus the tree. A click on the row's content, its
chevron and its text, reports a click. A second click on the same row within 500 ms reports a
double click instead, and also opens or closes a node, whatever modifier keys are held. A click on
a node's chevron opens or closes it and reports a double click.

**Open nodes.** When a node closes, the tree also forgets which of its descendants were open, so
they are closed when the node opens again. If the app opens a node whose parent is closed, the tree
forgets that node too. The tree never removes rows from the selection: a selected row stays selected
while a closed node hides it, and shows as selected when the node opens again.

**Focus.** The tree takes focus as a list does. A chevron is a Tab stop too, as in Jewel, where
a `clickable` takes keyboard focus on the desktop: after the tree, Tab goes to each node's chevron in
turn, with no ring, and Space or Enter on a chevron opens or closes its node and reports a double
click. The tree draws its selection inactive meanwhile, and the other keys still reach it.
docs/JEWEL_FINDINGS.md records this as a probable bug in Jewel.

### Where Ruwel differs from Jewel

A chevron has a name for screen readers, "Expand" or "Collapse", because Tab gets to it. Jewel's has
none. The comparison with Jewel doesn't see this: it knows an element by its key, and a chevron has
none.

Rune's Tab reaches only the rows that `virtual_rows` has built, the viewport and up to two
viewports beyond it. Jewel's lazy column composes rows further on to find the next chevron, so in a
long tree Jewel's Tab can reach a chevron that Ruwel's skips.

As with lists, the headless oracle selects the first row on Tab, and the parity check allows that
at the first step of the keyboard scenario.

### How trees are tested

The `trees` parity fixture has a tree in a light block and one in a dark block, each 200 by 168
points, so 7 rows show, with nested nodes, some of them open, and 18 rows to start with, so the tree
scrolls. Its `keyboard` scenario opens, closes and moves with Left and Right on nodes and leaves,
moves with Up, Down, Home and End, and tabs to the chevrons. Its `pointer` scenario presses rows
with and without modifier keys, clicks chevrons, double-clicks a node and presses beside the rows.
After every step, both scenarios compare each tree's selection, open nodes, anchor, first visible
row, clicks and double clicks, and the focus.

The harness's `double_click` step clicks twice 100 ms apart, and every runner keeps separate click
steps at least 600 ms apart, so they are never a double click. Unit tests in `tree.rs` check every
rule and quirk above, and unit tests in `lazy_tree.rs` check the pointer, the chevrons, the row
width and the virtual rows.

## Speed search

Speed search lets a user find a row in a list or a tree by typing part of its text. Ruwel ports it
in three steps: the matcher, the search on a list, and then the search on a tree, which is still to
come.

### The matcher

`ruwel::search` is Jewel's `SpeedSearchMatcher`. It decides whether a row's text matches what the
user typed, and returns the parts of the text that matched, for highlighting. Here "gcu" matches the
"g" and the "Cu" of `getCurrentUser`:

```rust
let m = SpeedSearchMatcher::pattern("gcu", false, MatchingCaseSensitivity::None, "").cached();
assert_eq!(m.matches("getCurrentUser"), MatchResult::Match(vec![0..1, 3..5]));
```

`SpeedSearchMatcher::exact_substring` finds the first place where the typed text appears, as one
range. `SpeedSearchMatcher::pattern` matches as IntelliJ matches names: by camel humps (`gCU`
finds `getCurrentUser`), by the starts of words split by spaces, `_`, `-`, `:`, `+` and `.`, and by
digits, with `*` and a space as wildcards. Its case sensitivity is `None`, `FirstLetter` (only the
first letter's case counts) or `All`. Its `ignored_separators` are characters that a lower-case
pattern may not skip over. A blank pattern matches nothing. `cached` keeps the results of the last
100 texts, and `filter` keeps the items whose text matches.

The ranges are byte ranges of the text. Inside, the matcher works as Jewel's does, on UTF-16 units,
and asks for each unit what Java answers: whether it is upper case, a digit or a letter, and how its
case changes. Those answers come from `rune-intui/src/ruwel/search/java_chars.rs`, which the JVM
generates, since Rust's own character tables differ from Java's for some characters. With case
ignored, the exact matcher compares as the JVM's `String.regionMatches` does: when both texts hold
a character above U+00FF, it compares whole characters, so letters outside the Basic Multilingual
Plane, such as Deseret's 𐐀 and 𐐨, match in either case.

Jewel's quirks stay. A match lists its ranges in the order the matcher builds them, which is not
always the order in the text. With `FirstLetter`, the pattern's first letter is compared with the
case of the text's first character, wherever the match starts, as IntelliJ's matcher does.

### How the matcher is tested

Jewel's 54 matcher tests are ported one to one, with their names, to
`rune-intui/src/ruwel/search/tests.rs`. Beyond those, `./gradlew dumpSpeedSearch` in `jewel-oracle`
runs Jewel's own matchers over 62 texts and every pattern made from them, under all ten matcher
options. It writes the matches to `parity/jewel_search/matches.json`, and `cargo test` checks that
Ruwel gives the same result in each of the 364,560 cases. The texts include file names,
identifiers, accented letters, Japanese, letters outside the Basic Multilingual Plane, and
characters whose case changes their length. A Gradle test fails when the committed file or the
character table differs from a fresh dump. Another test matches a pattern against 100,000 names.

## Speed search on a list

Ruwel's `speed_searchable_lazy_column` ports Jewel's `SpeedSearchArea` with a
`SpeedSearchableLazyColumn` inside it. It draws a selectable list that passes the keys a user
types on to its search.

The app keeps the search's state in a `SpeedSearch` beside the list's `SelectableList`. The list
draws the search's input itself, under the second key it is given. For that it needs the view's
`Cx`, the icons and the display scale, as in this view:

```rust
const FILES: ListAccess<App> = ListAccess::new(|s| &s.files, |s| &mut s.files);
const SEARCH: SearchAccess<App> = SearchAccess::new(|s| &s.search, |s| &mut s.search);

col().w(220.0).h(240.0)
    .child(speed_searchable_lazy_column(s, cx, t, Some(&icons), scale, "files", "files_input", FILES, SEARCH))
```

The search matches each row's text with the pattern matcher, and skips rows that can't be
selected. `SpeedSearch` gives the typed text, whether anything matches, and the match of each row.

### What the search does

With the list focused, typing a letter, a digit or one of Swing's punctuation marks shows the search
input above the list and starts the search. While the search shows, each row highlights the parts
of its text that match.

The selection follows the matches. A selected row that still matches stays selected. Otherwise the
list selects the visible match closest to a selected row. When no visible row matches, it selects
the first match below the rows that show, or else the first one above them, and scrolls to it.

While the search shows, the Down and Up keys move the selection from one match to the next, and the
rows between are skipped. In a list that selects many rows, ⌘A (Ctrl+A) selects nothing while the
search shows.

The user edits the search with Backspace, which removes the last character, and with Alt and
Backspace together, which clear the whole text. Pressing Enter changes neither the search nor the
list. When the text matches no row, the input turns to its error look, and the selection stays
where it was.

The Escape key hides the search and gives the focus back to the list. A second Escape then goes to
the list, as it would without a search. Tab and Shift+Tab also hide the search, and move the focus
from the list's place in the Tab order: Tab to what follows the list, and Shift+Tab to what comes
before it.

Jewel's search input is a popup that can't take the focus, but its field asks for the focus, so
Jewel reports the input as focused while the window's focus stays with the list. Ruwel does the
same: the input's field holds Rune's focus and passes every key on to the list. The rows keep
drawing as in a focused list while the search shows.

Jewel's quirks stay. A typed character goes at the end of the text, wherever the caret is. Delete
removes nothing, but still takes the key. A list that shows 6 rows or fewer doesn't scroll to a
match, because Jewel's `scrollToItem` then has no room to scroll in, so the match stays out of view.

### What the search draws

![The showcase's list of files with "set" typed: the search input above the list, settings.gradle.kts selected, and the matched letters highlighted in three rows](img/speed-search-list.png)

![The same in the dark theme](img/speed-search-list-dark.png)

The input is Jewel's `SearchTextField` with no clear button: a search icon, then the text, at least
as wide as ten "H" characters and 28 points tall, with a 1-point border in the speed search's border
colour on its background. It sits above the list, from the list's left edge, with its bottom on
the list's top edge, and moves down into the window when there is no room above. Its style is
`theme.speed_search`, and the field's is `theme.search_text_field`. When nothing matches, its text
takes the error colour.

Jewel draws the input in a popup. Ruwel draws it in the tree, right after the list, and raises it
over everything else, so that Rune's Tab order runs through it from the list's place. While the
search shows, the list itself leaves the Tab order, so that Shift+Tab goes past it.

Ruwel draws the input's caret the way Compose draws the caret of a focused text field. The caret is
as tall as the line and 1 point wide, rounded down to a whole number of device pixels, and Ruwel
centres it on a pixel so that its edges stay sharp. The caret appears as soon as the input shows,
disappears after 500 ms, and then blinks at that rate. Every edit starts the blink again with the
caret shown. In the parity runs the caret doesn't blink, because the oracles also hold it still.

A match's highlight follows `theme.search_match`: a yellow rectangle with 2.5-point corners behind
the matched characters, in the match foreground colour. Compose places it on the line's text layout
box, 2 points beyond it above and below. That box is the line untrimmed, 17 points tall for the body
text, while the text itself takes only the trimmed line, Inter's ascent and descent. Rune's line box
is that trimmed line, 15.5 points, so Ruwel adds the leading it lacks: 1.2 points above and 0.3
below, in proportion to Inter's ascent and descent. Matches side by side on a line share one
rectangle.

### Where the search differs from Jewel

A search match style whose start and end backgrounds differ draws a gradient in Jewel. Rune paints
only vertical gradients, so Ruwel draws the start colour. Int UI's two colours are the same.

Because the input is in the tree, an ancestor that clips the list clips the input too, which
Jewel's popup escapes: a list in a scrolling container with no room above it can cut the input
off. The input also stays in the window only at its top and left edges, since a view in Rune
doesn't know the window's size.

A Tab into the list selects nothing, as in the selectable lists. Rune also mounts rows below the
view that Jewel doesn't compose, and the parity check allows those rows.

### How the search is tested

The `speed_search_lists` parity fixture has a list of 40 file names, 240 points tall, so 10 rows
show. Its `keys` scenario focuses the list, types "set", steps through the matches with Down and Up,
types a character that matches nothing and takes it back, and presses Enter and Escape twice. Its
`off_screen` scenario types "url", whose one match lies below the rows that show. Its `tab`
scenario leaves the input with Tab and with Shift+Tab, for which the fixture has a button after
the list. After every step,
both runners record the selection, the anchor, the first visible row, and whether the search shows
with its text and whether it matches.

Unit tests in `rune-intui/src/ruwel/speed_search.rs` check the key rules, with Jewel's quirks. In a
window, they check the focus and Escape, the steps through the matches, the scroll to a match off
screen and the list too short to scroll, a press on a row, and the caret's blink starting again on
each edit. `rune-intui/src/ruwel/caret.rs` tests the blink.

The showcase's Speed search page matches what you type against a fixed list of names. It highlights
the matched parts of each name with Jewel's search match colours, and dims the names that don't
match. Beside it is a list of files to search: press a row, then type.

## Speed search on a tree

Ruwel's `speed_searchable_tree` ports Jewel's `SpeedSearchArea` with a `SpeedSearchableTree`
inside it. It is a lazy tree that passes the keys a user types on to its search, as the list above
does. The app keeps a `SpeedSearch` beside the tree's `LazyTree`:

```rust
const PROJECT: TreeAccess<App> = TreeAccess::new(|s| &s.project, |s| &mut s.project, |_, _| {}, |_, _| {});
const SEARCH: SearchAccess<App> = SearchAccess::new(|s| &s.search, |s| &mut s.search);

col().w(220.0).h(240.0)
    .child(speed_searchable_tree(s, cx, t, &icons, scale, "project", "project_input", PROJECT, SEARCH))
```

![The showcase's tree with "set" typed: the search input above the tree, Settings.kt selected, and the matched letters highlighted in two rows](img/speed-search-tree.png)

![The same in the dark theme](img/speed-search-tree-dark.png)

### What the tree's search does

The search matches the label of each row the tree shows, in the order the rows show. A row under a
closed node doesn't match. Jewel lists the nodes whose parent is open (`SpeedSearchableTree.kt`,
lines 139 to 153), and its open set keeps only the open nodes that show (`BasicLazyTree.kt`, lines
106 to 115), so those are the rows that show. When a node opens or closes while the search shows,
the search finds its matches again among the new rows, and the selection follows them.

Everything else works as on a list. The tree takes the same typed keys, and Down and Up step
through the matches. ⌘A (Ctrl+A) does nothing, and Escape hides the search. The selection follows
the matches, and the input and the highlight look the same. Left and Right with text typed hide the search and go on to the tree, which then opens,
closes or moves as it does without a search. A press on a row or a chevron hides the search before
it selects.

Tab and Shift+Tab hide the search and move the focus from the tree's own place in the Tab order,
which comes before its chevrons, as measured in the oracle. Tab goes to the first chevron, and
Shift+Tab to what comes before the tree. Ruwel puts the input in the tree as the tree's first child,
so that Rune's Tab order runs through it from that place.

### How the tree's search is tested

The `speed_search_trees` parity fixture has a tree 240 points tall, so 10 rows show, with src, main
and res open. "set" matches three rows that show, one of them below the view, and two under closed
nodes. Its `keys` scenario types "set", steps through the matches into the row below the view,
types a character that matches nothing and takes it back, and presses Escape twice. Its
`left_right` scenario hides the search with Right and Left, and opens a node with Right so that
the next search matches its child. Its `tab` scenario leaves the input with Tab and Shift+Tab, and
its `pointer` scenario hides the search with a click on a row and on a chevron. After every step,
both runners record the selection, the open nodes, the anchor, the first visible row, and the
search.

Unit tests in `rune-intui/src/ruwel/speed_search.rs` check, in a window, that the search matches
only the rows that show, that a node opened while searching is matched again, Right, Select All, a
press on a row, and Tab. The showcase's Speed search page has a tree below its list: press a row,
then type.
