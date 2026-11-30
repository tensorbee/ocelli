F-252 redesign pass 1: 6 defects, 8 smells, 8 nitpicks.

Reviewed: `.claude/plans/F-252-design.md` (1241 lines) on branch `work/f-252-glm-s49` at `fa37ed57`, read only. cornerstone3D 5.8.2 confirmed in the main checkout (`tools/oracle/node_modules/@cornerstonejs/tools/package.json:3`, `core/package.json:3`).

Verdict: not ready to approve. The architecture is right, and it applies Q1 to Q4 and the pass-1 review in substance. Every hand computation in AC1 to AC5, AC7 and AC10 to AC11 checks out by hand, and so does every nearest-index value. Six findings block approval: two fixture rows that cannot fail, one set of wrong offset values, an AC6 cap row that misses the off-by-one, the OQ2 ruling missing from the documents, and slice check lists that do not mirror the gate arms.

Citations sampled: 74, every one in "Approach as slices" included. All hold except the nitpicks below. The claims about F-088 (`crosshair.ts:18-31`, `:38-67`, `index.ts:351`), F-209 and F-283's grammar (`examples/folder-viewer/src/link.rs:11-29`, `d87c99b4`, `reason_of` at `:306-312`, `answer` at `:267-275`) and `HeldPlane::index_through_point` (`crates/ocelli-volume/src/sync.rs:41-69`) are true. The exception is N5.

Rounding rule against cornerstone. cornerstone 5.8.2 does no rounding at all. It moves the focal point by the continuous signed distance (`ReferenceCursors.js:297-306`), so its plane passes through the point. F-203 holds a named plane at a whole index (`ortho.rs:379-383`, `volume.rs:2804-2806`). On that grid, nearest-with-ties-up is the best rule available. It keeps the residual within half a spacing, it matches the tie direction of cornerstone's stack walk (`getClosestStackImageIndexForPoint.js:35`, `:47`), and it avoids both `f64::round` at -0.5 and `(f + 0.5).floor()` at 0.49999999999999994. Every listed value is right: 0.49999999999999994 gives 0, 0.5 gives 1, -0.5 gives 0 and 2.5 gives 3. `f - f.floor()` is exact for every finite `f64`, so the comparison against 0.5 is exact too. The rule is as good as cornerstone allows on a whole-index grid, with one exception at the upper volume edge (S2).

## Defects

### D1. AC8's dead-zone rows cannot detect a missing or shrunken dead zone

