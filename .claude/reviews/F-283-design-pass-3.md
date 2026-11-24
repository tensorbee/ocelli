# F-283 design review, pass 3

- Plan: `.claude/plans/F-283-design.md`, 913 lines, read whole
- sha256: `78417d5ec6765eec339e819f5c373e8b34f824b36aea6c9ae613330189a8cc65` (shasum -a 256)
- Pass 2: `.claude/reviews/F-283-design-pass-2.md`, 220 lines, read whole
- Tree: branch `sprint/s49`, HEAD `6ce0bc87`. `examples/folder-viewer/src/page.html` is 13,650 lines on HEAD, one more than pass 2's 13,649, because `c1e182a1` (F-242) inserted one line at 7137. Page citations were checked against both HEAD and the pass 2 tree `7c458349` (`git show 7c458349:examples/folder-viewer/src/page.html`)
- Reference: `tools/oracle/node_modules/@cornerstonejs/tools` 5.8.2 (package.json), `dist/esm`
- Binding: every Lead rulings section, including the pass 2 rulings at plan 892-913
- F-203 line-number citations were not verified, per the caller's note that F-203's plan is being rewritten
- Reviewer: independent adversarial design review, read only

## Pass 2 disposition

| Pass 2 | Status | Evidence |
|--------|--------|----------|
| ND1 rotation formula | Closed | Plan 136, 484 and 561 write `((Math.round(r - a) % 360) + 360) % 360` with a counter-clockwise positive (129-131). node: `atan(100/173)` is 30.0294 degrees, so r - a = -30 and the result is 330, which AC1 (535) asserts |
| ND2 lens floor rule | Closed | Plan 239-243 and 260-272 use `floor(page x)` and `floor(page y)`, citing value.rs 45-49 (`PAGE_PIXEL_CENTRE` at value.rs 49) and the readout at page.html 9751-9752 (pass 2 tree). Recomputed below, every row matches |
| ND3 cut segment space | Closed | AC3 (537) and Tests (761) give the index segment and the page segment separately. Recomputed below |
| ND4 self pair | Reopened | The self pair is skipped (336-339), `LINK_TARGETS = CELLS` (380) and the applyLink change is named (345-348). But the cut sources are described the wrong way round and the page has no rule for entries a target did not ask for. See P3-D1 and P3-D2 |
| ND5 per-image identity | Closed | Body-order attribution at 313-316 and 343-345. The page holds the image when it builds each line (page.html 13410 and 13421-13423 on the pass 2 tree) |
| ND6 scroll from several active-cell lines | Closed | One `ref` source (329-331), index applied only from it (349-352), row 496 and AC4 (538). The ruling's "cut and grid pairs send scroll 0" is not met, filed separately as P3-D3 |
| ND7 cap arithmetic | Closed | node: `6+1+4+1+10+1+64+1+296+1 = 385`, `65536*385 + 9*23724049 = 238747801`, below `BODY_CAP = 1024*1024*1024` (serve.rs 45). The plan names the expression (367-371) |
| ND8 lens on MPR | Closed | Pass 2 ruling carried at 217-222, 487, AC14 (548) and the tier rows 745-753. Its F-203 citations are by line number, see P3-S1 |
| ND9 lens selection | Reopened | A separate `#toggle-lens` is named (197-200), but whether the button click or a later click in the cell places the lens is contradictory. See P3-D6 |
| ND10 cut drag and double click | Closed | Gaps at 289-293, 429-432 and 775-779, the More row at 806-811. SliceIntersectionTool.js 43 is `jumpToIntersectionOnDoubleClick: false` and 181-203 is `doubleClickCallback` (read at the pin) |
| NS1 private physical_bounds | Closed | Plan 151-158 and 470 go through `fit` and `scale`. view.rs 184 `pub fn fit`, 197-200 `scale`, 386 private `fn physical_bounds`. The page equals the Rust scale times the least spacing, because page bounds are millimetres over the least spacing |
| NS2 Cobb write set | Closed | Per-item field in sr.ts with sr.ts and mark-documents.mjs in the write set (395-400, 679-686), the compatibility claim at 451-454. The public-type consequence is P3-S3 |
| NS3 count refusal | Closed | `countLinkSources` (363-366), AC4 drives it with 65537 (538) |
| NS4 cut lines on the hidden layer | Reopened | New nodes and a two-node hide while slice intersection holds (301-305), but every other existing hide still hides the whole layer. See P3-D4 |
| NS5 F-203 dependency | Closed | Plan 662-665 and AC14's owner column (548) |
| NS6 lens in tile mode | Closed | Plan 217-222, 492-493, AC16 (550) |
| NS7 scale 1 survives layout | Closed | Plan 245-252. Pass 2 tree 7711-7712 is the fit reset and 8982 writes `vp.zoomMode = "free"` inside the cited 8981-8983 |
| NS8 MPR as a source | Closed | Plan 298-301, 489, AC15 (549). The same gap for a remote-owned cell is part of P3-D5 |
| NN1, NN2 F-203 citations | Closed in substance, carried as P3-S1 | Rewritten to new F-203 line numbers, which are now unstable |
| NN3 default factor | Closed | Plan 205-207, AdvancedMagnifyTool.js 38 `zoomFactor: 3` |
| NN4 direction word | Closed | Plan 273 says "up" |
| NN5 page help text | Closed | Plan 819-821 |

