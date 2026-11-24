# F-283 design review, pass 4

- Plan: `.claude/plans/F-283-design.md`, 1017 lines, read whole
- sha256: `06825820c705de9c4767ebe540f8e4cfdeb5a31f7e15a9ffe65b3e576dbc0449` (shasum -a 256)
- Pass 3: `.claude/reviews/F-283-design-pass-3.md`, 222 lines, read whole
- Tree: branch `sprint/s49`, HEAD `f0a168d6`. page.html is 13,650 lines on HEAD. The plan states its page citations are on `7c458349` (plan 120-123), so they were checked against `git show 7c458349:examples/folder-viewer/src/page.html`. Lines below 7137 are equal on both trees
- Change reviewed: `git diff HEAD -- .claude/plans/F-283-design.md`, 388 insertions and 134 deletions
- Binding: every Lead rulings section, plan 951-1017
- F-203 is cited only by section heading, checked against the working copy of `.claude/plans/F-203-design.md` (Scope at 314-969 holds the canvas sentence at 434-436 and the link refusal at 838-839, ruling 3 is at 1534-1535)
- Reviewer: independent adversarial design review, read only

## Pass 3 disposition

| Pass 3 | Status | Evidence |
|--------|--------|----------|
| P3-D1 cut sources named per toggled viewport | Open, residue | Item 3 (296-299), row 560 and AC3 (605) now name the cutting viewports. Item 5's grammar still defines the field the other way: 356 "`<cell>` is the requesting viewport's cell" and 361 "`cut` for a viewport holding slice intersection", and map row 538 "one purpose-marked `source` line per requesting viewport". See P4-D1 |
| P3-D2 drawing only where the toggle holds | Closed | Plan 388-393, 701-706, rows 560-561, AC3 and AC4 rejected columns (605, 606) |
| P3-D3 scroll only on ref pairs | Closed | Plan 393-399 and 716-718 gate the index on `target.scroll` and purpose `ref`, row 562, AC4's Rust case "a `grid` source against a coplanar target with scroll 1 answering index null". link.rs 181-187 is today's gate |
| P3-D4 hiding only the two refLines nodes | Closed | Plan 326-335, 706-711, row 560, AC17 (619). On `7c458349`, makeLineNodes hides the layer at 13499, clearLine at 13522, setReference calls clearAllLines at 13362. The image-change `clearLine` sites are a separate gap, P4-D2 |
| P3-D5 remote-owned or imageless active cell | Closed | Plan 319-323, 400-404, 722-727, AC18 (620). `7c458349` 13407 and 13409 are the two null returns, 13414 the remote target skip, 13437-13438 the `clearAllLines` |
| P3-D6 the armed lens toggle | Closed | Plan 203-209, 660-670, row 558, AC2 (604). `onPointerDown` is 8994 on `7c458349` |
| P3-D7 the factor control | Closed in substance | The `<select>` of eight values (199-200, 217-222, 670-672), AC2 drives it to 2 and drives 1.7. The function the 1.7 refusal is driven through is unnamed, P4-S1 |
| P3-D8 the existing /link cases | Closed in substance | Plan 365-373, 500-501, 520-529, Tests 863. One existing case cannot keep its expectation, P4-D3 |
| P3-S1 F-203 by line number | Closed | `grep -n "F-203-design.md" .claude/plans/F-283-design.md` gives 232, 317, 538, 553, 554, 616, 846, every one by heading. No F-203 line number remains |
| P3-S2 per-pair cost | Closed | Plan 711-721, the per-body stack and `O(targets * images + sources * targets)`, the largest body inside the suite's time (AC4 606) |
| P3-S3 NUM field | Closed | `unitVersion?: string` named (445-450, 782-787), Compatibility 511-513, LLD impact 902-904. index.ts 241 exports `ContentItem` (the plan cites 242, the `export {` after it, which is the same statement pair), public-api.md 387 holds "A NUM may carry `unitMeaning`" |
| P3-N1 page tree | Closed | Plan 120-123 names `7c458349`, and 13386-13388, 13403-13410, 13474-13487, 13499 match that tree |
| P3-N2 F-263 ranges | Closed | Plan 472 "1194-1209", 498 "1210-1224" |
| P3-N3 cell in today's answer | Closed | Plan 379-381 cites `push_answer` at link.rs 215-216 |
| P3-N4 ring citation | Closed | Plan 272 cites synthetic.rs 84 |

