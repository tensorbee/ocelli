# F-283 slice A2, review pass 3

Fix round 9275844b on 6fad1947, on a6142e81, on bdc33f60, worktree
`ocelli-wt/f283b`. I reviewed `git show HEAD`, 7 files, against pass 2 in
full and the coordinator's rulings for D1, S2 and N1. I then read the whole
slice, `git diff bdc33f60..HEAD`, 16 files, for anything new. I read
page.html by grep and bounded ranges only.

## Pass 2 findings

| Pass 2 | State | Evidence |
|--------|-------|----------|
| D1, every source excluded names nothing | Closed | `linkRequest(record)` writes `record.dropped` before `countLinkSources` (page.html 13616). On a null request `sendLink` calls `clearLinkGeometry` and `settleLinkNotes(record.dropped)` (13723-13724). The line nodes clear and each toggled shown cell names the exclusions. New rows `excludedMpr` and `excludedRemote` assert `cut 0` and a note naming Cell 1 with "MPR" or "remote". Run output: "Cell 1 draws no line: a remote frame owns it, so no local geometry is computed from it." Mutation: restoring `clearAllLines()` and dropping `settleLinkNotes` turned view-tools.mjs red with "D1: the toggled cell's notice does not name the excluded MPR source" and the same for remote. |
| D2, grid parallel reason unasserted | Closed | `problems()` now reads `r4.cell0`'s note for Cell 2, Cell 3 and "the planes are parallel". Mutation: the grid branch's `recordLinkReason` replaced with `void 0` (13804) turned it red with "AC4: the toggled cell's notice does not name the grid's parallel sources" and the N2 settled row. |
| S1, O(nodes x kept) sweep | Closed | `keptCuts` and `keptGrids` are built once over `kept` (13644-13649). The sweep then does one `Set.has` per node pair (13650-13667). That is linear in kept plus nodes. |
| S2, note covers the corner text | Closed | `.bl-stack` is a bottom-left flex column holding the note above `.bl`, both `position: static` (page.html 346-368, 959-962). Stacking holds: the stack has z-index auto but follows `.frame` in tree order, so it still paints over the stage and the ref layer. The `noteClearsCorner` row drives a five-line corner and reads both boxes as not intersecting. Mutation: restoring `.bl { bottom: 8px }`, the note's `bottom: 30px` and the sibling markup turned it red with "S2: the link note's box intersects the five-line corner text's box". |
| N1, raw reason token | Closed, with N1 below | `LINK_REASON_WORDS` (13837) maps all seven tokens, listed under "Verified clean". No sentence carries a story ID. |
| N2, toggle-off blinks the other toggle's note | Closed | Each toggle-off clears the note only when the other toggle is off (13454, 13488). The `toggleOffKeepsNote` row asserts the note held while the reply is held and settled after release. |
| N3, cap sentence outlives its state | Closed | `clearLinkCapSentence` is factored out, and `scheduleLink` calls it whenever `linkWanted()` is false (13544-13550). The `capClearsWhenUnwanted` row asserts it clears after the grid goes off with Reference lines off, and after one cell. |

## Defect

### D1. Going to one cell leaves a toggled cell's cut and grid lines drawn from cells no longer shown

`setLayout` calls `clearLine` only for the hidden cells (page.html 13245). It
then calls `scheduleLink`. With one cell, `linkWanted()` is false, so
`scheduleLink` clears only the cap sentence and returns (13544-13550). No
request is built, so `linkRequest`'s stale-source sweep never runs. Nothing
hides the cut or grid nodes the shown cell holds from the cells that are now
hidden.

Failure scenario, measured with a temporary probe built on view-tools.mjs's
own helpers and release build, then deleted: a two-cell layout, axial in
cell 0, coronal in cell 1, slice intersection on in cell 0, then the 1 by 1
layout. Before: cell 0 `cut 1`. After, with `layout 1`: cell 0 `cut 1`,
layer `""`, node `0.5,0.5,31.5,0.5` keyed to cell 1. The only shown image
carries a cut line from a viewport that is not on screen. That is a drawn
line that is quietly wrong.

The grid takes the same path in code, because `gridLines` pairs are hidden
only by the sweep, a null answer or a toggle-off. Round 2's own comment at
13545 names "a layout of one cell" as a path where no request is built, and
it cleared only the status sentence there.

Fix: when `linkWanted()` is false, hide every cut and grid node and settle
the notices as the empty-request path already does. Alternatively, have
`setLayout` hide the shown cells' nodes keyed to cells that went hidden.
Add a row: toggle on in two cells, go to one cell, assert `cut 0` and
`grid 0`.

## Nitpick

