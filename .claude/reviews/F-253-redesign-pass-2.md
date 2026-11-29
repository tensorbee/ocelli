F-253 redesign pass 2: 2 D defects, 1 S smells, 2 N nitpicks.

Reviewed `.claude/plans/F-253-design.md` (987 lines, status draft) at
`2ae8e41e` in `ocelli-wt/f253`, against the diff from `3a885965`. Read only.
Source unchanged since `aa90783a`.

Verdict: close, not yet approvable. Every pass 1 finding is closed except
where noted below. Two new defects block: the facts record's length changes
in one slice while the parser that refuses any other length changes three
slices later, and `move_surface`'s signature cannot return the refusal the
plan names.

## Pass 1 closure

- D1 closed. No "Open question", "contingent" or "if approved" remains, the
  Open questions section reads "None", AC28 and slice 6 land
  `viewer.slab_step` unconditionally, and plan 797-802 states the F-203 file
  history and OQ4 as the start condition.
- D2 closed. Two exports at plan 428-431 and 857-858.
- D3 closed in substance, see D2 below for the error type.
- D4 closed. `slab_stagings` in slice 2b, `slab_sample_calls` in slice 3a.
- D5 closed. `held + request`, `Bs` and `Br`, the held-stamp Ownership row
  and the two-cell AC12 row.
- D6 closed. Slice 5 runs `npm run test` and `preview.rs`, slices 1 to 3b
  run `gate docs`, slices 1 and 2 run `gate native`, slice 3a runs the
  wasm32 clippy line.
- D7 and D8 closed. `more.html:409` and `volumes.md:378-379` are corrected,
  `present_cpu_slot` (`volume.rs:2973`) and `present_cpu_plane`
  (`ortho.rs:239`) are both cited correctly, and AC26 names the slab-cell
  probe refusal.
- S1 to S5 and N1 to N5 closed.

## Recomputed, all correct

- `named_slab_reach` on dims [4, 3, 5], named sagittal: still axis 0,
  extent 4. Index 2 gives `min(2, 4 - 1 - 2)` = 1, index 0 gives
  `min(0, 3)` = 0.
- AC21 at index 2, step 1.6: thickness 5.0 halves to 2.5, one step, admitted.
  6.4 halves to 3.2, `2 * 1.6` = 3.2 <= 3.2, two steps, above the reach of 1,
  refused. The maximum is `slab_thickness_for(1)` = `2 * 1.6` = 3.2.
- AC12, nothing held, budget `12 * 5 * Br`: `C` 5, `S` 2, maximum 4.0, 6.0
  (count 7) refuses. Budget below `12 * Br`: count 1 does not fit, `C` 0,
  maximum 0.
- AC12, two cells: `held` is `12 * 5 * Bs`. Cell 2's first request has no
  held stamp to clone, so count 7 costs `12 * 7 * Br` and the sum equals the
  budget, admitted under `<=`. Count 9 exceeds it. `C` 7, `S` 3, maximum 6.0.

New citations checked and true: `graph.rs:1281-1301`, `:2531`, `:4391`,
`:4453`, `:4459`, `:4460-4486`, `:4501`, `:4854-4866`, `:5498-5505`,
`:6875-6880`, `:6890`, `render-graph.md:356-360`, `:365-367`, `:374`,
`volumes.md:378-379`, `volume.rs:2973`, `:3825`, `ortho.rs:239`,
`preview.rs:764`, `bin/ocelli.sh:608-609`, the crate name
`ocelli-folder-viewer`, and the bench files
`tools/bench/src/runners/viewer_mpr_plane_step.mjs`,
`tools/bench/src/viewer_mpr_work.mjs` and
`tools/bench/tests/viewer_mpr_work_test.mjs`.

Counter ownership holds: `slab_stagings` is made in slice 2b and asserted
there (AC16, AC17), and `slab_sample_calls` is made in slice 3a and asserted
there (AC11, AC12, AC16). The facts record change does not hold, see D1.

## Defects

### D1. The facts record grows in slice 3a, and the worker refuses any length but 56 until slice 5

Plan lines 409-415, 662-668, 711-725.

