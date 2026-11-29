# F-202 browser slice, independent review pass 3: 2 defects, 1 smell, 1 nitpick, verdict not clean

Reviewed tree: HEAD `e6ddb5bf`, "F-202, browser slice fix round 2, the measured one-code quantizer divergence between the routes and the ICC kind codes pinned", against `.claude/reviews/F-202-browser-pass-2.md` and the section "Lead rulings after the browser slice's review pass 2" at `.claude/plans/F-202-design.md:3383`.

## Defects

- **D1. The Rust override twin still claims the routes draw the same bytes, and its remote half is the local quantizer, not the route's.** `tests/remote_route.rs:348` opens "A request window draws the same bytes on both routes when the padding attributes cannot be read", a general claim, and `:353` says the transferred samples window "to the local route's bytes". The remote half at `:386` to `:411` windows the samples through `VoiTransform` and then `display_index`, "quantised the way the local route's own byte step quantises" (`:388`), so it re-implements the remote side with the local quantizer instead of running the route's draw, and `:411` asserts "the same bytes". The real remote route draws a LINEAR grey window through `reference_ramp_index` (`crates/ocelli-render/src/colour.rs:449`, chosen by `preset_index` at `:424`), which is exactly what the new preset twin proves diverges on 13 of 150 values at centre 40 width 400. Mutation: `preset_index`'s ramp branch disabled (`&& false`), so the remote route quantizes through `display_index`. `cargo test -p ocelli-folder-viewer --test remote_route` went red only in the new preset twin, at `:1128` (198 expected), and the override twin stayed green, so it cannot see the remote quantizer at all. Restored with `git checkout`. The ruling says "The override case's claim is corrected the same way where its points agree only by coincidence", and only the browser half (`worker.mjs:977` to `:989`, `:1016`, `:1018`) was corrected. The override twin could run `committed_preset_grey_bytes`'s real draw at centre 64 width 128 (the helper is hard-wired to 40 and 400 today), and its doc should state the measured agreement at that window rather than a route equality. My f32 measurement: at centre 64 width 128 LINEAR all 150 stored values agree under the two quantizers, so the bytes the test asserts are right and only the claim and the remote half are wrong.
- **D2. `page.html:3607` to `:3612` still says "so a preset-chosen cell draws remotely as it draws locally".** That is the pass 1 ruling's overstated wording, which the pass 2 ruling withdraws for exactly this case: the preset draws through each route's own quantizer and the two differ by one code on 13 of the instance's 150 values. The comment above `requestWindowChoice` should say the request window is one rule and the bytes are each route's own, as the More row now does. No sentence in `more.html`, `use.html`, `README.md` or `worker.mjs` makes the claim.

## Smell

- **S1. The kind code test pins the constants but not the classification that assigns them, while its doc names the hazard it does not close.** `tests/remote_route.rs:1158` to `:1163` says a drifted code "names the wrong kind on the remote route, and a printer profile would be named device-link". The test pins each `icc_kinds` constant's value to its position and each constant name to `colour.rs`'s name, which is what the ruling asks, and the requested mutation goes red (below). But the assignment arms at `crates/ocelli-wasm/src/remote.rs:2089` to `:2109`, the header-byte match that picks a constant, are a second copy of `colour.rs`'s `read_profile` match (`examples/folder-viewer/src/colour.rs:96` to `:111`) that nothing pins. Mutation: `Some(b"prtr") => icc_kinds::DEVICE_LINK` and `Some(b"link") => icc_kinds::PRINTER` at `remote.rs:2091` and `:2092`. `cargo test -p ocelli-wasm` stayed green, 92 passed, and `--test remote_route` stayed green, 9 passed, so a printer profile is named device-link on the remote route with every test green, the exact case the doc cites. Restored with `git checkout`. Either the doc narrows to what the test pins, or the test also walks the two match bodies arm by arm (the same slice technique already used for `colour.rs`).

## Nitpick

- **N1. Plan row AC36 (`.claude/plans/F-202-design.md:1819`) still reads "the frame draws the local route's bytes".** The ruling at `:3383` supersedes it, so this is the lead's text to align, not the implementer's.

## Verified clean

