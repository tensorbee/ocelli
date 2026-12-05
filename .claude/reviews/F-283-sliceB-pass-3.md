# F-283 slice B, review pass 3: 0 defects, 0 smells, 4 nitpicks, verdict clean

Fix round 2 b2b07c05 on 6b2c7814, worktree `ocelli-wt/f283b`. I reviewed
`git show HEAD`, 5 files, against `.claude/reviews/F-283-sliceB-pass-2.md`
and `.claude/plans/F-283-design.md` scope item 2, AC2, AC14 and AC16, the
state transitions table and the lead rulings. I read page.html by grep and
bounded ranges only.

## Defects

None.

## Smells

None.

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | The plain magnifier's 30-degree lung read does not tell a dropped aspect correction from the right one. Without it the read lands at (50.681, 44.431), stored cell (50, 44), and the left lung test gives 16·144 + 16·64 = 3328 ≤ 9216, so -800 HU and grey 0, the same byte as the correct (50, 45). Mutation `shownY = ... vp.scale * vp.aspectX` (page.html 10275): view-tools.mjs stayed green, and one-to-one.mjs drives only the one-to-one branch. The comment (view-tools.mjs 1018-1028) claims only the rotation and the sign, and AC2 asks only for the rotation, so nothing stated is wrong. The general branch's aspect term is unpinned in the browser. |
| N2 | The lens button's pressed state reads a held lens, not a shown one. syncToolButtons uses `vp.lensArmed \|\| Boolean(vp.lens)` (5282), while renderLens hides a held lens on a remote frame, a waveform, an MPR cell, a hidden stage or a missing grey (10416-10419), and only the button and the tile entry clear `vp.lens` (10529, 5880). On a fault or non-drawable frame the button reads pressed with no lens on screen, against the comments "reads pressed while the lens is shown" (4463-4464, 5276-5278, 10514). The behaviour itself holds: one press removes the held lens. Found by inspection, not by a run. |
| N3 | Two log lines read wrong. The AC14 line prints "draws its plane.." because the template appends a full stop to a sentence that has one (view-tools.mjs AC14 `console.log`). The AC2 linear line says "has no control on this branch" before printing "An interpolation control on the page: true" on the run where one is found (seen under the trip wire mutation below). The red line that follows is right. |
| N4 | The widened trip wire still misses a checkbox (`input[type='checkbox']`) and any control that says "linear" or "smoothing" without "interpolation". It cannot pass, as the plan requires. Found by inspection. |

## Mutations

Each was applied alone to page.html with a scratch script, run through
`node examples/folder-viewer/tests/browser/view-tools.mjs` on a rebuilt
release viewer, and restored with `git checkout`.

| Mutation | Result |
|----------|--------|
| One-shot disarm removed from `placeLens` | Red, exit 1, through its own rows and no TypeError: "the primary press after the placing click left {x 2, y 94.00002 ...}, not the one lens untouched", "drew 0 marks, not the active length tool's one", the drag row at 32 and the rim row at 152. S2 closed. |
| Press offset zeroed (`drag.lensOffsetX = 0`, `drag.lensOffsetY = 0`) | Red, exit 1, one row: "the off-centre press drag left the lens at 144, not the 94 centre carried by exactly the 30 pixel drag". N1 closed. |
| Trip wire: a radio `input` with aria-label "Linear interpolation" added beside `#toggle-lens` | Red, exit 1: "an interpolation control exists, so the lens's linear-unavailable sentence is reachable". N2 closed for the radio shape. |
| Magnifier aspect dropped, `shownY` from `aspectX` | Green (N1 above) |

## Verified clean

- **D1 closed, driven in the browser.** A scratch Playwright probe over the release viewer on the synthetic: start unpressed. Press 1 arms, `aria-pressed` true. The placing click at (64, 48) places one lens, armed false and pressed true. A later primary click 352 CSS pixels off the disc places nothing and the lens stays at (64, 48), so the arming stays one-shot. Press 2 removes the lens, the node is hidden and the button is unpressed. Press 3 arms with no lens and press 4 drops the arming. Press 5 and a click place again, a click on the disc keeps the one lens, and one press removes it. This matches scope item 2, the `#toggle-lens` state table row, AC2, the button help (page.html 1309, "Press again to remove it") and the More paragraph (more.html 552).
- **The suite's removal row** now starts from the placed lens with the arming consumed, and the outside-picture row runs from a fresh arming with no lens and asserts no placement. The pass 2 assertion that locked in the re-arm is gone.
- **S1 recomputed from src/synthetic.rs `sample_hu`**, slice 0, window 40/400 `LINEAR` (PS3.3 C.11.2.1.2.1). Lens at CSS (-12.75, -23.75), factor 2, aspectY 1.4: correct (52.5416, 42.9310), cell (52, 42), lung, grey 0. No rotation (57.6250, 39.5179), cell (57, 39), d² 130, ring, 255. Reversed sign (64.4166, 38.3775), cell (64, 38), d² 100, ring, 255. No aspect (52.5416, 40.9034), cell (52, 40), d² 208, body, 128. Every lens wrong mapping reads a different byte, and both comments (page-view-tools.test.ts 152-158, view-tools.mjs 1035-1040 and 1096-1098) now state these cells. Magnifier at offset (-19.5, -19.5), power 2: correct (50.6813, 45.4509), cell (50, 45), grey 0. No rotation (54.25, 41.04), cell (54, 41), body, 128. Reversed sign (60.43, 38.49), cell (60, 38), ring, 255. No aspect reads 0 (N1). The 30-degree ring row (74, 43) reads 255 under every mapping, as pass 1 found, and the lung row carries the discrimination.
- **S3 closed.** A green run prints "AC14 open evidence" naming planar rotate on an MPR cell's drawn plane, the lens on an MPR cell and both toggle refusals as open, and the lens refusal sentence driven. It records no pass.
- **Button handler.** `setLensArmed(vp && (vp.lens \|\| vp.lensArmed) ? false : true)` is safe with no active viewport, because `setLensArmed` returns before writing.
- **Duplicate top-level declaration scan:** `dupscan.mjs` from the canonical checkout, no duplicates, exit 0.
- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b-rev`, on the restored tree:
  - `cargo test -p ocelli-folder-viewer`: 635 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
  - `cargo fmt --all --check`: 0.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 587 passed, 9 files.
  - `bin/ocelli.sh gate viewer-browser`: ALL GREEN, exit 0.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK, 2108 files.
  - The gate run created `target/` at the worktree root, and I removed it. git status is as found apart from this report.

F-283 slice B, pass 3: 0 defects, 0 smells, 4 nitpicks.

Verdict: clean. D1, S1, S2, S3, N1 and N2 from pass 2 are closed. The four nitpicks are coverage and wording, and none changes a pixel or a state.