## The grammar written out

Layout 2 by 2, cells 0 to 3, active cell 0 axial, cell 1 sagittal, cell 2 coronal, cell 3 a fourth series, one Frame of Reference.

### Default state, showReference on, slice intersection on in the active cell 0, links.scroll off

What the plan's own geometry needs (cell 0 is the target, the other cells are the cutting sources):

```text
source 0 ref <for> <token of cell 0's displayed image>
source 1 cut <for> <token of cell 1's displayed image>
source 2 cut <for> <token of cell 2's displayed image>
source 3 cut <for> <token of cell 3's displayed image>
target 0 <shown0> 0 <cell 0's list>
target 1 <shown1> 0 <cell 1's list>
target 2 <shown2> 0 <cell 2's list>
target 3 <shown3> 0 <cell 3's list>
```

Reply, in body order, self pairs skipped:

```text
{"sources":[
 {"cell":0,"purpose":"ref","uid":"<for>","targets":[{"cell":1,...},{"cell":2,...},{"cell":3,...}]},
 {"cell":1,"purpose":"cut","uid":"<for>","targets":[{"cell":0,...},{"cell":2,...},{"cell":3,...}]},
 {"cell":2,"purpose":"cut","uid":"<for>","targets":[{"cell":0,...},{"cell":1,...},{"cell":3,...}]},
 {"cell":3,"purpose":"cut","uid":"<for>","targets":[{"cell":0,...},{"cell":1,...},{"cell":2,...}]}]}
```

The page needs the three `ref` entries for cells 1 to 3 and the three `cut` entries for cell 0. The other six `cut` entries are for cells that hold no toggle (P3-D2). The plan's literal "one `source` line marked `cut` per toggled viewport" (283-285, 494, 537) gives instead `source 0 cut <token of cell 0>`, which is self-skipped at target 0 and pairs only with cells 1 to 3, so cell 0 draws no cut (P3-D1).

### Overlay grid on in cell 1 (not active), links.scroll on, showReference on

```text
source 0 ref  <for> <token of cell 0's displayed image>
source 0 grid <for> <token of cell 0's image 0>   ... one per image of cell 0's series
source 2 grid <for> <token of cell 2's image 0>   ... one per image of cell 2's series
source 3 grid <for> <token of cell 3's image 0>   ... one per image of cell 3's series
target 1 <shown1> 1 <cell 1's list>
target 2 <shown2> 1 <cell 2's list>
target 3 <shown3> 1 <cell 3's list>
```

