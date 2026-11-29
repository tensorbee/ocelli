F-284 slice B pass 9: 1 defects, 1 smells, 0 nitpicks.

HEAD 717c0d57, fix round 9, on the lead ruling after slice B review pass 8.
I reviewed `git diff HEAD^ HEAD` against `.claude/reviews/F-284-sliceB-pass-8.md`
and the ruling. page.html was read by grep and bounded ranges only. Probes
ran from `scratchpad/review-284-p9/probe*.mjs` against the clean tree, with a
mouse sculpt held and CDP touches as the second pointer. Each mutation was
applied alone and restored with `git checkout` of the files it touched.

## What the round closes

Both guards are where the ruling puts them. `beginGrip` refuses a held sculpt
at page.html:11499, before its `stopPropagation`, and `sculptBegin` refuses a
held sculpt, grip, move or drag at page.html:10087. The new rows bite:

| Mutation | Result |
|----------|--------|
| M1, `beginGrip`'s `if (sculpt) return;` removed | red, "started a grip drag under the held sculpt" |
| M2, `sculptBegin` back to `if (sculpt) return;` | red, "started a sculpt under the held grip" |
| M3, `onPointerDown`'s guard removed and both `drag !== null` checks disabled | red at the bounds check, a point at x 128.35 |
| M3 plus the bounds throw disabled | red at the view check, the origin moved 400 client px |

So S1 holds: the view and the bounds assertions each go red on their own.

The `/* global */` line names five page functions and variables the new rows
use and the eslint block for the browser suites does not grant, in the form
histogram.mjs:209 already uses. Lint is clean with it. Nothing to report.

## Closing check of the hold design

Every handler that can start an edit or change the view, with a sculpt held:

| Handler | Under a held sculpt |
|---------|---------------------|
| `wrap` wheel, `onWheel` (page.html:9007, 9047, 9055) | refused |
| `wrap` capture pointerdown, `activateUnder` (page.html:14170) | refused |
| `wrap` pointerdown, `onPointerDown` (page.html:9174) | refused |
| window keydown, `onKey` (page.html:12315) | refused |
| handle pointerdown, `beginGrip` (page.html:11499) | refused |
| `wrap` contextmenu (page.html:4559) | `preventDefault` only |
| `wrap` dblclick (page.html:4562) | acts only on a click draft, none can exist |
| tiles dblclick (page.html:14030) | tile mode cannot be entered |
| document pointerdown (page.html:4400, 4413, 4654) | close menus only |
| text label dblclick (page.html:11159) | opens the text editor on a text mark, edits no geometry |
| undo and redo buttons | refused through `historyLocked` (page.html:10868) |
| mark band pointerdown, `bindShape` (page.html:11379) | **acts** when the tool is not the sculptor, D1 |
| tool buttons, `setTool` (page.html:4298, 5193) | **acts**, D1 |
| rotate, flip, invert, one-to-one, layout, Remove (page.html:4300-4345, 4387-4398, 4425) | **act**, D1 |

Setters of `grip`, `move`, `drag` and `sculpt`: page.html:9205 (guarded),
10107 (guarded), 11518 (guarded), 3765 (remote cells only, which no sculpt
reaches), the clears at 2523, 2528, 3664, 5915, 5920, 9402, 9424, 9467 and
14187, and **11424 and 11444 in `bindShape`, unguarded**.

## Defects

| ID | Finding |
|----|---------|
| D1 | **The toolbar is an input the hold does not cover, and through it a second pointer starts a pan or a move under the held sculpt, moves the view, or deletes the ring.** `setTool` (page.html:5193) has no hold check, so a touch tap on a tool button during a held mouse sculpt changes `tool` and leaves the sculpt held. A touch on the ring's band then reaches `bindShape` (page.html:11379), which has no sculpt check either and stops propagation before `onPointerDown`'s guard. Probe G, with a mouse sculpt held: after a tap on the pan button, a touch on the band built `drag` in pan mode beside the held sculpt and moved the view 120 client px. After a tap on the length button, the touch built `move` beside the held sculpt, moved the ring's points, and the gesture committed **two** history entries. The view buttons need no band at all. Probe C: a tap on rotate, flip-h, invert or one-to-one each changed the view mid-sculpt. Because the extent is captured in client px at the press (page.html:10106, `imageExtentClient`), the stale extent no longer bounds the image after the view moves. Probe E: a tap on one-to-one, then the held mouse driven right, committed a ring with x up to **175.3 on a 128 column image**, the outcome the pass 4 and pass 5 rulings forbid. Probe D: a tap on Remove deleted the ring being sculpted, mid-drag, with its own history entry. By reading, the layout picker (page.html:4394, `setLayout` at 14086) and flip-v act the same way. Pass 5's ruling says a held sculpt holds the view and the image "for every input, not only the wheel", and only the keyboard and the viewport were brought under it. Fix: one hold check for the toolbar while a sculpt is held, the counterpart of `onKey`'s guard, for example a capture-phase `click` and `pointerdown` listener on the toolbar that refuses while `sculpt` is held, so tools, view buttons, the layout picker and Remove all wait for the drag to end. Add `if (sculpt) return;` to `bindShape` before its first `stopPropagation`, so a band press under a held sculpt is refused whatever the tool. Add a hold row that taps a tool button and then the band, and taps one-to-one and then drives toward the edge, and asserts no drag or move starts, the view is unchanged, the depth rises by one and no point leaves the picture. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **The `move` and `drag` terms of `sculptBegin`'s new guard have no row.** Mutation M2b, `if (sculpt \|\| grip) return;` at page.html:10087, leaves the suite green. By reading, the `drag` term is reachable without the toolbar: with the sculptor chosen, a mouse button 2 drag on empty canvas holds a generic drag in the profile's right mode, and a touch left press then routes through `onPointerDown` (page.html:9199) to `sculptBegin`, so only that term stops a sculpt from starting under a held pan. A later edit that trims the guard to the grip the row exercises passes unseen. Fix: in the reverse half of the new row, hold a button 2 drag under the sculptor and press a second pointer on the ring, asserting `sculpt` stays null and the view is unchanged after the held drag moves. The `move` term needs a held move with the sculptor chosen, which only the toolbar route of D1 makes, so once D1 refuses that route the `move` term can be kept as defence and its comment can say so. |

## Nitpicks

None.

## Runs

| Command | Result |
|---------|--------|
| `npx vitest run examples/folder-viewer` | pass |
| `npm run lint` | pass |
| `npx tsc --build --force` | pass |
| `npm run build --workspace packages/core` | pass |
| `marks-history.mjs` | pass |
| `marks.mjs` | pass |
| `conformance.mjs` | pass |
| `python3 scripts/prose_check.py` | pass |
| duplicate declaration scan | clean |
