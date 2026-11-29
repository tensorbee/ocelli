F-284 slice B pass 6: 1 defects, 1 smells, 1 nitpicks.

HEAD 703d4d2b, fix round 6, on the rulings after slice B review pass 5
(`.claude/plans/F-284-design.md` lines 1355 to 1361), worktree
`ocelli-wt/f284`. I reviewed `git diff 703d4d2b^ 703d4d2b` against
`.claude/reviews/F-284-sliceB-pass-5.md`, the rulings and
`.claude/scratch/F-284-sliceB-extract.md`. page.html was read by grep and
bounded ranges only. Each mutation and each probe was applied alone, the
suite run on its own, and the touched files restored with `git checkout`
of those files.

## Defects

| ID | Finding |
|----|---------|
| D1 | **A second pointer still changes the active cell mid-sculpt, so the drag silently stops pushing, and a second press replaces the held sculpt.** The pass 5 ruling says a held sculpt holds the view, the image and the cell "for every input, not only the wheel". `activateUnder` (page.html:14143-14147), the capture phase pointerdown listener, guards `if (drag \|\| move \|\| grip) return;` and omits `sculpt`. A second pointer, a finger on the touch surface the page supports (`touch-action: none`, page.html:232) or a pen beside the mouse, pressing the other cell during the drag calls `setActive` on it. `sculptMove` then returns on `vp.cell !== sculpt.cell` (page.html:10105) for the rest of the drag, which is the stall pass 5 S1 named for the wheel, reached by a different input. Probe P3 below reproduced it in the hold row: a synthetic `pointerType: "touch"` pointerdown and pointerup with pointerId 7 at cell 1's centre moved `activeCell` 0 to 1 with `sculpt` still held on cell 0. Separately, `sculptBegin` (page.html:10069-10101) never checks for a held sculpt, and both press routes (page.html:9187-9190 off the band, 11395-11399 on it) call it, so a second press on the same cell in sculpt mode overwrites `sculpt`. When the second press targets another mark, the first mark's pushed points are already in `note.points` (page.html:10120) but its `commitMarks` never runs, so the edit is live with no history entry of its own. This half is read from the code and was not driven. Fix: add `sculpt` to the `activateUnder` guard, return from `sculptBegin` while a sculpt is held, and add a row to the hold case that dispatches a second pointer's press on the other cell mid-drag and asserts the active cell and the push are unchanged. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **Nothing ends a sculpt when the capture is lost without a pointerup, so the keyboard stays dead until the next press and release on the viewport.** The new guard makes a held sculpt refuse every key, which raises the cost of a sculpt that outlives its pointer. `lostpointercapture` routes to `remoteLostPointerCapture` (page.html:4571, 3668-3674), which handles the remote waveform and remote drag only. Probe P2: with the capture released mid-drag, the cursor moved outside the window and the button released there, `sculpt` stayed non-null and `-` did nothing. The mouse path in practice is safe: with the capture kept, a release outside the window still ends the sculpt (P2 variant 2), and `pointercancel` reaches `sculptEnd` through `onPointerUp` (page.html:4570, 9405-9407). No current code releases the wrap capture for a held sculpt's pointer, so this needs a later change to bite, and a press and release on the viewport recovers it. Fix: end the sculpt in the `lostpointercapture` listener when `sculpt.pointer === event.pointerId`, through `sculptEnd` so the pushed edit still commits. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | marks-history.mjs:986 says a sculpt drag holds the view "for every input, as a move drag does", then names the keyboard's view guard. The keyboard guard is sculpt only (page.html:12292), and a held `move`, `grip` or `drag` still lets ArrowDown, `-` and the rest through, so a move drag does not hold the view for every input. Say "as a move drag does for the wheel". Whether a move drag should also be held by the keyboard is outside F-284. |

## Pass 5's findings

