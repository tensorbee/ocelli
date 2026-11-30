F-252 slice D pass 1: 3 defects, 4 smells, 2 nitpicks.

Reviewed `git diff HEAD^ HEAD` at d5fbbe78 in the f252d worktree against
`.claude/plans/F-252-design.md`: Normative source, Scope item 4, AC9 to AC11,
AC22, Slice D and the lead rulings.

## What was run, all green on the unmutated tree

- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`:
  165 lib tests passed, 8 ignored.
- `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown
  --no-default-features --features volume-worker --no-deps -- -D warnings`:
  clean. `cargo fmt --check -p ocelli-wasm`: clean.
- `bin/ocelli.sh wasm-volume`: the module is 4,373,192 bytes, +8,425 over the
  4,364,767 baseline, under the 4,583,005 ceiling. `ci/` is unchanged in the
  diff, so the record was not re-baselined. The built `.d.ts` exports exactly
  `volume_cursor_cell` and `volume_cursor_point`, each taking `Uint32Array`
  targets.
- `python3 scripts/pin_and_size_check.py --with-size`: OK, volume line as above.
- `python3 -B -m unittest discover -s scripts/tests -p test_pin_and_size_check.py`:
  118 tests, exit 0.
- `npx vitest run examples/folder-viewer`: 679 passed. `npm run lint` and
  `npx tsc --build --force`: clean.
- `mpr.mjs` on its own, bounded by `with-timeout.sh 1500`: exit 0. Both viewer
  PIDs it started (15884, 18952) had exited when it finished.
- `bin/ocelli.sh gate bindgen`: green. `python3 scripts/prose_check.py`: clean.

## Boundary and wire, confirmed

The two exports have the plan's signatures, both call `VolumeWorker::cursor`,
and they are the only two names added to `VOLUME_EXPORTS`. The header is 88
bytes (point as three `f64` at 0..24, UID NUL-padded at 24..88, 64 bytes per
PS3.5 Table 6.2-1). Each target gets a 68-byte record. A refused call is the
probe's 32-byte refusal. No record carries a pixel. Host rows pin 88, 88 + 68
and 88 + 136, plus the 32-byte refusal. `parseCursorRecord` uses the strict
`!==` check (volume-worker.js:720). Deleting the check turns the exact-length
row red, as the implementer reported. The first weaker mutation it reported
also stays green when I run it, and D3 explains why. The diff restates no
threshold, dead zone or `+ 0.5`. The only uses are `within_display_threshold`,
`page_from_index`, `page_inside`, `named_hold` and `follow`. D1 and S1 are the
two restatements I did find.

## Hand recomputation, PS3.3 C.7.6.2.1.1 over V

V is `(0.5 i, 0.5 j, 2 k)`, dims `(4, 4, 5)` and spacing `(0.5, 0.5, 2)`.

- AC9, axial k 2. `(0.5, 1.5, 20)`: offset 16, `f = 10 > 4.5`, Edge, distance
  16, threshold, page `(1.5, 3.5)`. `(0.5, 1.5, 9)`: offset 5, `f = 4.5`, the
  inward tie gives `Moved(4)`, distance 9 - 8 = 1. Axial k 0. `(0.5, 1.5, -5)`:
  `f = -2.5`, Edge, distance -5, threshold because the comparison is strict.
  `(0.5, 1.5, 6)`: `f = 3`, `Moved(3)`, distance 0. Axial k 4.
  `(0.5, 1.5, 12.75)`: offset 4.75, `f = 6.375`, Edge, distance 4.75, drawn.
  Sagittal i 2. `(1, 1.75, 4)`: column 3.5, page x 4.0, the width, inside.
  `(1, 2, 4)`: page x 4.5, outside. All of these match the rows.
- AC10, oblique 0, 0. Origin `(-0.25, -0.25, 4)`, so `(0.75, 0.75, 6)` reads
  column 2, row 2, distance 2, page `(2.5, 2.5)`. Pixel `(2, 2)` maps to
  `(0.75, 0.75, 4)`. An axial target at k 1 reads offset 2, `f = 2`,
  `Moved(2)`, page `(2.0, 2.0)`. These match.
- AC11, reversed staging with p mapped to 4 - p. Position 2 is spatial 2. A
  point at z 2 gives `f = 1`, `Moved(1)`, and spatial 1 is stack position 3.
  This matches, but see D2.

## Defects

### D1. The draw distance is rebuilt from the index, so the threshold can disagree with the hold's own offset

`crates/ocelli-wasm/src/volume.rs:3674-3678`, `cursor_distance`, computes
`(index_through_point(point) - index) * spacing_mm`. That is the product
rebuilt from an index that Scope item 4 rules out: "A named cell's draw
distance is the hold's own signed offset of `point`, through the same helper
`follow` reads ... so the dead zone and the threshold read one quantity". The
doc comment says "through the same helper `follow` reads", which is not true.
`offset_from_plane` is private to `ocelli-volume` (`sync.rs:173`), so the
worker cannot call it, and this function restates the arithmetic instead.
`(i + o / s - i) * s` equals `o` only when the spacing is dyadic.

Failure scenario: a 3 mm axial series with 8 slices, held at k 7 (z 21). The
point is at z 26. `follow` reads offset exactly 5.0, `f = 8.667 > 7.5`, Edge.
`cursor_distance` returns `(8.666666666666666 - 7) * 3 = 4.999999999999998`,
so `threshold` is false and the cursor draws. The hold's own offset is 5.0,
which `within_display_threshold` refuses, as cornerstone's strict `< 5`
(`ReferenceCursors.js:275`) does. This is the AC9 boundary, quietly wrong on
a common slice spacing. Moved answers have the same problem, because the
distance at index k goes through the same rebuild. A search over typical
spacings found 5,206 such flips within 6 ULP of plus or minus 5 mm.

Fix: expose the one helper from slice A, for example
`pub fn offset_mm(&self, point) -> Result<f64, PlaneSyncError>` on `HeldPlane`
wrapping `offset_from_plane`. Call it from the worker on
`HeldPlane { index: k, ..hold }` or on the hold, and delete
`cursor_distance`'s arithmetic. This edits slice A's `sync.rs`, so it needs a
lead ruling. Add a worker row with this example: a 3 mm, 8-slice volume held
at k 7, point 5 mm past it, must answer threshold.

### D2. The acquired forward mapping, stack position to held spatial index, is untested

`crates/ocelli-wasm/src/volume.rs:3647-3657`, `cursor_held_index`, maps the
stamp's stack position through `stack_slice` to the spatial index that
`named_hold` holds. The only acquired row,
`the_cursor_moves_an_acquired_target_in_stack_terms` (volume.rs:8602), holds
stack position 2, and 4 - 2 = 2, so the forward map is the identity there. I
replaced the `0 =>` arm with `0..=3 => Some(index)`, which skips
`stack_slice`, and all 8 cursor rows stayed green.

Failure scenario: a reversed acquired series held at stack position 1 is
spatial 3. With the mutation, the hold is built at spatial 1, and the offset,
the follow, the moved index and the distance are all measured from the wrong
plane. The target scrolls to the wrong slice and no test sees it.

Fix: add a row held at a stack position that is not its own image under
`4 - p`. Example: position 1, which is spatial 3 at z 6. Point `(0.5, 1.5, 6)`
must answer `Kept` and distance 0. Point `(0.5, 1.5, 2)` must give offset -4,
`f = 1`, spatial 1, `Moved` to stack position 3. Under the mutation the hold
sits at spatial 1 (z 2), so the first point gives `Moved` and the second gives
`Kept`.

### D3. The exact-length row does not catch a record that grows, which is AC11's stated failure mode

`examples/folder-viewer/src/volume-worker.test.ts:1098-1114` feeds an 89-byte
record for one target, which is shorter than the expected 156. I changed
`volume-worker.js:720` from `!==` to `<`, a floor that accepts any longer
record, and all 34 worker rows stayed green. This is the "first weaker
mutation" the implementer reported. The replacement mutation the implementer
used, deleting the check, goes red only through a `RangeError` on the short
buffer, not through the length rule. AC11 names "a record that grows silently"
as the failure. The strict check is correct, but no row pins the direction
that matters.

Fix: add a row whose record is longer than expected, for example
`cursorRecord(2)` (224 bytes) answering a one-target request, or 157 bytes.
Expect `ExportUnavailable`. Confirm that the `<` mutation turns it red.

## Smells

### S1. A second copy of the stamp parse, with a second `as` cast and a magic mode

`crates/ocelli-wasm/src/volume.rs:3627-3640`, `cursor_whole_index`, copies
`plane_index` (volume.rs:3029-3041) check for check, with its own `as u32`
cast. The match at volume.rs:2674-2681 copies `parse_request`'s mode-to-name
table (volume.rs:3016-3020), and `mode() == 4` (volume.rs:2662) is a bare
literal. The acquired lookup in `cursor_held_index` also restates
`plane_draw`'s `stack_slice` lookup (volume.rs:2101-2121).

Failure scenario: a change to the mode table or the index domain lands in
`parse_request` and not here. The cursor then names a different plane from the
one the plane message drew, and a reviewer now has two casts to audit where
there was one.

Fix: call
`parse_request(stamp.mode(), stamp.index(), horizontal, vertical)` and match
on `PlaneRequest::Named(name, index)` or `PlaneRequest::Oblique`. Extract the
`stack_slice` lookup that `plane_draw` and the cursor share into one function.

### S2. A refusal record's residency and stamp echo is unpinned

`crates/ocelli-wasm/src/volume.rs:2637-2642`. I replaced the
frame-of-reference refusal's `cell.residency, stamp` with `0, None`, and all 8
cursor rows stayed green. AC11 says "Each answer echoes the residency id and
the stamp", and the page's commit rule (Scope item 5) applies a refusal only
when its echo matches `vp.mprShownStamp`.

Failure scenario: a refusal that carries the wrong echo is discarded by the
page, so a cursor drawn from an earlier frame stays on a target that now
refuses.

Fix: in `the_cursor_refuses_a_foreign_or_missing_frame_of_reference`, assert
the refused target's `residency`, `mode` and `index`.

### S3. Each target's resolved residency is computed and then dropped

`examples/folder-viewer/src/volume-worker.js:1185-1189`. `runCursor` resolves
`requireResidency(target.series)` for each target and passes only `viewport`
to the export. Rust answers for whatever residency the cell holds. `runProbe`,
which the plan names as the pattern, passes the residency so that Rust can
refuse `WrongResidency`.

Failure scenario: a target cell that has adopted another series answers for
that series, and the worker never compares the result with the series the
message named. The page's echo check is then the only guard.

Fix: compare each parsed target's `residencyId` with the residency that
target resolved, and refuse a mismatch by name. Otherwise drop the dead
resolution and say that the echo is the guard.

### S4. AC9 rows from the plan are missing

AC9 names "AC8's x 0.25 after its move draws at signed distance -0.25,
absolute 0.25". That is sagittal at i 2, with x 0.25 giving `f = 0.5` and
`Moved(1)`, distance -0.25 against x 0.5. No worker row has it. It is the
only row that pins a negative distance against a moved plane. The
`(0.5, 1.5, 9)` row also leaves AC9's "drawn at page `(1.5, 3.5)`"
unasserted (volume.rs:8434-8440).

Fix: add the sagittal x 0.25 row, asserting `Moved`, moved index 1 and an
exact distance of -0.25. Add the page assertions to the z 9 row.

## Nitpicks

### N1. The record's distance doc is wrong for threshold and edge answers

`crates/ocelli-wasm/src/volume.rs:3531-3532` says "0.0 when the answer draws
nothing". Threshold, outside and edge answers draw nothing and still carry the
distance, for example 16 in the k 2, z 20 row. Fix: say "0.0 for a
frame-of-reference or degenerate answer".

### N2. A UID over 64 bytes is silently truncated in the header

`crates/ocelli-wasm/src/volume.rs:2593`. The comparison uses the full UID, but
the header echo is cut at 64 bytes. For a cell source, the page forwards the
header frame to `/cursor`. A nonconforming longer UID would then link the MPR
targets and refuse every stack target as `frame-of-reference` without saying
why. Fix: refuse a source UID over `CURSOR_FRAME_BYTES` by name. On the JS
side, refuse a point source's `frame` over 64 characters in
`validateCursorSource`.

## Housekeeping

Every mutation was restored with `git checkout` of that file only, and
`git status` is clean apart from the existing untracked `.venv` and
`node_modules`. I applied no Rust mutation to a wasm build. `pkg-volume` was
built from the clean tree before the mutations and was not rebuilt after.
There is no `target/` at the worktree root. `mpr.mjs` wrote its trap build to
`crates/ocelli-wasm/target/volume-trap-probe`, as the gate arm does.