## The grammar written out

Layout 2 by 2, cells 0 to 3, active cell 0 axial, cell 1 sagittal, cell 2 coronal, cell 3 a fourth series, one Frame of Reference, every cell local and painted.

### Default state: no toggle, showReference true (page.html 1676), links.scroll off

`linkWanted` holds through `showReference` (7c 13387). The active cell holds no toggle, so it is not a target (plan 374-377, 384-387).

```text
source 0 ref <for> <token of cell 0's displayed image>
target 1 <shown1> 0 <cell 1's list>
target 2 <shown2> 0 <cell 2's list>
target 3 <shown3> 0 <cell 3's list>
```

```text
{"sources":[{"cell":0,"purpose":"ref","uid":"<for>","targets":[
 {"cell":1,"index":null,"line":[...],"reason":""},
 {"cell":2,"index":null,"line":[...],"reason":""},
 {"cell":3,"index":null,"line":[...],"reason":""}]}]}
```

Drawing rule: the one `ref` entry is drawn on cells 1 to 3, because `showReference` holds and none holds slice intersection (388-393). No index is applied, scroll is 0. This is today's picture with the reply wrapped once, as the rewritten cases claim (365-370). Correct.

### Overlay grid on in cell 1 (not active), links.scroll on, showReference true

Grid sources are each image of every other visible viewport's series (338-340), with `<cell>` the viewport whose series it is (the only reading under which the self pair skip at 374-377 is right, see P4-D1).

```text
source 0 ref  <for> <token of cell 0's displayed image>
source 0 grid <for> <token of cell 0's image k>   one per image of cell 0's series
source 2 grid <for> <token of cell 2's image k>   one per image of cell 2's series
source 3 grid <for> <token of cell 3's image k>   one per image of cell 3's series
target 1 <shown1> 1 <cell 1's list>
target 2 <shown2> 1 <cell 2's list>
target 3 <shown3> 1 <cell 3's list>
```

```text
{"sources":[
 {"cell":0,"purpose":"ref","uid":"<for>","targets":[{"cell":1,"index":<k1 or null>,...},{"cell":2,"index":<k2 or null>,...},{"cell":3,...}]},
 {"cell":0,"purpose":"grid","uid":"<for>","targets":[{"cell":1,"index":null,...},{"cell":2,"index":null,...},{"cell":3,"index":null,...}]},  one per cell 0 image
 {"cell":2,"purpose":"grid","uid":"<for>","targets":[{"cell":1,"index":null,...},{"cell":3,"index":null,...}]},  one per cell 2 image
 {"cell":3,"purpose":"grid","uid":"<for>","targets":[{"cell":1,"index":null,...},{"cell":2,"index":null,...}]}]}  one per cell 3 image
```

Drawing rule: `ref` entries draw on cells 1 to 3. `grid` entries draw on cell 1 only, so the grid answers for cells 2 and 3 are discarded, as 388-393 requires. Every `grid` entry answers index null (393-398). Cell 1 takes its index only from the `ref` entry. The rule is right for this reply. Two gaps remain around it. The `grid` lines for cell 1 are computed against `<shown1>` (link.rs 188 uses `shown` when `index` is None), while the `ref` entry moves cell 1 to `k1`, and nothing re-requests after the move (P4-D2). If the three series together pass 65536 images, the page sends no request at all, so cells 2 and 3 lose their reference lines and linked scroll stops (P4-D4).

## New findings

### P4-D1. Defect. The source cell and the cut source rule are wrong for the grammar and for two toggled viewports

Plan 296-299, 355-362, 538, 560, 605.

