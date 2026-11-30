# F-203 slice C1, review pass 1

Commit ba423e44 on 72c290f5, worktree `ocelli-wt/f203c`. Read against
`.claude/plans/F-203-design.md` lines 314 to 432, 1118 to 1140, 1217 to 1316
and the lead rulings from 1574 to the end. Review only, nothing fixed.

## Defect

None.

## Smell

**S1. `scripts/decode_graph_check.py:273`, a feature naming `volume-worker` from outside the route is not refused.**
The manifest loop refuses any other feature that names `decode-worker` or
`video-worker`, because naming a worker feature re-links that worker's codec
and parser edges from outside the route. This slice adds a third worker
feature carrying `dep:ocelli-codec` and `dep:ocelli-dicom` and does not add it
to that tuple. Measured: with `extras = ["volume-worker"]` planted in a copy of
the real manifest, `check_features` returns `[]`, while
`extras = ["decode-worker"]` returns "feature extras enables decode-worker
from outside its route". No graph walk builds `extras`, so nothing else sees
it. The loop's own comment says "a future `extras` feature still cannot
re-link the demuxer", and for this route that is now false. `mpeg2-worker`
has the same gap from F-242, which this slice did not open but repeats.
Fix: add `volume-worker` (and `mpeg2-worker`) to the refused worker-name
tuple, with a unit test and a level 1 probe planting `extras =
["volume-worker"]`.

