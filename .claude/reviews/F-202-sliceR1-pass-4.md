# F-202 slice R1, review pass 4

Reviewed commit `e55d9780` in the detached checkout `ocelli-wt/f202-rev`.
In scope: the answers to pass 3 (S1, S2, N1 to N3), and a final read of the
whole of slice R1, `git diff 1f68e6b9^..e55d9780 -- crates examples scripts
THIRD_PARTY_LICENSES .claude/plans/F-202-design.md`.

## Defects

None.

## Smells

None.

## Nitpicks

**N1. AC36's criterion still fixes one sentence while its evidence allows two.**
`.claude/plans/F-202-design.md:1812`.

The evidence column now says the browser slice either builds `The remote
frame was refused: window.` or asserts today's `The remote frame could not
be decoded. Code window.` in its place. The criterion column still says,
without the alternative, "the panel shows `The remote frame was refused:
window.`". A browser slice that takes the second branch meets the evidence
column and fails the criterion column. The red-condition column ("a refusal
named anything but `window`") is right under either branch.

**Fix.** Put the same "or" in the criterion column, or drop the sentence
from the criterion and leave the evidence column to name it.

## Pass 3 findings

| Finding | State | Evidence |
|---|---|---|
| S1, render walk not tied to the render build arm | Closed | `test_the_render_walk_uses_the_shipped_build_command` (`scripts/tests/test_licence_check.py:933`) parses `_case_arm(shell, "wasm")`, checks stage.mjs still ships `wasm` and `wasm-decode`, and asserts that both the arm's cargo tail and `RENDER_TREE_COMMAND` have no feature in any spelling, no `--all-features`, no `--no-default-features`, the wasm32-unknown-unknown target, and `-e` equal to the native walk's. The mutations below go red. |
| S2, the plan quoting a sentence the page does not write | Closed, with the criterion column as N1 above | `page.html:3030` in `remoteDecodeRefusal` (`:3023`) writes `"The remote frame could not be decoded. Code " + String(reply.code) + "."`. With the code `attribute` that is the sentence the plan now quotes at `F-202-design.md:1231` to `:1232`. It reaches `#remote-state` through `remoteFailOwner` (`:2589`) and `remoteState` (`:2256`). The cited validations are still `decode-worker.js:561` (`windowSource > 1`) and `render-worker.js:1110` (neither 0 nor 1). AC36's target sentence matches the designed status line `The remote frame was refused: {code}.` (`F-202-design.md:1429`), so it is coherent with the design. |
| N1, ragged reflow | Closed | `F-202-design.md:1238` to `:1243` is rewrapped. |
| N2, the comment should name AC36 | Closed | `remote_route.rs:311` ends "the integrated browser row's job, AC36." The AC28 wording point stays with the coordinator, as pass 3 said. |
| N3, `_wasm_shipped`'s error lacks its label | Closed | `licence_check.py:1337` is `f"{name} v{version} is in the {label} module's graph "`. `test_a_missing_record_error_names_the_module` (`test_licence_check.py:1029`) patches `_tree_pairs` to yield a ghost crate, calls `_wasm_shipped` under both labels and asserts each label is in the message. Putting the old fixed text back turns it red (L1 below). |

## Final read of slice R1

Nothing new false. Checked in particular:

- `remote.rs`. `padding_stored_range` is the local route's `stored_range`
  and `exact_bound` (`preview.rs:1607` to `:1632`). The 24-bit refusal
  matches `stored_padding` (`value.rs:171`). The `Err(_)` arm records
  centre 0, width 0, LINEAR, `REFUSED_AUTO_WINDOW_SOURCE` and the automatic
  index, which the module comment, the constant's comment and the tests all
  describe the same way.
- `remote_route.rs`. The LINEAR hand values at centre 64 and width 128 are
  right: the lower bound is 63.5 - 63.5 = 0, stored 64 gives 64 / 127 * 255 =
  128.504, which rounds to 129, and the upper bound is 127, so 149 draws 255.
  The padded counted set (1 to 99, ranks 1 and 99) and the no-padding
  counterfactual (1 to 149, ranks 2 and 148) are right.
- `remote_independent.rs`. SIGMOID at centre 40 and width 400 gives 30,
  128, 225 and 69. The LINEAR and LINEAR_EXACT bytes 0, 64, 128 and 255 at
  -160, -60, 40 and 240 are right for both functions.
- `test_pin_and_size_check.py`. int(898 * 1.05) = 942 and int(897 * 1.05) =
  941, as the comments say. A ceiling of int(r * 1.05) jumps by 2 once in
  every 20 steps of r, so one value in 21 is skipped, as the guard's comment
  says.
- `catalogue.py`. The new fragment `byte baseline). Either reduce it or
  re-baseline the decode module` is in the decode refusal only
  (`pin_and_size_check.py:645` to `:646`). The render (`:968`), video
  (`:1043`) and mpeg2 (`:1174`) refusals share the opening words and name
  their own modules or none, as the note says.
- `licence_check.py`. The comments on `NATIVE_TREE_COMMAND`, the wasm block
  and `_rust_shipped` describe the two tree walks and no longer name
  `_walk_closure`, which is gone. The `wasm` arm's `"$@"` sits before the
  `--`, so the test does not read it. stage.mjs calls the arm with no
  arguments (`stage.mjs:38` to `:39`), so the shipped build passes none.

## Mutations

Each one was applied, run against the whole licence suite and restored with
`git checkout`.

| # | Mutation | Result |
|---|---|---|
| A1 | `--features video-worker` added to the `wasm` arm's cargo tail | Red: the new render test |
| A2 | `-Fvideo-worker` in the arm | Red: the new render test |
| A3 | `--target wasm32-wasip1` in the arm | Red: the new render test |
| A4 | `--no-default-features` in the arm | Red: the new render test |
| A5 | `--all-features` in the arm | Red: the new render test |
| C1 | `RENDER_TREE_COMMAND`'s target changed to `wasm32-wasip1` | Red: the new render test, `'wasm32-unknown-unknown' != 'wasm32-wasip1'` |
| C2 | `--target` removed from `RENDER_TREE_COMMAND` | Red: 4, the new test, the count, the no-fetch gate and the objc2 test |
| C3 | `--features video-worker` added to `RENDER_TREE_COMMAND` | Red: the new render test |
| C4 | `--no-default-features` added to `RENDER_TREE_COMMAND` | Red: 4, the new test and the count and regeneration tests |
| C5 | `-e normal` in `RENDER_TREE_COMMAND` | Red: 4, the new test and the count and regeneration tests |
| L1 | The error text set back to "the shipped wasm module's graph" | Red: `test_a_missing_record_error_names_the_module` |

## Commands

Green:
- `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` (106)
- `python3 scripts/licence_check.py binaries`
- `bin/ocelli.sh gate licences`, `gate guards`, `gate docs`
- `CARGO_TARGET_DIR=.../target-f202rev cargo test -p ocelli-folder-viewer --test remote_route` (3)
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`
- `python3 scripts/prose_check.py` (2010 files clean)

I removed `target-f202rev`. The checkout is clean apart from this report.
`gate docs` writes under the ignored `target/`.

F-202 slice R1, pass 4: 0 defects, 0 smells, 1 nitpick.

**Verdict: clean on defects and smells.** The render walk is now tied to the
`wasm` build arm the way the decode walk is tied to `wasm-decode`, and every
feature, target and default-feature drift on either side goes red. The plan
quotes the sentence the page actually writes today. N1 to N3 are closed.
The one nitpick is that AC36's criterion column should carry the same
either-or sentence its evidence column now carries.