Evidence: item 5 defines `<cell>` as "the requesting viewport's cell" (356) and `cut` as "for a viewport holding slice intersection" (361), and map row 538 says one source line "per requesting viewport". The requesting viewport is the toggled target. A source line carrying the toggled cell is self-skipped at that very target (374-377), so an implementer following item 5 draws no cut and no grid where the toggle is, the P3-D1 defect in the grammar section. Item 3's corrected rule has its own hole: "one `cut`-marked `source` line per visible viewport other than a toggled one" (297-298). With cells 0 and 1 both holding slice intersection, the sources are cells 2 and 3 only, so cell 0 never draws cell 1's cut and cell 1 never draws cell 0's, although item 3 says a toggled viewport draws "the plane cut of every other visible viewport" (296-297). Item 4's grid sources, "every other visible viewport's series" (338-339), leave the same choice open.

Fix: in item 5 write "`<cell>` is the viewport whose displayed image (`ref`, `cut`) or whose series image (`grid`) the line carries", and "`cut` for the displayed image of a viewport that cuts a toggled viewport". In item 3, row 560 and AC3 write "one `cut`-marked `source` line per visible eligible viewport, except a viewport that is the only one holding the toggle", and the same rule for `grid` series in item 4 and row 561. Map row 538: "per cutting viewport or per source image". Add to AC3: cells 0 and 1 both hold slice intersection, the body carries four `cut` lines, cell 0 draws the cuts of cells 1, 2 and 3 and cell 1 those of cells 0, 2 and 3. The existing "three lines for the one toggled axial cell" row stays true.

### P4-D2. Defect. A cell moved by the reply leaves its cut and grid lines on the old plane and sends nothing back

Plan 393-399, 405-409, 326-335. page.html 6239-6242 and 6510-6514 (equal on both trees). link.rs 188.

Evidence: with links.scroll on, the `ref` entry moves a target through `showIndex` (7c 13484). Its `cut` and `grid` entries in the same reply carry index null, so `answer` computes their lines against `shown`, the pre-move plane (`let drawn = index.and_then(...).unwrap_or(shown)`, link.rs 188). A moved cell is also a cut source for every toggled viewport, and the body carried its pre-move token. After the move, `showIndex` and `adoptGrey` run `clearLine(vp)` and schedule a link only `if (active)` (6239-6242, comment "Only the active viewport is a source, so a target moved by a reply sends nothing back", and 6510-6514). The plan makes `clearLine` hide only the two refLines nodes (326-330) and leaves both schedule sites as they are. Written out: cells 0 and 1 two axial series, cell 2 sagittal holding slice intersection, links.scroll on, scroll in cell 0. The reply moves cell 1 to the matching slice, but cell 2 keeps cell 1's cut at its old height until the active cell changes, and cell 1's own cut or grid nodes, built for its previous image, stay over the new one. The wheel path makes the scrolled cell active (onWheel, 8841-8851 HEAD), so a user scroll is covered and only the reply-driven move is not. The rejected column's "a stale line after a layout change" (605) does not reach this.

Fix: state that while any shown viewport holds `sliceInter` or `overlayGrid`, the two sites at 6239-6242 and 6510-6514 schedule the link for a non-active cell too, and that `clearLine` at those image-change sites clears that cell's cut and grid nodes as well as its refLines, because each belongs to the image it was computed for. The follow-up request converges, because its `ref` answer for the moved cell is the shown index. Add a browser row to AC3: the case above, after the reply moves cell 1, cell 2's cut from cell 1 sits at cell 1's new position.

### P4-D3. Defect. The grammar admits several `ref` lines, and the existing "two sources" case cannot be carried unchanged

Plan 355-373, 399, 520-525, 863. preview.rs 4788-4790.

