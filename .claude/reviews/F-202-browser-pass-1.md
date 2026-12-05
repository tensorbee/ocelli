# F-202 browser slice, independent review pass 1: 2 defects, 2 smells, 1 nitpick, verdict not clean

Reviewed tree: HEAD `e9a068ae`, "F-202, the browser slice, the ICC profile reads, the three unsupported kinds named, window source 2 admitted with the request window drawing the local route's bytes, and the More row", against `.claude/plans/F-202-design.md` rows AC13, AC22, AC23 and AC36 and the `window_source` ruling at plan lines 1177 to 1250.

## Defect

- **D1. The AC22 and AC23 colour fixture declares its grid transposed, and its band read passes by an arithmetic coincidence.** `colourBandImage` in `examples/folder-viewer/tests/browser/worker.mjs:258` writes `(0028,0010)` Rows 60 and `(0028,0011)` Columns 64, but the pixel loop above it writes 64 rows of 60 columns (`at = (y * 60 + x) * 3`, `y < 64`, `x < 60`). PS3.3 C.7.6.3 reads the buffer row major at 64 columns, so the frame that draws is 64 columns by 60 rows of diagonal bands, with stored pixel `(c, r)` taking band `floor(((4r + c) mod 60) / 12)`, not "five vertical bands of twelve columns". `remoteBandPixels` then maps its points through a 60 by 64 grid. On the gate's 668 by 575 canvas the five reads land on drawn row 30, columns 9, 21, 32, 43 and 54, and row 30's shift is `4 * 30 = 120`, which is 0 mod 60, so each read happens to land in the band it names. The comment's "far from every band edge, so no interpolation straddles two codes" is false for the real geometry: at row 31 the band edge moves to column 8, one column from the first read. The assertion still tells an applied profile from a dropped one, because each band is uniform, so the AC22 and AC23 detection holds today. But the fixture contradicts its own specification, and a canvas size change moves the read row and turns the case red for a reason unrelated to ICC. The fix is Rows 64 and Columns 60, which is what the loop, the comment and `remoteBandPixels(60, 64)` all assume.
- **D2. Nothing pins the render worker's refusal of `windowSource` 3.** `render-worker.test.ts:1193` says "3 and above stay refused", but the only refusal case uses `windowSource: 7` (`:1165`). Mutation: `render-worker.js` `validateFacts` extended to admit 3 as well as 0, 1 and 2. `npx vitest run examples/folder-viewer/src/render-worker.test.ts` stayed green, 128 passed. The decode worker's boundary is pinned: `decode-worker.test.ts:814` refuses 3, and both `windowSource > 3` and `windowSource > 1` mutations turned that file red, 1 failed. Restored with `git checkout`. The render side needs the same `windowSource: 3` refusal case.

## Smell

- **S1. The request window reads only the cell's override window.** `remoteRequestWindow` (`page.html:3613`) returns `vp.overrideWindow` or null. On the local route `requestGrey` (`page.html:7295` onwards) sends the override first, then an active preset as `X-Ocelli-Window-Preset`, then the file index, so a cell whose window was chosen by a preset has a request window locally and refuses `window` on the remote route. AC36 says "With a series or request window". The series half is moot, because the plan keeps series window pooling local-route only (plan lines 979, 1399 and 1676), so the AC text and the out-of-scope list disagree. Either the preset should be consulted, or AC36 and the More sentence should say "the cell's chosen window" and the plan should drop "series" from AC36.
- **S2. `remoteIccKindName` is a third copy of the 15-kind table, and only 3 of its 15 entries are pinned.** The names live in `examples/folder-viewer/src/colour.rs:96` to `:116`, the codes in `crates/ocelli-wasm/src/remote.rs:313` to `:329`, and now the page's array at `page.html:5241`. All three agree today in order and spelling, checked entry by entry against `read_profile`. The browser case reads kinds 1, 9 and 10 only, and no vitest case reads the array, so a drift in any of the other twelve passes every check. `remote.rs:310` already calls a drift "a review defect", which is a review-time guard, not a test. A vitest case that reads all 15 names against `colour.rs` would close it.

## Nitpick

- **N1.** The new More matrix sentence and the `#worker` paragraph say "an ICC profile inside the F-240 subset". This is not a fixed status sentence, and the `span.status` line carries no story ID, so AC13 is met. The Use book names the same thing by content, "the ICC.1:2022 matrix and tone-curve subset" (`use.html:798`), and a reader of the More page has no way to resolve F-240.

## Verified clean

