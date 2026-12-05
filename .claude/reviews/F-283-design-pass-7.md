# F-283 design review, pass 7

- Plan: `.claude/plans/F-283-design.md`, 1078 lines
- sha256: `3c98ca42d4f622c474c6ba5962f1af2e1af1c1cb9fc7e947f516318e61bb47ca` (shasum -a 256)
- Pass 6: `.claude/reviews/F-283-design-pass-6.md`
- Tree: branch `sprint/s49`, HEAD `a52ebb38`. page.html citations checked against the copy of `7c458349` at `../rev-d283f/page7c.html`
- Scope: AC3 (plan 657) and AC17 (plan 671) only, as the pass 6 verdict allowed
- Reviewer: independent adversarial design review, read only

## Pass 6 disposition

| Pass 6 | Status | Evidence |
|--------|--------|----------|
| P6-D1 AC3's third-row clause could never fail | Closed | The row now gives cell 1 slice intersection ("with cell 1 also holding slice intersection"), so cell 1 holds a cut node from cell 2's sagittal against s1 before the scroll (axial cell 0 is parallel and draws none, which leaves cell 2's cut as the discriminating node). Trace on 7c: `applyLink` calls `showIndex(vp, answer.index)` without awaiting it (13484) and `showIndex` is async (6167), so the first reply's draws for cell 1 all run while `vp.paintedImage` is still s1 (`displayedImage` at 1719). The image-change site that runs when the new grey lands is the `noteKey(previous) !== noteKey(image)` block (6510-6514), the 6239 site being reached only when `!vp.paintedImage` (6228). With `clearImageLines` absent and `clearLine` hiding only the refLines pair, cell 1's cut node stays displayed from the moment the grey lands until the follow-up reply, and with that reply held the assertion sees it and goes red. With `clearImageLines` present it is hidden and nothing redraws it while the follow-up is held. This holds in any order the page walks the first reply's entries, because every one of them is applied before the paint lands. A build that also fails to schedule the follow-up for the non-active cell never issues the second `POST /link`, so a test waiting on the held request fails too. Observable: the browser suite already holds and releases routed requests (`examples/folder-viewer/tests/browser/window-link.mjs` 985-1012, `hold()` and `release()` over `page.route`), and the same pattern applies to `**/link`, the page's one `fetch("/link", { method: "POST" ... })` at 13444 |
| P6-D2 AC17's row passed for one walk order only | Closed | The test column now calls `drawLine(vp, null)` directly on the coplanar cell after its grid has drawn. On 7c `drawLine` (13503) and `clearLine` (13519) are top-level declarations in the classic `<script>` at 1120, and `viewports` is a top-level `const` at 1686, so `page.evaluate(() => drawLine(viewports[k], null))` reaches them, as `compare.mjs` 922 and 930 already reach `viewports`. `drawLine` with `null` fails `Array.isArray` at 13506 and calls `clearLine` at 13507, and no reply follows, so no later `grid` entry can redraw the nodes. A `clearLine` that hides all three kinds hides the grid nodes and goes red, and a whole-layer hide (13522 today) hides the layer and goes red, whatever order a reply would have been walked in |

## Observations, not findings

Neither changes whether a row can fail, so neither is filed.

1. AC3's test column (657) still reads "Browser case reading the line elements, the reasons and the page segment" and does not name the held follow-up, which pass 6's fix asked for. The hold is stated in the row's trigger text, which is enough for the row to fail on the wrong code.
2. AC17's row does not say the visibility check runs in the same `page.evaluate` as the `drawLine(vp, null)` call. On a quiescent page no link request is in flight, so no reply can re-show the nodes between the call and the check, and the implementer may still choose the same-evaluate form.
3. The first reply's `cut` entry for cell 1 is drawn against s1 before the grey lands and is then hidden by `clearImageLines`, which is the behaviour the row pins. If an implementation applied cut entries for a moved target after its paint instead, the row would go red, which is the stale-node defect the row targets rather than a false red.

## Citations checked clean

On 7c: 1120 (classic `<script>`), 1674, 1676, 1686, 1719, 6167, 6228-6242, 6510-6514, 13392-13398 (`scheduleLink`), 13429-13471 (`sendLink`, the POST at 13444), 13474-13487 (`applyLink`, the unawaited `showIndex` at 13484), 13499, 13503-13517 (`drawLine`), 13519-13523 (`clearLine`).

## Counts and verdict

Defects 0 new, Smells 0, Nitpicks 0.

Pass 6: 2 closed (P6-D1, P6-D2), 0 open.

Verdict: ready. Both rows now go red on the code they guard: AC3's third row on a missing `clearImageLines` at the paint-time image-change site, AC17's row on a `clearLine` that hides cut and grid nodes or the whole layer. Both are observable with the suite's existing route-hold pattern and a direct `page.evaluate` call.