**D1 of pass 2, the measured divergence**
- Independent recomputation in f32 (numpy `float32`, my own script, not the implementation): `apply_window`'s LINEAR at centre 40 width 400, range 255, ymin 0, which is PS3.3 C.11.2.1.2 with `c - 0.5` and `w - 1`. Local byte `display_index(d, 255)`: 0 at or below 0, 255 at or above 255 or when `d + 0.5 >= 255`, else `floor(d + 0.5)`. Remote byte `reference_ramp_index(d, false)`: `coord = d / 255` clamped to `[0.5 / 1024, 1 - 0.5 / 1024]`, `bin = floor(coord * 1024) / 1023`, round half to even of `bin * 255`. Over stored 0 to 149: **13 differing values, maximum difference 1**, at stored 2, 13, 27, 52, 66, 77, 88, 91, 102, 105, 110, 124 and 149. Stored 149 is 197.4812, local 197, remote 198. Stored 0 and 64 agree at 102 and 143. Both match the test's `assert_eq!(max, 1)` and `assert_eq!(differing, 13)` and the More sentences.
- Both sides call the real route code. The local side is `preview_frame` with `window_preset_from_token("soft_tissue")`, whose preset branch is `select_window` (`preview.rs:2191`) and whose byte step is `display_byte` over `display_index` (`preview.rs:2154`). The remote side is `decoded_remote`, the real `StagedDecode` stage and decode, then `committed_preset_grey_bytes`, which commits the transferred samples into an `ocelli_wasm::Session`, applies the Grey colormap and the preset's pair as packed `KIND_SET_COLORMAP` and `KIND_SET_WINDOW` commands, and runs `Session::draw_committed_mono`, reading byte 0 of each RGBA pixel. Neither quantizer is restated in the test. Grey is the session's default colormap (`ocelli-viewport/src/commands.rs:158`), so the explicit command matches what the page's replay sends (`SetWindow` with the resolved preset pair, `page.html:3665`). The ramp mutation above turned the twin red at the 198 assertion.
- The padding-unreadable fixture gains `(0008,0060)` CS "CT" only, which the preset branch's `recipe.ct` needs, and the other tests over it stayed green.
- The browser preset case (`worker.mjs:1046`) asserts `[102, 143, 198]` with "the remote route's ramp bytes", and its log line says the same. The comment above it derives each byte through the ramp and names stored 149's local 197.
- The override case's new claim, "the agreement is a coincidence of these three points, never a route equality", is true: 0 and 255 are clamp ends both quantizers share, and 128.5039 gives 129 under `display_index` and bin 516, 128.622, 129 under the ramp. It understates: my measurement finds all 150 stored values agree at centre 64 width 128, so the agreement holds across this instance at this window, though it is still a property of the window, not of the routes.

**S1 of pass 2, the kind codes**
- `PRINTER` 2 and `DEVICE_LINK` 3 swapped to 3 and 2 in `remote.rs`. `cargo test -p ocelli-folder-viewer --test remote_route the_icc_kind` went red at `remote_route.rs:1217`, "PRINTER carries the code its position in colour.rs's order names", left 3 right 2. Restored with `git checkout`.
- The test slices `mod icc_kinds {` to the next `\n}`, parses 15 `pub const NAME: u32 = N;` lines, requires values 1 to 15 in order, and maps each name through a fixed correspondence table to `colour.rs`'s 15 names, read from the same slice the vitest pin uses. A new kind on either side changes a count and goes red.

**The rest of the diff**
- `more.html`'s two sentences are identical and name the quantizers correctly, the remote 1024-wide ramp and the local nearest rounding, with the measured 13 and 1.
- No new shipped code. The diff touches only tests, the More page and the review record. No corpus data.

**Commands**, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202-rev`
- `cargo test -p ocelli-folder-viewer`: 641 passed, 0 failed, 0 ignored (pass 2's 639 plus the two new tests).
- `cargo test -p ocelli-wasm`: 92 passed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo clippy -p ocelli-wasm --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `npm run lint`: clean.
- `npm run typecheck`: clean.
- `npx vitest run examples/folder-viewer`: 8 files, 591 passed.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, with the three AC36 lines printed, 0, 129, 255 and 102, 143, 198.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2110 files.
- The `target/` the cargo runs and the gates created at the worktree root was removed after each, and `crates/ocelli-wasm/target/` was left as it was.
- `git status` matches what I found: only the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
