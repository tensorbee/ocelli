F-253 slice 1 pass 1: 0 defects, 3 smells, 3 nitpicks.

Commit reviewed: 35d9caed, `git diff HEAD^ HEAD` in `crates/ocelli-volume`.
Governing text: `.claude/plans/F-253-design.md`, Normative source, Scope's
`ocelli-volume` API, AC2, AC5, AC6, AC8, AC13, AC21, Slice 1 and the lead
rulings.

## Verification run

- `bin/ocelli.sh test ocelli-volume`: green, every file, `slab.rs`,
  `ortho.rs`, `oblique.rs`, `mpr_planes.rs`, `tilted.rs` and the new
  `slab_frame.rs` (6 tests) among them.
- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`:
  green, 157 passed and 8 ignored in the main suite.
- `bin/ocelli.sh clippy ocelli-volume`, `bin/ocelli.sh fmt`,
  `bin/ocelli.sh gate docs`, `python3 scripts/prose_check.py`: all exit 0.
- `bin/ocelli.sh gate native`: 15 of 15 green with `NODE_OPTIONS` unset. Under
  the reviewer shell's inherited `NODE_OPTIONS`, which preloads a file that no
  longer exists, step 7 fails before any Ocelli code runs. That is the host,
  not the slice.
- No `as` cast, no `unsafe`, no em-dash and no prose semicolon in the added
  lines. The new code uses `f64::from(u32)`, `checked_mul`, `saturating_sub`
  and the crate's `u32_from_nonneg_floor` through `included_steps`. `slab.rs`
  stays `alloc` only.

## Signatures and reuse

All seven items match the plan's declared signatures: `named_slab_frame`,
`named_slab_reach`, `oblique_slab_frame` as free functions re-exported from
`lib.rs`, and `slab_step_mm`, `slab_sample_count`, `slab_thickness_for` on
`Volume`, plus the exact branch inside `step_along`. The named axis resolution
moved verbatim into `named_axes` and `named_origin_index`, and the oblique
index transform into `oblique_index`, which `sample_world`, `fill_oblique` and
`oblique_slab_frame` all call. I compared the moved lines against `HEAD^` and
they are the same expressions in the same order, so `named_plane`,
`reslice_oblique` and `sample_world` are bit-identical. The existing
`mpr_planes.rs`, `oblique.rs` and `tilted.rs` suites stay green. The thickness
to count rule exists once, in `included_count`, which `slab_samples` and
`slab_sample_count` both call.

## Hand recomputation against the plan

- AC2. Axial normal is `+k`, step `10.0`. Half 2.5 over 10 is 0.25, count 1.
  Half 12.5 is 1.25, count 3. Coronal normal is `+j`, since
  `(1,0,0) x (0,0,-1) = (0,1,0)`, step `0.8`. `3 * 0.8` is
  `2.4000000000000004 <= 2.5` and `4 * 0.8 = 3.2 > 2.5`, count 7. Matches the
  plan and the test.
- AC5. Sagittal still axis `i`, display row along `j` unflipped, display
  column along `k` flipped against `-view_up = (0,0,-1)`. `origin_index`
  `[2,0,4]`, `column` `[0,1,0]`, `row` `[0,0,-1]`, and
  `(0,1,0) x (0,0,-1) = (-1,0,0)`. Step 1.6, half 2.5, one step, count 3.
  Slots from the most negative step: `[2,0,4] - [-1,0,0] = [3,0,4]`, then
  `[2,0,4]`, then `[1,0,4]`, values `12k + 4j + i` = 51, 50, 49. The extra
  pixels are also right: pixel (1, 0) at `[2,1,4]` is 54 at slot 4, pixel
  (0, 1) at `[2,0,3]` is 38 at slot 10 (pixel index 3, x-fastest). The plan's
  values are reproduced exactly. **No plan amendment and no defect.** The
  reported "corrected pixel address" is not a departure from the plan text,
  which already reads `[3,0,4], [2,0,4], [1,0,4]`.
- AC6. The plan's AC6 row names no thickness at all, so 2.0 mm departs from
  nothing and needs no amendment. The implementer's reasoning about 5.0 is
  right: coronal at `j = 1` steps 0.8, half 2.5 gives 3 steps, reaching
  `j = -2` and `j = 4` against an extent of 3, so every pixel would be absent
  and OQ2 would refuse it. The chosen value has a coverage cost, see S1.
- AC8. Delta `(2,4,6) / 2 = [1,2,3]`. `(0.6,0.8,0) * 5 / 2 = [1.5,2,0]`.
  `(0,0,1) * 4 / 2 = [0,0,2]`. `(0.6,0.8,0) x (0,0,1) = (0.8,-0.6,0)`.
  `M = 2I`, so `d = n / 2` and the real step is 2.0. The pinned f64 step is
  `2.0` bit for bit, the largest centre difference is `0.0` and there are no
  presence disagreements. The plan asked for these to be measured and pinned
  and claimed no bound, so pinning them is what the plan says. **No plan
  amendment and no defect.**
- AC13. `f64::from(6) * 0.8` is `4.800000000000001`, half
  `2.4000000000000004`, which keeps 3 steps, count 7. A typed 4.8 has half
  2.4, and `3 * 0.8 = 2.4000000000000004 > 2.4`, so 2 steps, count 5.
  Matches. The inverse always round-trips, because doubling and halving are
  exact in binary floating point, so `(2s * step) * 0.5` equals `s * step`.
- AC21 reach. Sagittal extent 4: index 2 gives `min(2, 1) = 1`, index 0 gives
  0. Matches. Index 4 refuses `PlaneOutOfRange { axis: 0, index: 4.0 }`, the
  same as `named_plane`.

## Mutations

Each mutation was applied with `sed` to `crates/ocelli-volume/src/slab.rs`,
then `slab_frame` and `slab` were run, then the file was restored with
`git checkout -- crates/ocelli-volume/src/slab.rs`.

| Mutation | Result |
|---|---|
| Remove the exact branch | red: AC2, AC5, AC6 |
| Swap the named normal's cross order | red: AC5 |
| `named_slab_reach` returns `index` | red: AC21 |
| Oblique `row` uses `column_mm` | red: AC8 |
| Oblique normal `column x row` | red: AC8 |
| `slab_thickness_for` uses `steps`, not `2 * steps` | red: AC13 |
| Exact branch sign always `+1` | red: AC5 |
| Inclusion `<` instead of `<=` | red: AC2, AC13 and `slab.rs` |
| Oblique origin without `- volume_origin` | **survives**, S2 |
| Exact branch `step_mm` without `* length` | **survives**, S3 |

All three mutations the plan's Slice 1 names go red.

## Smells

### S1. AC6 exercises the step on one plane of three

`crates/ocelli-volume/tests/slab_frame.rs:128-138`. At thickness 2.0 the
axial slab (step 10) and the sagittal slab (step about 1.6) each hold one
sample, so the index step never moves off the centre and the "no edge
absence" half of AC6 is vacuous for them. Only coronal takes three samples. I
confirmed this by removing the exact branch and running AC6 over axial and
sagittal only, and it stayed green. Sagittal is the plane whose normal,
`(cos 30, sin 30, 0)`, picks up an inverse residual on `j`, so it is the
plane AC6 most needs. With one step each way it goes red under that mutation
(`Sagittal absent`).

Failure scenario: a later change breaks the exact branch for the `i` axis
only, for example a wrong component index in `exact_axis_step`, and every
rotated sagittal slab loses its last display row. AC6 stays green.

Fix: give each plane its own in-volume thickness from the crate's own rule
rather than a shared constant, and assert the count, for example
`let Ok(reach) = named_slab_reach(&volume, name, 1)`, then
`let Ok(thickness) = volume.slab_thickness_for(frame, reach)`, then
`assert_eq!(image.sample_count, 2 * reach + 1)` with `reach` 1 on all three
planes at index 1 of dims `[4, 3, 5]`. Update the comment at lines 127 to 131
to match.

### S2. AC8's volume origin of 0 cannot see the origin subtraction

`crates/ocelli-volume/src/slab.rs:353-354` against
`crates/ocelli-volume/tests/slab_frame.rs:309-311`. `oblique_slab_frame`
subtracts the volume origin before `oblique_index`. Dropping that subtraction
leaves every test green, because `wide_volume` sits at the patient origin and
no other test calls `oblique_slab_frame`. Real volumes never sit at 0, so the
mutated code puts every oblique slab at the wrong index, which is the quietly
wrong pixel CLAUDE.md warns about. The AC8 hand values are the plan's and
must stay, so this is a missing row and not a wrong one.

Fix: add a second AC8 case with a non-zero volume origin, hand-computed the
same way. For example volume origin `(10, 20, 30)` with the same spacing and
plane origin `(12, 24, 36)` gives `origin_index` `[1, 2, 3]` again, `column`
and `row` unchanged, and the centre slot against `reslice_oblique` on that
plane measured and pinned as AC8 already does.

### S3. The exact branch's `* length` factor has no fixture

`crates/ocelli-volume/src/slab.rs:491`. The plan's item 3 defines `step_mm`
as that axis's spacing times the f64 length of the direction, which is what
keeps the exact branch equal to the general formula `1 / length(M^-1 n)` when
the cosines are not unit length. PS3.3 C.7.6.2.1.1 cosines are not
renormalised here (`ortho.rs:14-19`). Every fixture uses identity or
`from_rotation_z`, whose columns have length 1 to the bit or close enough
that dropping `* length` changes nothing tested. A defect there changes the
millimetre step, and so the sample count and the reported maximum, on any
series whose stored cosines are not exactly unit.

Fix: add a hand-computed row with a direction whose still column has a
length other than 1, for example `direction.col(2) = (0, 0, 1.0000005)`,
spacing 10, and assert `slab_step_mm` equals `10.0 * 1.0000005_f64` to the
bit, and that it agrees with the general branch's value on a normal that is
not bit-equal to the column but parallel to it, within the difference the
implementer measures and pins.

## Nitpicks

### N1. AC13 computes its expected value with the implementation's expression

`crates/ocelli-volume/tests/slab_frame.rs:249`. The expected bits are
`(6.0_f64 * 0.8_f64).to_bits()`, the same product `slab_thickness_for`
evaluates. The plan's hand value is the literal `4.800000000000001`, which I
checked is the same f64. Pin the literal so the assertion states the hand
value rather than re-deriving it.

### N2. `named_origin_index` subtracts 1 from a possibly zero extent

`crates/ocelli-volume/src/ortho.rs:549` and `:555`. `axes.width - 1` and
`axes.height - 1` were moved unchanged from `named_plane` (`HEAD^`
`ortho.rs:482-484`), so this is not new behaviour. The new `named_slab_frame`
now reaches it without going through `reslice`, and `Volume`'s fields are
public, so a flipped display axis of extent 0 overflows. Use
`saturating_sub(1)` in the shared helper, which leaves every valid volume
bit-identical.

### N3. The exact branch moves `step_mm` by one ULP for existing `slab_plane` frames

`crates/ocelli-volume/src/slab.rs:434`. `slab_plane` builds its normal from
`direction.col(n)`, so the exact branch now fires for it too. Without the
branch the identity-volume steps were `0.8` and `1.6` plus one ULP. The plan's
item 3 intends this, it is more exact, and today only tests call
`slab_samples`. It is still a behaviour change to an existing public method
that no existing test pinned, so name it in the slice 6 LLD update for
`docs/lld/volumes.md` "Thick slab", next to the step sentence.

## Departures reported by the implementer

- AC6 thickness 2.0 in place of 5.0: the plan states no AC6 thickness, so no
  amendment is needed. 5.0 would indeed cross the OQ2 reach on coronal. The
  chosen value is legitimate but weak, see S1.
- AC5 pixel address: the plan's three slots are right and the test asserts
  them exactly. No amendment and no defect.
- AC8 measured values: pinned as the plan asks, step `2.0`, difference `0.0`,
  0 disagreements. No amendment and no defect.