| Pass 5 | Status | Evidence |
|--------|--------|----------|
| D1 | Closed for the keyboard, see D1 above for the pointer | One guard at page.html:12285-12295 sits after the modifier guard and before every view, slice, cell, panel, tool and mark key. Probe P1 pressed every key `onKey` handles mid-sculpt (the four arrows, Space, Delete, Backspace, `=`, `+`, `-`, `_`, 1 to 9, 0, `\`, `[`, `]`, Shift+R, Shift+F, Shift+G, `g`, the ten click keys, the fifteen tool keys, Enter) and compared tool, playing, selection, active cell, layout, body classes, full screen, the layout picker, every image's mark ids and point counts, key images, the view's index, rotation, flips, invert, scale and pan, and the image corner mapping: nothing changed. With the guard removed the same probe saw every key change state. Escape, handled above the guard, changed nothing and left the drag pushing. The Ctrl+Z chord keeps its own guard (page.html:12278). The guard is `if (sculpt)`, and `sculptEnd` sets `sculpt = null` first (page.html:10131), so no key is refused once the drag ends |
| D2 | Closed | The hold row's ring runs columns 118 to 126 of the 128 column synthetic, the press at 125, the Control wheels are `deltaY 240`, a zoom out, and `holdDrive` walks the cursor to column 140 in the current view reading every ring. With the Ctrl+wheel guard blind to sculpt and the view comparison disabled (B1v), the point check went red on its own, "drive step 6 let a push leave the picture: a point reads x 128.117". The same with the `-` key let through (K2), x 128.453 |
| S1 | Closed | The row switches to a 2 by 1 layout and wheels over cell 1 mid-drag. B3 goes red with "a wheel over the other cell during the sculpt drag made that cell active" |
| N1 | Closed | public-api.md:381 names "a non-finite or missing ring point", true against sculpt.ts:965 |
| N2 | Closed | sculpt.ts:1061-1066 gives "about 6e-6 image px on the synthetic, review pass 4's B2 measurement" |
| N3 | Closed | sculpt.test.ts:1480-1487 says the refusal fires before `external` is read and the value never matters |

## Mutations and probes, each alone

| Change | Suite | Result |
|--------|-------|--------|
| K0 page.html: the `onKey` sculpt guard removed | marks-history.mjs | Red, the view comparison, index 0 to 1 and the origin moved |
| K1 the guard lets ArrowDown through | marks-history.mjs | Red, index 0 to 1, the mapping unchanged |
| K2 the guard lets `-` through, the view comparison disabled | marks-history.mjs | Red on the point check alone, x 128.453 |
| B1 `sculpt` removed from the Ctrl+wheel guard | marks-history.mjs | Red, the view comparison |
| B1v B1 with the view comparison disabled | marks-history.mjs | Red on the point check alone, x 128.117 |
| B2 `sculpt` removed from the plain wheel guard | marks-history.mjs | Red, index 0 to 2 |
| B3 `sculpt` removed from the wheel's `held` | marks-history.mjs | Red, the active cell |
| P1 every `onKey` key, then Escape, mid hold row | marks-history.mjs | Nothing changed, and with K0 every key changed state |
| P2 capture released mid-drag, up outside the window | marks-history.mjs | Sculpt still held and `-` refused, S1. With the capture kept, up outside ends it |
| P3 a touch pointerdown on cell 1 mid-drag | marks-history.mjs | `activeCell` 0 to 1, sculpt still held on cell 0, D1 |

## The ESLint change

`activeCell: "readonly"` joins the block whose `files` is
`examples/folder-viewer/tests/browser/**/*.mjs` (eslint.config.js:631),
the block that already grants `notes`, `drag` and `activeViewport`. The
removed inline `/* global */` entries in auto.mjs:62, metadata.mjs:99 and
window-link.mjs:67 declared it readonly too, which the block now does for
the same files. No file in the directory assigns `activeCell`, and
`npm run lint` exits 0. It weakens nothing.

## Verified clean

- `npx vitest run packages/core/src/sculpt.test.ts`: 45 passed.
- `npx vitest run examples/folder-viewer`: 569 passed.
- `npm run lint`: 0. `npx tsc --build --force`: 0.
- `npm run build --workspace packages/core`, then marks-history.mjs on its
  own under the 900 s bound: exit 0 before the mutations, and every run
  after restoring.
- `python3 scripts/prose_check.py`: OK, 2104 files.
- Duplicate top-level declaration scan of page.html: exit 0.
- No `target/` at the worktree root. git status is as found apart from
  this report. Three probe runs that failed left their viewers, PIDs
  20776, 22097 and 23707, and I stopped those three by PID. The many older
  viewers from `target-f284`, `target-f284-rev`, `f284/target` and
  `f246c` are not mine and I left them.

Verdict: not clean. D1 needs `sculpt` in `activateUnder` and a refusal of
a second `sculptBegin` while one is held, with a second pointer row in
the hold case.
