# F-283 slice A2, review pass 2

Fix round 6fad1947 on a6142e81, on bdc33f60, worktree `ocelli-wt/f283b`.
I reviewed `git diff a6142e81..6fad1947`, 8 files. I read it against
`.claude/plans/F-283-design.md` lines 295-337, the rows AC3, AC4, AC15, AC17
and AC18, and pass 1 in full.

## Pass 1 findings

| Pass 1 | State | Evidence |
|--------|-------|----------|
| D1, no drawn-coordinate assertion | Closed | `cutGeometry` writes AC3's fixture as two one-image series. `segmentHolds` reads both nodes of the cut pair and of a grid pair against (64.5, 0.5) to (64.5, 47.5 / 0.7 + 0.5) within 1e-9. Mutation: `drawCut` painting `line.map((v) => v - 0.5)` turned the suite red with "D1: the drawn cut in the geometry cell is ... 64,0,64,67.857...". |
| D2, grid drawn in an untoggled cell | Closed | `overlayGrid` now observes cells 1, 2 and 3 and asserts `grid === 0` on each. Mutation: removing `&& vp.overlayGrid` from applyLink's grid branch turned it red with "AC4: grid lines drew in cells that do not hold the toggle (cell1 8, cell2 4, cell3 4)". |
| D3, no named reasons | Partly closed | A parallel cut pair, a remote-owned source and an MPR source are each named in the toggled cell's `.link-note`. The browser rows assert all three: view-tools.mjs 661, 756 and the `mprSource` row. The MPR row stays open evidence until F-203 lands. Two gaps remain, D1 and D2 below. |
| S1, count sentence on the wrong line | Closed | `countLinkSources` writes `#status`. A within-cap call clears it, but only while the line still holds that sentence. The row reads `#status` and asserts `cleared === ""`. |
| S2, quadratic grid redraw | Closed for what it named | `drawCut` and `drawGrid` make no node for a null answer and hide only an existing pair. `syncRefLayer` runs once per touched target at the end of `applyLink`. AC4 now asserts 4 node pairs, not 12. A separate quadratic sweep remains, S1 below. |
| N1, toggle-off comments and blink | Closed | The other-viewport loops run only when no other shown viewport holds the toggle. The comments now describe both cases correctly. |
| N2, cap wording | Closed | `docs/lld/viewport.md:419` reads `LINK_SOURCES * 385 + 9 * 23724049` bytes. |

## Defect

### D1. A toggled cell beside one excluded cell names nothing when that cell is outlined

`linkRequest` returns null when no source is kept (page.html 13589).
`sendLink` then calls `clearAllLines` (13673), which reaches
`clearImageLines`, and that hides every `.link-note`. `applyLink` never runs,
so the `dropped` list is never shown.

Failure scenario, measured: a two-cell layout, slice intersection on in cell
0, then cell 1 outlined and put in MPR mode through the predicate
(`viewports[1].mprMode = true; scheduleLink()`). The active cell gives no
`ref` source. Cell 0 is the sole holder, so it is skipped. Cell 1 is
dropped. `kept` is empty. My probe read cell 0 as `cut 0`, note
`{hidden: true, words: ""}`, `sliceInter: true`. That is the silent
exclusion that plan item 3 and AC15 reject.

The remote-owned case takes the same path in code: a local cell beside a
remote frame that is itself outlined. That is the ordinary way to show a
remote frame next to a local one. README and more.html say "and so does a
source the page never sends" without this condition.

Fix: when `kept` is empty but `dropped` is not, write the dropped sentences
into each toggled viewport's note before clearing the lines, or keep a
request with only target lines. Add a two-cell browser row that asserts the
sentence.

### D2. The overlay grid's parallel reason is not asserted, so removing it passes

AC4 asks for "nothing on a parallel target with the reason named", and its
browser case reads "the parallel refusal". Pass 1 D3's fix listed "the AC4
parallel reason". `problems()` reads a note only in AC3 row 1 (cut pairs),
the remote row and the MPR row. The `overlayGrid` row never reads cell 0's
note, although cells 2 and 3 are axial beside the toggled axial cell 0.

Failure scenario, measured: I replaced the grid branch's
`if (!drawnAnswer(answer)) recordLinkReason(...)` (page.html 13754) with
`void 0`. `node view-tools.mjs` exited 0 with "view tools: ... hold".

Fix: in `overlayGrid`, assert that cell 0's note names Cell 2, Cell 3 and
"parallel". Confirm that the mutation above turns the suite red.

## Smell

### S1. linkRequest's stale-source sweep is O(nodes x kept)

page.html 13612-13627 calls `kept.some(...)` once for every cut and grid
node pair of every shown viewport. This code dates from a6142e81 and pass 1
missed it. After this round, `gridLines` holds only pairs a reply drew, but
those pairs persist. A grid holder beside a large non-parallel series can
hold up to `LINK_SOURCES` pairs. Against a kept list of the same size, that
is about 4e9 comparisons per request, and one request runs on every scroll
step while a toggle holds.

