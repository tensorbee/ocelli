# F-203 slice C1, review pass 2

Fix round b3966c24 on ba423e44, on 72c290f5, reviewed as `git diff
ba423e44..b3966c24` in the detached checkout `ocelli-wt/f203c-rev`. The
pass 1 findings are in `.claude/reviews/F-203-sliceC1-pass-1.md`. The
coordinator's S3 ruling: refuse the render-only `previewCpuCanvasResize`
binding by name in pkg-volume's emitted d.ts and js now, and slice C2 widens
that refusal to the full export list. Review only, nothing fixed.

## Pass 1 findings

**S1, closed.** The refused tuple in `check_features` now holds all four
worker names (`scripts/decode_graph_check.py:274-277`). With `volume-worker`
removed from it, `test_a_feature_naming_volume_worker_is_refused` and the
probe `decode-graph.extras-names-volume-worker` both go red. With
`mpeg2-worker` removed, `test_a_feature_naming_mpeg2_worker_is_refused` and
`decode-graph.extras-names-mpeg2-worker` both go red.

**S2, closed.** `graphs()` takes a `--depth 1` walk of the volume build and
`classify_volume_graph` refuses a volume crate that is not a direct
dependency. Measured on the real manifest: with `dep:ocelli-volume` dropped
from the feature, `graphs()` returns `['volume graph: the volume build does
not name ocelli-volume as a direct dependency']`, where pass 1 measured `[]`.
Restored, it returns `[]`. Mutating the check to `elif False:` turns
`test_an_indirect_volume_crate_is_refused_by_the_depth_one_walk` and
`decode-graph.volume-graph-indirect-crate` red. The Cargo.toml comment and
the `VOLUME_ALLOWED` comment now say the crate is already in the render
graph and the route adds only the direct edge.

**S3, closed under the ruling.** `check_volume_exports`
(`scripts/pin_and_size_check.py:652-676`) refuses `previewCpuCanvasResize`
by name in both `ocelli_wasm.d.ts` and `ocelli_wasm.js`. I reran the pass 1
survivor. I removed the `not(feature = "volume-worker")` arm, rebuilt with
`CARGO_TARGET_DIR=.../target-f203crev bin/ocelli.sh wasm-volume`, and found
`previewCpuCanvasResize` twice in each emitted file. The full `--with-size`
on this checkout stops earlier, because `pkg` and `pkg-decode` are not
built, so I planted a measured record for a moment and called
`check_volume_size()`. It returned both refusals by name. "volume bindings
export the render-only previewCpuCanvasResize in ocelli_wasm.d.ts" was the
first and the same sentence for `ocelli_wasm.js` was the second.
`check_volume_exports()` called directly gave the same two. Restored with
`git checkout`, rebuilt: zero occurrences in either file and
`check_volume_size()` returned `[]`. The record was then removed. cpu_resize
has exactly one export (`crates/ocelli-wasm/src/cpu_resize.rs:32`), so the
single name covers the module. With the `extend` call replaced by `pass`,
both new unit tests and `pins.volume-render-only-export` go red.

**S4, closed.** `check_volume_size` refuses a stored `ceiling_bytes` that
disagrees with the computed ceiling (`:727-733`). Mutated to `if False:`,
`test_volume_record_with_a_disagreeing_stored_ceiling_is_refused` and
`pins.volume-ceiling-copy` go red.

**N1, closed.** A record without `bytes` is refused by name as unmeasured
(`:700-704`), which is the mpeg2 guard's condition copied exactly. With the
`or "bytes" not in recorded` disjunct removed,
`test_volume_record_without_bytes_refuses_by_name` errors with the KeyError.
`pins.volume-budget-unmeasured` stays green under that mutation, by design,
because it plants `bytes` beside the marker. See N2 below.

**N2, closed.** The test now also asserts `pkg-volume` in the arguments.

**N3, closed.** `decode-graph.volume-graph-loss` is split into
`-loss-renderer`, `-loss-parser` and `-loss-volume-crate`. Each one loses a
single edge and matches that refusal's full sentence. The pins description
now says only the absent-module refusal holds on the accept path. No
reference to the old probe id remains outside the review files.

## Defect

None.

## Smell