Evidence: the refusals listed at 362-365 are a field past `<token>`, an unknown purpose, a cell past 8 and more than `LINK_SOURCES` lines. Nothing refuses a second `ref` line, so a body with two `ref` lines answers two indices for one target, and "the page applies an answer's index only from the `ref` entry" (399) names an entry that is no longer unique. The existing malformed-body case "two sources", `format!("source - {source}\nsource - {source}")` (preview.rs 4788-4790), expects 400 today. The plan says every existing case is rewritten "with their geometry expectations carried unchanged" (367-371, 522-525, 863), but under the stated grammar two source lines are well formed, and a body with no target line is accepted (preview.rs 4766-4767 answers it today), so the rewritten case either flips to 200 or is quietly dropped.

Fix: `parse` refuses a body carrying more than one `ref` source line. Rewrite the "two sources" case as two `ref` lines, still 400, and add the control "one `ref` and one `cut` line" answering 200. Add both to the Rust case row (863) and to item 5's refusal list.

### P4-D4. Defect. The source count refusal drops the reference lines and linked scroll with the grid

Plan 341, 412-416, 561, 606.

Evidence: past `LINK_SOURCES` the page "refuses before sending" and AC4 asserts "no `/link` request is sent" (606). The `ref` and `cut` lines ride the same body (405-407), so while the overlay grid is on over series whose images pass 65536 in total, no reference line is redrawn and linked scroll stops in every viewport, although only the grid passed the count. One feature's refusal silently disables two others.

Fix: past `LINK_SOURCES`, `countLinkSources` refuses the grid only, with the count named, and the page still sends the `ref` and `cut` sources. AC4 then asserts the sentence names 65537, no `grid` line is in the sent body, and the `ref` line is.

### P4-S1. Smell. The 1.7 refusal is driven through a function the plan does not name

Plan 217-222, 670-672, 604.

Evidence: AC2 drives "1.7" and its test column says "the refusal cases through the function", but the membership check lives in "the lens button's handler" (220-221), an unnamed closure, and the `<select>` holds only the eight listed values, so setting it to 1.7 yields an empty value rather than 1.7. The test cannot reach the check, which is the shape that got `countLinkSources` named in pass 2.

Fix: name the function, for example `lensFactor(value)`, called by the `<select>`'s change handler and by placement, and make AC2 drive `lensFactor(1.7)` and assert the sentence names 1.7.

## Citations checked clean in the changed text

link.rs 40, 46-49, 50-52, 130-148, 158-175, 181-187, 188, 215-216, 241-246, 263-272. crates/ocelli-viewport/src/link.rs 51-59, 72, 85-91, 113. serve.rs 4548, 4560, 4563, 4564. preview.rs 4646, 4661, 4774-4870, 4883, 4919, 5124. On `7c458349`: page.html 920, 1674, 1676, 4204, 4206, 8128, 8840, 8994, 9069, 9923, 9938, 13069-13070, 13357-13363, 13386-13388, 13403-13410, 13414, 13421-13423, 13437-13438, 13441, 13460, 13474-13487, 13479, 13499, 13519-13522. sr.ts 37-44, index.ts 241, public-api.md 387. F-203 by heading, its Scope at 434-436 and 838-839, ruling 3 at 1534-1535. The cap arithmetic is unchanged from pass 3 and recomputes: `6+1+4+1+10+1+64+1+296+1 = 385`, `65536*385 + 9*23724049 = 238747801 < 1073741824`. A 385 character source line is reachable as `source 0000000008 grid ...`, since `small_number` reads a 10 digit field.

## Counts and verdict

Defects 4 new plus 1 open residue (P4-D1 carries P3-D1), Smells 1, Nitpicks 0.

Pass 3: 13 closed (P3-D2, D3, D4, D5, D6, S1, S2, S3, N1, N2, N3, N4, and D7 and D8 closed in substance with P4-S1 and P4-D3 filed), 1 open (P3-D1, residue in item 5 and map row 538, carried as P4-D1).

Verdict: not ready. The loop is converging (21, 18, 11, now 5 blocking), and the drawing rule, the purpose-gated index, the layer hide and the lens controls are right. What is left is one pass over item 5 and item 3: who a source line names (P4-D1), the re-request after a reply-driven move (P4-D2), one `ref` line per body (P4-D3) and a grid-only count refusal (P4-D4). None needs a new lead ruling.
