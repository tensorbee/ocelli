# F-252 design review, pass 1

- Plan: `.claude/plans/F-252-design.md`, 439 lines
- sha256: `2bf616e524df30a8a1f2f587fb69d6c085ff4cf7d4a2065e551e80fd795cc024`
- Tree: sprint/s49 at 410a747f, read only
- Reviewer: independent adversarial design review, pass 1
- Binding: the plan's "Lead rulings on the open questions, 2026-11-23" and F-203's two lead ruling sections. Question 5 is held for the operator and is not a finding.

Hand computation follows PS3.3 C.7.6.2.1.1 Equation C.7.6.2.1-1. Pixel Spacing element 0 is the row spacing and scales the column cosine Y, element 1 is the column spacing and scales the row cosine X. `ImagePlane::index_to_world` does exactly that (`crates/ocelli-pixel/src/image_plane.rs:218-219`).

## Findings

### D1 Defect. Lead rulings 1 to 4 are not carried into the body

Plan lines 86-100, 216, 400-418.

Evidence: line 100 says "No tolerance and no new deviation is introduced by this story", which ruling 2 contradicts. Lines 89-99 still present the four decisions as the plan's own open picks. The consumer map row at line 216 says "Open question 4 decides whether an MPR plane is a cursor target in S49 ... or a stack-only cursor", which ruling 4 and F-203's ruling 2 ("F-252 builds its cursor on these cells") have settled. Open questions 1 to 4 at lines 402-418 still read as open with "F-252 stays draft on this point".

Fix: rewrite lines 86-100, the line 216 row and open questions 1 to 4 to state the ruled answers, mark questions 1 to 4 resolved with the ruling date, and leave only question 5 open.

### D2 Defect. Ruling 2's slab tolerance has no provider, no rule and no acceptance row

Plan lines 100, 256, 406-408, 426-428.

Evidence: the plan defines no distance-to-plane rule. AC1's source point `(3.2, 0.8, 10.0)` is 3.2 mm off the sagittal target plane x = 6.4, so whether AC1's target shows a cursor at all is undefined. No provider in the tree states a stack slab tolerance: `ocelli_viewport::link` (`link.rs:27-31`) has only `COPLANAR_DOT` and `PLANE_EPSILON`, and `HeldPlane` (`crates/ocelli-volume/src/sync.rs:13-23`) has a spacing but no tolerance. cornerstone3D 5.8.2 `ReferenceCursors` shows the cursor only when `planeDistanceToPoint < displayThreshold`, default `displayThreshold: 5` (`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/ReferenceCursors.js:20,274-275`).

