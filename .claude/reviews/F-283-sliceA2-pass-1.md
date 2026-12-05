# F-283 slice A2, review pass 1

Commit a6142e81 on bdc33f60, worktree `ocelli-wt/f283b`, 14 files. Read
against `.claude/plans/F-283-design.md` lines 295-484, 583-640, 745-798,
817-930, the rows AC3, AC4, AC5, AC6, AC7, AC9, AC15, AC17 and AC18, and
every lead ruling from line 1012 to the end.

## Defect

### D1. The browser suite cannot tell a cut drawn in index space from one drawn in page points

`examples/folder-viewer/tests/browser/view-tools.mjs:19-23` says the
browser rows "assert the nodes the reply reached, never recomputed
geometry". Every row counts visible node pairs, or checks that a pair's
coordinates changed. No row checks a coordinate against a hand-computed
value. AC3's verification column asks for a "Browser case reading the line
elements, the reasons and the page segment". The plan's Tests table, in its
cut geometry fixture row, says "the browser case asserts the page segment".
The AC3 rejection list names "a page line asserted in index space when it
carries page points".

Failure scenario, measured: I changed `drawCut` (page.html 13768) to write
`line[n] - 0.5` into x1, y1, x2 and y2. That puts every cut half a pixel
off, which is the quietly wrong line. `node view-tools.mjs` exited 0 and
printed "view tools: ... hold". The Rust fixture
`link_route_carries_the_hand_computed_cut` proves the reply. Nothing
proves the page.

Fix: add a browser row that reads one cut pair's x1, y1, x2 and y2 against
values hand-computed from the suite's own synthetic geometry. Series 2 is
coronal at y = 8k over the 32 by 32 axial at 1 mm spacing, so its cut in
an axial cell is the row y = 8k + 0.5 in page points (PS3.3 C.7.6.2.1.1 and
10.7.1.3). Assert it within 1e-9 and confirm that the -0.5 mutation turns
it red.

### D2. A grid line drawn in a viewport that does not hold the overlay grid passes the suite

AC4 rejects "a cut or grid line drawn in a viewport that does not hold its
toggle". `overlayGrid` (view-tools.mjs 350-379) observes only the holder,
cell 0. No row reads a non-holder's `gridLines`. AC3 row 1 does check the
cut half (`r1.cell1.cut !== 0`).

Failure scenario, measured: I removed `&& vp.overlayGrid` from the grid
branch of `applyLink` (page.html 13664 onward). Cells 1, 2 and 3 then draw
grid lines they never asked for, and `node view-tools.mjs` exited 0.

Fix: in `overlayGrid`, also observe cells 1, 2 and 3 and assert
`grid === 0` on each. Re-run the mutation to confirm it goes red.

### D3. No exclusion or parallel reason ever reaches the toggled viewport

Plan item 3 (line 313): "A viewport whose plane does not cut the toggled
viewport draws none of its lines and the reason names it." The same item
(lines 315-325) says the MPR cell and the remote-owned cell are each
"excluded as a source with its reason named in the toggled viewport". AC3
row 1 says the same, "the reason names it". AC15 rejects a silent
exclusion. AC4 says "nothing on a parallel target with the reason named"
and its browser case reads "the parallel refusal".

The page never reads a link answer's `reason`. `grep -n '\.reason'
page.html` finds only the video paths. `linkRequest` (page.html 13528,
13534) drops a remote-owned or MPR cell from the sources with a bare
`continue`, so for those exclusions not even the reply carries a reason.
The suite reads no reason in any row. README and more.html now say "the
reply names the reason". That holds for parallel pairs. It does not hold
for the remote and MPR exclusions, which are never sent.

Failure scenario: a reader toggles slice intersection beside a remote-owned
cell or an MPR cell and gets no line and no word. That is the silent
exclusion AC15 and plan item 3 reject.

Fix: write one named sentence in the toggled viewport for each excluded
source cell (remote-owned, MPR) and for a parallel or non-cutting answer.
For example, collect them while applying the reply and set them on the
status line. Assert them in the browser rows: the AC3 row 1 fourth-cell
reason, the AC4 parallel reason, and the remote-owned exclusion in
`remoteRefusals`. Alternatively, record a lead ruling that "named" means
the reply's `reason` field, amend item 3 and AC15 to match, and then drop
the claim for the remote and MPR exclusions, which are never in the reply.

## Smell

### S1. The grid count refusal writes to the sentence line, not the status line the AC names, and the sentence never clears

AC4 and plan item 5 put the count sentence "on the status line (page.html
5063)". At bdc33f60, line 5063 is `setTool`'s `status.textContent`.
`countLinkSources` (page.html 13598-13602) writes through
`setWindowNotice`, which is the window-notice slot of the tool sentence.
The toggles' other refusals (page.html 13410, 13434) use
`status.textContent`. The test reads `sentence.textContent`.
`windowNotice` is cleared only by `setTool`, `loadSeries`, `chooseWindow`
and `syncControls`. So after the grid falls back under the cap, or the
toggle goes off, the line still says "the overlay grid's lines are left
out", and it sits where window notices go.

Fix: write the sentence to `status`, as the AC names. Clear it when a
later `countLinkSources` call is within the cap. Have the test read
`#status`.