Plan line 826 (AC8) and line 866 (slice A's mutation list).

Evidence, worked by hand from the plan's own sagittal hold: `i = 2`, spacing 0.5, `f = 2 + 2(x - 1)`. The only row inside the dead zone is x 0.75, with offset -0.25 and `f = 1.5`. With the dead zone deleted, `nearest_index(1.5)` is 2, which equals the held index, so the answer is still `Kept` and the row stays green. The same holds when `DEAD_ZONE_MM` is mutated to 0.25 or lower. No AC9, AC10 or AC11 row has an offset below 0.5 mm with a different whole index nearby. The x 0.5 row catches `<=` but not a deletion. The dead zone only changes the answer when the spacing is below 1 mm and `|offset| / spacing` is above 0.5, and no row has both. The current-tree review's S5 asked for dead-zone rows "signed both ways". Every dead-zone row here has a negative offset.

Amendment, add to AC8 after the x 0.5 row:

> x 0.625: offset -0.375, inside the dead zone, `Kept`. Without the dead zone `f = 1.25` names `Moved(1)`. x 1.375: offset 0.375, `Kept`. Without the dead zone `f = 2.75` names `Moved(3)`. x 1.5: offset exactly 0.5, not in the dead zone, `f = 3`, `Moved(3)`.

Add "the dead zone deleted, or `DEAD_ZONE_MM` set to 0.25" to the wrong-implementation column and to slice A's mutation list.

### D2. AC8 states the wrong sign for two offsets

Plan line 826.

AC8 defines the offset as `x - 1`. It then writes "x 0.75: offset 0.25" and "x 0.5: offset exactly 0.5". By its own definition, and by `index_through_point`'s dot product against the hold normal `(1,0,0)` (`sync.rs:61-63`), those offsets are -0.25 and -0.5. The verdicts do not change, because the rule takes `offset.abs()`. But a fixture comment copied from these values asserts the wrong signed quantity. AC9's "draws at distance 0.25" after AC8's x 0.25 move is signed -0.25 for the same reason: the point is at x 0.25 and the moved plane is at x 0.5.

Amendment: "x 0.75: offset -0.25", "x 0.5: offset exactly -0.5", and in AC9 "draws at signed distance -0.25, absolute 0.25".

### D3. AC9 claims to reject a threshold read against the old plane, but no row can see one

Plan line 827 (AC9), with lines 587-597 and 1060-1061 (the record's contents).

Evidence: AC9's only after-move row is AC8's x 0.25 point. Its distance is 0.25 mm against the moved plane and 0.75 mm against the held one, and both are drawn. The answer record carries page positions, refusal names and indexes, and no distance (line 1061). So a host row asserting the record cannot tell the two implementations apart.

Amendment, add to AC9:

> Axial held at `k = 0` (z 0), point `(0.5, 1.5, 6)`: offset 6, `f = 3`, `Moved(3)`. Against the moved plane (z 6) the distance is 0, so the point is drawn at page `(1.5, 3.5)`. Against the held plane it would be 6, `threshold`.

This row discriminates through the record alone.

### D4. The OQ2 ruling is not carried into the documents

Plan lines 1140-1146 (user-facing documentation), 838 (AC20) and 1157-1163 (Open question 2).

The OQ2 ruling (line 1238) says the More page states the glyph style difference against cornerstone3D 5.8.2. The More row's list at line 1140 names the toggle, the default, the availability, the refusals, the oblique gap and the remote cut, but not the glyph. AC20 lists the same items, so the documents can pass without it. Open question 2 still reads as an open recommendation with "Decision owner: lead".

Amendment: add "and the full-span lines in place of cornerstone3D 5.8.2's four-arm cursor, a style difference" to the More row sentence at line 1142 and to AC20's trigger. AC20's rejected column gains "the glyph difference left unstated". Mark Open questions 1 to 3 "Resolved by OQ1 to OQ3 of 2026-11-29".

### D5. Slice check lists do not mirror the gate arms they touch

Plan lines 894-910 (slice D), 920-934 (slices E1 and E2).

Evidence (`bin/ocelli.sh gate --list` and the arms):
- The `wasm` arm (`bin/ocelli.sh:482-505`) lints the volume module on wasm32: `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings`. That is the only lint that sees the new `wasm_bindgen` attributes taking `&str` and `&[u32]`. Slice D does not run it.
- The same arm runs `python3 scripts/pin_and_size_check.py --with-size` and `python3 -B -m unittest discover -s scripts/tests -p test_pin_and_size_check.py`. The unittest file pins `VOLUME_EXPORTS` (`scripts/tests/test_pin_and_size_check.py:1444-1475`). Slice D runs the script without `--with-size` and skips the unittest, but its own step claims to check the size against the record.
- The `lint` arm is `npm run lint`, which is `eslint .` (`package.json:14`). It covers `volume-worker.js`, `volume-worker.test.ts`, `page-cursor.test.ts` and the new runner. No slice runs it.
- The `types` arm covers `volume-worker.test.ts`. Slice D does not run `npx tsc --build --force`.
- The `gpu` arm runs the volume module's ignored GPU rows (`bin/ocelli.sh:693-703`) over the file slice D edits. Slice D does not name it, not even as a GPU-host step.

Amendment, slice D's checks add: the wasm32 volume-worker clippy line, `python3 scripts/pin_and_size_check.py --with-size` and its unittest, `bin/ocelli.sh gate bindgen`, `npm run lint`, `npx tsc --build --force`, and `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib -- --ignored --test-threads=1` on a GPU host. If no GPU host is available, the handoff records the row as unavailable. Slices E1, E2 and F add `npm run lint`.

### D6. AC6's cap row does not catch an off-by-one at the cap

Plan line 824 (AC6) and line 889-890 (slice C).

AC6 says a body over `CURSOR_BODY_CAP` is refused and "one byte under is parsed". A `>=` in place of `>` at the header arm refuses a body of exactly the cap, but passes "over" and "one under", so AC6 stays green. Slice C's list says "at the cap and one byte over", which is the right pair, but AC6 does not say it.

Amendment, AC6: "A body of exactly `CURSOR_BODY_CAP` bytes is parsed, and one of `CURSOR_BODY_CAP + 1` is refused from its declared length before any body byte is read." Add "`>=` at the cap" to the rejected column.

## Smells

### S1. The MPR commit rule names a match the replies cannot make

Plan lines 587-589, 657-660 and 684-693.

The plan applies an MPR answer only against "the echoed stamp". It also defers a moved target's draw until "the MPR target's matching facts reply accepted". The facts reply carries no stamp, mode or index (`volume-worker.js:102-104`), and `volumeSendPlane` captures only the generation (`page.html:15944-15953`). The page sets `vp.mprIndex` when it sends (`showIndex`, `page.html:6642-6646`), not when the plane lands. So the plan never says which page value the echoed stamp is compared against, or how a facts reply is matched to the cursor's move. It also does not say where the cursor message sits in `volumeFlush` relative to the plane messages, and that order decides which held plane the worker answers on.

Amendment: "The page records the mode and index each plane message carried in `volumeSendPlane`'s closure, and on an accepted facts reply stores them as `vp.mprShownStamp`. An MPR answer applies only when its echoed stamp equals `vp.mprShownStamp`. A moved target draws when a facts reply lands whose recorded index is the move's. The cursor message is sent after the frame's plane messages in `volumeFlush`." Name the edited F-203 functions in E2's write set (S6).

### S2. The rounding rule is asymmetric at the two volume edges

Plan lines 382-396 (Scope item 1) and 826 (AC8).

`f = -0.5` moves to 0, but `f = extent - 0.5` names `edge` and keeps the plane. At x 1.75 in AC8, slice 3 is 0.25 mm away and the held slice 2 is 0.75 mm away. The plane stays at 2, where cornerstone would move onto the point (`ReferenceCursors.js:304-306`). The plan's own in-plane rule includes both edges (lines 509-510 and 583-584). Q4 asks for a stated rule and rows at each boundary, and the plan has both. But the asymmetry itself is not stated.

Amendment: either admit `f` in `[-0.5, extent - 0.5]` and name `extent - 1` at the upper tie, with x 1.75 becoming `Moved(3)`, or state in Scope item 1: "On the upper face, `f = extent - 0.5`, the tie names `extent` and refuses `edge`. On the lower face, `f = -0.5` names 0. This follows from ties-up, and is accepted." The lead picks one.

### S3. The worker's `+ 0.5` is a second home of a rule that says it has one

Plan lines 583-585 and 745-751.

`examples/folder-viewer/src/value.rs:46-48` says "`index = page - 0.5` on both axes, here and nowhere else". The design pass 1 ruling (line 1206-1208) puts the half pixel "through the existing `ImagePoint` and `PAGE_PIXEL_CENTRE` route". The worker adds its own `+ 0.5` in `ocelli-wasm`, and `PAGE_PIXEL_CENTRE` is private to the example crate.

Amendment: name the constant's one home. One option is moving it to a crate both `ocelli-wasm` and the example reach, with `value.rs` re-reading it. The other is stating the second copy as a lead-acknowledged exception and amending `value.rs`'s comment in slice D's write set.

### S4. Q1 rules "a new export", and the plan adds two

Plan lines 531-547 and 1056-1057, against the ruling at line 1229.

Both exports call one worker method. One export with a source discriminator would match the ruling as written.

Amendment: either merge them into one `volume_cursor` export, or state why two are needed and get the lead to confirm the count, because AC22 pins it ("grown by exactly the two names").

### S5. The Start ruling is not applied in the body

Plan lines 984-990.

The body still says "whether F-252's implementation may begin before F-203's `/complete-feature` is the coordinator's call, and nothing in this plan assumes it." The Start ruling (line 1240) settles this: F-203 is code-complete and the slices may start in dependency order.

Amendment: replace the sentence with "By the Start ruling of 2026-11-29, F-203 is code-complete under the operator's gating, and the slices start in the order of 'Approach as slices'."

### S6. The page write set does not name the existing functions E1 and E2 edit

Plan lines 623-697 and 999-1011.

The plan lists the new page symbols but not the existing ones it must change:
- `onPointerMove`, which F-283's plan also names.
- `volumeFlush`, plus `volumeSendPlane` or `volumePlaneReply` for the deferred draw.
- `volumeTrap`, for the busy clear in the state table at line 771.
- `volumeSetMode` (`page.html:15540`), for "cleared when the cell enters or leaves an MPR mode".
- The toolbar markup at `:962-964`, the tooltip table at `:1385`, the cell template at `:1020` and the CSS block near `:465`.

F-253 and F-254 depend on F-203 and will edit the same MPR functions. Without the list, the coordinator cannot order E1 and E2 against them.

Amendment: add a per-slice page write list naming each existing function and markup block, with `onPointerMove` marked as shared with F-283, and the `volume*` functions as shared with F-253 and F-254.

### S7. The estimate's sum does not give 4w

Plan lines 946-960.

The per-slice ranges sum to 21 to 25 working days, about 23 at the midpoints. That is 4.6 weeks of effort, not "about 22, so 4w". The parallel critical path is A, B, C, E1, E2, F, about 19 days with D beside B and C. That would support 4w, but the plan does not say that is the basis.

Amendment: "About 23 working days of effort. With D in parallel to B and C, the critical path is about 19 days, so 4w calendar, with E2 the most likely to run over." The other option is to raise the estimate to 5w.

### S8. Rows without values, and one refusal with no home

Plan lines 821 (AC3 row 3), 823 (AC5) and 476-478 (Scope item 3).

AC3 row 3 and AC5's zero-spacing row name no stack, point or expected index. AC5 also requires a zero spacing on "either plane" to be `degenerate`. The source plane is converted by the route through `index_to_world`, which substitutes 1.0 for a zero spacing (`image_plane.rs:205-217`), and Scope item 3 gives the route no spacing check.

Amendment: state each row's values. For example, AC3 row 3 could use z 0, `None`, 20 with point z 10. Indexes 0 and 2 tie at 10 mm, so ties-up names 2, and a `None` read as distance 0 would name 1. Add to Scope item 3: "A source plane with a zero spacing on either axis answers every target `degenerate`, checked as `reference_segment` checks (`link.rs:121-124`)." Move that row to the route tests.

## Nitpicks

- N1. Line 527: the header-time arm at `serve.rs:3953-3959` is in `read_request_charged` (`serve.rs:3839`), not `parse_header` (`serve.rs:4965`).
- N2. Line 488: `FLOAT_FIELD_CHARS` is at `examples/folder-viewer/src/link.rs:47-50`, not `:44-47`. Line 482: `/link`'s target line is `link.rs:16`, not `:15`.
- N3. Line 824: the `exchange` harness is defined at `tests/preview.rs:1617`. Line 4664 is one of its calls.
- N4. Line 1082: "A headless run resolves tier C" is `subjects.json:281` (the note), not `:275`.
- N5. Lines 389-390: `sync.rs:57-63` is inline code in `index_through_point`, not a private helper that "already computes it". Slice A extracts the helper, as line 856 says, so say "extracted from".
- N6. Line 501 and AC6: `String(-0)` is `"0"`, so a `-0.0` coordinate does not come back with the same bits. Say "the same value" or exclude signed zero.
- N7. Line 348: `nearest_index` returns `f64` and `Moved` carries `u32`. Name the conversion and its justification, because section 27.3 asks a human to check every `as` cast.
- N8. Line 901: the volume-worker test and clippy lines are `bin/ocelli.sh:190-191`. Line 924: the trap builds end at `:364`.

## Checks that passed

- Tier answers are declared for A, B and C (lines 1070-1083). The MPR step inherits F-203's rows (`F-203-design.md:1396-1418`, verified).
- No pixel crosses the boundary. Between the two Rust sides only a patient point and the UID text travel. The page arithmetic is limited to `imageToClient` and the new `volumePlaneClient` layout inverse.
- `wasm-bindgen` stays in `ocelli-wasm`, and there is no `unsafe`.
- The volume size rule is stated against `ci/wasm-volume-size.json` (4,364,767 bytes, ceiling 4,583,005), with no predicted byte count. The number-field length and the body cap are measured, not guessed.
- Pass-1 review: D1 to D11, S1 to S4, S6 to S10 and N1 to N7 are applied. S5 is applied in part (D1 here). S11 is applied in part (D5 here).
- Lead rulings: Q1 is applied except for the export count (S4). Q2 and Q3 are applied. Q4 is applied, with D1 and D2 here. OQ1 and OQ3 are applied. OQ2 is not (D4), and Start is not (S5).
