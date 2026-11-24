# F-283 design review, pass 6

- Plan: `.claude/plans/F-283-design.md`, 1078 lines
- sha256: `efc779585cf2b5ff62a7fa70215734c776480e72e097792eeb0d5aa9998aa51c` (shasum -a 256)
- Pass 5: `.claude/reviews/F-283-design-pass-5.md`
- Tree: branch `sprint/s49`, HEAD `a52ebb38`. page.html citations checked against `git show 7c458349:examples/folder-viewer/src/page.html`, copy beside this record as `page7c.html`
- Change reviewed: the fix round's hunks only, item 3 (328-336), item 5 (414-443), item 5's count refusal (455-465), map row 590, state row 612, AC3 (657), AC4 (658), AC17 (671), Approach 3 (760-770, 794-797)
- Reviewer: independent adversarial design review, read only

## Pass 5 disposition

| Pass 5 | Status | Evidence |
|--------|--------|----------|
| P5-D1 `clearLine`'s two meanings | Closed | `clearLine` now has one meaning everywhere it is described: item 3 (328-330), item 5 (425-427, "`clearLine` keeps the meaning item 3 states, the two `vp.dom.refLines` nodes only"), map row 590, state row 612 and Approach 3 (760-761). `clearImageLines(vp)` is named at 427 and 765 and replaces `clearLine` at the four sites, each checked on 7c: 6239 (`clearLine(vp);` under the quoted comment, `if (active) scheduleLink();` at 6242), 6513 (inside the `noteKey(previous) !== noteKey(image)` block, `if (vp.cell === activeCell) scheduleLink();` at 6514), 6153 (`showLocalWaveform`'s `paintOverlays(vp); paintEdges(vp); renderInk(vp); clearLine(vp);`) and 8160 (the new-study reset). The signalDisplayed refusal for the new draw paths is stated at 440-441 and 769-770 against `drawLine`'s `if (remoteOwns(vp) \|\| vp.signalDisplayed) return;` at 13505. `.ref-lines` is a child of `.stage` at 918-920 and the waveform branch unhides `.stage` at 6152, as 438-440 state. The waveform return in `showIndex` is at 6176-6179, inside the cited 6175-6179. The remaining `clearLine` calls on 7c, 3958 (remote display, a no-op because `vp.remoteDisplayed` is set at 3931 and `clearLine` returns on it) and 5578 (series load, followed by `showIndex`, which reaches the 6239 or 6513 site), are not image changes the replacement misses. AC3 and AC17 gained the rows asked for. Their discriminating power is filed below as P6-D1 and P6-D2 |
| P5-D2 AC4's test column | Closed | `grep -n "asserting no request"` over the plan prints nothing. AC4's test column (658) reads "driving `countLinkSources` with 65537 and asserting the sentence names 65537, the sent body carries no `grid` line and carries the `ref` line", matching its trigger column and its rejected column ("a refusal that stops the `ref` and `cut` sources with the grid"). Item 5 (455-465), state row 613 and Approach 3 (794-797) agree |

## New findings

### P6-D1. Defect. AC3's new third-row assertion cannot fail, because cell 1 never draws a cut or grid node

Plan 657, third browser row, the clause "after cell 1's new grey lands and before the follow-up reply cell 1 carries no cut or grid node from s1 (the `clearImageLines` replacement at the image-change sites)".

Evidence: in that row only cell 2 holds slice intersection, and neither cell 0 nor cell 1 holds a toggle. The plan's draw rule (item 5, 402-407, and Approach 3, 755-759) draws "a `cut` entry only on a target whose `vp.sliceInter` holds, a `grid` entry only on a target whose `vp.overlayGrid` holds". Cell 1 holds neither, so no cut or grid node is ever drawn in cell 1, and the assertion holds with `clearImageLines` absent and `clearLine` left as it is today. The row also observes a window, "before the follow-up reply", that the test column (Browser case reading the line elements, the reasons and the page segment) gives no means to hold open, so even a non-vacuous form would race the reply. This row was worded by pass 5's own fix text, and the vacuity is pass 5's error carried into the plan.

Fix: in the third row give cell 1 a toggle as well, for example slice intersection on in cells 1 and 2, so cell 1 draws the cuts of cells 0 and 2 against s1. State that the browser case holds the follow-up `POST /link` (route interception) after the reply that moves cell 1, asserts cell 1's cut nodes are hidden once its new grey lands, then releases the follow-up and asserts cell 2's cut from cell 1 sits at cell 1's new position. Add the held follow-up to AC3's test column.

### P6-D2. Defect. AC17's new row passes under the defect it targets whenever the `ref` entry is walked first

Plan 671, trigger and test columns, "keeps its grid nodes after a reply whose `ref` entry for that cell has `line: null`".

Evidence: the defect the row guards is a `clearLine` that hides cut and grid nodes, reached from `drawLine`'s null-line branch (7c 13506-13508). The row observes the grid nodes only after the whole reply is applied. The plan fixes no order in which the page walks a reply's entries or places the `ref` source line in the body (no ordering rule in item 5, 355-412, or Approach 3), and the natural build puts the one `ref` line first. Walked in body order with `ref` first, a defective all-kinds `clearLine` runs, then the `grid` entries for the same target redraw their nodes and re-show the layer (item 3, "the layer's own display holds while any cut, grid or reference node is visible"), and the row passes. The test goes red only for one walk order, so it does not pin the behaviour.

Fix: make the observation independent of walk order. In AC17's test column, after the grid has drawn in the coplanar cell, call `drawLine(vp, null)` on that cell directly (or apply a reply carrying only the `ref` entry for it) and assert its grid nodes are still displayed and the layer's display holds.

## Citations checked clean in the changed hunks

On `7c458349`: page.html 918-921, 6152, 6153, 6175-6179 (6176-6179), 6239-6242, 6510-6514, 8160, 13499, 13503-13517 (`drawLine`), 13505, 13506-13508, 13519-13523 (`clearLine`), 3931 and 3958 (remote display, for the replacement set), 5578 (series load). The phrase at 430-433, "hiding the refLines pair and that cell's cut and grid nodes as well as its refLines", repeats the refLines pair but states nothing false.

## Counts and verdict

Defects 2 new, Smells 0, Nitpicks 0.

Pass 5: 2 closed (P5-D1, P5-D2), 0 open.

Verdict: not ready. Both pass 5 defects are closed in text and every changed citation holds. The two new defects are test rows that would not go red if the code they guard were wrong: AC3's third row asserts on a cell that never draws a cut or grid node, and AC17's row depends on the order the reply is walked. Both are fixed in the AC rows alone, neither needs a lead ruling, and a pass 7 can be confined to AC3 and AC17.