### N1. Four of the seven reason sentences are unasserted, and an unmapped token drops its reason silently

The browser rows assert only the `parallel`, `mpr` and `remote` sentences.
No test reads `frame-of-reference`, `no-plane`, `degenerate` or
`not-coplanar`, and `grep` finds none of them outside page.html and
link.rs. Deleting one key from `LINK_REASON_WORDS` therefore stays green.
For an unknown token, `linkReasonWords` writes "Cell N draws no line." with
no reason. A token added to `reason_of` would then lose its reason without
any failure.

`not-coplanar` cannot reach the note. link.rs sets it only for the `ref`
purpose, and `applyLink` records reasons only for `cut` and `grid`. Its
sentence, "no image of the series shares the source image's plane", is also
loose: `LinkError::NotCoplanar` means the shown target's normal is not
within `COPLANAR_DOT` of the source's, which is an orientation test.

Fix: add a vitest row that feeds each link.rs token to `linkReasonWords` and
asserts a sentence. Either drop the unreachable entry or word it as an
orientation.

## Verified clean

- **N1 token inventory.** link.rs emits `frame-of-reference`, `no-plane` and
  `degenerate` as `refused` literals (link.rs 268-277), and `not-coplanar`,
  `parallel` and `degenerate` through `reason_of` (306-312). The page adds
  `remote` and `mpr`. All seven keys are in `LINK_REASON_WORDS`.
  - `parallel`, "the planes are parallel": true. `reference_segment`
    refuses when `abs(dot)` is above `1 - PLANE_EPSILON`.
  - `frame-of-reference`, "the two series do not share a frame of
    reference": true. `common_frame` returns none on a missing or differing
    UID, which PS3.3 C.7.4.1.1.1 says identifies none.
  - `no-plane`, "an image of the pair carries no plane": true. The refusal
    covers the source plane or any listed image of the target's series.
  - `degenerate`, "the drawn image's geometry is degenerate": true for
    `reference_segment`'s zero-spacing and non-finite cases on the drawn
    target.
  - `remote` and `mpr`: true. They are unchanged from round 1.
  - No product sentence carries a story ID. The only ID nearby is
    "(plan item 3, AC15)", and it is in a code comment at 13720.
- **README.md and more.html.** The new sentences are true of the code. The
  first says that when every candidate source is excluded, nothing is sent
  and the exclusions are still named. The second says the count sentence
  clears even when no further request is built. Neither lists a reason
  sentence, so N1 leaves them true.
- **The empty-request path.** `clearLinkGeometry` matches `clearImageLines`
  except that it leaves the notes alone. It skips a remote-displayed cell
  the same way. `settleLinkNotes` clears every untoggled or unshown cell's
  note. A null request from `!targets.length` also carries the recorded
  exclusions, which is correct.
- **link.rs slice.** `common_frame` plus one comparison is equivalent to
  the old per-image `same_frame_of_reference`, because parse refuses an
  empty target list. `cut` and `grid` never take a scroll index, so they
  draw against the shown plane. `applyLink` handles the `ref` source first,
  because it is pushed first. A target that the ref answer moved fails the
  `viewIndex` check for its later cut and grid entries, so it never draws
  against the old plane.
- **Duplicate top-level declaration scan** (parse-based `dupscan.mjs` from
  the canonical checkout): no duplicates printed. The six new top-level
  names are each declared once.
- **Mutations.** Each was built through view-tools.mjs's own release build,
  run one at a time, and restored with `git checkout`.

  | Mutation | Result |
  |----------|--------|
  | Grid branch's `recordLinkReason` removed (D2) | Red, AC4 note rows |
  | `clearAllLines()` on a null request, no `settleLinkNotes` (D1) | Red, D1 MPR and remote rows |
  | Note back to `bottom: 30px` as a sibling of `.bl` (S2) | Red, S2 intersect row |
  | Probe: two cells, cut on, then one cell | `cut 1` stays, D1 above |

- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b`, all green on
  the restored tree:
  - `cargo test -p ocelli-folder-viewer`: 597 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
    clean.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 541 passed.
  - `view-tools.mjs`: exit 0. `link.mjs`: exit 0.
  - `bin/ocelli.sh gate viewer-browser`: ALL GREEN.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK.
  - The probe file was deleted, and git status is as found apart from this
    report.

F-283 slice A2, pass 3: 1 defect, 0 smells, 1 nitpick.

Verdict: not clean. Every pass 2 finding is closed, and the three requested
reverts each turn view-tools.mjs red. D1 is new and measured: after the
layout goes to one cell, the only shown image keeps a cut line drawn from a
viewport that is no longer on screen. Fix and re-review.