**S1. `scripts/pin_and_size_check.py:664-667`, the new "volume pack did not emit bindings" refusal is not driven by any test or probe.**
`check_volume_exports` adds a refusal for a missing `ocelli_wasm.d.ts` or
`ocelli_wasm.js` in pkg-volume. No unit test and no probe plants a volume
pack without bindings. Every volume fixture (`setUp`,
`_healthy_volume_package`, the guard_probe control) plants both files. The
census counts the site as claimed because the `pins.decode-bindings-absent`
probe matches the shared substring "did not emit bindings", but that probe
drives the decode check only. This is the shared-substring shape pass 1 N3
closed for the graph probes. Measured: with the condition changed to
`if not emitted.is_file() and name == "never":`, the 75 pin tests pass.
`pins.volume-size-ceiling`, `-module-absent`, `-ceiling-copy`,
`-render-only-export` and `pins.decode-bindings-absent` all pass, and
`guard_census.py` exits 0. The real failure scenario is a pack whose glue
was not emitted. The check would raise `FileNotFoundError` with a traceback,
or pass silently if the refusal were simply dropped. Deleting the append
outright does turn the census red, but only through the `entry_sites` count
ratchet. Fix: add a unit test that removes one of the two files and asserts
the refusal names it, plus a `pins.volume-bindings-absent` probe whose match
is specific to the volume sentence ("The volume pack did not emit
bindings").

## Nitpick

**N1. `scripts/pin_and_size_check.py:734`, the render-only refusal sits after every early return.**
The `extend` runs only once the record exists, carries `bytes`, is not
marked unmeasured and has the shared tolerance. Today the tree has no
`ci/wasm-volume-size.json`, so on this tree a rebuilt module carrying the
binding reports only "is absent". `--accept-volume` alone then writes the
record for that module without reading its bindings, and the refusal first
appears on the next `--with-size`. The gate is red throughout, so no green
run is lost, and `check_video_size` has the same ordering. The ruling said
"now", though, and a reader would expect the bindings refusal to show up
beside the absent-record refusal. Fix: run `check_volume_exports` before
the record checks and join its problems to the early returns, or say in
the docstring that the record must exist first.

**N2. `scripts/guards/catalogue.py`, the `pins.volume-budget-unmeasured` note.**
The note says the record is refused by name "instead of raising a KeyError
out of the checker". The probe plants `"bytes": 1000` beside the marker
(its helper's comment says so), so it cannot reach the KeyError case. That
case is watched only by the unit test. Fix: narrow the note to the marker,
or name the unit test that covers the missing-bytes disjunct.

**N3. `scripts/guards/catalogue.py:1168`.** `_healthy_volume_package`
imports `pin_and_size_check as pins` and never uses it. Only
`_volume_carries_render_only_export` reads `pins`. Fix: drop the import.

## Verified clean

- **Scope.** The fix round touches the files the pass 1 fixes need: the
  two checkers, their two test files, the catalogue, the `guard_probe.py`
  control, the Cargo.toml comment, the probe budget and the rendered
  runbook, plus the pass 1 review file. `crates/ocelli-wasm/src/lib.rs` is
  unchanged. No `VOLUME_EXPORTS` list was started.
- **Runbook.** `runbook_body(render_table())` rendered into my scratch dir
  `rev-203c1p2/runbook.md` is byte-identical to
  `docs/runbooks/guard-verification.md`.
- **Probe budget.** `catch_all_sites(match_sites(discover()))` equals
  `ci/guard-probe-budget.json` `entry_sites` in full: `decode-graph` 49
  (the two direct-walk refusals) and `pins` 114. The five new pins sites
  are the absent bindings, the render-only export, the unmeasured return,
  the stored ceiling and the `check_volume_exports` extend.
- **New probes alone.** `guard_probe.py --only` was run on each of
  `pins.volume-ceiling-copy`, `pins.volume-budget-unmeasured`,
  `pins.volume-render-only-export`,
  `decode-graph.volume-graph-indirect-crate`,
  `-volume-graph-direct-walk-unresolved`, `-volume-graph-loss-renderer`,
  `-volume-graph-loss-parser`, `-volume-graph-loss-volume-crate`,
  `-extras-names-volume-worker`, `-extras-names-mpeg2-worker` and the
  edited `-volume-graph-unpinned-crate`. Each was red for its declared
  reason with its control green.
- **Commands.** `python3 -m unittest
  scripts/tests/test_decode_graph_check.py
  scripts/tests/test_pin_and_size_check.py` passed 91 tests.
  `python3 scripts/decode_graph_check.py` OK. `python3
  scripts/guard_census.py` exits 0 with 1773 refusals, all claimed, 0
  watched by nothing. `bin/ocelli.sh gate guards` ALL GREEN, with 635
  refusal probes red for their declared reason and 171 controls green.
  `bin/ocelli.sh gate docs` ALL GREEN. `npm run lint` clean. `python3
  scripts/prose_check.py` clean over 2057 files.
- **Every mutation was restored with `git checkout`.** The pkg-volume
  build output and `ocelli-wt/target-f203crev` were deleted.

F-203 slice C1, pass 2: 0 defects, 1 smell, 3 nitpicks.

Verdict: not clean. All seven pass 1 findings are closed with measured
evidence. The removed cfg arm is now refused by name in both emitted
binding files, which is what the coordinator's ruling asked for. S1 is a
refusal this fix round added without a test or probe of its own. The
census claims it only through another module's probe that shares its
substring. A fix round and pass 3 are needed.