**S2. `scripts/decode_graph_check.py:61-65` and `:523-524`, the `ocelli-volume` graph assertion can never fire on the real tree.**
`ocelli-volume` is already in the default render graph, through
`ocelli-render` and `ocelli-viewport` (`cargo tree -p ocelli-wasm -e normal
--target wasm32-unknown-unknown -i ocelli-volume`). So `VOLUME_ALLOWED`
subtracts nothing, the comment "the volume crate is the one name this route
adds" is false, and "the volume graph does not link ocelli-volume" holds for
any build that links the renderer. Measured: with `dep:ocelli-volume` removed
from the feature, `graphs()` returns `[]`. Only the exact-set check went red
under that mutation. The Cargo.toml comment at
`crates/ocelli-wasm/Cargo.toml:259` ("the render, video, mpeg2 and decode
modules enable none of it") is true of the edge but reads as if they do not
link the crate. Fix: assert the direct edge instead (a `cargo tree --depth 1`
walk, or the root's own dependency list) so a dropped `dep:ocelli-volume`
fails the graph half too, and correct both comments to say the crate is
already in the render graph and this route adds only the direct edge.

**S3. `crates/ocelli-wasm/src/lib.rs:53`, removing the `not(feature = "volume-worker")` arm stays green in this slice.**
Mutated: with the arm removed, `cargo test -p ocelli-wasm
--no-default-features --features volume-worker` passes (69 tests instead of
65, the four `cpu_resize` tests now compiled in), both feature clippy lines
pass, `decode_graph_check.py` passes and both Python suites pass. The plan
puts the catch in the volume export check (lines 383 to 389, "asserts the
`cpu_resize` render-only export is absent"), and `VOLUME_EXPORTS` is
deliberately deferred, so the arm this slice writes has no watcher until that
slice lands. Failure scenario: a later slice edits the cfg before the export
check exists and the volume module silently acquires
`previewCpuCanvasResize`. Fix: carry into the export-check slice's brief an
explicit requirement that the volume export check refuses
`previewCpuCanvasResize` by name, with a probe that removes this arm and goes
red, or add a source-level assertion of the cfg to `decode_graph_check.py`
now.

**S4. `scripts/pin_and_size_check.py:644-680`, `check_volume_size` does not refuse a stored `ceiling_bytes` that disagrees.**
`accept_volume_budget` writes `ceiling_bytes`, and its docstring
(`:1038-1039`) says it is recomputed "so it cannot disagree with the ceiling
`check_volume_size` computes". The video check refuses a disagreeing stored
copy (S48 review S1, `:942-952`). The volume check never reads the key, so a
hand-edited `ceiling_bytes` drifts silently beside the computed one, which is
the exact defect S48 S1 closed for video. Fix: add the video check's
`recorded_ceiling` refusal to `check_volume_size`, a unit test, and a
`pins.volume-ceiling-copy` probe.

## Nitpick

**N1. `scripts/pin_and_size_check.py:662`.** A volume record without
`bytes` raises `KeyError` with a traceback rather than a named refusal. The
mpeg2 check (`check_mpeg2_size`) refuses that state by name as unmeasured.
Fix: take the mpeg2 guard.

**N2. `scripts/tests/test_pin_and_size_check.py:1174-1176`.** The comment
says "the volume arm selects its own feature and out-dir" and the test
asserts only `volume-worker`. Fix: also assert `pkg-volume` in the arguments,
or narrow the comment.

**N3. `scripts/guards/catalogue.py:11486` and the pins description at
`:10817-10821`.** `decode-graph.volume-graph-loss` plants a graph missing
wgpu, the parser and `ocelli-volume` at once and matches the shared prefix
"the volume graph does not link", so deleting any one of the three refusals
leaves it green. The pins description says the volume refusals hold "on the
size path and on the accept path alike", and only the absent-module refusal
has an accept-path probe. Fix: one probe per loss, and narrow the sentence or
add the accept-path probes.

## Verified clean

- **Scope.** The diff touches exactly the files the brief lists plus
  `Cargo.lock` (one line, `ocelli-volume` under `ocelli-wasm`) and
  `scripts/guard_probe.py` (the control preparation). No `serve.rs`,
  `volume-worker.js`, `mpr.mjs`, `volume.rs`, `VOLUME_EXPORTS` or
  `ci/wasm-volume-size.json`.
- **Feature edge set.** `volume-worker = ["render-worker",
  "dep:ocelli-volume", "dep:ocelli-dicom", "dep:ocelli-pixel",
  "dep:ocelli-codec", "ocelli-codec/image"]` matches plan lines 323 to 326
  exactly. No `dep:ocelli-cache`. The optional declaration is
  `ocelli-volume = { path = "../ocelli-volume", optional = true }` with a
  comment naming the feature as its only user. The shared `ocelli-codec`
  declaration is not duplicated.
- **Default and other module graphs unchanged.** `cargo tree -p ocelli-wasm
  -e normal --target wasm32-unknown-unknown` for default, `decode-worker`,
  `video-worker` and `mpeg2-worker`, full tree form, at 72c290f5 in a
  detached worktree and at ba423e44, identical after the worktree path is
  normalised. The volume graph's additions over the default graph are all in
  `DECODE_ALLOWED`. The base worktree was removed.
- **cfg arm.** `not(feature = "volume-worker")` is on the `cpu_resize` cfg
  and nothing else in `lib.rs` changed.
- **Graph check.** `volume-worker` joins the accepted names, the exact-set
  assertion and the absent-feature refusal are present, and
  `classify_volume_graph` is wired into `graphs()`. `python3
  scripts/decode_graph_check.py` passes.
- **Build command.** `wasm-volume` runs `wasm_remap_config`, then `wasm-pack
  build crates/ocelli-wasm --target web --out-dir pkg-volume --
  --no-default-features --features volume-worker --config "$WASM_REMAP"`,
  release, no unstable-apis cfg, matching plan lines 345 to 351.
- **Gate arms.** The `wasm` arm builds `wasm-volume` (`bin/ocelli.sh:460`)
  and lints the feature on wasm32 (`:469-474`). The browser arm builds
  `wasm-volume` (`:339`). The `test` arm runs the feature's suite and its
  host clippy line (`:190-191`). The GATES descriptions name both.
- **Size check.** `check_volume_size` joins both return points of
  `check_size`, the composed return and the extend. `VOLUME_BUDGET` and
  `VOLUME_PKG` sit beside the decode ones. The missing-record refusal names
  `--accept-volume` and invents no bytes.
- **Accept path.** `--accept-volume` joins the pre-write scan condition and
  has its guarded `if args.accept_volume and not path_problems` arm.
  `accept_volume_budget` follows the video accept's shape.
- **Presence rule.** `pkg-volume` joins the shipped-pack presence rule with
  its build command named.
- **Test patching.** `setUp` plants `pkg-volume` and its record, and `main()`
  patches `VOLUME_PKG` and `VOLUME_BUDGET`. `VOLUME_EXPORTS` is correctly
  absent because the constant is deferred.
- **Ignores.** `.gitignore` gains `crates/ocelli-wasm/pkg-volume/` beside
  the pkg entries, `eslint.config.js` gains `**/pkg-volume/**`.
- **Runbook.** `runbook_body(render_table())` rendered to my scratch dir is
  byte-identical to `docs/runbooks/guard-verification.md`, and the real
  `--render-runbook` left no diff (restored with `git checkout` regardless).
- **Probe budget.** `ci/guard-probe-budget.json` `entry_sites` recomputed
  from `catch_all_sites(match_sites(discover()))` equals the recorded map in
  full, `decode-graph` 47 and `pins` 109. The seven new decode-graph sites
  and five new pins sites match the refusals the slice adds.
- **Mutations.** Dropping `dep:ocelli-volume`: `decode_graph_check.py` red
  and two unit tests red. Dropping `check_volume_size` from the composed
  return: `test_volume_record_is_judged_on_a_render_accept_too` red. Dropping
  it from the extend: the overrun and missing-record tests red. Dropping
  `args.accept_volume` from the scan condition:
  `test_volume_accept_refuses_a_leaking_package_without_writing_its_record`
  red. Removing the cfg arm: green, see S3. All restored with `git checkout`.
- **Commands.** `python3 -m unittest scripts/tests/test_decode_graph_check.py
  scripts/tests/test_pin_and_size_check.py` 83 tests OK. `cargo test -p
  ocelli-wasm --no-default-features --features volume-worker` OK (65 plus
  5). Host clippy for the feature and the wasm32 clippy line, both clean.
  `bin/ocelli.sh gate guards` ALL GREEN, the nine new probes red under
  mutation. `python3 scripts/guard_census.py` exit 0 with 0 watched by
  nothing. `bin/ocelli.sh gate docs` ALL GREEN. `npm run lint` clean.
  `python3 scripts/prose_check.py` clean over 2056 files.
- **Expected red.** `pin_and_size_check.py --with-size` refuses until the
  coordinator's `--accept-volume` at integration writes
  `ci/wasm-volume-size.json`, which is correct for this slice.

F-203 slice C1, pass 1: 0 defects, 4 smells, 3 nitpicks.

Verdict: not clean. The slice meets every requirement it owns in plan lines
319 to 431, and the default, decode, video and mpeg2 graphs are unchanged.
S1 and S2 are guard holes in the graph check this slice extends, S3 is the
unwatched cfg arm that the deferred export check has to close, and S4 is a
refusal the video sibling carries and this one dropped. A fix round and pass
2 are needed.
