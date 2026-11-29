F-203 slice D pass 8: 2 defects, 1 smell, 1 nitpick.

Verdict: not clean.

Reviewed HEAD 91d8a1ed (fix round 7) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-7.md` and "Lead rulings after slice D review pass 7" (`.claude/plans/F-203-design.md:2077-2083`). This is a review only. Every mutation was applied in place, run, and restored with `git checkout` of that one file. `pkg-volume` was rebuilt after each `volume.rs` mutation and again after the restore. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. No `target/` was written at the worktree root.

Browser evidence came from the standing `mpr.mjs` and from scratch copies in `rev-f203c-d8`, each HEAD's own `mpr.mjs` with `main` cut down to one row:
- `angle.mjs`: only the angle row.
- `focus.mjs`: only the focus and marks row.
- `probe.mjs`: a 2 by 1 layout. A mark is drawn on cell 0, cell 1 goes oblique, its angle field takes Backspace, `20`, Enter, then ArrowDown, Backspace and Delete, then coronal and ArrowDown.
- `probe2.mjs`: one cell. A mark is drawn and left selected, the cell goes oblique, focus is blurred, then ArrowUp, Backspace, Delete, then acquired and Backspace.
Each viewer was stopped by the PID it printed.

## The round's fixes

- **Pass 7 D1, the angle row selects a mark and types every shortcut key.** The row draws and selects a rectangle, types Backspace, Delete, `-30` and one ArrowUp, and calls `angleRowUnchanged` after each group (`mpr.mjs:1105-1118`, `:1228-1235`, `:1281`). The ruling's last sentence is not met, see D1.
- **Pass 7 D2, the draw tick reports the plane it drew.**
  - `push_presented` writes the mode, index and two angles at payload bytes 8 to 28 (`volume.rs:2672-2694`). The event stays a 32-byte ring record with no pixels, polled with the other ring events, so decisions D3 and D4 hold.
  - `volume-worker.js:513-521` forwards the fields, and the page's only reader, `volumeEvents` (`page.html:15460-15470`), ignores them.
  - The nonce is sound. The record is written as the last step of `show_plane` (`volume.rs:4444`) and taken in the same synchronous call (`:2270`), and `take` always clears the slot. So the nonce is a guard against a stale record, not something a correct run needs.
  - The review's own mutation goes red, but a sibling of it stays green, see D2.
  - Mutation: skip `show_ortho` and the tick after a worker's second draw, answering `Ok(true)`, with `pkg-volume` rebuilt. `angle.mjs` goes red at `waitPlaneReport` after the `-30` commit (`mpr.mjs:1274`), a 30 s timeout.
  - Host tests: swapping the two angle slots in `push_presented`, and filtering `take_graph_drawn` with `|| true`, turn `the_presented_event_names_the_plane_it_drew` and `the_graph_drawn_record_answers_only_its_own_nonce` red. Reading the horizontal angle at byte 24 in `volume-worker.js` turns "forwards a presented event's drawn plane, D2" red.
- **Pass 7 S1, the comments.** `canvas_rejection.rs:1-25` and `lib.rs:64-72` now say the host pins the name map only and that the per-site variants are watched by the browser rows. Closed.
- **Pass 7 N1, Enter returns focus.**
  - `page.html:14178-14180` blurs the field on Enter.
  - Driven in `probe.mjs` (2 by 1): clicking cell 1's angle field made cell 1 active. After Enter, focus was `BODY`, cell 1 was still active and `mprHorizontal` was 20. ArrowDown left the angle at 20. In coronal, ArrowDown stepped cell 1 from 16 to 17.
  - Mutation: the blur replaced by `void 0` turns `focus.mjs` red at "Enter commits the angle and returns focus to the cell, N1". Closed.
- **Pass 7 N2, an MPR cell deletes no undrawn mark.**
  - `page.html:12430-12433` refuses with a named status.
  - Driven in `probe2.mjs`, one cell in oblique with the mark selected and focus off the field: Backspace and Delete left one mark, `selected` stayed 1, and the status read "The selected mark is not deleted in an MPR mode". The acquired mode refused the same way, which is right because the worker draws it too.
  - In the 2 by 1 probe, activating the MPR cell cleared the selection first, so nothing was left to refuse.
  - Mutation: the guard as `if (false)` turns `focus.mjs` red at "Backspace on the MPR cell deleted nothing the cell does not draw, N2". Closed.
- **`histogram.mjs`.**
  - Why it changed: `selected` left its `/* global */` line (`histogram.mjs:209`) because `eslint.config.js:689-692` now grants `selected` as readonly to the whole `tests/browser/**/*.mjs` block (`eslint.config.js:637`). With the old line restored, `eslint` fails at `209:171`, "'selected' is already defined as a built-in global variable" (`no-redeclare`).
  - It is not weakened. The name is still declared readonly, the file only reads it (`:1130`, `:1175`), and `histogram.mjs` runs green on its own.

## Defects

**D1. With N2 in place, each of the angle row's unchanged checks still watches nothing in an MPR cell. Restoring the old `typingTarget` passes all of them, and the row goes red only at the window message.**
- **Marks and selection.** N2's guard (`page.html:12430`) refuses every delete on an MPR cell, so Backspace or Delete reaching `onKey` cannot change the mark count or `selected`. The round's N2 fix and its D1 fix cancel each other.
- **Zoom.** The `-` branch calls `zoomCentre`, which calls `zoomAt`, and `zoomAt` returns at once when `vp.dom.stage.hidden` (`page.html:9677`), which is true in every MPR mode.
- **Still index.** `volumeAxisExtent` returns null for `oblique` (`page.html:15325-15331`), so an arrow reaching `showIndex` cannot move `mprIndex`. `probe2.mjs` measured ArrowUp on the page in oblique: index 0 stayed 0. `focus.mjs`'s own comment says the same thing (`mpr.mjs:1418-1422`).
- Measured with `angle.mjs`, each mutation alone in `page.html`:

  | Mutation | Result |
  |---|---|
  | Only Delete bypasses `typingTarget` | **green** |
  | Only `-` bypasses it | red at "the -30 typed into the horizontal field sent the oblique plane message", the field lost its `-`. The zoom check before it passed. |
  | Only ArrowUp bypasses it | red at "the ArrowUp stepped the field to -29". The still index check after it was never reached, and it cannot fail in oblique anyway. |
  | The old `typingTarget` | red at "no window message went out" (`mpr.mjs:1236-1240`), after both `angleRowUnchanged` calls had passed |

- So these claims are false:
  - "each of its unchanged checks ... watches a key that would reach a shortcut" (`mpr.mjs:1143-1148`, header `:22-25`).
  - "the still index would have stepped instead" (`:1277`).
  - "'-' would have zoomed, and Backspace and Delete with the mark selected would have deleted it" (`:1259-1261`).
  - The ruling's "turns each check red on its own".
- **Fix.**
  - For Backspace and Delete, assert the observable that N2 left: the status line is unchanged and does not read "not deleted in an MPR mode" after each key. Under the Delete-only mutation that line appears.
  - For `-` and ArrowUp, the only observables in an MPR cell are the field's value and its plane message. The row already asserts both, so narrow the comments to say those assertions are what watch the two keys, and drop the zoom and still index claims or the checks themselves.
  - The lead may prefer to re-rule, since the D1 and N2 rulings together make the mark check unfailable on any MPR cell.

**D2. The report names the plane the cell was asked to draw, not the plane the graph drew. A skipped `show_ortho` with the tick still running stays green.**
- The stamp is built from the request's own fields (`volume.rs:2158`), passed into `show_plane`, and recorded after any presenting tick (`:4436-4445`). Nothing ties it to the image `show_ortho` uploaded.
- Mutation: in `show_plane`, skip only the `show_ortho` call after a worker's second draw, keeping `set_view` and the tick. `pkg-volume` was rebuilt.
  - `angle.mjs` stays **green** and prints "D2: the draw tick's report names the committed angle, and S2: the redrawn bitmap left the 0-degree draw".
  - The tick presents the held 0-degree plane, refit by the new `set_view`. The record names `-30`, and the fingerprint moves because the extent moved, which is pass 7's D2 again.
  - Restored and rebuilt.
- The ruling says "a skipped `show_ortho` or a skipped tick goes red". The comments at `volume.rs:671-673`, `:2152-2155`, `:2234-2237`, `:4388-4393` and `mpr.mjs:1150-1152`, `:1271-1273` say the record is written "only where `show_ortho` and the tick actually ran". That holds only when `show_ortho` fails through `?`, not when the call is skipped.
- **Fix.** Make the stamp something only an upload can produce. For example, record the stamp from a value that `show_ortho`'s success returns, such as the stored texture's generation or extent, checked against `image`'s extent. Or read back the graph's held image identity after the tick and compare it with the request. Or add the pixel assertion pass 7 offered, a `pixelAt` inside a region the 0-degree plane fills and the committed angle leaves absent. Then confirm this mutation goes red beside pass 7's.

## Smells

**S1. On the GPU arm, a drawn frame with no matching record now lands no presented event at all, so a later draw path that forgets `record_graph_drawn` stops the readout re-ask without a sound.**
- `volume.rs:2265-2273`: `drew` true on the GPU arm pushes an event only when `take_graph_drawn(draw)` answers. Before this round every presented draw pushed one.
- `volumeEvents` (`page.html:15460-15470`) re-asks the value under the pointer on each presented event, so a missing event leaves the readout naming the old plane, and no row would see it unless it probes after a draw.
- **Fix.** When `drew` is true and no record answers, push the event with `None`, so the mode reads `NO_PLANE_MODE`. The page keeps its re-ask, and the angle row still goes red because no event names the angle.

## Nitpicks

**N1. The angles travel as `f32` and `waitPlaneReport` compares them with `===` against the `f64` plane message (`mpr.mjs:1129-1130`), so any fractional angle would never match.**
- Only integer angles are typed today, so the row is green. A typed 12.3 reads back as 12.300000190734863, and a row using it would time out with no message about precision. The cast's reason, "the f32 precision the degrees carry" (`volume.rs:655`), does not match the plane request, which carries `f64`.
- Compare against `Math.fround(expected.horizontal)` in the row, or state the integer limit beside `waitPlaneReport`.

## Mutations

| Mutation | Row | Result |
|---|---|---|
| D1: only Delete bypasses `typingTarget`, `page.html` | `angle.mjs` | **green**, D1 |
| D1: only `-` bypasses it | `angle.mjs` | red at the `-30` plane message, not at the zoom check |
| D1: only ArrowUp bypasses it | `angle.mjs` | red at the `-29` step, not at the still index check |
| D1: the old `typingTarget` | `angle.mjs` | red at "no window message went out", after both unchanged checks passed |
| D2: `show_plane` skips `show_ortho` and the tick after the second draw, `Ok(true)`, `volume.rs`, `pkg-volume` rebuilt | `angle.mjs` | red at `waitPlaneReport` (`mpr.mjs:1274`) |
| D2: `show_plane` skips only `show_ortho` after the second draw, tick kept, `pkg-volume` rebuilt | `angle.mjs` | **green**, D2 |
| N1: the Enter blur removed, `page.html` | `focus.mjs` | red, "Enter commits the angle and returns focus to the cell, N1" |
| N2: the MPR delete guard as `if (false)`, `page.html` | `focus.mjs` | red, "Backspace on the MPR cell deleted nothing the cell does not draw, N2" |
| `take_graph_drawn` filter `\|\| true`, and the angle slots swapped, `volume.rs` | `cargo test --lib` | red, the nonce test and the payload test |
| the horizontal angle read at byte 24, `volume-worker.js` | vitest `volume-worker.test.ts` | red, "forwards a presented event's drawn plane, D2" |
| `histogram.mjs` with its old `/* global ... selected ... */` | `eslint` on the file | red, `no-redeclare` at `209:171` |

Each was restored with `git checkout` of the one file. After the last `volume.rs` restore, `pkg-volume` was rebuilt with `bin/ocelli.sh wasm-volume`, exit 0. The host-only `volume.rs` mutation never reached a wasm build. The `page.html` mutants were served by the release viewer that `ensureViewerBinary` rebuilt, and each mutant going red shows it was served.

## Commands

Every cargo and `bin/ocelli.sh` run used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`. Node ran under `env -u NODE_OPTIONS`, and browser runs were bounded with `with-timeout.sh`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 152 lib (5 ignored), plus 5 and 4, all pass |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `npx vitest run examples/folder-viewer` | 652 pass in 11 files |
| `npm run lint` | exit 0 |
| `npx tsc --build --force` | exit 0 |
| `node examples/folder-viewer/tests/browser/mpr.mjs`, bounded 1200 s | exit 0, the angle row, the focus and marks row and D8 green |
| `node examples/folder-viewer/tests/browser/histogram.mjs`, bounded 1200 s | exit 0 |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `python3 scripts/prose_check.py` | clean over 2136 files |
| `cargo fmt --all --check` | clean |
| duplicate declaration scan of `page.html` | no duplicates, exit 0 |
