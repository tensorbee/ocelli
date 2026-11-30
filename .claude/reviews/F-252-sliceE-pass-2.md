F-252 slice E pass 2: 3 defects, 4 smells, 3 nitpicks.

Reviewed: `git diff d46369a3^ HEAD -- . ':!.claude'` at d35809f2 against the slice E extract, the lead rulings after slice E1 review pass 1, pass 1's findings and the implementer's report (tail of `t-252k/log.txt`). Line numbers are page.html and cursor.mjs at HEAD. Scratch, drivers and logs: `.claude/scratch/glm/rev-252-sE-p2` in the main checkout.

## What ran

- Build chain: `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, `npm run build --workspace @ocelli/core`, exit 0. The three trap builds were already in place from the implementer's gate run.
- `cursor.mjs`, `link.mjs`, `mpr.mjs`, `view-tools.mjs`, each bounded: all exit 0. `view-tools.mjs` is unchanged by the slice and its F-283 AC14 row ("no request and no worker message sent") passes with the cursor off.
- `npm run test` (86 files, 2036 tests), `npx tsc --build --force`, `npm run lint`, `bin/ocelli.sh gate docs`, `python3 scripts/prose_check.py`: all exit 0.
- Duplicate scan: 1 inline script, no duplicate top-level declaration.
- Pass 1's driver (`rev-252-sE1-p1/drive.mjs`) re-run against this tree. The cached target scrolls to 2 and draws. The threshold reply at patient x 30.2 now scrolls the target to 3 and leaves its layer empty (D1 fixed). The oblique cell draws and names its sentence (D2 fixed). The driver's "rotated" step no longer turns the cell, because `o` is not a rotate key. Its y read-back of 2.5 is correct: clicking cell 1 made it the source, which scrolled the stack cell to z 1. A re-drive showed the reply's own pageY is 2.5 there.
- A new driver (`rev-252-sE-p2/drive.mjs`, built on cursor.mjs's fixture) covered the planar turn at 90 and 270, a dead MPR exchange, the edge note, the oblique note under a link pass, and an MPR source's held post. Results are cited below.
- Mutations: each was applied to page.html, then cursor.mjs or the driver ran (rebuilding the release viewer), then page.html was restored with `git checkout`. The tree is clean and has no `target/`.

| Mutation | Result |
|---|---|
| D1, refused answer does not scroll | red, the threshold row times out at cursor.mjs:453 |
| D2, oblique not drawn | red, cursor.mjs:906 |
| D2, edge not drawn | red, cursor.mjs:1173 |
| D3, no turn on the draw | red, reads back (15.5, 3.5) against (12.5, 1.5) |
| D3, turn in the wrong direction | red, reads back (19.5, 2.5) |
| D4, `showCursorNote` writes unconditionally | **green**, see S4 |
| S1, `cursorReply` checks only `on` | **green**, see S1 |
| S2, no early return after the await | red, the live layer is swept |
| S2, no flight id | red, the tail posts 1 request |
| S3, MPR source returns null | red, 10 posts and 10 worker messages |
| S6, a lagging stamp clears the entry | red, cursor.mjs:1018 |
| `volumeEnterCell` clear removed | red, "stayed drawn through its entry into an MPR mode" |
| `volumeLeaveCell` clear removed | red, "stayed drawn through its return to the stack" |
| `volumeSetMode` clear removed | red, but only through the oblique row, see S3 |
| N4, no ticket re-check in `drawCursor` | green. The ruling asked for no row |
| stamp taken from live `vp.mprIndex` | **green**, see S2 |
| generation and residency check removed | red, cursor.mjs:992 |

## Defects

**D1. An MPR source's dead exchange still clears `busy` for the live one. This is the S2 and S3 rulings unmet on the MPR path.** `page.html:17276-17301`. `cursorWorkerReply`'s MPR branch skips the apply under a dead ticket, but it falls through to `cursorFlightDone()` anyway (`:17300-17301`). After a toggle off and on, a new MPR exchange owns `busy`. The old worker reply then clears `busy` while the new one is still in flight, and the next pointer frame sends a second exchange. Driven (`BUSY`): an axial-source message is held, the toggle goes off and on, and a second message is held. Releasing only the dead one leaves `cursorState.busy` false while the live message is still unanswered. Three more pointer frames then post a third worker `cursor` message: the log reads 3 where one-in-flight gives 2. The stack path has the flight id S2 asked for (`:17109-17111`), and the worker path does not. Fix: carry the flight id in the queued context and call `cursorFlightDone` only when it still equals `cursorFlight`. Add a row shaped like `BUSY` that goes red without the check.

**D2. A cursor sentence outlives the answer that wrote it, so an in-volume cursor is drawn beside "The cursor is beyond this volume.".** `page.html:17388-17399` and `:17472-17491`. The `moved` branch of `applyCursorMpr` never touches the cursor's note, and neither does the deferred draw in `cursorPendingPaint`. Only the `kept`, `edge` and `oblique` branches call `showCursorNote`. Driven (`EDGE`, cursor.mjs's own edge setup): the axial plane of the two-slice series 3 sits at index 1 and the stack source is at z 3. The answer is `edge`, the plane stays at 1, and the note names the edge sentence. The stack source then goes to slice 0 and the pointer names (11, 20, 0). The answer is `moved` to 0 at distance 0, the plane moves and the cursor draws, and the note still reads "The cursor is beyond this volume.". Fix: the `moved` branch clears the cursor's own sentence (`showCursorNote(vp, "")`) when it records the entry. Add a row that goes from edge to moved and asserts the note is empty.

**D3. A link pass erases the oblique sentence while the oblique cursor stays drawn, so the refusal goes silent.** `page.html:17021-17028`. The cursor and F-209 share `.link-note`. `settleLinkNotes` writes `""` to every viewport that holds no slice-intersection or grid toggle. An MPR cell can never hold one, because entering an MPR mode clears both (`:18165-18176`). So every settled link pass blanks an MPR cell's note. Reference lines are on by default, and any scroll triggers one. Driven (`SETTLE`, the 2 by 2 mixed layout with cell 2 oblique): the pointer over the stack cell draws on the oblique cell and names "This oblique plane does not follow the cursor yet.". One wheel step on the stack cell (view index 0 to 1) leaves the oblique cell's layer drawn (5 children) and its note `""`. This fails the scope item's "named in the target cell in words, never silent" and AC15's "draws and names `oblique-fixed-centre`". D4's fix protects F-209's note from the cursor but not the reverse. Fix: give the cursor its own note element in the cell template, as pass 1 suggested. That also removes S4's dead guard. Add a row that scrolls a stack cell while an oblique target holds its sentence.

## Smells

**S1. The ticket check in `cursorReply` still has no row, against the S1 ruling ("a row goes red when only the ticket check in `cursorReply` is removed").** `page.html:17322`. The implementer reports it as shadowed by S2's early return (`:17231`), but that is true only on the stack-source path. `cursorPointPost` (`:17304-17313`), the MPR source's follow-up post, reaches `cursorReply` with no ticket check of its own, so this guard is the only one there. With the guard reduced to `!cursorState.on`, cursor.mjs stays green. The driver (`POST`, mixed layout) then shows the defect it hides: the axial MPR source's `/cursor` post is held, the toggle goes off and on, the reply is released, and the stack target moves from 0 to 2 under a dead ticket. Unmutated, it stays on 0. Fix: add `POST` as a cursor.mjs row.

**S2. The commit rule's "what the plane message carried" record has no row.** `page.html:18584-18592`. The plan says `volumeSendPlane`'s closure records the mode and index, "never the live field", because `showIndex` sets `vp.mprIndex` at send time. Replacing the stamp with `{ mode, index: vp.mprIndex }` leaves cursor.mjs green. The stamp-lag row holds every facts reply, so no older reply ever lands under a newer `mprIndex`. Fix: a row with two plane messages in flight (a move then a reader scroll, facts held) that releases the first reply and asserts that an answer echoing the second index does not draw until the second reply lands.

**S3. The AC14 mode-change row cannot catch the clear it is named for.** `cursor.mjs:934-943`. The comment says the layer "is empty at once, before any reply", but the row reads the layer only after waiting for the new mode's facts. With `volumeSetMode`'s `clearCursor` removed, the row passes: the moved answer's pending entry clears the layer when the coronal facts land (`cursorPendingPaint`, mode differs). The mutation goes red only through the oblique row, whose "layer has children" wait is satisfied by the stale draw. Driven (`MODE`, unturned sagittal): with the clear in place the layer is empty at once. Without it, the layer is still drawn at once and is still drawn after the facts. Fix: read the layer straight after `selectOption`, before the facts wait.

**S4. D4's fix in `applyCursorMpr` cannot be exercised.** `page.html:17424-17434`. `showCursorNote`'s "never over a foreign note" branch needs an MPR cell that holds an F-209 or slice-intersection note. D3 shows that cannot happen, because entry clears the toggles and the settle blanks the cell. Making `showCursorNote` call `showLinkNote` unconditionally leaves cursor.mjs green. The two D4 rows (`cursor.mjs:482-508`, `:1188-1228`) put the foreign note on a stack cell and pin `clearCursor`'s guard only, which the implementer's M5 did go red on. So pass 1's D4 premise, an MPR target's `mpr` refusal erased, was not reachable, and the real conflict runs the other way (D3). This goes once the cursor has its own note element.

## Nitpicks

**N1. The new use.html paragraph (`use.html:869`) has three untrue clauses.**
- "one target line per other shown viewport that can take the point: a stack viewport ... or an MPR plane with a residency". MPR planes get no `/cursor` target line (`cursorBody` takes stack targets only). They go in the worker message.
- "A stack target that refuses the draw, because the point sits past the display threshold or the volume's edge". A stack target refuses on `threshold` or `outside` the target image. There is no volume edge on a stack target. Also, "The target scrolls to the named slice, on a refusal as well" is not true of `frame-of-reference`, `no-plane` or `degenerate`, which echo the shown index.
- "a point beyond the volume draws at its located point". Only within the 5 mm threshold. AC9's z 20 row is `edge` with `threshold` and draws nothing, and only the sentence shows.

The README toolbar sentence and the more.html changes are true.

**N2. cursor.mjs's prose is stale in two places.** The head comment (`:1-17`) still calls the file "slice E1, the page's stack side" and lists AC12 to AC14's stack rows only. The MPR, mixed, AC15 to AC17 and AC21 sections are not named. `:927-933` reads "left a dot on the coronal cell, wait, the oblique cell", which is draft text.

**N3. AC21's declaration half is absent.** AC21's evidence names "declarations in `docs/lld/feature-availability.md`". The file has no F-252 entry, and F-203 is there at `:250`. cursor.mjs records the tier (tier C on this host). The lead may place the declaration in slice F.

## Asked checks with no finding

- **The planar turn's direction and centre.** The driver (`TURN`) checked the dot against the browser's own layout of the turned canvas (`getBoundingClientRect` of the rotated `.mpr-plane`), not against the page's turn code. At `rotate(90deg)`, page (12.5, 1.5) and (3.5, 1.5) land exactly on the expected client points. At `rotate(270deg)`, page (25.5, 1.5) does too. `volumePoint` reads all of them back exactly. The page's `volumeReturnPoint` is CSS `rotate(θ)` in y-down coordinates about the cell centre, and the wrap turns about its own centre (`transformOrigin: center center`, `inset: 0`), so the two centres agree. `volumeUnturnPoint` is algebraically identical to the pre-slice `volumePoint` step (rad = +θ with the signs folded), so F-283's probe is unchanged.
- **`volumeEnterCell` and `volumeLeaveCell`.** The implementer named the enter and leave rows (M13, M14), and each goes red on its own here, with the messages in the table above.
- **eslint.config.js.** It adds five `readonly` globals (`volumePlaneBox`, `volumePlaneClient`, `volumePoint`, `paintOverlays`, `links`) to the existing `examples/folder-viewer/tests/browser/**/*.mjs` globals block, with a comment, the same pattern as the neighbouring F-203, F-246 and F-283 entries. No rule is disabled or downgraded and no path is ignored. Lint is not weakened. The only cost is that `no-undef` no longer flags those five names in browser suites.
- **No page geometry** beyond `imageToClient`, `volumePlaneClient` (a linear box map with no floor) and the turn. Every point, slice and distance comes from `/cursor` or the worker record.
- **E2's rows exist and can fail:** AC14 MPR (generation, stamp lag), AC15 (named planes and oblique), AC16 (both directions), AC17 (no link set, the `mpr` note kept), AC21 (tier recorded), AC9 and AC10's edge and oblique draws. Each is red under its mutation in the table, except where S2, S3 and S4 say otherwise.
- **`cursorBody`** is one pure builder used by both posts, and its unit row compares the whole string.
