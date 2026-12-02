F-253 slice 6 pass 1: 1 defects, 3 smells, 4 nitpicks.

Commit 129f3c54 (`git diff HEAD^ HEAD`), worktree ocelli-wt/f253s6.

## Defects

**D1. more.html calls the composite difference "a measured divergence under decision D14", and nothing has measured it.**
The slab section's tiers paragraph says: "Composite on the slab pass is the centre sample, where cornerstone3D 5.8.2's generic planar path maps COMPOSITE to a mean over its projected samples, a measured divergence under decision D14". The plan (extract lines 489 to 507) lists it under "Named divergences, not parity claims", and says the oracle comparison for slabs comes "when it is built". No slab comparison exists in tools/oracle. The only slab item there is the null-slab thickness in `produce_current.rs:44` and the sidecar field. The mapping itself is real: `planarVolumeSliceBlendMode.js:11-12` maps `BlendModes.COMPOSITE` to `SlabTypes.MEAN` in the pinned 5.8.2. So this is a stated difference, not a measurement. CLAUDE.md's rule and D14 allow "measured" only with evidence. Fix: call it a named or stated divergence, for example "a named divergence, not yet measured by the oracle", and drop "measured".

## Smells

**S1. `commitSlabThickness` is a new wait that does not end early on a stale discard and has no unit row.**
- `waitForFirstFacts` and `takeStep` both end at once on `consumed` with `ok === true && consumed === false`. The new wait (`viewer_mpr_work.mjs` around line 388) checks only for a refusal status and a consumed reply, so a stale first slab runs out the full 180 s and is never named.
- No row drives the wait over a stub page, the way the step-wait row drives `takeStep`. Mutation 8 (drop `event.ok === true` from its consumed match) and mutation 9 (wait on a `plane` post instead of `slab`) both stay green.
- The catalogue limit, and the runbook rendered from it, say "the refusal and stale branches of a live wait are proven by the pure rows and by the step-wait row". That is not true of this third wait. Its refusal hand-off to `stepFailureOf` and its missing stale branch are reached by nothing.
- Fix: add the stale early end, and add a stub-page row over the refusal, stale and accepted branches.

**S2. The Slab status says "Implemented" for a feature that runs on the local route only, while MPR keeps "Partial" for the same restriction.**
- The F-253 matrix row, the Slab TOC mark and the section's status span are all "Implemented" / `done`.
- F-203's row and the MPR section stay "Partial", for the stated reason "The DICOMweb remote route is phase 2". A DICOMweb series refuses MPR, so it cannot draw a slab either.
- The row's own text says "over a local series". So the page grades the dependent feature above the feature it rides on, under the page's own convention.
- Either mark Slab partial with the same remote-route sentence, or have the coordinator rule that the local-route scope counts as done.

**S3. The slab run's per-sample tier classification is not pinned by any row.**
- The brief requires each sample to carry the tier of the path that served it. `runSlabStep` does this through `samplesOfRunTier(samples, tiersPerSample)`.
- Mutation 14 replaces that with `{ tier: tiers[0], samples }`, which pools samples from mixed tiers into one figure without saying so, and it stays green.
- The source-shape row "each recorded run builds its detail through its pure builder" already slices `runSlabStep`. It could assert `samplesOfRunTier(` and `"slab"` on `takeStep` and `stepSamplesOf` the same way. Mutations 10 and 11, the run auditing or stepping plane posts, also stay green.
- `runPlaneStep` has the same gap from before this slice, so this is a smell rather than a defect.

## Nitpicks

**N1.** more.html's tiers sentence says a plane wider or taller than the 3D texture limit refuses "at every thickness". Thickness 0 draws F-203's plane, and that path is not subject to `max_tex_3d`. "At every thickness above 0" is exact.

**N2.** more.html says the maximum is "read from the cell's current state on every reply, never stored". The worker computes it on read (`shown_max_mm`, volume.rs:1637). The page does keep the latest accepted reply's value in `vp.mprFacts.maxThicknessMm`. Something like "computed by the worker on every read, never a stored value" would be exact. Also, "carries the requested frame's own maximum beside the cell's drawn record" holds only when the frame resolved and a slab is held. The worker omits both fields otherwise (volume-worker.js runSlab).

**N3.** The More page library sample imports `Volume` and never uses it.

**N4.** The five-sample row's comment says "this row goes red if the constant or the workload's spacing moves apart". The row hard-codes `sliceSpacingMm = 1.0`. I mutated the writer's Image Position z to `index * 2`: this row stayed green, and only the separate geometricCtPart10 row went red. Read the spacing from the writer, or reword the comment to the constant alone.

## Checked and found correct

