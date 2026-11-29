F-253 redesign pass 3: 1 D defects, 0 S smells, 0 N nitpicks.

Reviewed `.claude/plans/F-253-design.md` at `ed893721` in `ocelli-wt/f253`,
against the diff from `b37874d1`. Read only.

Pass 2 closure:

- D1 closed. The facts field, the Rust encoder and its pin
  (`volume.rs:3226-3227`, `9538`), `parseFactsRecord` and its length check
  (`volume-worker.js:590-596`), the header contract (`volume-worker.js:104-107`)
  and the vitest fixture (`volume-worker.test.ts:80-88`) all land in slice
  3a with `npm run test`. Slice 4 runs `mpr.mjs` after its module build, and
  the write set names both JS files in slice 3a. Every citation is true.
- D2 changed and still open, see D1 below. `GraphError::UnknownViewport`
  (`graph.rs:320`) and `graph.rs:326` are cited correctly.
- S1 closed. A plane wider or taller than `max_tex_3d` sets `C` to 0,
  refuses `slab-extent` and reports 0, in Scope, AC12 and the tier B answer.
- N1 closed. `held` is an input of the pure admission function and AC12's
  two-cell row sets it to `12 * 5 * Bs`.
- N2 closed. The in-crate `move_surface` rows run under `gate gpu`, and
  `graph.rs:7088-7090` is the `#[ignore]` neighbour cited.

Nothing else in the diff introduces a new problem.

## Defects

### D1. `GraphError::Surface(#[from] SurfaceError)` cannot compile, because `GraphError` is `Copy`

Plan lines 332-344, AC15, slice 2b.

Evidence: `GraphError` derives `Debug, Clone, Copy, PartialEq, Eq`
(`crates/ocelli-render/src/graph.rs:313`). `SurfaceError` derives `Debug,
Clone, PartialEq, Eq` without `Copy` (`crates/ocelli-render/src/gpu.rs:76`),
because its `Create(String)` variant holds a `String` (`gpu.rs:80`). A
`Copy` enum cannot hold a non-`Copy` field, so slice 2b's new variant is a
compile error. The fix as written would force removing `Copy` from a
public error type that every `ocelli-render` caller may copy, which is an
API change this plan does not scope or review.

Amendment, the first refusal bullet: "A `from` with no attached surface
refuses a new unit variant `GraphError::SurfaceNotAttached`, the meaning
`SurfaceError::NotAttached` carries for `reconfigure_surface`
(`graph.rs:2531`, `2551`), so `GraphError` stays `Copy`." AC15's row reads
`GraphError::SurfaceNotAttached` in place of
`GraphError::Surface(SurfaceError::NotAttached)`. `SurfaceAlreadyBound` is
a unit variant already and stays.
