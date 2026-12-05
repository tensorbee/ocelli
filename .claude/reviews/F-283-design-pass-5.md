# F-283 design review, pass 5

- Plan: `.claude/plans/F-283-design.md`, 1059 lines, read whole
- sha256: `9022d514804355d8a2d75d228143c09dd050113493c2869012bc49004c6ec309` (shasum -a 256)
- Pass 4: `.claude/reviews/F-283-design-pass-4.md`, 132 lines, read whole
- Tree: branch `sprint/s49`, HEAD `0ee199ad`. The plan's page.html citations are on `7c458349` (plan 120-123) and were checked against `git show 7c458349:examples/folder-viewer/src/page.html`, a copy of which is beside this record as `page7c.html`
- Change reviewed: the fix round's hunks, items 3, 4 and 5 (295-306, 338-354, 359-452), the lens function (217-223), map row 577, state rows 599-600, AC2 to AC4 (643-645), Approach 2 and 3 (709-713, 763-779) and the Rust case row (905)
- Binding: every Lead rulings section, plan 993-1059
- F-203 is cited only by section heading: `grep -n "F-203-design.md [0-9]"` over the plan prints nothing, and the two quoted passages hold in the approved F-203 (`0ee199ad`) at its Scope, 434-436 and 863-864, and ruling 3 at 1587-1589
- Reviewer: independent adversarial design review, read only

## Pass 4 disposition

| Pass 4 | Status | Evidence |
|--------|--------|----------|
| P4-D1 source cell and cut source rule | Closed | Item 5 at 361-368 now reads "`<cell>` is the viewport whose displayed image (`ref`, `cut`) or whose series image (`grid`) the line carries" and "`cut` for the displayed image of a viewport that cuts a toggled viewport". Item 3 (298-301), item 4 (340-342), state rows 599-600 and AC3 (644) use "per visible eligible viewport, except a viewport that is the only one holding the toggle". Map row 577 reads "per cutting viewport or per source image". AC3's second browser row is the two-toggle case, and it recomputes below |
| P4-D2 a reply-moved cell | Closed in substance | Item 5 at 414-430 names both sites, the `if (active)` gate and the index-null `shown` line, and makes both sites schedule for a non-active cell while a toggle holds. AC3's third browser row is the case. The `clearLine` it relies on is given two meanings in one function, filed as P5-D1 |
| P4-D3 one `ref` line per body | Closed | Item 5 at 371-373 refuses "more than one `ref` source line", 379-385 rewrites `two sources` as two `ref` lines still 400 with the one `ref` one `cut` control at 200, Compatibility 562-564 and the Rust row 905 carry it. preview.rs 4788-4790 holds `format!("source - {source}\nsource - {source}")` and 4762-4768 answers a source with no target as `{"targets":[]}`, as the plan states |
| P4-D4 grid-only count refusal | Open, residue | Item 4 (344-346), item 5 (447-452), state row 600, Approach 3 (777-779) and AC4's trigger column (645) now drop only the `grid` lines and still send `ref` and `cut`. AC4's test column, same row, still reads "driving the count function with 65537 and asserting no request", which asserts the behaviour the trigger column and the rejected column ("a refusal that stops the `ref` and `cut` sources with the grid") now reject. See P5-D2 |
| P4-S1 the lens factor function | Closed | `lensFactor(value)` named at 220-223 beside `updateMag` (7c 9923 is `function updateMag(vp, event, tile, point)`), called by the `<select>`'s change handler and on placement, Approach 2 at 709-713, AC2 drives `lensFactor(1.7)` and asserts the sentence names 1.7 (643) |

## The grammar written out

### Two toggled cells

Layout 2 by 2, one Frame of Reference, every cell local and painted. Cell 0 active and axial, holding slice intersection. Cell 1 sagittal, holding slice intersection. Cell 2 coronal, cell 3 a fourth series. showReference true (7c 1676), links.scroll off.

Sources: the one `ref` line from the active cell (365-367), and one `cut` line per visible eligible viewport. Two viewports hold the toggle, so no viewport is "the only one holding" it and all four cells cut (298-301). Targets: every non-active shown cell as today, and the active cell because it holds a toggle (388-390).

```text
source 0 ref <for> <t0>
source 0 cut <for> <t0>
source 1 cut <for> <t1>
source 2 cut <for> <t2>
source 3 cut <for> <t3>
target 0 <shown0> 0 <list0>
target 1 <shown1> 0 <list1>
target 2 <shown2> 0 <list2>
target 3 <shown3> 0 <list3>
```