No target 0, since the active cell holds no toggle (345-348). A `ref` line is present, so the "all cut or grid sends scroll 0" rule (352-354) does not apply and every target line carries scroll 1. The server then runs `closest_coplanar` for every grid pair (link.rs 181-187), and each grid source pairs with every target except its own cell, so grid answers are also returned for cells 2 and 3, which hold no grid (P3-D2, P3-D3, P3-S2). Cell 1 follows only the `ref` entry's index, as row 496 says.

### Caps as named-constant expressions

- `TOKEN_MAX_CHARS = TOKEN_FLOATS * FLOAT_FIELD_CHARS + TOKEN_COUNTS * COUNT_FIELD_CHARS + (TOKEN_FLOATS + TOKEN_COUNTS - 1) = 11*24 + 2*10 + 12 = 296` (link.rs 46-48)
- `LINK_SOURCE_LINE_MAX = SOURCE_WORD.len() + 1 + LINK_PURPOSE_MAX_CHARS + 1 + COUNT_FIELD_CHARS + 1 + UID_MAX_CHARS + 1 + TOKEN_MAX_CHARS + 1 = 6+1+4+1+10+1+64+1+296+1 = 385` (today's form at serve.rs 4548 is 6+1+64+1+296+1 = 369)
- `LINK_IMAGE_MAX = 1 + UID_MAX_CHARS + 1 + TOKEN_MAX_CHARS = 362`
- `LINK_TARGET_LINE_MAX = TARGET_WORD.len() + 1 + digits(CELLS - 1) + 1 + digits(FRAME_LIST_CAP - 1) + 1 + 1 + FRAME_LIST_CAP * LINK_IMAGE_MAX + 1 = 6+1+1+1+5+1+1+23724032+1 = 23724049`, unchanged because the largest cell stays 8
- `LINK_BODY_CAP = LINK_SOURCES * LINK_SOURCE_LINE_MAX + LINK_TARGETS * LINK_TARGET_LINE_MAX = 65536*385 + 9*23724049 = 25231360 + 213516441 = 238747801 < BODY_CAP = 1073741824`

All match the plan (369-380).

### Fixtures recomputed

Lens, synthetic 128 by 96, Pixel Spacing `0.7\0.5` (synthetic.rs 43), so `greyAspect` gives aspectX 1 and aspectY 1.4 (page.html 5521-5525), scale 1, factor 2, centre (64, 48), centre row `floor(48) = 48`:

- CSS +24: 24 / 2 / 1 = 12, page x 76.0, column 76, `(76-64)^2 = 144` inside `36..=144` (synthetic.rs 84), 700 HU, above `40 - 0.5 + 399/2 = 239`, grey 255. Matches
- CSS +25: page x 76.5, column 76, grey 255. Matches
- CSS +26 to +52: page x 77.0 to 90.0, columns 77 to 90, lung at (82, 48) with rx 8 ry 12 (`25*144 <= 9216` at 77, `64*144 = 9216` at 90), -800 HU, at or below -160, grey 0. Matches
- 30 degrees, CSS (24, 0): `clientToImage` rotates by `-vp.rotation` (pass 2 tree 9667-9682), so `x = 64 + 12 cos(-30) = 74.39230484541326`, `y = 48 + 12 sin(-30) / 1.4 = 43.714285714285715`, cell (74, 43). Matches
- Vertical CSS +33.6: 16.8 / 1.4 = 12, row 60, column 64, distance 144, ring. Matches

Slice intersection, `reference_segment` (crates/ocelli-viewport/src/link.rs 113): sagittal IPP (32, 0, 50), row cosine (0, 1, 0), column cosine (0, 0, -1), 96 columns at 0.5 mm, 128 rows at 0.7 mm. Corners at pixel centres: top left (32, 0, 50), top right (32, 47.5, 50), bottom left (32, 0, -38.9). `top_bottom` is (0, 0, 1), its dot with the axial normal is 1, so the left and right edges are cut: (32, 0, 0) and (32, 47.5, 0). Target index: x / 0.5 = 64, y / 0.7 = 0 and 67.85714285714286. `ImagePoint::from_index` (value.rs 74) adds 0.5: (64.5, 0.5) to (64.5, 68.35714285714286). Matches AC3 and Tests 761.

## New findings

### P3-D1. Defect. The cut sources are named per toggled viewport, which is the target, not the source

Plan 283-285, 494, 537.

Evidence: item 3 says the toggled viewport "draws the plane cut of every other visible viewport", so the toggled viewport is a target and the other visible viewports are the sources. The same sentence then says "one `source` line marked `cut` per toggled viewport", repeated in row 494 and in AC3's "the body carries one `cut`-marked `source` line per toggled viewport". Written out above, that one line names cell 0's own image, is self-skipped at target 0 (336-339), and pairs only with the cells that do not hold the toggle. An implementation that follows the sentence draws no cut where the toggle is and cuts where it is not, and AC3's body assertion rejects the correct body, which has three `cut` lines for one toggled cell.

Fix: write "one `cut`-marked `source` line per visible viewport other than a toggled one, each cutting viewport sent once however many viewports hold the toggle", in item 3, row 494 and AC3, and make AC3 assert three `cut` lines (sagittal, coronal and the fourth cell) for the one toggled axial cell.

### P3-D2. Defect. Nothing stops a cut or grid entry drawing in a viewport that does not hold the toggle

Plan 338-348, 495, 537-538.

Evidence: every target line pairs with every source line except its own cell's (338-339), and a target line is sent for every shown viewport as today (page.html 13414-13424 pass 2 tree), so a `cut` or `grid` source is answered for every target, toggled or not. Written out above, six of the nine `cut` entries in the default case are for cells holding no toggle. The plan names the active-cell filter only (345-348), not a filter by toggle, and rows 494 and 495 say lines are drawn "per reply". The pass 2 fix asked that the page "draws and applies only the pairs it asked for", which the purpose mark alone does not do. No AC row rejects grid or cut lines in a viewport without the toggle.

Fix: state in item 5 and in Approach 3 that the page draws a `cut` entry only on a target whose `vp.sliceInter` holds, a `grid` entry only on a target whose `vp.overlayGrid` holds, and a `ref` entry only while `showReference` holds and the target does not hold slice intersection. Add to AC3 and AC4's rejected column "a cut or grid line drawn in a viewport that does not hold its toggle", observed on cell 2 in the default body above. Optionally add a per-target wanted-purpose field to the target line so the server does not answer those pairs, and recompute `LINK_TARGET_LINE_MAX` if it is added.

### P3-D3. Defect. Cut and grid pairs still compute a scroll index in any body that carries the `ref` line

Plan 349-354, ruling 904-909.

Evidence: the pass 2 ruling says "cut and grid pairs send scroll 0". The scroll flag is a field of the target line (link.rs 266-270), not of the pair, and `answer` runs `closest_coplanar` whenever `target.scroll` holds (link.rs 181-187). The plan sends scroll 0 only when every source is `cut` or `grid` (352-354). Written out above, any body with links.scroll on carries a `ref` line, so every grid pair of the overlay-grid case and every cut pair computes and returns an index the page then discards. The page-side filter keeps the picture right, but the ruling is not carried, and the reply carries non-null indices on cut and grid entries that the Rust case cannot reject.

Fix: gate the index in `answer` on the source purpose, `target.scroll && purpose == ref`, so a `cut` or `grid` entry always answers `"index":null`, and add the Rust case "a `grid` source against a coplanar target with scroll 1 answers index null". The 352-354 sentence can then go.

### P3-D4. Defect. Every existing hide of a reference line hides the cut and grid nodes with it

Plan 301-305, 472, 494, 620-624.

Evidence: the cut and grid lines are new nodes in `.ref-lines`, and only the two `vp.dom.refLines` nodes are to be hidden while slice intersection holds. But the existing paths hide the whole layer by `vp.dom.refs.style.display = "none"`: `makeLineNodes` at creation (pass 2 tree 13499), `clearLine` (13522), which `drawLine` calls whenever the `ref` answer has no line or `showReference` is off, `linkRequest` for a series past `FRAME_LIST_CAP`, and `clearAllLines`, which `setReference(false)` calls (HEAD 13358-13364). So with overlay grid on in T and showReference on, a `ref` pair that answers `parallel` (T coplanar with the active cell) hides T's grid lines, and switching Reference lines off hides every cut and grid line while the toggles still hold. The plan changes only the slice intersection case.

Fix: say `drawLine` and `clearLine` set the display of the two `vp.dom.refLines` nodes only, the layer's own display holds while any cut, grid or reference node is visible, `setReference(false)` clears only the reference nodes, and `clearAllLines` on a refused reply clears all three kinds. Add browser rows: overlay grid on in a cell coplanar with the active cell draws its grid, and Reference lines off with slice intersection on keeps the cuts.

### P3-D5. Defect. A remote-owned or imageless active cell drops every cut and grid line

Plan 286-301, 345-354, 436-440.

Evidence: `linkRequest` returns null when the active cell is remote-owned or has no displayed image (HEAD 13404-13411), and `sendLink` then calls `clearAllLines` (HEAD 13438-13439). The plan grows the body but does not change those returns, so selecting a remote-owned cell, or a cell before its first paint, removes the cuts and grids that other local viewports hold, although none of those pairs involve the active cell. The plan also excludes an F-203 MPR cell as a cut or grid source (298-301) but says nothing of a remote-owned cell, whose `displayedImage` is the local image under the remote frame (`linkRequest` already skips such a cell as a target, HEAD 13415), the same plane-nobody-sees case NS8 raised.

Fix: state that `linkRequest` omits only the `ref` line when the active cell is remote-owned or imageless and still builds the cut and grid sources and their targets, and that a remote-owned cell is excluded as a cut or grid source with its reason named in the toggled viewport. Add a browser row: slice intersection on in a local cell, then a remote-owned cell made active, the cuts from the other local cells stay.

### P3-D6. Defect. Whether the button click or a click in the cell places the lens is contradictory

Plan 197-205, 492, 536, 590-594.

Evidence: item 2 and AC2 say "Clicking the lens button places a lens", and 203-205 justify the click not reaching the active tool by "a length tool placed on the same click would also drop a point, so the lens button consumes the click". A click on a toolbar button never reaches a canvas tool, and it has no image point, so it cannot place the lens at the fixture's (64, 48). Row 492 instead has the button "active" and a "Click inside a picture cell" placing the lens. AC2's trigger cannot be performed as written, and nothing says whether the button stays armed after a placement, how many lenses a viewport holds, or how a lens is removed.

Fix: state one mechanism, for example: `#toggle-lens` is a per-viewport `aria-pressed` toggle, pressing it arms the lens, the next primary click inside that viewport's picture places one lens centred at the clicked image point and is consumed before `onPointerDown`'s tool dispatch, a viewport holds at most one lens, and pressing the button again removes it. Rewrite AC2's trigger and item 2 to match row 492, and add "a lens removed only by reload" and "a second lens on a second click" to AC2's rejected column.

### P3-D7. Defect. No control selects the lens factor, so AC2's chosen factor and the factor 2 fixture cannot be driven

Plan 210-216, 244, 536.

Evidence: the factor "comes from the reference's list 1.5 to 5" and is "validated in the lens button's handler", and AC2 asserts a re-render "at the chosen factor" and a refusal of a factor at or below 1. No gesture, menu or key changes a placed lens's factor, and a fresh lens takes 3 (205-207). The mandatory pixel fixture runs at factor 2, which only a selection can produce. The refusal rule also admits values the list does not hold, such as 1.7, while the list's least value 1.5 makes "at or below 1" unreachable through any control. The reference offers the list through a context action (`AdvancedMagnifyToolActions.ShowZoomFactorsList`, AdvancedMagnifyTool.js 26-28).

Fix: name the control, for example a factor `<select>` beside `#toggle-lens` holding the eight listed values, or a wheel over a placed lens stepping through the list, and validate membership in the list rather than a lower bound, refusing any other value with the value named. AC2 drives the control to 2 before the fixture rows and drives the handler with 1.7 for the refusal.

### P3-D8. Defect. The existing Rust link cases are written in the grammar this story replaces

Plan 324-326, 340, 445, 460-463, 762.

Evidence: `examples/folder-viewer/tests/preview.rs` holds about twelve `/link` cases (4646 to 5124, 20 body literals of the form `source <uid> <token>`) and pins replies as `{"targets":[...]}`, for example 4661, 4694, 4757, 4941 and 5098. The grown `parse` reads `source <cell> <purpose> <uid> <token>`, so every one of those bodies is refused, and the reply becomes `{"sources":[...]}`. `link_body_cap_admits_the_largest_body` (4883) builds the old largest body and asserts the old cap. The Compatibility section says "All existing local routes, suites and sentences are untouched" (445) and that the grammar "grows" (460-461), and the Tests table adds new cases "beside the existing ones" (762). None says the existing cases are rewritten, and an implementer who keeps them sees them fail or, worse, keeps an old-form fallback in `parse` that the plan does not define.

Fix: state that the one-source form is no longer accepted, list the existing cases at preview.rs 4646 to 5124 as rewritten to the new grammar with their geometry expectations carried unchanged (each as one `ref` source against the same targets, the reply wrapped in one `sources` entry), and rewrite the largest-body case to 65536 source lines of 385 characters and nine targets at the new cap. Correct 445 so it does not claim the link cases are untouched.

### P3-S1. Smell. F-203 is cited by line number in a plan being rewritten

Plan 221, 301, 428, 487, 488, 548, 745.

Evidence: F-203-design.md 353, 690, 736-737, 1157 and 1129-1131. F-203's plan is under revision by another writer, so each number will point at other text when it lands, which is how pass 2's NN1 and NN2 arose.

Fix: cite by section heading, for example "F-203-design.md, the lead ruling on the volume worker route" and "F-203-design.md, its refusal of F-209 links in an MPR cell", with the quoted sentence.

### P3-S2. Smell. The cross product repeats the per-target work for every source line

Plan 338-339, 369-385, 762.

Evidence: `answer(source, target)` checks the Frame of Reference of every listed image and collects every plane into a new `Vec` (link.rs 158-175), then scans the stack in `closest_coplanar` (crates/ocelli-viewport/src/link.rs 85-91). Called once per pair, the admitted worst case is `LINK_SOURCES * LINK_TARGETS * FRAME_LIST_CAP = 65536 * 9 * 65536`, about 3.9e10 image visits and 589,824 vectors of 65536 planes, for a body the cap admits. The rewritten largest-body case (P3-D8) runs exactly that, and a large overlay grid repeats it on every scroll step.

Fix: build each target's plane stack and its single Frame of Reference once per body, check each source against that one UID, and run `closest_coplanar` only on the `ref` pair (P3-D3), so the cost is `O(targets * images + sources * targets)`. Say so in Approach 3 and keep the largest-body case inside the suite's time.

### P3-S3. Smell. The new NUM field grows an exported public type that the LLD documents

Plan 395-400, 451-454, 793-802.

Evidence: `ContentItem` is exported from `packages/core` (packages/core/src/index.ts 242), and docs/lld/public-api.md 387 lists the NUM's optional fields ("A NUM may carry `unitMeaning`, the UCUM meaning"). The plan adds an unnamed optional field to that type, but its LLD impact omits public-api.md and the Compatibility section does not mention the public type growth, so the as-built API record goes stale.

Fix: name the field (for example `unitVersion?: string`, written as the unit code's CodingSchemeVersion only when present), add docs/lld/public-api.md 387 to the LLD impact, and say in Compatibility that the exported `ContentItem` gains one optional field.

### P3-N1. Nitpick. Page citations are on the pass 2 tree

Every page.html citation past 7137 is one line short on HEAD, because `c1e182a1` inserted a line at 7137 (for example `fitScale` is HEAD 7529, `onWheel` 8841, `applyLink` 13475). `linkWanted` at 358 is cited 13387-13389, which is HEAD's numbering, so the plan mixes two trees. Plan 410-411 already re-measures at implementation start, so either restate all on HEAD or say the cited tree is `7c458349`.

### P3-N2. Nitpick. The carried F-263 section ranges are wrong

Plan 419 cites "F-263 lines 1194-1224" for the non-goals and 443 cites "1225-1238" for Compatibility. In F-263-design.md the non-goals are 1194-1209, Compatibility is 1210-1224, and 1225 starts the Consumer and provider map.

### P3-N3. Nitpick. Today's answer already carries its target cell

Plan 341-342 says each target entry carries "the same fields today's answer carries plus its target cell". `push_answer` already writes `"cell"` first (link.rs 215-216). Drop "plus its target cell".

### P3-N4. Nitpick. The ring citation

Plan 258 cites synthetic.rs 81 for the ring. Line 81 is `let dx = column - 64`. The `36..=144` ring test is at synthetic.rs 84.

## Citations verified clean

page.html on the pass 2 tree: 837, 875, 880, 918-921, 1130, 1179, 1180, 1258, 1557, 1674, 1676, 1948, 1956, 2256-2258, 4201-4210, 5063, 5097-5102, 5521-5525, 6499, 7528-7536, 7576-7583, 7598, 7612-7627, 7686-7687, 7691-7698, 7706, 7711-7712, 7785, 7828, 7990-7992, 8055, 8128, 8212-8219, 8229-8243, 8840, 8981-8983, 8994, 9069, 9667-9682, 9685-9696, 9699, 9751-9752, 9906-9921, 9913-9914, 9923, 9931-9945, 9962-9969, 9986-9990, 10326, 11331, 13069-13070, 13394-13396, 13403-13427, 13441, 13460, 13474-13487, 13499, 13522. `grep -c requestAdapter page.html` is 0. `grep -rn magnifyCircle examples/folder-viewer/src` finds none. `grep -rn "set_rotation\|Parsed::Rotate" examples/folder-viewer/src` finds none. link.rs 40, 46-52, 130-148, 190, 241-246, 261-284. serve.rs 45, 617-618, 2292-2297, 3578-3582, 4548, 4560, 4563, 4564. preview.rs 132, 136, 3606. value.rs 45-49, 74-79. synthetic.rs 43. view.rs 145-148, 184-200, 386. commands.rs 644. ocelli-viewport link.rs 72, 113-157. sr.ts 37-44. mark-documents.mjs 452-458. bin/ocelli.sh 70, 317. more.html 155. README 446-447. viewport.md 18-20, 30-40, 358-368, 376. B-parity-surface.md 20, 25. DEVIATIONS.md 20, 28. feature-availability.md 207-216. BACKLOG 406, 429, 430, 434, 440, 453. AS_BUILT 6374. CURRENT_SPRINT 20. F-263-design.md 370-378, 1005-1107. Reference at 5.8.2: PlanarRotateTool.js 17, 34, 39-44, 69, wheelListener.js 18, AdvancedMagnifyTool.js 22, 37-39, SliceIntersectionTool.js 25-31, 43, 181-203, OverlayGridTool.js 13-15.

## Counts and verdict

Defects 8, Smells 3, Nitpicks 4.

Pass 2: 18 closed (ND1, ND2, ND3, ND5, ND6, ND7, ND8, ND10, NS1, NS2, NS3, NS5, NS6, NS7, NS8, NN3, NN4, NN5), 3 reopened (ND4 as P3-D1 and P3-D2, ND9 as P3-D6, NS4 as P3-D4), and NN1 and NN2 closed in substance and carried as P3-S1.

Verdict: not ready. The grammar's arithmetic and both fixtures are now right, but the grammar's use is not: P3-D1, P3-D2, P3-D3 and P3-D5 are one pass over item 5 and Approach 3 (who is a source, which entries a target draws, purpose-gated scroll, the request built without the active cell), P3-D4 is the layer hide, P3-D6 and P3-D7 are the lens controls, and P3-D8 is the existing link cases. None needs a new lead ruling. P3-D3 carries an existing one.
