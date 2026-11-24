# F-203 design review, pass 9

- Plan: `.claude/plans/F-203-design.md`, 1847 lines
- sha256: `d556999dc5bed50a14cb49f288793e3c1138db9a15fbe56f99fdf548c0483b2d`
- Branch: `sprint/s49`, HEAD `310dc091`, plan modified in the working tree
- Reviewer: independent design reviewer, read only
- Prior pass: `.claude/reviews/F-203-design-pass-8.md` (0 defects, 3 smells, 1 nitpick), plan sha256 `31bcf697...`
- Scope: the pass 8 fixes (write set 1296, "### Pass 7 and pass 8 write-set additions" at 1311-1314, regression row 1443, LLD impact closing sentence at 1507, user-facing documentation entry at 1512), checked against the tree and the rest of the plan

## Counts

Defect 0, Smell 1, Nitpick 1. Verdict: not ready for implementation. The smell is one more LLD sentence to name in the impact section, with no design change.

## Pass 8 disposition

| Finding | Disposition | Evidence |
|---------|-------------|----------|
| P8-S1 | Closed | 1313 adds `tests/cpu_plane.rs` with `Background::Refuse` at every existing `present_cpu_plane` call and no assertion changed, naming `cpu_plane.rs`'s absent oblique refusal. Row 1443's Where cell names `tests/cpu_plane.rs`. Verified: `present_cpu_plane` calls at `cpu_plane.rs:79, 106, 129, 172`, none in `ortho.rs` or `oblique.rs`, and `ortho.rs` and `oblique.rs` call sites unchanged from pass 8 |
| P8-S2 | Closed | 1314 names the `present_plane` and `present_cpu_plane` calls and the absent-sample sentence. Verified `more.html:384` (`present_plane`), `:385` (`present_cpu_plane`), `:387` ("An absent sample or a raster refusal writes nothing"). 1512 names the same lines |
| P8-S3 | Closed | 1507 adds `docs/lld/volumes.md` around 232-233. Verified `volumes.md:232-233` "An absent sample or a raster refusal writes nothing" in the tier C paragraph. The other cited lines hold: `volumes.md:226-227`, `viewport.md:281-282`, `:285`, `:290-291` (the plan's "291 to 292" is one line late, harmless) |
| P8-N1 | Closed | 1296 and 1493 both say five. The subsection now sits at 1311 under "## Dependencies, write ownership and resources" (1217), before "## Verification and evidence reuse" (1316), and no second copy remains under "## Boundary and tier" |

## New findings

### P9-S1. Smell. `docs/lld/feature-availability.md:36` carries the same tier C sentence F-203 makes false, and the plan reuses that row rather than rewriting it

Plan LLD impact 1483-1485 (feature-availability gains only the new F-203 row), 1347 and 1422 (the F-X004 contract at `feature-availability.md:36` reused as a library note).

Evidence. `docs/lld/feature-availability.md:36`, the CPU MPR `present_cpu_plane` row: "An absent sample or a raster refusal writes nothing." Under `Background::Mask` the plan applies the background after `raster_into` on tier C (1009, 1283, 1507), so an absent sample draws byte 0. This is the sentence P8-S3 fixed in `volumes.md:232-233` and P8-S2 fixed in `more.html:387`, and it is the third copy. No other tracked prose repeats it (grep over `docs/lld`, `examples/folder-viewer/src/*.html`, `README.md`).

Fix. Add `docs/lld/feature-availability.md:36` to the closing LLD impact paragraph with the same rule, `PlaneIncomplete` under `Background::Refuse` and byte 0 at absent samples after `raster_into` under `Background::Mask`, and note at 1347 or 1422 that the reused F-X004 contract holds under `Refuse`.

### P9-N1. Nitpick. "The rewrites of four LLD sentences" at 1500 now introduces five, six with P9-S1

The paragraph counts four, then 1507 adds the `volumes.md:232-233` sentence. Fix: drop the count or make it match the list.

## Checked and consistent

- Nothing in the plan says `cpu_plane.rs` is outside the write set or that the tier C refusal is unconditional, apart from the reused F-X004 contract in P9-S1.
- The new sentences agree with the body: named planes `Refuse`, obliques `Mask` (worker path row, AC7), mask after the LUT, background after `raster_into` on tier C.
- The non-test callers of the three functions are unchanged: `graph.rs` inside `show_ortho` and the `more.html` snippet.

## Commands run

- `shasum -a 256`, `grep -n '^#'`, `sed -n` over plan 1270-1320, 1340-1352, 1415-1450, 1480-1522
- `grep -n` for `present_cpu_plane`, `present_plane`, `show_ortho` over `crates/ocelli-render/tests/ortho.rs`, `oblique.rs`, `cpu_plane.rs`
- `sed -n` over `examples/folder-viewer/src/more.html:380-390`, `docs/lld/volumes.md:222-236`, `docs/lld/viewport.md:278-294`
- `grep -rn 'writes nothing\|PlaneIncomplete\|no second upload\|second GPU upload'` over `docs/lld`, `examples/folder-viewer/src/*.html`, `README.md`