Self pairs skipped (388-391), one entry per source in body order (391-393):

```text
{"sources":[
 {"cell":0,"purpose":"ref","uid":"<for>","targets":[{"cell":1,"index":null,...},{"cell":2,...},{"cell":3,...}]},
 {"cell":0,"purpose":"cut","uid":"<for>","targets":[{"cell":1,...},{"cell":2,...},{"cell":3,...}]},
 {"cell":1,"purpose":"cut","uid":"<for>","targets":[{"cell":0,...},{"cell":2,...},{"cell":3,...}]},
 {"cell":2,"purpose":"cut","uid":"<for>","targets":[{"cell":0,...},{"cell":1,...},{"cell":3,...}]},
 {"cell":3,"purpose":"cut","uid":"<for>","targets":[{"cell":0,...},{"cell":1,...},{"cell":2,...}]}]}
```

Drawing rule (402-407): the `ref` entry draws on cells 2 and 3 and not on cell 1, which holds slice intersection, so cell 1 shows cell 0's plane once, through the `cut` 0 entry, not twice. Cell 0 draws the `cut` entries of 1, 2 and 3, applied as lines only because it is active (398-401). Cell 1 draws the `cut` entries of 0, 2 and 3. Every `cut` answer for cells 2 and 3 is discarded. Four `cut` lines, as AC3's second row states. Index null everywhere, scroll 0. Correct.

### A target moved by the `ref` reply while a cut is drawn elsewhere

Cells 0 and 1 two axial series of one study, cell 2 sagittal holding slice intersection, links.scroll on, the wheel in cell 0 (active). Only cell 2 holds the toggle, so cell 2 is not a cut source.

```text
source 0 ref <for> <t0 at k0>
source 0 cut <for> <t0 at k0>
source 1 cut <for> <t1 at s1>
target 1 s1 1 <list1>
target 2 <shown2> 1 <list2>
```

Reply: `ref` 0 answers cell 1 with `index` k1 (`closest_coplanar`, link.rs 181-187) and `line` null with reason `parallel`, because two axial planes are parallel for `reference_segment`, and answers cell 2 with index null, reason `not-coplanar`, and a line, which the page does not draw because cell 2 holds slice intersection. `cut` 0 answers cell 2 with a line, drawn. `cut` 1 answers cell 2 with a line against cell 1's plane at s1, drawn, and cell 1 is self-skipped.

Page: `applyLink` moves cell 1 through `showIndex` (7c 13484). On a painted cell the 6239-6242 site does not run (it is gated on `!vp.paintedImage`), and the move is caught when the new grey lands, at `adoptGrey`'s `noteKey(previous) !== noteKey(image)` block (7c 6510-6514), which runs `clearLine(vp)` and today schedules only `if (vp.cell === activeCell)`. Under the plan that site schedules for cell 1 because cell 2 holds a toggle (423-425). The follow-up body carries `source 1 cut <t1 at k1>` and `target 1 k1 1`. Its `ref` answer for cell 1 is `closest_coplanar` again, which reads only the source position and the stack, so it returns k1, equal to `target.shown`, and `answer` writes index null (link.rs 183-184). `applyLink` then calls no `showIndex` (7c 13484 requires `answer.index !== vp.viewIndex`), so nothing reschedules and the loop ends after one follow-up. Cell 2's `cut` from cell 1 is then at k1. The rescheduling rule converges as 428-430 claims.

The step that does not hold is what `clearLine` is at that site, P5-D1.

## New findings

### P5-D1. Defect. `clearLine` is given two contradictory meanings, and either reading breaks a stated row

Plan 328-330, 425-427, 577 (observable column), 599 (refusal column), 747-749. page.html on `7c458349`: `drawLine` 13503-13517, its null-line branch 13506-13508, `clearLine` 13519-13523, `adoptGrey` 6510-6514, `showIndex` 6239-6242 and its waveform return 6175-6179, `showLocalWaveform`'s `clearLine` 6153, the new-study `clearLine` 8160.

Evidence: item 3 (328-330), map row 577, state row 599 and Approach 3 (747-749) say "`drawLine` and `clearLine` set the display of the two `vp.dom.refLines` nodes only". Item 5 (425-427), the P4-D2 fix, says "`clearLine` at those sites clears that cell's cut and grid nodes as well as its refLines". It is one function with one body, called from both kinds of place, so the implementer must pick one reading:

