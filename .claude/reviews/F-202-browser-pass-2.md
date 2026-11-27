# F-202 browser slice, independent review pass 2: 1 defect, 1 smell, 0 nitpicks, verdict not clean

Reviewed tree: HEAD `82d0983e`, "F-202, browser slice fix round 1, the colour bands declared 64 by 60, window source 3 refused on the render side, one request window rule for both routes, and the kind table pinned to the Rust table", against `.claude/reviews/F-202-browser-pass-1.md`, the section "Lead rulings after the browser slice's review pass 1" at `.claude/plans/F-202-design.md:3366`, and plan row AC36 at `:1819`.

## Defect

- **D1. The new preset case asserts remote bytes that are not the local route's bytes, while its message, its log line and AC36 say they are.** `worker.mjs:1038` asserts `[102, 143, 198]` for stored 0, 64 and 149 under the Soft tissue preset, centre 40 width 400 LINEAR, with the message "the local route's bytes", and the comment above it derives 198 through `reference_ramp_index`, the remote route's 1024-wide ramp. The local route does not quantise through that ramp. `select_window`'s preset branch (`preview.rs:2191`) draws through `display_index` (`crates/ocelli-render/src/colour.rs:554`), nearest with ties up, and `tests/remote_route.rs:699` already names the two quantizers as different. My f32 arithmetic, PS3.3 C.11.2.1.2 LINEAR: stored 149 gives `((149 - 39.5) / 399 + 0.5) * 255 = 197.4812`. The local byte is `floor(197.4812 + 0.5) = 197`. The remote ramp gives `floor(197.4812 / 255 * 1024) = 793`, `793 / 1023 * 255 = 197.669`, so 198. The margin to the tie is 0.019, far above f32 error. Stored 0 and 64 agree on both, 102 and 143. So a preset-chosen cell draws this instance one code brighter at stored 149 on the remote route than on the local route, which is what the ruling ("draws a padding-unreadable instance remotely exactly as it draws it locally") and AC36 ("the frame draws the local route's bytes") rule out, and nothing compares against the local route: the browser case reads the remote canvas only, and `remote_route.rs:356`'s cross-route equality covers the override window at centre 64 width 128, whose three points happen to agree under both quantizers (128.5039 rounds to 129 either way). The override case's own "the local route's bytes" holds by that coincidence. The fix is either read points where the two quantizers agree, with a Rust twin in `remote_route.rs` running `preview_frame` with `window_preset` on `padding_unreadable_instance` (now needing Modality CT there too) against the transferred samples, or an honest statement of the measured one-code quantizer divergence in the assertion, the log line and the More row, as D14 asks. The lead should rule which.

## Smell

- **S1. The kind table test pins the page's names against `colour.rs`, but nothing pins `remote.rs`'s code numbering to that order beyond kinds 1, 9 and 10.** The page maps the record's `icc_kind` code to a name. The names come from `examples/folder-viewer/src/colour.rs` `read_profile` (`:96` to `:111`), and the codes come from `crates/ocelli-wasm/src/remote.rs` `icc_kinds` (`:313` to `:329`), assigned at `remote.rs:2077` and `:2089` to `:2109` by the same IccError and header-byte match. Both tables agree today, entry by entry. Mutation: `PRINTER` 3 and `DEVICE_LINK` 2 swapped in `remote.rs`. `cargo test -p ocelli-wasm` stayed green, 92 passed, and `npx vitest run examples/folder-viewer` stayed green, 591 passed. The browser case reads kinds 1, 9 and 10 only (`remote_independent.rs:1789`), so it cannot see the swap either. A printer profile would then be named "device-link" on the remote route. `remote.rs:310` still calls a drift "a review defect". The same test could read the `icc_kinds` constants from `remote.rs` and require them to be 1 to 15 in `colour.rs`'s order. Restored with `git checkout`.

## Verified clean

**D1 of pass 1, the colour band fixture**
- `colourBandImage` (`worker.mjs:236`) declares `(0028,0010)` Rows 64 and `(0028,0011)` Columns 60, and the loop writes 64 rows of 60 columns at `(y * 60 + x) * 3` with code `codes[floor(x / 12)]`. PS3.3 C.7.6.3 row major at 60 columns gives five vertical bands, band b over columns 12b to 12b + 11.
- `remoteBandPixels` reads columns 6, 18, 30, 42 and 54 at row 32 of a 60 by 64 grid through `remoteGridPixels`, which samples the texel centre `(x + 0.5) * scale`. Each read is the sixth or seventh column of its band, at least 5.5 columns from either edge, so it lands mid-band for any canvas size.
- Mutation: the first read moved to the band edge, `[11.5, 32]`. The gate went red at `worker.mjs:941`, "the plain twin draws the device codes", reading 64 where 5 was expected. Restored with `git checkout`.