### S2. `drawGrid` makes a node pair for every refused answer, and `syncRefLayer` rescans per entry

`drawGrid` (page.html 13788) calls `lineNodes` before it checks the line.
Every parallel or null grid answer therefore creates and keeps two SVG
nodes, keyed by image, and nothing ever deletes them.
`syncRefLayer` (13729) runs once per entry and walks
`gridLines.values()` until it finds a visible pair. When the parallel
sources come first in body order, which is the common case of an axial
series beside the toggled axial cell, each call rescans every hidden pair
made so far. The cost is quadratic in the hidden count. Near the
`LINK_SOURCES` bound of 65536 that is about 2e9 node checks per reply, and
up to two nodes per source image per holder accumulate for the life of the
page. The plan makes no performance claim, but the no-slowdown rule
applies.

Fix: return before `lineNodes` when the line is null, and hide an existing
pair only if `map.get(key)` holds one. Call `syncRefLayer` once per target
at the end of `applyLink` rather than once per entry.

## Nitpick

### N1. The toggle-off comments claim an invariant that does not hold

page.html 13415-13417 says another viewport's cut nodes from this cell go
"because the follow-up body no longer names this cell as a cut source".
`setOverlayGrid`'s off branch (13448-13449) makes the same claim for grid
nodes. The claim is false whenever another viewport still holds the
toggle. That viewport is then the sole holder, and every other cell,
including this one, stays a cut source for it (`linkRequest` 13525-13530).
The hide is redone on the next reply, so the cut from this cell blinks
off, and `linkRequest`'s stale-source sweep already covers the case the
comment means. Fix: delete the other-viewport loops, or correct the
comments to say the hide is transient.

### N2. `docs/lld/viewport.md:419` reads "`LINK_SOURCES * 385 + 9` target lines"

That reads as `+ 9`. Write `LINK_SOURCES * 385 + 9 * 23724049`, or "plus
nine target lines of at most 23724049 bytes".

## Verified clean

- **Grammar and parse** (link.rs).
  - The `source <cell> <purpose> <uid> <token>` lines come first. A source
    word after a target line is refused.
  - `parse` refuses: a field past `<token>`, a purpose outside `ref`,
    `cut` and `grid`, a source cell past 8, a second `ref` line, a line
    past `LINK_SOURCES` (the check runs before the push, so 65536 is
    accepted and 65537 refused), and the one-source form (`source - tok`
    fails at `small_number`).
  - A body with sources and no target answers each source with
    `targets: []`.
  - Each refusal has a Rust case in `link_route_refuses_a_malformed_body`
    or a dedicated test. The two-ref case is still 400, and the ref plus
    cut control answers 200.
- **Per-body work**.
  - Each target's `Stack` collects its planes once and reads the Frame of
    Reference once through `common_frame`. That matches the old per-pair
    `same_frame_of_reference` for every input: a missing UID, a mixed UID
    and all images missing UIDs all refuse.
  - `answer` computes `closest_coplanar` only under
    `stack.target.scroll && source.purpose == Purpose::Ref`.
  - The self pair is skipped by cell in `link_json`.
- **Cap** (serve.rs 4546-4584).
  - `LINK_SOURCE_LINE_MAX` = 6+1+4+1+10+1+64+1+296+1 = 385.
  - `LINK_TARGET_LINE_MAX` = 6+1+1+1+5+1+1+65536*362+1 = 23724049.
  - `LINK_TARGETS = CELLS` = 9.
  - `LINK_BODY_CAP` = 65536*385 + 9*23724049 = 25231360 + 213516441 =
    238747801, below `BODY_CAP`. The const assert is kept.
  - The declared-length refusal is kept at serve.rs 3580, with the
    existing text.
- **Largest-body test**.
  - The body has 65536 lines of `source 0000000001 grid` with the 64
    character UID and the widest token, each asserted at 385 characters.
  - It has nine target lines, cells 0 to 8, each showing 65535 of 65536
    images. Each target line is 16 + 23724032 + 1 = 23724049 characters.
  - The total is exactly 238747801 = `LINK_BODY_CAP`.
  - The test accepts that body and refuses `len + 1`, so together they pin
    the equality.
  - It ran in about 3.5 s.