**AC22, the applied profile**
- My own arithmetic, ICC.1:2022 Table 7 gamma `0x0100` as the identity TRC, then IEC 61966-2-1 encode `1.055 * L^(1/2.4) - 0.055` above 0.0031308: device 5 gives 38.2513, 64 gives 137.2066, 128 gives 187.8450, 192 gives 224.9999 and 255 gives 255.0000. These round to 38, 137, 188, 225 and 255, matching `crates/ocelli-pixel/tests/icc.rs:339` to `:343` and the browser assertion.
- Applied once, decode side. `ColorTransform::with_icc` appears in the wasm crate only at `remote.rs:1663`, inside the stage-time transform build. The render half receives interleaved display RGB f32 (`remote.rs:266`). `canvas.rs`, `render-worker.js` and the page hold no ICC transform. `render-worker.js` only validates the `icc` and `iccKind` columns.
- The plain twin draws 5, 64, 128, 192 and 255, so a dropped profile goes red.

**AC23, the refused kinds**
- `remoteIccNotice` calls the local route's own `iccWarning` (`page.html:5232`). It does not write a second sentence.
- The kind array matches the 15 kinds of `read_profile` in order, with the empty slot at 0. The browser case asserts device RGB, the record's `icc` 2, `iccKind` 1, 9 and 10, and the exact panel suffix for each kind.
- The minimal profiles follow the `icc.rs:134` shape. The fixed `.icc` files are the committed F-240 synthetic fixtures, with provenance in `tests/fixtures/ICC-PROVENANCE.md`.

**AC36, window source 2**
- `decode-worker.js` admits 2 (`windowSource > 2`) and refuses 3. `render-worker.js` admits 2 and refuses 3 at runtime. D2 covers the missing render test.
- PS3.3 C.11.2.1.2 LINEAR, c 64, w 128: the lower bound is `63.5 - 63.5 = 0`, so stored 0 gives 0. The upper bound is `63.5 + 63.5 = 127`, so stored 149 gives 255. Stored 64 gives `((64 - 63.5) / 127 + 0.5) * 255 = 128.5039`, which rounds to 129.
- `paddingLimitImage` declares Rows 15 and Columns 10 (`worker.mjs:293`) and stores 0 to 149 contiguously. Row major at 10 columns puts stored s at `(s mod 10, floor(s / 10))`, so 0 is at (0, 0), 64 at (4, 6) and 149 at (9, 14), which are the read points. It is the same shape as `remote_route.rs:225` `padding_unreadable_instance`.
- The expected bytes come from the hand formula and agree with `remote_route.rs:399`'s `VoiTransform` assertion over the local `preview_frame`. They were not read off the remote draw.
- The refusal case asserts the state `The remote frame could not be decoded. Code window.`, which the plan permits, plus `remoteDisplayed` false and the relayed `windowSource` 2.
- Mutation: removing `facts.windowSource !== 2 &&` from the `remoteFactsRelay` facts check (`page.html:3154`). The first run's viewer build was killed by a signal (exit null) before the suite ran, so I reran it. On the rerun the gate went red after AC22 and AC23 passed, with `page.waitForFunction: Timeout 30000ms exceeded` at the AC36 refusal state. Restored with `git checkout`.
- `remoteInitialPresentation` passes `?? undefined`, so a null record window falls through to `owner.remoteWindow`. The other kinds are unaffected: kind 0 with source 0 or 1 always has a record window by the facts check, and kind 1 sends no window command.

**AC13, docs**
- The More F-202 row and the `#worker` paragraph name the new ICC and window behaviour, and the reference-gap list is unchanged. The `span.status` sentence carries no story ID. The F-245 row's sentence is not the stale partial one.
- README line 366 and Use book line 292 make no remote ICC or window claim that the code contradicts. The general ICC claims (README 785, `use.html:798`) now hold on both routes.

**Hard rules**
- All fixtures are built in the test or are the committed synthetic ICC profiles. No corpus data is touched.
- The page receives facts and no sample buffers. The inbound wrap's `buffer` walk is unchanged, and the only pixel reads are the test-only canvas copies.

**Commands**, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202-rev`
- `cargo test -p ocelli-folder-viewer`: 639 passed, 0 failed, 0 ignored. One run without the variable created `target/` at the worktree root. I removed it and reran with the variable.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `npm run lint`: clean.
- `npm run typecheck`: clean.
- `npx vitest run examples/folder-viewer`: 8 files, 587 passed.
- `bin/ocelli.sh gate viewer-browser`: green, and AC22, AC23 and both AC36 lines print. Its root `target/` was removed afterwards, and `crates/ocelli-wasm/target/` probe builds were left as they were.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2108 files.
- The duplicate declaration scan of `page.html`: exit 0, no output.
- `git status` matches what I found: only the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
