# F-202 browser slice, independent review pass 4: 0 defects, 1 smell, 2 nitpicks, verdict not clean

Reviewed tree: HEAD `3e092da1`, "F-202, browser slice fix round 3, the override twin on the real remote route with its measured zero divergence and the ICC classification arms driven per kind", with the coordinator's `5c52409c` before it, against `.claude/reviews/F-202-browser-pass-3.md` and the section "Lead rulings after the browser slice's review pass 2" at `.claude/plans/F-202-design.md:3383`. The whole slice was read again as `git diff sprint/s49...HEAD -- examples/folder-viewer crates/ocelli-wasm`, whose browser slice proper is `e9a068ae` onward.

## Defects

None.

## Smell

- **S1. A vitest comment still carries the claim the pass 2 ruling withdrew.** `src/page-remote.test.ts:2859` to `:2864`, above "the remote request window's preset choice", says "a preset-chosen cell draws a padding-unreadable instance remotely exactly as it draws it locally". That is the pass 1 ruling's wording, which the pass 2 ruling withdraws for exactly this case, and which pass 3's D2 corrected in `page.html`. Pass 3 searched `more.html`, `use.html`, `README.md` and `worker.mjs` for it and did not search the vitest files. The preset twin measures 13 of 150 values one code apart at this preset's kind of window. The two tests under the comment assert the window pair and the refusal, not bytes, so only the comment is wrong. It should say the preset is one request window rule on both routes and the bytes are each route's own.

## Nitpicks

- **N1. The browser override case's comment now understates what the Rust twin pins.** `tests/browser/worker.mjs:979` to `:986` says the two quantizers "happen to agree on these three points" and that the agreement "is a coincidence of these three points", and the log line at `:1018` says "agree on at these three points". The Rust twin now measures 0 differing values of 150 at centre 64 width 128, so the agreement holds over the whole instance at this window. The comment is not false about the three points, but "coincidence of these three points" reads as if other values differ. It could say the routes agree on all 150 values at this window, a property of the window and never a route equality, as `remote_route.rs:357` to `:363` now does.
- **N2. `tests/remote_route.rs:1419` says "A lookup-table profile is named before the tags are read".** In `IccProfile::parse` (`crates/ocelli-pixel/src/icc.rs:204` to `:237`) the tag table is read and every entry bounds-checked first, and the lookup-table refusal comes before any tag payload is read. The fixture is right, an in-bounds `A2B0` entry with no payload, and the clause after the comma says so. Only "before the tags are read" should read "before any tag payload is read".

## Verified clean