- **README, use.html and the rest of more.html, against the current code:**
  - Thickness above 0 sends `slab` and 0 sends `plane`: page.html `volumeSlabSelection`.
  - A blend change and a window change are uniform updates with no restage. This covers the worker's blend-change path and `set_slab_blend`, graph.rs:4837.
  - The budget holds three full slabs: `SLAB_HOST_BYTES` derivation, volume.rs:902-916.
  - Refusals are named statuses carrying `maxThicknessMm` and `drawn`.
  - A refusal leaves the held picture. A sentence describing slice 5's whole-state restore is acceptable.
  - The cursor stamp is set on an accepted slab reply only.
  - `slab-probe`: volume.rs:3758. The probe readout names `reply.refusal.name`.
  - `cell.slab` clears on a plane draw, so the probe at 0 is the plane's.
  - Tier C: `tier-c-unavailable` before allocation, volume.rs:3330. Shown maximum 0.
  - The negative-slope sentence is corrected.
  - The cornerstone probe sentence is consistent with ProbeTool reading `voxelManager.getAtIJKPoint` at the focal-plane point. It is stated as a gap, not parity.
  - The README addition departs from the plan's "README: no change". It is justified, because README does inventory the Plane control.
- **LLD handoff.** Nothing in docs/lld changed. Spot-checked these claims, and they hold:
  - `CAMERA_WGSL` concatenated by `tier_b_fragment_module()` and `slab_module()`.
  - `set_slab_blend`'s four refusals.
  - `held_slab` cleared in `rebind` and `install_recovered`.
  - `move_surface`'s three refusals.
  - `slab_stagings`.
  - The exact axis branch with its one-ULP note.
  - The tier C feature-availability row.
  - The benchmarks text matches the subject row.
- **viewer.slab_step:**
  - One scalar figure for one configuration (axial, 5.0 mm, Composite), with no pooled median.
  - Every wait waits on recorded events. There is no fixed sleep in the diff.
  - The tier is read per page from the volume worker and classified per sample.
  - Tiers `["A","B"]` matches what the runner can produce. On tier C, `commitSlabThickness` ends on the `tier-c-unavailable` status and throws, so no figure is recorded.
  - No figure, baseline or ledger was written.
- **F-203's subjects are unchanged.**
  - `takeStep` and `stepSamplesOf` default to `"plane"`.
  - The `waitForFunction` argument became `[baseline, postKind]`, destructured inside.
  - `installMprHooks` now also requires and wraps `volumeSlabReply`, which page.html declares at global scope. At thickness 0 no slab reply occurs, so F-203 runs record the same events.
  - All 41 rows in viewer_mpr_work_test.mjs pass.
- **Mutations, each restored by `git checkout` of that file.** The implementer's six go red:
  - stepSamplesOf forced to plane: 2 slab rows.
  - Slab hook record dropped: the slab hook row.
  - Thickness 6.0: the five-sample row.
  - Span +1: 6 rows.
  - Hook reads `args[1]`: the slab hook row.
  - Tiers A, B, C: the registry row.

  Added here:
  - Red: takeStep ignoring the kind, caught by the takeStep kind row.
  - Green: commitSlabThickness ok dropped (S1).
  - Green: commitSlabThickness waits on a plane post (S1).
  - Green: runSlabStep audits plane posts (S3).
  - Green: runSlabStep steps plane (S3).
  - Green: runSlabStep skips the commit. It fails loudly in a browser on the 60 s step wait.
  - Green: the hook no longer requires `volumeSlabReply`.
  - Green: tier classification dropped (S3).
- **The guard catalogue and the runbook agree.** `--check-runbook` exits 0. The census shows 0 watched by nothing.
- **Not reviewed by execution:** the runner self-test, as instructed. The implementer reports that it timed out at 180 s, the same as F-203's plane-step self-test on that host, so the slab half of the browser path has not yet run once.

## Commands (CARGO_TARGET_DIR=ocelli-wt/target-f253s6, NODE_OPTIONS unset)

| Command | Exit |
|---|---|
| `python3 scripts/prose_check.py` | 0 |
| `npm test` in tools/bench (541 tests, 535 pass, 6 skipped) | 0 |
| `python3 scripts/bench_check.py` | 0 |
| `bin/ocelli.sh test ocelli-folder-viewer --test preview` (196 passed) | 0 |
| `npm run lint` | 0 |
| `npx tsc --build --force` | 0 |
| `bin/ocelli.sh gate docs` | 0 |
| `python3 scripts/guard_census.py` | 0 |
| `python3 scripts/guard_census.py --check-runbook` | 0 |

No target/ at the worktree root. The tree is clean apart from the pre-existing untracked .venv and node_modules.