- refLines only: at `adoptGrey` (7c 6513) cell 1's own cut or grid nodes, computed against s1, stay over the k1 picture until the follow-up reply lands, and if the follow-up refuses or is dropped by a newer ticket they stay indefinitely. P4-D2's second half is then unfixed.
- all three kinds: `drawLine` calls `clearLine` for any `ref` answer whose line is not four finite numbers (7c 13505-13507). In the walk-through above the `ref` 0 answer for cell 1 is `line: null`, reason `parallel`, and in AC17's first case (658, overlay grid on in a cell coplanar with the active cell) the `ref` answer for that cell is null for the same reason. Calling `drawLine` with it hides the grid nodes AC17 asserts are drawn, depending only on the order the page walks the reply entries.

The same principle the fix states, "each belongs to the image it was computed for", is also left unapplied at the other sites that replace a cell's picture: a toggled cell stepping onto a waveform image returns through `showLocalWaveform` before the 6239 site (7c 6175-6179) and clears only at 6153, and `drawLine` returns early on `vp.signalDisplayed` (13505), so under the refLines-only reading the cut and grid nodes stay over the ECG trace, the `.ref-lines` layer being a child of `.stage` (7c 918-921), which that branch unhides. The new-study reset at 8160 has the same shape.

Fix: keep `clearLine` exactly as 328-330 states, the two refLines nodes only, and name a second function, for example `clearImageLines(vp)`, that hides the refLines pair and that cell's cut and grid nodes. Write in item 5 and Approach 3 that `clearImageLines` replaces `clearLine` at the two image-change sites (7c 6239-6242, 6510-6514), at the waveform display (6153) and at the new-study reset (8160), and that the new cut and grid draw paths refuse on `vp.signalDisplayed` as `drawLine` does. Add to AC3's third row: after cell 1's new grey lands and before the follow-up reply, cell 1 carries no cut or grid node from s1. Add to AC17: overlay grid on in a cell coplanar with the active cell keeps its grid nodes after a reply whose `ref` entry for that cell has `line: null`.

### P5-D2. Defect. AC4's test column still asserts no request (P4-D4 residue)

Plan 645, test column.

Evidence: `grep -n "asserting no request" .claude/plans/F-283-design.md` prints 645. The trigger column of the same row says the sent body "carries no `grid` line and still carries the `ref` line", and the rejected column rejects "a refusal that stops the `ref` and `cut` sources with the grid". A browser case written from the test column fails against the designed behaviour, or is written to pass by sending nothing, which is the pass 4 defect.

Fix: in AC4's test column replace "driving the count function with 65537 and asserting no request" with "driving `countLinkSources` with 65537 and asserting the sentence names 65537, the sent body carries no `grid` line and carries the `ref` line".

## Citations checked clean in the changed hunks

examples/folder-viewer/src/link.rs 40, 46-49, 50-52, 130-148, 181-187, 188, 190, 215-216, 241-246, 261-284, 263-272. crates/ocelli-viewport/src/link.rs 72 (`closest_coplanar`, its result independent of `shown` but for the coplanar check, which is why the follow-up converges), 85-91, 113. examples/folder-viewer/tests/preview.rs 4646, 4762-4768, 4774, 4788-4790, 4883, 5124. On `7c458349`: page.html 1674, 1676, 5063 (`status.textContent`), 6239-6242 (the quoted comment is verbatim), 6510-6514 (`if (vp.cell === activeCell) scheduleLink();` verbatim), 8840-8851 (`onWheel` calling `setActive` at 8850, and `setActive` calls `stopPlay` at 13244, so cine in a no longer active cell is not a second unscheduled path), 9923, 13357-13363, 13386-13388, 13403-13410, 13414, 13421-13423, 13437-13438, 13441, 13460, 13474-13487, 13479, 13484, 13499, 13517-13522. The cap arithmetic is unchanged and recomputes: `6+1+4+1+10+1+64+1+296+1 = 385`, `65536*385 + 9*23724049 = 238747801 < 1073741824`.

## Counts and verdict

Defects 1 new plus 1 open residue (P5-D2 carries P4-D4), Smells 0, Nitpicks 0.

Pass 4: 4 closed (P4-D1, P4-D3, P4-S1, and P4-D2 closed in substance with P5-D1 filed on its `clearLine` step), 1 open (P4-D4, residue in AC4's test column, carried as P5-D2).

Verdict: not ready. The loop went 21, 18, 11, 5 and now 2 blocking. The grammar, the source rule for two toggled cells, the one-`ref` refusal and the rescheduling rule all recompute correctly. What is left is naming the all-kinds clear as a function separate from `clearLine` (P5-D1) and one test-column phrase (P5-D2). Neither needs a lead ruling, and a pass 6 can be confined to those two hunks.
