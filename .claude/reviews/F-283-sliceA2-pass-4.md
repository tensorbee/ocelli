# F-283 slice A2, review pass 4

Fix round f5b454e1 on 9275844b, on 6fad1947, on a6142e81, on bdc33f60,
worktree `ocelli-wt/f283b`. I reviewed `git show HEAD`, 4 files, against
pass 3 in full. I then probed the other ways a cell stops being shown or
stops being a local source, and read the whole slice, `git diff
bdc33f60..HEAD`, 17 files, for anything new. I read page.html by grep and
bounded ranges only.

## Pass 3 findings

| Pass 3 | State | Evidence |
|--------|-------|----------|
| D1, one-cell layout leaves a cut and grid drawn from a hidden cell | Closed | `scheduleLink`'s `!linkWanted()` branch now calls `clearLinkGeometry()` and `settleLinkNotes([])` after `clearLinkCapSentence()` (page.html 13544-13556). `setLayout` itself is unchanged and still calls `clearLine` for hidden cells and then `scheduleLink` (13245, 13263). The new `oneCellHidesSources` row asserts `cut 0` and `grid 0` after the 1 by 1 layout. Mutation: removing both new calls turned view-tools.mjs red with "D1: after the one-cell layout cell 0 keeps cut 1 and grid 4 drawn from the hidden cell 1, not none". Restored with `git checkout`. See S1 for the settle half. |
| N1, four reason sentences untested | Closed | The new vitest block in page-remote.test.ts runs the real `LINK_REASON_WORDS` and `linkReasonWords` and asserts all seven sentences and the exact key set. Mutation: deleting the `no-plane` key turned two rows red. Restored. |
| N1, an unknown token drops its reason | Open, as N1 below | |
| N1, not-coplanar wording | Closed | Listed under "Verified clean". |

## Defect

### D1. A cell that goes remote-displayed through the real UI leaves its cut and grid lines drawn in the toggled cell

`showRemoteFrame` sets `vp.remoteDisplayed = true` and calls `clearLine(vp)`
on the remote cell (page.html 3973, 3999). It never calls `scheduleLink`.
No request is built, so `linkRequest` never records the `remote` exclusion
and its sweep never runs. The toggled cell keeps the cut and grid nodes it
drew from the cell's local image, which the cell no longer shows.

Failure scenario, measured with a temporary probe built on view-tools.mjs's
own helpers and release build, then deleted. A 2 by 1 layout on the
remote-capable origin, axial series 1 in cell 0, coronal series 2 in cell
1, and slice intersection and the overlay grid both on in cell 0. Before:
cell 0 `cut 1`, `grid 4`. Cell 1 is then outlined, and the remote instance
is fetched and displayed through `#source-dicomweb` and `#remote-display`
until `#remote-state` reads the SHOWN sentence. After 3 s: cell 1
`remoteDisplayed true`, cell 0 still `cut 1` with node
`0.5,0.5,31.5,0.5` keyed to cell 1, `grid 4`, and the note hidden. A manual
`scheduleLink()` then gives `cut 0`, `grid 0` and the note "Cell 1 draws no
line: a remote frame owns it, so no local geometry is computed from it."
That proves the exclusion code is right and only the trigger is missing.

So the only image beside a remote frame carries lines from a plane that is
not on screen, and no notice says so. That is a drawn line that is quietly
wrong. README.md and more.html both say a remote-owned source draws nothing
and is named beside the toggled viewport's notices. That is false on this
path. The `excludedRemote` row cannot see it, because it sets
`remoteDisplayed` directly and then calls `scheduleLink()` itself
(view-tools.mjs 630-634). `remoteRefusals` drives the real UI, but its
remote cell 3 is axial and parallel to cell 0, so it never had a cut to
leave behind.

The reverse path is not measured. Show local runs `showIndex` only when the
released cell is the active one (page.html 2261). An inactive released
cell would therefore not reschedule, and the toggled cell's lines from it
would stay absent until the next schedule. That is a missing line, not a
wrong one.

Fix: schedule the link wherever a cell's remote display starts or ends.
Add a real-UI row in which the remote cell was a cut and grid source, and
assert `cut 0`, `grid 0` and the remote sentence afterwards.

## Smell

### S1. The new row cannot fail on the settle half of the fix

In `oneCellHidesSources`, cell 0's note is hidden before the layout change.
The coronal pair has no reason to name, so the after-note assertion holds
whether or not `settleLinkNotes([])` runs. Mutation: keeping
`clearLinkGeometry()` and deleting only `settleLinkNotes([])` left
view-tools.mjs at exit 0. Without the settle, a note naming a cell that is
no longer shown stays on screen. With the fix in place, the probe below
(P1) shows the note clearing. No test proves it.

Fix: start the row, or a sibling row, from a note that is already showing,
for example cell 1 on the parallel series 3, and assert that the note
clears after the 1 by 1 layout.

## Nitpick

### N1. An unmapped token still loses its reason, and the test's title says it does not