**D2 of pass 1, render worker window source 3**
- `render-worker.test.ts:1168` adds `{ ...FACTS, windowSource: 3 }` to the refusal list. Mutation: `render-worker.js:1267` extended to admit 3. `npx vitest run examples/folder-viewer/src/render-worker.test.ts` went red, 1 failed, 127 passed, at "refuses facts that contradict the record contract before any commit". Restored with `git checkout`.

**S1 of pass 1, the ruling's single chooser**
- `requestWindowChoice` (`page.html:3615`) is override first, then active preset, else null. `requestGrey` (`page.html:7329`) calls it and sends the override pair or the `X-Ocelli-Window-Preset` header from it. `remoteRequestWindow` (`page.html:3631`) calls it on `owner.vp` and resolves a preset against `remoteCatalogue(owner)`. The rewritten `requestGrey` is equivalent to the old one on every input: the caller's trial window still wins when `window === view`, and a preset is sent only when no pair was chosen.
- No second copy of the request rule. The other readers of `overrideWindow` and `activePreset` (`cacheKey` at `:6805`, `copyWindow` at `:14315`, `activeRow` at `:8645`, `windowWord` at `:8657`) key the cache, propagate links or label the UI, and were not changed by this slice.
- Mutation: the preset branch of `requestWindowChoice` removed. Vitest went red, 2 failed, one in `page-remote.test.ts` ("applies a preset-chosen cell's preset window to a refused own window") and one in `page-video.test.ts` ("sends the active preset's header through the shared request window choice"). Restored with `git checkout`.
- The Modality change from OT to CT keeps AC36's meaning. PS3.3 C.7.5.1.1.2 does not make Pixel Padding Range Limit depend on modality, and in this code `is_ct` gates only the preset catalogue, on the remote side (`remote.rs:918`) and the local side (`preview.rs:2197`). The image has no rescale and no window, so the refusal case and the override case draw exactly as before: the gate printed "Code window" and 0, 129, 255. Without CT neither route offers a preset, so CT is required for the preset case. It weakens nothing that was asserted. The Rust twin `padding_unreadable_instance` carries no Modality, which is fine for its override test and is where a preset twin would need CT (D1).
- The plan's "series window" in AC36 is settled by the ruling, and both More sentences now say "The remote route has no series window pooling".
- The preset arithmetic itself is right for the remote route: 102.2556, 143.1579 and 197.4812, ramp bins 410, 574 and 793, bytes 102, 143 and 198, and the gate drew those. D1 is about the claim, not the remote arithmetic.

**S2 of pass 1, the kind table**
- `crates/ocelli-pixel/src/colour.rs` does not exist (the crate has `color.rs`, which holds no kind names). `examples/folder-viewer/src/colour.rs` `read_profile` is the only Rust table of the 15 names, and `remote.rs`'s `icc_kinds` comment says it numbers them in that order, so it is the right file to read the names from. S1 above covers the numbering side.
- The test slices `colour.rs` from `let kind = match error {` to `(IccStatus::NotApplied(kind), None)`, which excludes the earlier non-bytes `"malformed"` arm and collects the 15 arms in order, and asserts slot 0 empty and slot 16 undefined.
- Mutation: `"printer"` renamed in `colour.rs`. The test went red, `expected 'printer' to be 'printers'`. Mutation: `"abstract"` and `"named-colour"` swapped in `page.html`. The test went red. Both restored with `git checkout`.

**N1 of pass 1**
- Both More sentences now say "the ICC.1:2022 matrix and tone-curve subset", the Use book's own words. No "F-240 subset" remains under `examples/folder-viewer/src`.

**The rest of the diff**
- `page-video.test.ts` widens its `preview` helper with an optional header capture and adds `requestWindowChoice` to the extracted names. The old cases are unchanged.
- The second new remote case, a preset the catalogue does not offer, refuses with `Code window` and leaves `remoteDisplayed` false, which is the ruling's "an unusable pair or a preset the catalogue does not offer refuses".
- The browser preset block clears `activePreset` afterwards and returns to local first, so no later case inherits it, and the gate's later cases stayed green.
- No new pixel arithmetic in shipped code. No corpus data is touched.

**Commands**, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202-rev`
- `cargo test -p ocelli-folder-viewer`: 639 passed, 0 failed, 0 ignored.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `npm run lint`: clean.
- `npm run typecheck`: clean.
- `npx vitest run examples/folder-viewer`: 8 files, 591 passed.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, with the AC22, AC23 and three AC36 lines printed. The `target/` it created at the worktree root was removed after each run, and `crates/ocelli-wasm/target/` was left as it was.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2109 files.
- The duplicate declaration scan of `page.html`: exit 0, no output.
- `git status` matches what I found: only the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