Evidence: slice 3a adds the trailing `maxThicknessMm` to the Rust `facts`
record, whose encoder fills exactly 56 bytes today (`volume.rs:3226-3227`,
pinned at `volume.rs:9538`). The worker's parser throws on any other length:
`if (record.byteLength !== 56) { throw invalid("ExportUnavailable", "the
facts record is not the fixed 56-byte record") }`
(`examples/folder-viewer/src/volume-worker.js:593-594`). Slice 5 owns that
parser, the header contract at `volume-worker.js:106` and the vitest fixture
(`volume-worker.test.ts:80-88`). Slice 4 builds the volume module, so from
slice 4's handoff to slice 5's, every MPR facts reply on the real worker
throws `ExportUnavailable` and F-203's `mpr.mjs` is red. Slice 4 runs no
`gate viewer-browser`, and the vitest fixture is hand-built at 56 bytes, so
nothing in slices 3a or 4 sees it. That is the red tree the story checks
rule exists to stop.

Amendment, slice 3a: "The `facts` record's trailing `maxThicknessMm` lands
with its consumers: the Rust encoder and its pin at `volume.rs:9538`, the
worker's parse and length check at `volume-worker.js:590-596`, the header
contract at `volume-worker.js:106`, and the fixture at
`volume-worker.test.ts:80-88`. Checks add `npm run test`." Slice 5 keeps the
page's use of the field and the `slabFacts` parse. Slice 4's checks add
`node examples/folder-viewer/tests/browser/mpr.mjs` after its module build,
so F-203's suite is green at slice 4's tree. The write set moves
`volume-worker.js` and `volume-worker.test.ts` into slice 3a beside slice 5.

### D2. `move_surface` returns `GraphError`, which cannot carry `SurfaceError::NotAttached`

Plan lines 325-335, AC15.

Evidence: the signature is `pub fn move_surface(&mut self, from:
ViewportId, to: ViewportId) -> Result<(), GraphError>`, and the refusal it
names is `SurfaceError::NotAttached`, the variant `reconfigure_surface`
returns (`graph.rs:2531`, `2551`). `SurfaceError` lives in `gpu.rs:77-108`
and `GraphError` has no variant that wraps it (its only `#[from]` is
`VoiParamsError`, `graph.rs:326`). An implementer must either change the
signature or invent a variant. The plan also names no refusal for a `to` the
graph never issued, or for a `to` that already holds a surface, which would
drop the second surface silently.

Amendment: "`pub fn move_surface(&mut self, from: ViewportId, to:
ViewportId) -> Result<(), SurfaceError>`. A `from` with no attached surface
refuses `NotAttached`. An unknown `from` or `to` refuses `NotAttached`,
since `SurfaceError` has no unknown-viewport variant, or a new
`SurfaceError::UnknownViewport` the slice adds and names. A `to` that
already holds a surface refuses a new `SurfaceError::AlreadyAttached`. Each
refusal changes nothing." The in-crate AC15 row adds the `to` cases.

## Smells

### S1. The reported maximum ignores a plane wider or taller than `max_tex_3d`

Plan lines 370-375, 409-412, AC12.

Evidence: `C` is the least of `max_tex_3d` and the budget count, and width
and height do not enter it. A tier B plane wider than the adapter's 3D limit
refuses `slab-extent` at every thickness (plan 873-874, AC12's last row),
yet the rule reports a positive `maxThicknessMm`. Since the revision puts
the maximum in every plane `facts` reply, the control offers a range in
which every value refuses.

Amendment: "When width or height exceeds `max_tex_3d`, `C` is 0, so every
thickness refuses `slab-extent` and `maxThicknessMm` is 0." AC12's
width-4-above-3 row adds "and the maximum is 0".

## Nitpicks

- N1. AC12's two-cell row is "a host test driving two slab cells to the
  budget", but on the host the GPU draw is a seam (slice 3a), so no graph
  holds a `SlabTag` for `held` to read. State that `held` is an input of the
  pure admission function, which the two-cell row sets to `12 * 5 * Bs`, and
  that the worker reads it from `held_slab` only in the wasm32 glue.
- N2. Slice 2b says the in-crate `move_surface` row runs under `bin/ocelli.sh
  test ocelli-render`. The rows beside it in `surface_grouping_tests` are
  `#[ignore]` for a real adapter (`graph.rs:7089`, `7323`, `7552`), because
  the registry seam needs a `RenderGraph` over a device. Name `gate gpu` as
  its runner in slice 2b's checks.
