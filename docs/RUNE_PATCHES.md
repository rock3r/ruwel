# Rune patches

Ruwel runs on Rune at the revision `setup.sh` checks out (`REV`), with patches applied on top. Rune
takes no pull requests, so Ruwel keeps its changes to Rune as patch files in the repository root
and moves `REV` to Rune's latest commit about every day (see "Updating Rune" below). `setup.sh`
applies the patches listed in its `PATCHES` line, in order, and the provenance record of every
parity run says which ones were applied (`rune.patches`, see [PROVENANCE.md](PROVENANCE.md)).

| Patch | What it adds |
| --- | --- |
| `rune-on_focus_change.patch` | `El::on_focus_change` |
| `rune-pixel-centring.patch` | Centring rounded to device pixels (#139) |

Each patch owns its files: no two patches change the same file. That keeps each patch separable
from the others when Rune moves on.

## rune-on_focus_change.patch

This patch adds `El::on_focus_change`, which calls a handler when an element gains or loses focus.
Ruwel's controls style themselves from their focus, as Jewel's Int UI does, so they need to know
when focus moves. `interactive` in `rune-intui/src/ruwel/interaction.rs` records it in `Ix`.

## rune-pixel-centring.patch

This patch makes Rune round a centred child's position to whole device pixels, as Compose does.

Compose places every node at whole device pixels. When `Alignment.Center` or `Arrangement.Center`
centres a child, Compose rounds the offset half up, with `roundToInt`. Rune places centred
children at fractional positions, so the two could draw the same content a device pixel apart. For
example, a 15.5-point link centred in a 24-point row sits at 8.5 device pixels at 2x. Compose puts
it at 9, and unpatched Rune at 8.5, which pixel snapping then draws a pixel shorter.

The patch changes `place` in `crates/rune/src/runtime/anchor.rs`, where Rune turns the layout into
element rectangles. For a child of a flex row or column, it rounds each axis the parent centres
the child on: across, through `align_items` or the child's `align_self`, and along, through
`justify_content`. It rounds half up at the display scale, after Rune mirrors a right-to-left row.
A child placed with `absolute`, and any axis that is not centred, keeps its exact position.

`rune-intui/src/ruwel/pixel_centring_tests.rs` checks the rounding at 1x, 1.5x, 2x and 3x, and
Rune's own test suite passes with the patch.

## Updating Rune

Rune merges about 80 commits a day. Once a day, the coordinator runs `tools/bump_rune.py` on the test Mac,
in a clean checkout of `main` after `./setup.sh`, and then runs the on-screen gate on the pull
request it opens. The pull request is merged like any other once the gate passes.

`tools/bump_rune.py` does the update in this order:

1. It runs `./run_parity.sh --headless` at the current `REV` and keeps the list of failed checks.
   The headless run is not the gate: it only gives a list to compare against.
2. It takes the patches that `setup.sh` applied off `vendor/rune`, so the checkout is clean, and
   then checks out Rune's latest commit there.
3. It applies each patch with a three-way merge and writes it back, so the patch matches the new
   commit. A patch that Rune already contains is deleted, and a line under "Removed patches" below
   records it.
4. It moves `REV` in `setup.sh`, then runs `cargo clippy --all-targets -- -D warnings`,
   `cargo test` and the headless parity run again. It reports the checks that fail now and did not
   before.
5. It commits on a branch `rune/<commit>`, pushes it and opens a pull request "Update Rune to
   <commit>". The description lists the upstream commits, any removed patch and any new failure.

With `--rev <commit>`, the script moves to that commit instead of the latest one. With `--no-pr`,
it stops before step 5 and leaves the pull request description in `out/bump_rune_pr.md`. With
`--no-gate`, it skips the builds and both parity runs.

### When a patch no longer applies

The script stops and names the patch. The patches before it are applied in `vendor/rune`, and the
files of the stopped patch are as Rune has them. Make the change by hand in those files, build, and
run `tools/bump_rune.py --continue`. The script takes every patch from what `vendor/rune` now holds
in its files, then carries on from step 3.

A patch can also apply and then not build, or fail a test, when Rune changed code around it. The
script stops after step 4 with the error. Fix the patch in `vendor/rune` and run `--continue` the
same way. When the new Rune needs a change in Ruwel itself, make it under `rune-intui` before
`--continue`: the update commits `rune-intui` with the patches. For example, Rune 415b03be stopped
rounding a text's height to device pixels unless the text asks for `El::rounded_lines`, so every
Ruwel text now asks for it, as `LINE_TRIM_SHIM` expects.

### Existing checkouts

`setup.sh` keeps a copy of each patch it applied in `vendor/rune/.git/ruwel-patches`. When `REV`
changes, it takes those patches off, checks out the new `REV` and applies the new patches. A
checkout set up before `setup.sh` kept those copies cannot be moved this way; `setup.sh` then asks
you to delete `vendor/rune` and run it again.

## Removed patches

None yet.