`linkReasonWords` returns "Cell N draws no line." for a token not in the
map (page.html 13857-13860). The new row "names an unknown token's cell
rather than dropping the reason" asserts exactly that sentence, so the
behaviour is pinned rather than fixed, and the title is untrue: the reason
is dropped. The token inventory in the test is written out by hand. A new
`refused(...)` literal or `reason_of` arm in link.rs therefore still passes
every test and reaches the note with no reason. Fix: either have the
fallback carry something that marks an unmapped reason, or derive the
token list in the test from link.rs. Then retitle the row.

## Verified clean

- **Other ways a cell stops being shown or stops being a local source**,
  measured with the same temporary probe (deleted):

  | Path | Result |
  |------|--------|
  | P1, 2 by 1 with a parallel note "Cell 1 draws no line: the planes are parallel.", then 1 by 1 | `cut 0`, note hidden. Clean. |
  | P2, 2 by 2 with cut keys 1 and 2 and grid 4, then 2 by 1 | `cut 1`, and only key 1 is shown. `grid 4` is kept because cells 1 and 2 show the same series 2, so the kept images are those of the still-shown cell 1. The note for the hidden cell 3 cleared. Clean, through `linkRequest`'s sweep. |
  | P3, cell 1 remote-displayed through the real UI | Stale `cut 1`, `grid 4`, no note. D1 above. |
  | P4, cell 1 `mprMode = true` with no schedule | `cut 1`, `grid 4` stay until a schedule. Then `cut 0`, `grid 0` and the MPR sentence. Not a defect today: `mprMode` is set nowhere on this branch (grep finds no assignment), and the page says the predicate "is false today". F-203's mode entry will have to schedule the link, as D1 shows the remote path must. |

- **N1 token inventory against link.rs.** `answer` emits
  `frame-of-reference`, `no-plane` (twice) and `degenerate` as `refused`
  literals (link.rs 268-277). `reason_of` emits `not-coplanar`, `parallel`
  and `degenerate` (306-312). The page adds `remote` and `mpr`. The vitest
  key-set row is exactly those seven.
- **not-coplanar wording.** `closest_coplanar` returns `NotCoplanar` when
  `abs(dot(source normal, shown normal))` is not above `COPLANAR_DOT`, 0.9.
  That is cornerstone3D 5.8.2's `areViewportsCoplanar`, and a NaN dot is
  refused too (`crates/ocelli-viewport/src/link.rs` 28, 76-84). "the shown
  image's plane is not aligned with the source's" is an orientation
  sentence and is true of that test. The new comment correctly says the
  token is reachable only through a `ref` answer, and `applyLink` records
  reasons only for `cut` and `grid`.
- **The `!linkWanted()` branch's side effects.** `clearLinkGeometry` bumps
  `linkState.ticket`, so a reply still in flight when the state stops being
  wanted is dropped by `sendLink`'s ticket check. That is correct. The
  branch skips `remoteDisplayed` cells, as the empty-request path does.
- **Slice read** (`git diff bdc33f60..HEAD`). `applyLink` draws each kind
  only where its toggle holds, and only after the load token, view index
  and displayed image re-checks. The `ref` entry draws only while Reference
  lines hold and the target does not hold slice intersection, as
  docs/lld/viewport.md says. `drawCut` and `drawGrid` hide a held pair on a
  null answer. Apart from D1, I found no new drawn-line defect.
- **README.md, use.html and more.html.** These are true except for the
  remote exclusion sentence in README.md and more.html, which is false on
  D1's path and true once D1 is fixed. The use.html waveform refusal list
  now names slice intersection and the overlay grid. The more.html parity
  row drops both from "still need controls", which is true.
- **Duplicate top-level declaration scan.** I ran the parse-based
  `dupscan.mjs` from the canonical checkout. It printed no duplicates.
- **Mutations.** Each was run one at a time and restored with
  `git checkout`.

  | Mutation | Result |
  |----------|--------|
  | Both new calls in the `!linkWanted()` branch removed | Red, D1 one-cell row |
  | Only `settleLinkNotes([])` removed | Green, S1 |
  | `no-plane` key deleted from `LINK_REASON_WORDS` | Red, two vitest rows |

- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b`, all green on
  the restored tree:
  - `cargo test -p ocelli-folder-viewer`: 597 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
    clean.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 550 passed.
  - `view-tools.mjs`: exit 0. `link.mjs`: exit 0.
  - `bin/ocelli.sh gate viewer-browser`: ALL GREEN.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK.
  - The probe file was deleted. git status is as found apart from this
    report.

F-283 slice A2, pass 4: 1 defect, 1 smell, 1 nitpick.

Verdict: not clean. Pass 3's D1 is closed for layout changes, and the
revert turns the new row red. A sibling path is still open and measured.
When a cell goes remote-displayed through the real UI, nothing schedules
the link, so the toggled cell keeps cut and grid lines from a plane that
is no longer shown, and no notice names the exclusion. Fix and re-review.
