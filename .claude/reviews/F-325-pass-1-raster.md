# F-325 review, pass 1, raster area

**Reviewed**: staged tree `b037ac2d273132891fa6fa6f67d62af292762fa0`
(`git write-tree` at the start of this pass), which is HEAD `2326a56a` plus
the staged edits, read as `git diff --cached 5b0ca350`. Area paths:
`crates/ocelli-render/src/cpu.rs`, `crates/ocelli-render/src/interpolation.rs`,
`crates/ocelli-render/src/colour.rs`,
`crates/ocelli-render/tests/cpu_cache_identity.rs`,
`crates/ocelli-viewport/src/presentation.rs`,
`crates/ocelli-viewport/src/view.rs`, `crates/ocelli-wasm/src/canvas.rs`,
`packages/core/cpu-canvas.mjs`, `docs/lld/render-graph.md`,
`docs/lld/viewport.md`, `docs/lld/feature-availability.md` and
`docs/hld/DEVIATIONS.md` D-40.

The index moved after the pin. At the time the area blobs were pinned the only
difference was the staged `tools/bench/node_modules` artefact. By the end of
the pass the index also carried the concurrent remediation's staged paths, and
among the area paths only `docs/lld/feature-availability.md` changed (its
`CpuRaster` row). This review covers the pinned version of every area file.
The later row keeps the same measured numbers and adds a byte-identity
sentence that is not reviewed here. Other unstaged or newly staged work from
the concurrent jobs (`crates/ocelli-wasm/src/session.rs`, `README.md`,
`docs/lld/benchmarks.md`, `docs/lld/public-api.md`,
`docs/lld/typescript-packaging.md`, `docs/sprints/AS_BUILT.md`, `Cargo.toml`,
`.claude/plans/F-325-design.md` and the `packages/core/src` test files) is
separate material, and one of those files cites a session-area review that is
not this pass.

**Author / reviewer**: author recorded as Atul Sharma for `2326a56a` and
`5b0ca350`. Reviewer is this independent pass. Independence limitation: the
reviewer is an AI agent in the same harness, the worktree is shared with
concurrent remediation jobs, and nothing here attributes those jobs to the
author of this diff.

**Result**: 2 defects, 0 smells, 2 nitpicks.

## Acceptance challenged

- **AC3** (`crates/ocelli-render/tests/cpu_cache_identity.rs:456-573`,
  `.claude/plans/F-325-design.md:568`) claims every geometry input rebuilds,
  and names "a geometry key missing target extent, device extent or DPR" as
  the wrong behaviour the tests reject. It does not. Setting `dpr: 0`,
  `device: [0, 0]` or `target: [0, 0]` in `GeometryKey::new`
  (`cpu.rs:142-150`) leaves `ocelli-render --lib`, `--test cpu` and
  `--test cpu_cache_identity` green (173, 42 and 19 passed, exit 0 each).
  Omitting `radians` or `flip_horizontal` from `View::cache_key`
  (`view.rs:214-229`) is also green. The tests change more than one key field
  at once, so one omitted field is masked by another. Independent probes that
  isolate one field each pass clean and fail under the mutation (D1).
- **AC18** (`packages/core/cpu-canvas.mjs`, plan `:583`): read, not executed.
  The counters are self-consistent: bind retains zero `ImageData` and zero
  `Uint8ClampedArray`, each writing publish adds one of each, resize adds
  none, and every assert names the fresh-view design. This is a reading of
  the harness, not a Chromium observation.
- **AC25** (plan `:590`): the `ImageData` count assertion change is
  operator-approved, recorded in
  `/data/projects/ocelli/.claude/scratch/F-322-progress.md:435`. The new
  asserts are stronger than the single-view-at-bind assertion they replace.
  The F-323 and F-324 `restore_into` edits keep their expected values.