**D1 of pass 3, the override twin**
- The remote half now runs the real route: `decoded_remote` (the real `StagedDecode` stage and decode), then `committed_grey_bytes(route.samples(), 64.0, 128.0)`, which commits the samples into an `ocelli_wasm::Session`, sends the Grey colormap and the LINEAR pair as packed `KIND_SET_COLORMAP` and `KIND_SET_WINDOW` commands, and runs `Session::draw_committed_mono`. No quantizer is restated, and the old `VoiTransform` plus `display_index` half and its imports are gone. The preset twin calls the same helper with 40 and 400.
- The local half's three bytes are now asserted on `preview.grey` too, and the test compares all 150 values, asserting max 0 and count 0.
- Independent recomputation in f32 (numpy `float32` from the worktree's `.venv`, my own script), `apply_window` LINEAR as `lut.rs:808` to `:819` defines it, `c - 0.5`, `w - 1`, `x <= lower` gives 0, `x > upper` gives 255. Local byte `display_index(d, 255)` as `colour.rs:554`. Remote byte `reference_ramp_index(d, false)` as `colour.rs:449`: clamp to `[0.5 / 1024, 1 - 0.5 / 1024]`, `floor(coord * 1024) / 1023`, round half to even of `* 255`. Stored 0 to 149, identity rescale (slope 1, intercept 0, the fixture at `remote_route.rs:235`). **At centre 64 width 128: 0 differing values, maximum difference 0.** Stored 0, 64 and 149 are 0, 128.5039 and 255, giving 0, 129 and 255 under both. The same script at centre 40 width 400 gives 13 differing, max 1, at stored 2, 13, 27, 52, 66, 77, 88, 91, 102, 105, 110, 124 and 149, matching pass 3 and the preset twin.
- The documented reason the ramp branch cannot be seen is true. `preset_index` (`colour.rs:425`) takes the ramp when the preset is Grey and `ramp` is set, and `linear_byte_ramp` (`colour.rs:433`) sets it for LINEAR or LINEAR_EXACT with output range 0 to 255, which this draw is. So the ramp branch does run in this twin, and the doc's wording is that it "cannot be seen", which is accurate: both quantizers give identical bytes on every value, so the twin cannot tell them apart. Mutation: `preset_index`'s condition gets `&& false`. `cargo test -p ocelli-folder-viewer --test remote_route` went red only in the preset twin at `remote_route.rs:1152`, and the override twin stayed green, as its doc says. Restored with `git checkout`.

**S1 of pass 3, the driven classification**
- `a_refused_profile_carries_the_kind_its_classification_arm_names` builds each profile with the ICC.1:2022 header layout: size at 0 patched to the exact length (7.2.2), class at 12, data colour space at 16, PCS at 20, `acsp` at 36, tag count at 128, a 12-byte tag table from 132 with big-endian offset and size, and payloads padded to four bytes. Each profile is embedded as `(0028,2000)` in the RGB instance, and the test reads record column 44 as 2 and column 48 as the kind.
- Each of the 15 fixtures, traced through `parse_with_matrix` (`icc.rs:171` onward) and then `icc_kind_of` (`remote.rs:2087`):
  - `prtr`, `link`, `spac`, `abst` and `nmcl` pass the length, size and `acsp` checks and fail the `mntr`/`scnr` match with `UnsupportedClass`. The bytes at 12 then pick kinds 2 to 6.
  - `nktn` is none of Table 18's seven classes, so it takes the default arm, kind 7.
  - `mntr` with one `A2B0` entry at offset 144 and size 0 is in bounds (`144 + 0 <= 144`), so it hits `LookupTableProfile` before any payload, kind 1.
  - `GRAY` gives `UnsupportedColourSpace` then the GRAY arm, kind 8. `CMYK` takes the default arm, kind 9.
  - `Lab ` gives `UnsupportedPcs` then the Lab arm, kind 10. `Luv ` takes the default arm, kind 11.
  - Zero tags give `MissingTag` at `rXYZ`, kind 12.
  - Three 20-byte zero `XYZ ` colourants pass `xyz_colourant`. A 12-byte `para` of function type 9 hits `_ => UnsupportedCurve`, kind 13.
  - Four appended bytes break the size match, `Malformed`, kind 14.
  - 16,400 bytes with the size patched and no tags pass the table and lookup-table checks and fail `> MAX_PROFILE_BYTES` (16,384), `TooLarge`, kind 15.
  - Every fixture reaches the arm it names and none lands in a neighbour's arm by accident.
- Mutation: `Some(b"spac") => icc_kinds::ABSTRACT` at `remote.rs:2094`. `--test remote_route` went red at `remote_route.rs:1425`, "colour-space class", left 5 right 4, and the constant pin stayed green. Restored with `git checkout`. The kind-code test's doc now points to the driven test rather than claiming it covers the arms itself.

**D2 and N1 of pass 3, as the coordinator fixed them in `5c52409c`**
- `page.html:3607` to `:3614` now says a preset-chosen cell "applies the same window on both routes. Each route quantizes through its own path", which is what the ruling says.
- Plan row AC36 at `.claude/plans/F-202-design.md:1819` now says the frame "draws at the same window as the local route, through the remote route's own quantizer", which matches the ruling.

**The rest of the slice**
- `requestGrey`'s refactor through `requestWindowChoice` behaves as before. The trial window still wins when `window === view`, then the override, then the preset header, and the preset is reached only when no override exists, as before.
- `remoteFactsRelay` admits `windowSource` 2 for mono only, applies `remoteRequestWindow(owner)` or refuses with `Code window`. Each display creates its owner fresh with `remoteWindow: null` (`page.html:2762`), so a request window cannot carry over to the next display. `remoteInitialPresentation`'s `?? undefined` sends a refused record's null pair to the replay's fallback.
- `remoteIccKindName`'s 15 names are pinned in order to `colour.rs` by the vitest. `remoteIccNotice` appends only for a colour record with `icc` 2.
- Both workers now admit `windowSource` 2. The `testTrap` key is allowlisted and boolean-checked in both, and the `recorded` field is present only when the probe export exists.
- `more.html`'s two F-202 sentences match the measured 13 and 1.
- This slice makes no change to `crates/ocelli-wasm`. No corpus data.

**Commands**, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202-rev`
- `cargo test -p ocelli-folder-viewer`: 642 passed, 0 failed, 0 ignored (pass 3's 641 plus the driven classification test, with `remote_route` at 10).
- `cargo test -p ocelli-wasm`: 92 passed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo clippy -p ocelli-wasm --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: clean.
- `npm run lint`: clean.
- `npm run typecheck`: clean.
- `npx vitest run examples/folder-viewer`: 8 files, 591 passed.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, and the three AC36 lines printed 0, 129, 255 and 102, 143, 198.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2111 files.
- The duplicate declaration scan over `page.html`: no duplicates, exit 0.
- The cargo test run and the viewer-browser gate each left a `target/` at the worktree root (the first held only `f216-runs`). Both were removed. `crates/ocelli-wasm/target/` was left as it was.
- `git status` matches what I found: only the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