Fix: build `Set`s of the kept cut cells and the kept grid images once, then
test membership.

### S2. The link note sits at a fixed bottom: 30px and covers the bottom-left corner text once that corner has more than two lines

`.link-note` (page.html 349) uses `bottom: 30px`. The `.bl` corner is a
multi-line list (page.html 7985-8006): Image, Instance, Frame, Location,
Thickness, kVp and mAs, TR and TE.

Measured on the synthetic folder at 1600 by 1000: `.bl` had two lines and
spanned top 486.1 to bottom 518.5. The note spanned 452.1 to 484.5, which
clears by 1.6 px. Each line is about 16.2 px. A real CT corner with
Location, Thickness and kVp/mAs has five lines, which would put its top
near 437.5, inside the note. The reason sentences would then be painted
over the acquisition corner text.

Fix: position the note relative to the corner block, for example inside a
shared bottom-left stack, so the two cannot overlap.

## Nitpick

### N1. The reply's reason token is shown raw

`linkReasonWords` (page.html 13797) writes "Cell 2 draws no line:
parallel." and would write "...: frame-of-reference." or "...: no-plane.".
The ruling allows the reply's reason. A word map for the five tokens
(link.rs 306-312 and the three `refused` literals) would read as a
sentence, not a protocol field.

### N2. Toggle-off clears a note that the other toggle still holds

`setSliceInter(false)` and `setOverlayGrid(false)` call
`showLinkNote(vp, "")` (page.html 13434, 13466). They do this even when the
other toggle still holds in `vp`, so that toggle's reasons blink off until
the follow-up reply writes them again. This is the same blink class as pass
1 N1.

### N3. The cap sentence stays when no further link request is built

The status line clears only from a within-cap `countLinkSources` call. It
stays if the layout goes to one cell, or if the grid goes off while Reference
lines and linked scroll are off. In both cases `linkWanted()` (13505) is
false, so no further request is built and no call clears it. It does yield
to any later status message.

## Verified clean

- **D3 sentences in the browser.**
  - Run output, AC3 row 1: cell 0's note names Cell 2 and Cell 3,
    "parallel".
  - Remote row: "Cell 3 ... a remote frame owns it".
  - MPR row: "Cell 3 draws no line: an MPR mode draws its plane in the
    volume worker, so no local geometry is computed from it." This is open
    evidence until F-203, driven through `mprCell`'s `mprMode` state.
  - No product sentence carries a story ID. The new README and more.html
    text has none.
  - use.html makes no claim about the reasons. Its only mention is the
    waveform refusal list at 1026, which still holds.
  - README and more.html are true apart from the D1 condition.
- **AC18 imageless flake fix (view-tools.mjs 560-587).**
  - `scheduleLink` sets `linkState.busy` synchronously whenever
    `linkWanted()` holds. The second `!linkState.busy` wait therefore
    cannot pass before the send, and once busy drops, the route handler
    has recorded the body.
  - `link.bodies.at(sent)` is the first request after the drain, and it is
    built with cell 5 outlined.
  - If no request were sent, the body would be "" and `cutCells` would be
    `[]`, which is red. The assertions on `refLines` and `cutCells` are
    unchanged.
  - `cell0` is now read after the reply is applied, not after a release.
    That is no weaker than the old held form, which asserted nothing while
    held.
- **Dedup and order.**
  - `dropped` names a cell once across the cut and grid loops.
  - `applyLink` names a dropped cell before a reply reason for the same
    cell.
  - `recordLinkReason` keeps the first reason per source cell.
  - Non-holders get their note cleared.
  - The vitest harness edits only add a `status` stub. No expectation
    changed.
- **Duplicate top-level declaration scan** (parse-based `dupscan.mjs`
  against the bdc33f60 copy in `rev-283a2p2/`): "No new duplicates against
  base".
- **Mutations.** Each was rebuilt through view-tools.mjs's own release
  build, run one at a time, and restored with `git checkout`.

  | Mutation | Result |
  |----------|--------|
  | `drawCut` at `line - 0.5` | Red, D1 geometry row |
  | Drop `&& vp.overlayGrid` in applyLink | Red, AC4 untoggled cells |
  | Drop the grid branch's `recordLinkReason` | Green, D2 above |
  | Two cells, outlined MPR neighbour (probe) | Note hidden, D1 above |

- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b`, all green:
  - `cargo test -p ocelli-folder-viewer`: all suites pass, 170 in
    `tests/preview.rs`.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
    clean.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 541 passed.
  - `view-tools.mjs`: exit 0. `link.mjs`: exit 0.
  - `bin/ocelli.sh gate viewer-browser`: ALL GREEN.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK.
  - The probe files were deleted, and git status is as found.

F-283 slice A2, pass 2: 2 defects, 2 smells, 3 nitpicks.

Verdict: not clean. Pass 1's D1, D2, S1, S2, N1 and N2 are closed. D3 is
closed for the shapes it named, but two gaps remain. D1 is a silent
exclusion that I measured, in an ordinary two-cell layout. D2 is a
coverage gap that I measured by mutation. Fix and re-review.