Fix: name the Rust function that states the tolerance and the rule it uses, derived from geometry rather than a number the plan picks (for a stack, a rule over the actual projected IPP gaps beside the shown slice, for an MPR cell whatever F-203's plane provider states), cite it by line, and state how it relates to cornerstone's 5 mm. Add an acceptance row with one point inside and one outside the tolerance, and state AC1's expected visibility.

### D3 Defect. Ruling 3's differences from cornerstone are not stated, and whether a target scrolls is undecided

Plan lines 82-100, 225-233, 257-258.

Evidence: `ReferenceCursors` defaults `positionSync: true` (`ReferenceCursors.js:21`) and on every render moves a stack viewport to `getClosestStackImageIndexForPoint` and a volume viewport's focal point onto the cursor (`ReferenceCursors.js:136-137,277-310`, `core/dist/esm/utilities/getClosestStackImageIndexForPoint.js:9-56`, nearest by plane distance with a walk from the current index). AC2 and AC3 say "the cursor answer names the target slice", which implies scrolling, but the state table has no row in which a target changes slice, and line 205 says linked scroll is not modified. Nothing in "What the specification does not cover" names the positionSync default, the 5 mm threshold or the image-bounds hide as differences.

Fix: decide whether a target moves to the named slice. If it does, add the state row, its interaction with linked scroll on and off, and the stale-reply case. If it does not, say what AC2 and AC3 name a slice for. Then list each difference from `ReferenceCursors` 5.8.2 with its line citation in "What the specification does not cover", as ruling 3 requires.

### D4 Defect. Ruling 4's MPR cells have no wire, provider or acceptance path

Plan lines 136-182, 214-216, 260, 433-437.

Evidence: `project_point` takes `&ImagePlane`, and the grammar takes plane tokens, which come only from `/file` (`page.html:1669-1671`, `examples/folder-viewer/src/link.rs:62-99`). An MPR cell has no such token. F-203's "Lead rulings for design pass 1", Readout, says the patient position in an MPR cell comes from a Rust plane provider beside F-203's route, and F-252 does not name it, call it or say how an MPR cell appears on the `/cursor` wire as source or target. No AC covers F-203's 1 by 3 preset ("Lead rulings on the open questions", ruling 2). The same F-203 ruling makes F-209 links refuse by name in an MPR cell, yet the plan's reproducer starts from "link two viewports" and line 186 applies the reply under the link ticket. If the cursor follows the F-209 link state, it cannot run on an MPR cell.

Fix: name F-203's plane provider by its F-203 section heading, define the MPR source and target forms on the wire (for example a volume id plus plane parameters that Rust resolves), state that the cursor's enable state does not depend on the F-209 link that MPR cells refuse, and add browser ACs on the 1 by 3 preset for MPR source to MPR target, stack to MPR and MPR to stack, plus a control that `/link` still refuses in the MPR cell.

### D5 Defect. The draft wire grammar cannot carry what the arithmetic needs

Plan lines 174-182.

Evidence: in the `/link` grammar `<uid>` is a Frame of Reference UID (`examples/folder-viewer/src/link.rs:19`). `cursor <uid> <col> <row>` therefore carries no source plane, so Rust cannot map the pointer to patient space. `target <cell> <uid> <plane>` carries one plane, so the nearest-slice answer of AC2 and AC3 has no stack to search. Lines 179-181 say "as `/link` already takes the shown index (`link.rs:18`)", but `<shown>` is an index into the target's own list (`link.rs:19-21`), not a pixel coordinate, and line 18 is the `<uid>` sentence.

Fix: `cursor <uid> <plane> <x> <y>` and `target <cell> <uid> <plane> <plane> ...` with the list in stack order as `/link` sends it, a body cap derived like `LINK_BODY_CAP` (`serve.rs:4561-4563`), and drop the false `/link` analogy.

### D6 Defect. `project_point`'s signature and AC1's index disagree with `ImagePlane::index_to_world`

Plan lines 144-151, 256.

Evidence: the signature takes `point: Pt<World>` but line 151 says it applies `source.index_to_world()`, so either the source parameter is unused or the parameter is an index. AC1 maps index `(2, 1, 1)` through `index_to_world` (`image_plane.rs:218-227`). That transform's third column is the unit normal (`image_plane.rs:220,225`). On the slice 1 plane, IPP `(0, 0, 10)`, `(2, 1, 1)` gives `(3.2, 0.8, 11.0)`, and on the slice 0 plane it gives `(3.2, 0.8, 1.0)`. Neither is the plan's `(3.2, 0.8, 10.0)`. That value is F-203's `Volume::voxel_world`, a different provider.

Fix: take `Pt<Index>` with `z` 0 on the chosen source plane, and state AC1 as source plane IPP `(0, 0, 10)`, index `(2, 1, 0)`, world `(0 + 1.6*2, 0 + 0.8*1, 10)` = `(3.2, 0.8, 10.0)`, citing `image_plane.rs` rather than F-203.

### D7 Defect. AC1's rejected-implementation arithmetic is wrong

Plan lines 256, 358.

Evidence, computed by hand. Correct: source world `(3.2, 0.8, 10.0)`, projected `(6.4, 0.8, 10.0)`, target `i = 0.8 / 1.6 = 0.5`, `j = (20 - 10) / 0.8 = 12.5`, so `(0.5, 12.5)` holds and is inside 3 columns by 25 rows. The defect class swaps one function that both planes share. A full swap (row cosine by 0.8, column cosine by 1.6) gives source world `(1.6, 1.6, 10)` and target `i = 1.6 / 0.8 = 2.0`, `j = 10 / 1.6 = 6.25`. Scaling only the column cosine by element 1 gives world `(3.2, 1.6, 10)` and target `i = 1.6 / 1.6 = 1.0`, `j = 10 / 1.6 = 6.25`. The plan's "target i = 1.0, a half-voxel shift" omits the row moving from 12.5 to 6.25, which is the larger error.

Fix: state both wrong outputs, `(2.0, 6.25)` for the swap and `(1.0, 6.25)` for the column-only misscale, and assert both coordinates.

### D8 Defect. AC2 and AC3 do not reject the uniform-spacing implementation they name, and have no provider

Plan lines 257-258, 359-360.

Evidence: AC3's stack z = 0, 3, 6, 9 is uniform, so a uniform spacing taken from the first projected gap (3) or the median gap (3) gives `6 / 3 = 2`, the correct answer. AC2's z = 0, 10, 20 is uniform too. Both only reject reading `SpacingBetweenSlices`. No function in the proposed API picks a slice: `project_point` takes one target plane, and `closest_coplanar` measures IPP-to-IPP distance from a source plane, not from a point (`link.rs:85-93`). A scratch search over four-slice stacks (`search.py` in this directory) found the discriminating shape.

Fix: name a slice-selection function, nearest by plane distance `|n . (p - IPP_k)|` with a stated tie rule checked against `getClosestStackImageIndexForPoint.js:24-55`. Replace AC3 with slices at z = 0, 10, 30, 40, SpacingBetweenSlices 5.0, and cursor z = 30. Nearest by actual position is index 2. The tag gives `30 / 5 = 6`, out of range. The first gap gives `30 / 10 = 3`. The median gap of 10, 20, 10 gives 3. Keep AC2 as the tag control and add a tie case.

### D9 Defect. A zero singleton spacing is not caught by a non-finite check

Plan lines 157-160, 361.

Evidence: `index_to_world` substitutes a spacing of 1.0 for a zero spacing (`image_plane.rs:205-217`), so the inverse is finite and the projection silently returns a millimetre value read as an index. `reference_segment` refuses this with an explicit check (`link.rs:121-124`), which the plan does not reuse.

Fix: refuse `Degenerate` on `spacing.row_mm() <= 0.0 || spacing.column_mm() <= 0.0` before projecting, as `link.rs:121-124` does, and add a one-row target fixture that would go green without the check.

### D10 Defect. The page-coordinate half-pixel shift has no owner

Plan lines 179-182, 219-223, 256.

Evidence: the page's pointer coordinates are edge-origin, 0 to `imageWidth` (`clampedImagePoint`, `page.html:9658-9665`). The viewer converts with `ImagePoint::to_index` and `from_index` and `PAGE_PIXEL_CENTRE = 0.5` (`examples/folder-viewer/src/value.rs:49,67-79`), and `/link` replies in page coordinates through `from_index` (`examples/folder-viewer/src/link.rs:190`). The plan says the page sends indices and the reply is a target index with the first pixel centre 0. Either the page subtracts 0.5 in JavaScript or the shift is lost, which puts the cursor half a pixel off on every target.

Fix: the route takes and returns page coordinates and converts in Rust with `ImagePoint::to_index` and `from_index`, as `/link` does. Add AC1's page-space form: source page point `(2.5, 1.5)` on the slice 1 plane gives target page point `(1.0, 13.0)`.

### D11 Defect. F-088's inside rule tests the viewport, not the target image

Plan lines 92-94, 221-222, 232, 409-411, 429-431.

Evidence: `inside` tests `0 <= x <= width` and `0 <= y <= height` of the viewport in canvas pixels (`packages/core/src/crosshair.ts:18-31`, `docs/lld/public-api.md:361` "spans the viewport width"). Ruling 3 hides the cursor outside the target image. With zoom, pan or letterboxing, a point can be inside the image and outside the viewport, or inside the viewport and outside the image. AC4 also forbids a page-side inside test, so as written the plan has no correct place for the image test.

Fix: the Rust reply refuses a named `outside` per target against the target's Rows and Columns in page coordinates, edges stated, and F-088's functions then only clip to the viewport. Add an AC with a zoomed target in which the two rules differ.

### D12 Defect. The CrosshairsTool citations name slab-handle code

Plan lines 74-80, 371, 407.

Evidence: `CrosshairsTool.js:456` (`let stHandlesCenterWorld = [...this.toolCenter]`) and `:477` (`viewport.worldToCanvas(worldVerticalRefPoint)`) sit in the slab-thickness handle computation, which the plan puts out of scope. The tool centre is drawn into each viewport at `CrosshairsTool.js:378` (`viewport.worldToCanvas(this.toolCenter)`). `ReferenceCursors`, the closer pin for a pointer cursor, is cited only for its class line.

Fix: cite `CrosshairsTool.js:378`, and transcribe `ReferenceCursors.js:17-23,136-137,274-275,277-310` for the behaviour this story mirrors or departs from.

### D13 Defect. F-203 is cited by line, against ruling 4, and one citation is false

Plan lines 196-197, 256, 287, 311, 416, 420.

Evidence: ruling 4 says to cite F-203 by heading because it is being revised in this round. The plan cites `F-203-design.md:211-221`, `:315-318`, `:338-344`, `:406` and `:459-463`. `:459-463` is F-203's open question 2, which F-203's ruling 2 has resolved. `:338-344` says "F-202 and F-245 both touch `page.html` and `serve.rs`", but line 310 cites it for "F-203 and F-251 both touch".

Fix: cite F-203 by section heading and ruling name, drop the stale open question 2 reference, and list the same-sprint writers of `serve.rs` and `page.html` from their own plans, including F-202, F-245, F-203, F-251 and F-253.

### D14 Defect. The allocation citation does not say what the reproducer quotes

Plan line 106.

Evidence: `docs/sprints/allocation.json:2693` is F-203's note ("cursor, slab, volume and fusion slices move explicitly to F-252 ..."). It does not say "every linked viewport shows where the pointer sits in patient space". F-252's own row is at `allocation.json:5529`, and its note reads "F-203 cursor remainder, beyond current reference lines and a local pointer crosshair". Grep of `page.html` finds no pointer crosshair.

Fix: cite F-252's own allocation note, state the expected behaviour as the plan's own sentence, and say that the note's "local pointer crosshair" does not exist in the page.

### D15 Defect. "The six viewer subjects" is a false count

Plan lines 330-331.

Evidence: `tools/bench/subjects.json` has seven `viewer.*` subjects: open, first_image, scroll_rate, window_step, resident_memory, colour_frame and video_playback. F-203's ruling 5 adds more this sprint.

Fix: name the subjects or write "the viewer subjects" without a count.

### S1 Smell. The new browser case is not wired into the gate

Plan lines 260, 308-310, 321.

Evidence: the `viewer-browser` arm lists its suites by name (`bin/ocelli.sh:70`) and runs each by path (`bin/ocelli.sh:336-356`). The write set omits `bin/ocelli.sh`, so `cursor.mjs` would pass locally and never run in `gate --sprint`.

Fix: add `bin/ocelli.sh` to the write set, with both the description at line 70 and the invocation, including the `--browser` variant where its siblings have one.

### S2 Smell. Sharing the `/link` ticket and a per-viewport handler would race

Plan lines 184-191, 229-233, 261.

Evidence: `linkState` holds one `busy`, `want` and `ticket` for `/link` (`page.html:1674`). Reusing it lets a cursor reply discard a link reply and the reverse, and one in-flight request starves the other route. The page has one `pointermove` listener (`page.html:4443`, `onPointerMove` at `:9069`), and per-frame batching is per feature (`schedulePreview`, `page.html:9406-9411`). The comment at `:1133-1134` is F-263's draft preview, not a batch the cursor can ride. AC6 covers a target series change but not a target slice scroll or pan while a reply is in flight.

Fix: a separate cursor state with its own ticket and its own animation-frame slot, entered from `onPointerMove`. Carry each target's plane identity in the ticket and drop a reply whose target plane changed. Add that case to AC6.

### S3 Smell. The normative transcription quotes comments, not the standard, and one quote is spliced

Plan lines 21-27, 46-72.

Evidence: PS3.3 C.7.6.2.1.1 and 10.7.1.3 are given as code comments (`image_plane.rs:197-202`, `link.rs:9-10`), which CLAUDE.md section 27.3 says not to check against. The block attributed to `crates/ocelli-volume/src/lib.rs:6-7` and `docs/lld/volumes.md:5-8` is the LLD's text, and `lib.rs:5-8` words it differently. The HLD section 26 block is labelled "lines 20 to 30" but leaves out the "One queue.submit() per frame" bullet at line 22.

Fix: transcribe Equation C.7.6.2.1-1 and the Pixel Spacing and Spacing Between Slices definitions from PS3.3 themselves, attribute each quote to the one file it comes from, and quote line ranges in full or mark the omission.

### N1 Nitpick. Template and offset details

Plan lines 191, 238-250, 260, 264.

Evidence: "Ownership, commit and recovery" is prose, and the template asks for its table. `link.mjs:12` and `:14-16` are about two lines off (`.ref-lines` is at line 10, `OCELLI_PORT=0` at 12-14). AC9 says the tier answer is "observed once in the browser case" without naming which tier that run resolves or how the other two are established.

Fix: use the table, correct the offsets, and name the tier the browser run resolves and the attribute-only argument for the other two.

## Citations verified true

`link.rs:9-10,18,28,40-42,51-59,72,77-84,103-104,113`, `image_plane.rs:180-190,182-184,204,218-227`, `serve.rs:599-617,617,2292,4561`, `crosshair.ts:18-31,38,54,57`, `index.ts:340`, `page.html:7,888,1271,1412,1670,1673,4306,8702`, `more.html:160`, `use.html:844`, `viewport.md:331-336`, `public-api.md:361`, `feature-availability.md:40-41`, `B-parity-surface.md:24`, `23-performance-rules.md:26`, `05-rendering.md:20`, `13-core-types.md:26`, `BACKLOG.md:279,358,430,440,441`, `ReferenceCursors.js:14`, `tests/preview.rs` and `tests/browser/window-link.mjs` exist. A grep of `docs/hld/` for crosshair, reference cursor and linked cursor returns nothing, so the "HLD names no linked-cursor feature" claim holds. The tier rows are present for all three tiers.

## Counts

Defects 15, smells 3, nitpicks 1.

## Verdict

Not ready. The lead rulings are not yet in the body. The wire grammar cannot carry a source plane, a target stack or an MPR cell. Two fixtures carry wrong or non-discriminating expected values, and the half-pixel and image-bounds rules have no owner. Revise and re-review.