- **D-40** (`docs/hld/DEVIATIONS.md:57`): WHATWG defines
  `new ImageData(data, sw, sh)` as setting `this.data` to the actual
  `ImageDataArray`, with no copy, so the wrapper is a JavaScript object and
  not pixel storage. The view is rebuilt from `memory.buffer` on each call
  (`canvas.rs:3007`), so a memory growth cannot leave a detached view. This
  is a specification check, not a runtime observation.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --test cpu_cache_identity -j 3` | pinned tree, clean copy | executed now | 19 passed, exit 0 |
| `cargo test -p ocelli-render --lib -j 3` | pinned tree, clean copy | executed now | 173 passed, 13 ignored, exit 0 |
| `cargo test -p ocelli-render --lib --release --ignored floor_fraction_agrees_on_every_f32_pattern` | pinned tree, clean copy | executed now | 1 passed in 210.60s, exit 0 |
| `cargo clippy -p ocelli-render -p ocelli-viewport -p ocelli-wasm --all-targets -j 3` | pinned tree, probes removed | executed now | exit 0, no warnings |
| `cargo test -p ocelli-render -p ocelli-viewport -p ocelli-pixel -p ocelli-wasm -j 3` | pinned tree, clean copy, three reviewer probe targets present | executed now | 87 target results all `ok`, 0 failed, exit 0. The long `ocelli-wasm` binary reports 32 passed in 1004.64s |
| `python3 scripts/prose_check.py` | worktree | executed now | `OK: voice rules clean over 2503 file(s)`, exit 0 |
| `python3 scripts/prose_check.py --staged` | index | executed now | `OK: voice rules clean over 17 file(s)`, exit 0 |
| Mutations M1 to M26 | clean copy, reverted after each | executed now | table below |
| Reviewer probes, clean and mutated | clean copy | executed now | clean pass, mutated fail |

Mutation results, all re-run on the clean copy and reverted:

- Red: M1 `floor_fraction` tie, M2 ramp direction, M3 preset table byte +1,
  M4 compact key +1, M5 blend sum order, M6 corner-memo epoch, M7 memo texel
  key, M9 invert, M10 colormap, M11 LUT identity, M11b freed LUT address,
  M12 `prepare_table` removed from `expand_mono`, M13 `prepare_table` removed
  from `write_mono`, M14 and M15 carry branches, M16 `floor_index` parity,
  M22 contiguous offset +1, M24 repeat-run fill.
- Green: M8 `dpr: 0`, M17a and M17b `device: [0, 0]`, M18a `source: [0, 0]`
  (the integration test stays green, a lib test catches it), M19a
  `target: [0, 0]`, M20 `invalidate_table` as a no-op, M25 `radians: 0`,
  M26 `flip_horizontal: 0`, M21 row-reuse condition.
- Probes: `probe_dpr_key.rs` fails at `:77`, `probe_device_key.rs` at `:80`,
  `probe_key_fields.rs` at `:61` and `:127`, `probe_view_key.rs` at `:81`,
  all under the matching mutation and all green clean. `probe_masked_window.rs`
  is green clean and fails at `:105` under M23.

## Defects

### D1, the geometry tests do not isolate the key fields they claim to cover

**Where**: `crates/ocelli-render/tests/cpu_cache_identity.rs:456-573`,
`crates/ocelli-render/src/cpu.rs:133-150`,
`crates/ocelli-viewport/src/view.rs:214-229`,
`.claude/plans/F-325-design.md:568` (AC3).

**What**: AC3 names six tests as proof that every geometry input rebuilds,
and names a key missing the target extent, the device extent or the DPR as
the wrong behaviour those tests reject. Three of the four non-view fields and
at least two view fields are not rejected by any test. With `dpr: 0`,
`device: [0, 0]` or `target: [0, 0]` in `GeometryKey::new`, and with
`radians` or `flip_horizontal` dropped from `View::cache_key`, the lib, the
`cpu` integration suite and the `cpu_cache_identity` suite all stay green
(173, 42 and 19 passed, exit 0). The tests change several key fields at once.
A DPR change also changes the device extent. A resize changes the CSS size,
the device extent and the target. The camera-change lib test moves zoom,
rotation and pan together. One omitted field is therefore masked by another
field that still changes.

**Why it is wrong**: microscope rule 2. A test that passes with the code wrong
is a defect, because it will be counted as coverage forever. AC3's own
discriminating case, a key missing exactly these fields, passes.

**Evidence**: the green mutation runs above, and the isolated probes. The DPR
probe holds the device at `[400, 400]` while the ratio goes from 2.0 to 1.0
(CSS 200 at DPR 2 becomes CSS 400 at DPR 1), so only the ratio changes. The
device probe holds the target at `[32, 32]` while the device goes from 64 to
65. The target probe holds the device at 64 while the target goes from 64 to
32. The rotation probe draws at 0.4 radians on the same raster and compares
to a fresh raster. Each probe is green clean and red under the matching
mutation. `source: [0, 0]` is the exception, caught by
`cpu::linear_identity::the_linear_geometry_rebuilds_when_the_source_changes`
(exit 101), so source is covered, but not by the AC-cited test.

**Scope and regression**: the code is correct. `GeometryKey` carries all
fourteen view fields plus source, target, device and DPR, and every probe
passes clean. The defect is coverage, present on the current tree. The
smallest meaningful regression is one test per field that holds every other
field fixed, or a table-driven test that omits one field at a time. A future
edit that drops a field would ship stale geometry with a green suite, and the
stale geometry is the exact failure AC3 exists to prevent.

### D2, `invalidate_table`'s test cannot distinguish the hook from the identity rebuild

**Where**: `crates/ocelli-render/tests/cpu_cache_identity.rs:645-661`,
`crates/ocelli-render/src/cpu.rs:2039-2052`.

**What**: the test is named
`invalidate_table_clears_the_table_before_the_next_draw` and its comment says
the public hook "clears the entries itself". With `invalidate_table` replaced
by an empty body, the test still passes (1 passed, exit 0). Installing the
reversed LUT changes `TableIdentity`, so `prepare_table` advances the
generation on the next draw whether or not the hook ran. The test's own doc
admits it "exercises the explicit call rather than proving it is the only
thing that saves the frame", but the name and the comment claim the opposite.

**Why it is wrong**: microscope rule 2. The test passes both ways, so it
cannot be counted as coverage for the hook. `cpu.rs:2044` already
documents that the call is redundant for every construction path in this
workspace, which makes the method untestable through the public path by
construction. The session still calls it at `session.rs:1222`, `:1305` and
`:1894`.

**Evidence**: M20 replaces the body with nothing and
`cargo test -p ocelli-render --test cpu_cache_identity invalidate_table`
reports `1 passed`, exit 0.

**Scope and regression**: the code is correct and the behaviour the test
asserts is correct. The defect is the name and the coverage claim. Rename the
test to what it checks (`a_draw_after_invalidate_table_matches_a_fresh_draw`)
and drop the "clears the entries itself" comment, or remove the method and
the test together, since no caller needs it. Do not add an assertion that
tries to observe the generation, because that would test a private counter
rather than drawn bytes.

## Smells

None found in this area.

## Nitpicks

### N1, AC3 lists interpolation as a geometry input

`GeometryKey` has no interpolation field, and `set_interpolation` selects
between the nearest and linear geometry rather than keying either on it. The
behaviour is covered by `an_interpolation_change_is_not_served_from_the_table`
(`cpu_cache_identity.rs:548-573`), so this is a wording issue in the plan, not
a behaviour issue. "Source shape, target extent, zoom, pan, DPR and
interpolation" reads as six key fields, and only five are fields.

### N2, the anisotropic fixture does not guard the row-reuse condition

Mutating `expand_mono_rows` (`cpu.rs:3070`) from `&& last == source_y` to
`&& last == last` leaves
`fit_anisotropic_spacing_shift_flip_quarter_turn_and_zoom` green, while six
other tests in `tests/cpu.rs` go red. The condition is covered, so this is a
positive-check gap in that one fixture, not a coverage hole. The same fixture
is a real guard for the contiguous offset, since M22 turns it red.

## Verified clean

- **Preset table identity.** `TableIdentity` (`presentation.rs:132`) covers
  the colormap, `chain.inverts()`, the modality rescale and LUT descriptor
  identity, the VOI window, function and LUT descriptor identity, and the
  output range through `largest_representable_value`, a descriptor field the
  constructor derives from `bits_per_entry` and `LutIdentity` compares
  (`crates/ocelli-pixel/src/lut.rs:74`, `:150`). M9, M10, M11 and M11b each
  turn a table test red, including the freed-address replacement.
- **Preset key range.** `preset_key` (`cpu.rs:2991`) is exact over every
  `i16` and `u16`. M3 and M4 turn the exhaustive per-value tests red, and the
  key range is compile-time checked against the table length
  (`cpu.rs:52`, `:63-65`).
- **`floor_fraction` and `floor_index`.** M1 and M16 turn the edge tests red,
  and the exhaustive `f32` test passes in release (210.60s, exit 0). The
  linear centre uses the same floor as the nearest sample, which is what the
  byte-identity tests compare.
- **Linear blend order.** M5 turns
  `linear_mono_agrees_with_the_reference_on_several_extents` red.
- **Corner memo.** M6 (epoch reuse) and M7 (texel key aliasing) turn the memo
  tests red. The memo is stamped per draw and keyed by the full source texel
  index, not by a truncated one.
- **Carry and compact paths.** M14 and M15 turn
  `linear_mono_is_byte_identical_on_the_pinned_cases` red. M24 turns three
  nearest tests red, so the repeat-run fill is compared against full sampling.
- **Present path.** `blit_presented` (`canvas.rs:3007`) rebuilds the
  `Uint8ClampedArray` over `wasm_bindgen::memory().buffer` on every call,
  refuses an extent or length mismatch, issues one `putImageData`, and drops
  both objects. `sync_cpu_buffer` allocates a fresh zeroed buffer on a length
  change, and `record_presentation` swaps a full frame or zeroes and
  replicates a reduced one, so no stale presented bytes survive a resize or a
  reduced frame.
- **Docs.** `View::cache_key` is `[u64; 14]` and names the fourteen fields the
  docs list. `GeometryKey` carries those plus source, target, device and DPR.
  `docs/hld/23-performance-rules.md:20` is the section 26 allocation rule
  D-40 cites. The feature-availability numbers (27.77 and 34.14 against 32.72
  and 36.64) match plan AC24.
- **Casts.** The only new non-test casts are
  `PRESET_KEY_OFFSET as i32` and `u16::MAX as usize` in the compile-time
  asserts (`cpu.rs:63-65`). The first is justified at the site (32,768 fits
  an `i32`) and the second is widening. The `allow` covers only the first.
  Test-file casts to `usize` (`cpu_cache_identity.rs:109`, `:617`, `:625`)
  are bounded by the test constants or are pointer-to-integer and lossless.
- **No `unsafe`** is added in the area diff.
- **Prose check** is clean over the worktree and over the staged set.

## Limitations and handoff

- `packages/core/cpu-canvas.mjs` was read, not run. It needs a `wasm-pack`
  build and Chromium. AC18's canvas observation, including the memory-growth
  detach case, remains unexercised in this pass.
- No `bin/ocelli.sh gate` run, as instructed. At the pin,
  `tools/bench/node_modules` was a staged build artefact in the index, and it
  is untracked at the end of the pass. Either way it is outside this area and
  needs the content gate's attention from whoever owns the tree.
- The nearest and linear paths were compared only as fresh against reused for
  the inputs listed above. Rotation and horizontal flip were the only two
  view fields mutated for the nearest geometry. The other twelve view fields,
  and the anisotropic spacing, shift and fitted fields, were not each mutated.
  D1 therefore proves at least five unguarded fields, not an exhaustive list.
- The pre-existing fixtures were not enumerated one by one. Only the fixtures
  named by AC3 and the anisotropic fixture were mutation-tested.
- This is a clean bounded review of the raster area at tree
  `b037ac2d273132891fa6fa6f67d62af292762fa0`. It is not sprint readiness.
  D1 and D2 need remediation and a fresh independent pass over the new tree.
  The concurrent session, decode and documentation remediations are separate
  material and were not reviewed here.
