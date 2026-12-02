F-284 slice B pass 7: 1 defects, 0 smells, 0 nitpicks.

HEAD f85ef71a, fix round 7, on the rulings after slice B review pass 6
(`.claude/plans/F-284-design.md` lines 1362 to 1366), worktree
`ocelli-wt/f284`. I reviewed `git diff f85ef71a^ f85ef71a` against
`.claude/reviews/F-284-sliceB-pass-6.md`, the rulings and
`.claude/scratch/F-284-sliceB-extract.md`, then made a closing pass over
the slice's pointer paths. page.html was read by grep and bounded ranges
only. I applied each mutation alone, ran the suite on its own and
restored page.html with `git checkout` of that file. The probes ran from
my scratch directory against the clean tree.

## Defects

| ID | Finding |
|----|---------|
| D1 | **A second pointer can still start a pan, zoom or W/L drag on the sculpt's own cell mid-sculpt. The view moves under the held drag and the push commits a point outside the picture.** The fix guards `activateUnder` (page.html:14156) and `sculptBegin` (page.html:10078). `onPointerDown` (page.html:9157-9213) has no sculpt check of its own. A second press on the active cell with `ctrlKey` set gets `pointerMode` "pan" (page.html:9150). A press with button 1 or 2, a pen's barrel button for example, gets the profile's middle or right mode. Either one skips the `mode === "sculpt"` branch at page.html:9192 and builds a generic `drag` with its own capture at page.html:9200-9213. That breaks the pass 5 ruling that a held sculpt holds the view "for every input", and the pass 6 ruling that it "owns the pointer". The sculptBegin comment and the hold row's comment both make that claim. Probe P2 held a mouse sculpt in the 2 by 1 layout and sent a CDP touch with modifiers 2 (Ctrl) on cell 0. `drag` became `{id: 3, mode: "pan"}`, the image corner mapping moved, and `sculpt` stayed held on pointer 1. Probe P4 used the hold row's ring, columns 118 to 126 of the 128 column synthetic. A mouse sculpt pressed at column 125, a Ctrl touch panned the view 200 client px left, and the mouse was then driven right in the current view. The committed ring's largest x read 145.99 image px with one history entry. That is the stale extent defect of pass 4 D2, reached through a second pointer. A press on a mark's band is safe because bindShape tests `tool === "sculpt"` (page.html:11404) before the Ctrl branch. Fix: make `onPointerDown` return while a sculpt is held, before the eraser, sculpt and generic drag branches (`if (sculpt) return;` after the `viewportAt` check). Add a row to the hold case that presses a second pointer with `ctrlKey` (and one with button 2) on cell 0 mid-drag and asserts `drag` stays null and the view is unchanged. |

## Smells

None.

## Nitpicks

None.

## Pass 6's findings

| Pass 6 | Status | Evidence |
|--------|--------|----------|
| D1 | Closed as ruled. See D1 above for the generic drag route the ruling's two guards do not reach | `activateUnder` now guards `sculpt` (page.html:14156) and `sculptBegin` returns while one is held (page.html:10078), before it reads the target or takes a capture. The new rows press a touch pointer 7 on cell 1 and a pen pointer 8 on cell 0 mid-drag. They assert that the active cell, the held drag's pointer, cell, key and tracking, and the ring are unchanged, and that the drag commits exactly one entry, which undo and redo walk. M1 and M2 below go red. Probe P3: a plain mouse press after the drag ends sculpts again with one entry |
| S1 | Closed | `remoteLostPointerCapture` ends the sculpt through `sculptEnd` when `sculpt.pointer === event.pointerId` (page.html:3678), so the push commits. After a normal pointerup, `sculptEnd` has already nulled `sculpt` before the implicit release's lostpointercapture fires, so nothing runs twice (P1 event log). On pointercancel, confirmed by reading: `wrap` routes it to `onPointerUp` (page.html:4575), which reaches `sculptEnd` at page.html:9410-9411. The early returns before that line are the remote waveform, a remote drag, a signal display, a remote-owned cell and a gesture on a cell without local action. A sculpt cannot begin under any of them, and pointercancel's implicit capture release now ends the sculpt through lostpointercapture anyway. Probe P1: a touch sculpt pressed on the polygon band keeps its drag through `wrap.setPointerCapture`. Chromium fires no lostpointercapture for the implicit capture handover, and the touch sculpt commits one entry. The new row calls `releasePointerCapture` alone, then asserts the drag ended, one entry, ArrowDown acting and the undo restoring the ring. M3 and M4 go red |
| N1 | Closed | marks-history.mjs:990-994 now says "as a move drag does for the wheel" and names the keyboard's view guard as covering the sculpt drag |

## The ESLint change

`sculpt` and `wrap` join `activeCell` as `readonly` in the
`examples/folder-viewer/tests/browser/**/*.mjs` block (eslint.config.js:664-668).
That block already grants page names such as `drag`, `notes` and `cache`.
Neither name is assigned in the directory. Every other file that uses
`wrap` declares its own local or uses it as an object key (metadata.mjs:364,
dicomweb.mjs:286). `npm run lint` exits 0. The change follows the
block's convention and weakens nothing the suites rely on.

## Mutations and probes, each alone

| Change | Suite | Result |
|--------|-------|--------|
| M1 `sculpt` removed from the `activateUnder` guard | marks-history.mjs | Red, "a second pointer's press on the other cell during the sculpt drag made that cell active" |
| M2 `if (sculpt) return;` removed from `sculptBegin` | marks-history.mjs | Red, "a second pointer's press on the drag's own cell replaced the held sculpt drag", pointer 8 after 1 |
| M3 the lostpointercapture `sculptEnd` line removed | marks-history.mjs | Red, "releasing the capture without a pointerup left the sculpt drag held" |
| M4 that line sets `sculpt = null` without `sculptEnd` | marks-history.mjs | Red, "the capture loss commit added 0 history entries, not one" |
| P1 a CDP touch sculpt on the ring's band | probe | Drag held across the moves, one entry, no early lostpointercapture |
| P2 a Ctrl touch on the sculpt's cell mid-drag | probe | A pan `drag` started and the view moved with the sculpt held, D1 |
| P3 a plain press after a drag ends | probe | Sculpts again, one entry |
| P4 P2 at the right edge, panned left, driven right | probe | A committed point at x 145.99 of 128, D1 |

## Verified clean

- `npx vitest run packages/core/src/sculpt.test.ts`: 45 passed.
- `npx vitest run examples/folder-viewer`: 569 passed.
- `npm run lint`: 0. `npx tsc --build --force`: 0.
- `npm run build --workspace packages/core`: 0.
- marks-history.mjs, marks.mjs and conformance.mjs, each on its own under
  the 900 s bound: exit 0, and marks-history.mjs went red under every
  mutation above.
- `python3 scripts/prose_check.py`: OK, 2105 files.
- Duplicate top-level declaration scan of page.html: exit 0.
- No `target/` at the worktree root. page.html is restored and git status
  matches what I found, apart from this report. Both probe viewers, PIDs
  11468 and 14687, were stopped by PID through `stopByPid`.

Verdict: not clean. D1 needs a sculpt guard at the top of `onPointerDown`
and a hold row with a Ctrl or barrel second press on the sculpt's own
cell.
