F-284 slice B pass 8: 1 defects, 1 smells, 0 nitpicks.

HEAD 2fbbdc93, fix round 8, on the lead ruling after slice B review pass 7
(`.claude/plans/F-284-design.md` line 1368), worktree `ocelli-wt/f284`. I
reviewed `git diff 2fbbdc93^ 2fbbdc93` against
`.claude/reviews/F-284-sliceB-pass-7.md` and the ruling. page.html was read
by grep and bounded ranges only. Probes ran from
`scratchpad/review-284-p8/probe.mjs` against the clean tree, and each
mutation was applied alone and restored with `git checkout` of the files it
touched.

## What the guard closes

The new `if (sculpt) return;` (page.html:9174) sits after the
`viewportAt` check and before `remoteLocalAction`, the tile branch, the
middle button `preventDefault`, `pointerMode`, the eraser, the sculptor and
the generic drag. The statements above it are the signal display branch,
the remote owned branch and the `viewportAt` check. None of them can run
on the held sculpt's cell, because a sculpt begins only on a local cell
showing an image, `activateUnder` (page.html:14163) refuses to change the
active cell while it is held, and a press on another cell returns at the
`viewportAt` check. Tile mode cannot be entered while it is held, because
the keyboard and the active cell are both held. The other listeners on the
viewport are `contextmenu` (page.html:4559, only `preventDefault`),
`dblclick` (page.html:4562, acts only on a click draft, which `setTool`
cancels before a sculpt), the document capture listeners that close the
layout picker, the link menu and the tooltip (page.html:4400, 4413, 4654,
harmless), `bindShape` (page.html:11377, which with `tool === "sculpt"`
reaches `sculptBegin` and its own guard), and the handle grip, D1 below.
There is no lens or MPR press listener on the viewport.

Probe results with a mouse sculpt held on cell 0 of a 2 by 1 layout:

| Second press | drag | view | active cell | sculpt |
|--------------|------|------|-------------|--------|
| CDP touch with Ctrl (modifiers 2), moved 120 px | null | unchanged | 0 | pointer 1 |
| CDP touch, no modifier, moved 120 px | null | unchanged | 0 | pointer 1 |
| Chorded right button on the held mouse, then a move | null | unchanged | 0 | pointer 1 |
| Chorded middle button on the held mouse, then a move | null | unchanged | 0 | pointer 1 |
| CDP pen with button 2 (barrel), moved 80 px | null | unchanged | 0 | pointer 1 |

The hold then committed exactly one history entry. A chorded button on the
held mouse fires `pointermove`, not `pointerdown`, so it reaches
`sculptMove` for the same pointer, which is correct.

## Defects

| ID | Finding |
|----|---------|
| D1 | **A second pointer on a selection handle starts a grip drag under the held sculpt, moves the sculpted ring's own points and commits a history entry mid-sculpt.** `beginGrip` (page.html:11489-11511) has no sculpt check. It runs from the handle's own listener (page.html:11576) and calls `stopPropagation` (page.html:11507), so the new guard in `onPointerDown` never sees the press. Handles stay on screen under the sculpt tool, because `setTool` (page.html:5193-5224) does not clear `selected` and `sculptMove` repaints the selection on every push (page.html:10141). Probe: with the pan tool, a click on the ring's band selected it (26 handles shown), the sculpt tool was chosen, a mouse sculpt was held on the ring, and a CDP touch pressed the handle at the ring's first point. `grip` became `{pointer: 5, index: 29}` with `sculpt` still held on pointer 1, the touch's end committed one history entry while the sculpt was still held, `selected` changed from 3 to 4, and the mouse's pointerup committed a second. One sculpt gesture became two entries, with the first sculpt pushes folded into the grip's entry, which breaks `sculptEnd`'s "one history entry for the whole push" (page.html:10144), the pass 6 ruling that a held sculpt owns the pointer, and the new comment at page.html:9168-9173 that "no second pointer starts a pan, zoom, window or any other drag under it". Fix: make `beginGrip` return while a sculpt is held, before its `stopPropagation`, for example `if (sculpt) return;` beside its first guards. By reading, the reverse holds too: `sculptBegin` (page.html:10085) refuses only a held sculpt, so a held grip, move or drag does not stop a second pointer from starting a sculpt. Refusing `grip`, `move` and `drag` there as well closes both directions. Add a hold row that selects the ring before choosing the sculptor, presses a second pointer on one of its handles mid-sculpt, and asserts `grip` stays null and the drag commits exactly one entry. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **The new row's view and bounds assertions cannot fail, so the row proves less than its comment says.** The row (marks-history.mjs:1172-1226) dispatches two `pointerdown` events and never moves either pointer, so even an unguarded generic drag leaves the view and the ring where they were. The implementer's note that those two checks "cannot go red on their own" is accurate, and the reason is that nothing drives them, not only that the drag check fires first. Mutation M2 removed the guard and replaced both `drag !== null` checks with `false`. The suite went red only at a later, unrelated row, "the sculpt drag's history entry did not restore the drawn ring", not at the view or bounds checks. The ruling asked for all three assertions, and two of them are inert. A later change that lets a second press move the view through a route that does not set `drag` passes this row unseen. Fix: after each second press, dispatch `pointermove` events for that pointer across the cell, for example 200 client px left as pass 7's probe P4 did, then drive the held sculpt toward the picture's edge before reading the view and the ring. With the guard removed and the drag checks disabled, the view check and the bounds check should then each go red on their own. |

## Nitpicks

None.

## Pass 7's findings

| Pass 7 | Status | Evidence |
|--------|--------|----------|
| D1 | Closed for the generic drag route, as ruled. D1 above is the handle grip route the guard cannot reach | The guard at page.html:9174 refuses every `onPointerDown` press while a sculpt is held. The five probe rows above changed nothing. M1 goes red |

## Mutations, each alone

| Change | Suite | Result |
|--------|-------|--------|
| M1 `if (sculpt) return;` removed from `onPointerDown` | marks-history.mjs | Red, "a second pointer's Control press on the drag's own cell started a drag under the held sculpt" |
| M2 M1 plus both `drag !== null` checks in the new row set to `false` | marks-history.mjs | Red only at the later row "the sculpt drag's history entry did not restore the drawn ring". The view and bounds checks stayed green, S1 |

## Verified clean

- `npx vitest run examples/folder-viewer`: 569 passed.
- `npm run lint`: 0. `npx tsc --build --force`: 0.
- `npm run build --workspace packages/core`: 0.
- marks-history.mjs on its own under the 900 s bound: exit 0.
- `python3 scripts/prose_check.py`: OK, 2106 files.
- Duplicate top-level declaration scan of page.html: exit 0.
- A `target/` at the worktree root was removed. page.html and
  marks-history.mjs are restored and git status matches what I found,
  apart from this report. The probe viewers were stopped by PID through
  `stopByPid`.

Verdict: not clean. D1 needs a sculpt guard in `beginGrip` and a handle
row in the hold case. S1 needs the new row to move its second pointers and
drive the sculpt before its view and bounds checks.
