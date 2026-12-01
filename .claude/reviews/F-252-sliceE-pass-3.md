F-252 slice E pass 3: 0 defects, 0 smells, 2 nitpicks.

Reviewed: fix round 2, b947f51d (`git diff HEAD^ HEAD`), against pass 2 and "Lead rulings after slice E review pass 2, 2026-11-30", with the slice as a whole (`git diff d46369a3^ HEAD -- . ':!.claude'`) for context and the implementer's report (tail of `t-252l/log.txt`). Line numbers are page.html and cursor.mjs at HEAD. Scratch, mutation scripts and logs: `.claude/scratch/glm/rev-252-sE-p3` in the main checkout.

## What ran

- Build chain: `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, `npm run build --workspace @ocelli/core`, exit 0.
- `cursor.mjs`, `link.mjs`, `mpr.mjs`, `view-tools.mjs`, each bounded: all exit 0.
- `npm run test` (86 files, 2036 tests), `npx tsc --build --force`, `npm run lint`, `bin/ocelli.sh gate docs`, `python3 scripts/prose_check.py`: all exit 0.
- Duplicate scan: 1 inline script, no duplicate top-level declaration.
- Mutations: each applied to page.html, cursor.mjs run (it rebuilds the release viewer), page.html restored with `git checkout` of that file. The tree is clean, there is no `target/` at the worktree root, and no viewer of mine is left running.

| Mutation | Result |
|---|---|
| D1, worker reply's flight check removed (`:17300`) | red, "cleared busy while the live one still flew" and "queued 1 worker cursor messages, not 0" |
| D1, post tail's flight check removed (`:17320`) | red, "the dead post's tail queued 1 worker messages past the two, not 0" |
| D3, `showCursorNote` writes the link note | red, every cursor sentence read and the wheel row |
| D3, `settleLinkNotes` also clears the cursor note | red, "the wheel step's link pass left the oblique note \"\"" |
| D3, `clearCursor` also clears the link note | red, "the mpr refusal note did not survive the toggle's clear" and "... the cursor" |
| D2, the `moved` branch's `showCursorNote(vp, "")` removed | red, "left the cursor note \"The cursor is beyond this volume.\"" |
| S1, `cursorReply`'s check reduced to `!cursorState.on` | red, "the dead post's reply moved the stack target to 2" |
| S2, stamp taken from live `vp.mprIndex` | red, the S2 row's deferred-draw wait times out at `cursor.mjs:1211` |
| S2, `cursorStampHolds` compares the live `vp.mprIndex` | red, through the stamp-lag row at `:1019` |
| S3, `volumeSetMode`'s `clearCursor` removed | red, "the sagittal cell's cursor stayed drawn through the mode change", the named row itself now |
| pass 2's S2 flight id removed | red, still |
| pass 2's MPR source returning null | red, still |
| pass 2's generation and residency check removed | red, still |

## The asked checks

- **D1.** `sendCursor` stamps `context.flight` on the queued MPR context (`:17117-17119`). That holds because `cursorExchange`'s MPR branch queues before its first `await`, so the async call has queued by the time it returns. The worker reply returns at once under a dead flight (`:17300`) and the follow-up post's tail checks the same flight (`:17318-17321`). Both rows exist (`cursor.mjs` the worker-hold row and the ruling's post-hold row counting two worker messages), and each goes red under its own check's removal. Every bump of the ticket (`setCursor`, `cursorExchange`) also bumps or replaces the flight, and the trap bumps the flight after terminating the worker, so no live-ticket reply is lost to the new early return. **The stack source does not need the same.** Its busy ends in `sendCursor`'s own tail closure, which already checks `id !== cursorFlight` (`:17121`, pass 2's S2, still red when removed). Its worker reply (`from: "stack"`) is ticket-checked and never touches busy.
- **D3.** The template gains `<p class="overlay cursor-note" hidden>` beside the link note (`:1058`), `ensureViewport` maps it, and `showCursorNote` and `clearCursor` touch only it. The old guards that read `CURSOR_OBLIQUE_WORDS`/`CURSOR_EDGE_WORDS` off the link note are gone from both functions, and no other code reads the link note for cursor words (`grep linkNote`: only `showLinkNote`, `clearImageLines` and the map). The three mutations above show the separation both ways. The F-209 `mpr` refusal rows (`cursor.mjs` AC17 and D4) pass and go red when the cursor clears the link note. `link.mjs` passes, which covers the slice-intersection rows. The global `[hidden] { display: none !important }` (`:27`) hides the new note the same way as the link note.
- **D2.** The `moved` branch clears the cursor's own note when it records the entry (`:17418`). The deferred draw needs no clear of its own: a pending entry is only made after that clear, and any later answer for the cell either clears again (`moved`) or deletes the entry before writing its words (`kept`, `edge`, `oblique`), and `clearCursor` takes the note with the layer. The edge-then-moved row reads an empty cursor note and goes red without the clear.
- **S1, S2, S3.** Each row goes red under its named mutation (table). S3's read now sits straight after `selectOption`, before the facts wait.
- **eslint.config.js.** The commit adds `cursorState: "readonly"` and `cursorFrame: "readonly"` to the same `examples/folder-viewer/tests/browser/**/*.mjs` globals block pass 2 checked, and extends its comment. No rule is disabled or downgraded and no path is ignored. `readonly` still lets `no-global-assign` refuse a reassignment, and the rows only write a property (`cursorState.want = null`).
- **Pass 1 and pass 2 confirmed items.** All four suites and the unit rows are green, and the earlier mutations I re-ran are still red. The planar turn, `cursorBody` and the entry and leave clears are untouched by this commit.

## Nitpicks

**N1. One use.html clause still overclaims, beside the clause the round fixed.** `use.html:869`: "An MPR plane switched to oblique draws the cursor where the point locates on it". `applyCursorMpr` draws an `oblique-fixed-centre` answer only when neither `threshold` nor `outside` is set, and otherwise clears the layer and only names the sentence (`page.html:17429-17444`). The round correctly qualified the edge clause ("only where the distance and the extent admit a draw"), so the paragraph now qualifies one refusal and not the other, although both take the same branch. Every other changed sentence checks out against the page and `cursor.rs`. A stack target lists only up to `FRAME_LIST_CAP` and remote, signal and tile cells are skipped (`cursorTargetKind`). MPR cells go only into `mprTargets`. `threshold` and `outside` answer the nearest slice, which `cursorReply` scrolls to, silently. `frame-of-reference`, `no-plane` and `degenerate` echo `target.shown` (`cursor.rs:159-184`) and only clear.

**N2. The S1 row's hold route lacks the try/catch the round gave the other two hold routes.** `cursor.mjs`, the S1 block's `page.route("**/cursor", ...)`. The implementer hardened the S3 and D1 routes against a "Route is already handled" race with the block's own `unroute`. This one has the same shape and no guard. It passed in every run here, so it is a flake risk only.

## For the lead, not counted

- The D3 ruling says the use.html paragraph should say "a stack refusal is named in the cell". The page names no words for a stack refusal, and the plan's naming rule (`F-252-design.md:795-798`) covers only the two follow refusals, `oblique-fixed-centre` and `edge`. use.html follows the page ("names no words in the cell"), which matches the ruling's lead clause "says what the page does". The ruling's wording reads as a slip. It is not a defect in this round.
- The S2 row's named assertion, "drew while the stamp still named the first reply's index", is not where the live-stamp mutation goes red. That mutation fails earlier at the row's deferred-draw wait (`:1211`), because the move's own draw never lands. A live-index compare in `cursorStampHolds` is caught by the stamp-lag row instead. Either way the ruling's requirement holds: the row goes red with the stamp taken from the live field.
- AC21's declaration in `docs/lld/feature-availability.md` remains slice F's, per the ruling.