- **AC3 fixture.** The source token is IPP 32\0\50, IOP 0\1\0\0\0\-1,
  spacing 0.7\0.5, 128 rows and 96 columns. The target is axial with 96
  rows and 128 columns at 0.7\0.5. I recomputed the result by hand: x =
  32 / 0.5 = 64 (element 1 divides x), y from 0 to 47.5 / 0.7 =
  67.857142857142857 (element 0 divides y), page points plus 0.5. The
  direct `reference_segment` call and the reply are both asserted within
  1e-9.
- **AC4 Rust half**.
  - Body-order attribution: `link_route_attributes_each_result_to_its_source`.
  - The grid source against a coplanar stack with scroll 1 answers index
    null while the ref source answers 1.
  - The source cap refusal is tested.
  - The page's `LINK_SOURCES` is pinned against the crate value, read from
    the served page.
- **AC4 browser half.** `countLinkSources` with 65537 keeps only the ref
  entry and names 65537. It keeps 65536 whole at the cap. `linkRequest`
  builds its lines from that same `kept` array.
- **AC17**.
  - `drawLine` and `clearLine` touch only `refLines` and then call
    `syncRefLayer`.
  - `setReference(false)` calls `clearLine` per viewport.
  - `clearAllLines` now clears all three kinds through `clearImageLines`.
  - The browser rows cover `drawLine(vp, null)` on a coplanar grid holder,
    Reference lines off with cuts kept, and the refused reply.
- **AC18.** With the active cell remote-owned or imageless, only the ref
  line is omitted. The browser rows assert the bodies, cut [1, 2] and
  [1, 2, 3], and the kept cuts.
- **AC3 rows 1 to 4.** These cover the sole-holder exclusion, the active
  cell as both source and target, two holders sent once each, and the
  reply-driven move. In that move, `clearImageLines` runs at `showIndex`
  and `adoptGrey`, the `anyToggleHeld()` schedule is checked while the
  follow-up request is held, and the moved cut is checked after release.
- **Image-change sites.** `clearImageLines` replaces `clearLine` at
  `showIndex`, `adoptGrey`, `drawSignal` (the waveform display) and
  `resetViewports`. `drawCut` and `drawGrid` refuse on `signalDisplayed`.
- **link.mjs.** `git diff bdc33f60..a6142e81 -- .../link.mjs` is empty.
  Run: exit 0.
- **page-*.test.ts.** The edits add only harness function names and
  context stubs (`LINK_SOURCES`, `layout`, `viewports`). No expectation
  changed.
- **AC6.** The grey bytes are identical before, during and after both
  toggles, and `requestAdapter` is absent.
- **AC7.** view-tools.mjs is registered in the `viewer-browser`
  description and in the gate arm, after link.mjs.
- **AC15.** Recorded as open evidence. F-203 is not on the branch, and the
  predicate and sentences are driven directly. This is not counted as a
  pass.
- **Mutations.** Each was restored with `git checkout`.

  | Mutation | Result |
  |----------|--------|
  | Drop the self-pair skip | Red, `link_route_skips_the_self_pair` |
  | Compute an index for a grid pair | Red, `link_route_answers_no_index_on_a_grid_pair`. `link_body_cap_admits_the_largest_body` also timed out at 300 s, which confirms the ref-only gate is what keeps the largest body fast |
  | Whole-layer hide in `drawLine` | Red, view-tools AC17 "after drawLine(vp, null) ... layer none" |
  | Grid-only refusal made to refuse everything | Red, "kept 0 of 65537" |
  | Grid-only refusal made to refuse nothing | Red, "kept 65537 of 65537" |
  | Swap `PixelSpacing::new` arguments in `plane_from_token` | Red, `link_route_carries_the_hand_computed_cut` and six more |
  | Two extra (D1, D2) | Green, so both are coverage gaps |

- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b`, all green:
  - `cargo test -p ocelli-folder-viewer`: all suites pass, 170 in
    `tests/preview.rs`.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
    clean.
  - `rustfmt --check --edition 2024` on link.rs, serve.rs, lib.rs and
    preview.rs: clean.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `vitest` over the folder-viewer src: 541 passed.
  - Duplicate top-level declaration scan: empty at HEAD and at bdc33f60.
  - `view-tools.mjs`: exit 0. `link.mjs`: exit 0.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK.

F-283 slice A2, pass 1: 3 defects, 2 smells, 2 nitpicks.

Verdict: not clean. D1 and D2 are coverage gaps that I measured by
mutation, and D1 is the half-pixel line class. D3 is an unmet plan
requirement: either implement the named reasons or record a ruling that
narrows them. Fix and re-review.
