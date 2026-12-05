# F-283 slice C, review pass 2: 0 defects, 0 smells, 2 nitpicks, verdict clean

Fix round 6c6f457f on ef241656, worktree `ocelli-wt/f283b`. I reviewed
`git show HEAD`, 4 files (README.md, page.html, marks-tools.mjs and the
pass 1 report), against pass 1's S1 and N1 to N4, PS3.3 C.7.6.1 and
C.7.3.1, and the convention cited in `packages/core/src/marks.test.ts`. I
read page.html by grep and bounded ranges only.

## Defects

None.

## Smells

None.

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | The README edit (README.md 725) left one 99 column line, "Laterality, or else its Laterality, names one. The drag probe shows the column, row and modality", inside a paragraph wrapped near 72. The text is right and the docs gate is green, only the wrap is ragged. |
| N2 | Residual half of pass 1 N3. The mutated detector row now fails by its own error, but it fails by a throw from `etdrsRefusal`, so `main` skips every evidence line, including the L, R and no-side readouts that were already observed. The brief asked for the named error rather than the timeout, which is delivered, so this is not a missed fix. |

## Pass 1 findings, confirmed

| ID | Result |
|----|--------|
| S1 | Fixed. `"tool-etdrs"` (page.html 1304) now says the readout names the side "when the image's Image Laterality, or else its Laterality, names a side". The section comment (page.html 9892-9894) says Image Laterality (0020,0062), read first, or Laterality (0020,0060) names L or R, PS3.3 C.7.6.1 and C.7.3.1, and refuses the side otherwise. Both now agree with `etdrsLaterality` (page.html 9937-9941), which names a side only for "L" or "R", and with the green run's "outer temporal" and "outer nasal". |
| N1 | Fixed. README 724-725 and the no-side readout (page.html 9961) name both tags, and the browser expectation (marks-tools.mjs 808) pins the new string. The green run printed "outer, no nasal or temporal name without Image Laterality or Laterality". |
| N2 | Left, and I agree. Precedence is pinned in Rust by `inspect_reports_the_image_laterality` (pass 1 showed it red under the swap) and the page reads one field, so AC10 does not need a browser disagreeing case. |
| N3 | Fixed. `etdrsRefusal` (marks-tools.mjs 664-674) waits 5 s and throws "the ETDRS grid was not refused: the status did not change". 5 s is ample: both refusals set `status.textContent` synchronously in `placeEtdrs` before the `await loadLibrary()`. See N2 above for what remains. |
| N4 | Fixed. The suite header (marks-tools.mjs 53-59) states temporal at +x for L and -x for R, the face-on fundus convention, and points at `packages/core/src/marks.test.ts`, whose lines 141-145 state it and assert `etdrsRegion(1, 0, true)` is inner temporal and `etdrsRegion(1, 0, false)` inner nasal. The page passes `grid.laterality !== "R"` as `temporalIsPositiveX`, which matches. |

## Against the standard

- PS3.3 C.7.6.1, General Image module: Image Laterality (0020,0062), Enumerated Values R, L, U and B. Only R and L name a side, so U and B rightly keep the refusal, and "names a side" in the help and "names L or R" in the comment are both accurate.
- PS3.3 C.7.3.1, General Series module: Laterality (0020,0060), Enumerated Values R and L, Type 2C, required for a paired body part when Image Laterality is not sent. Reading it second is the standard's own fallback order. The README's "the image's ... Laterality" is loose about the series level of the attribute but not wrong about what the file carries.

## Mutations

Applied alone with sed, run, and restored with `git checkout`.

| Mutation | Result |
|----------|--------|
| Detector accepted, `&& source !== "detector"` added to the placement guard (page.html 9905) | Red, exit 1, in 33 s rather than pass 1's 30 s timeout path: `Error: the ETDRS grid was not refused: the status did not change` at `etdrsRefusal` (marks-tools.mjs 672) from `observeEtdrsPlacement` 784. The `finally` blocks closed the browser and stopped the viewer, and no viewer process was left. |

## Verified clean

- **Nothing else in the diff is wrong.** The page hunks change two strings and one comment, add no arithmetic and no declaration. The test hunks change one wait, one expected string and the header.
- **Duplicate top-level declaration scan:** `dupscan.mjs` from the canonical checkout, no duplicates, exit 0.
- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b-rev`, on the restored tree:
  - `cargo test -p ocelli-folder-viewer`: 643 passed, 0 failed.
  - `npm run lint`: 0.
  - `npx vitest run examples/folder-viewer`: 598 passed, 9 files.
  - `node examples/folder-viewer/tests/browser/marks-tools.mjs` alone: exit 0, 23 s. The suite's own `ensureViewerBinary("release", true)` rebuilt the release viewer with HEAD's page.html, which the printed no-side string proves. The wasm packages and `packages/core/dist` are unchanged by this diff, so pass 1's builds stand.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK, 2116 files.
  - A `target/` holding only `f216-runs/` appeared at the worktree root during the runs, and I removed it. git status is as found apart from this report.

F-283 slice C, pass 2: 0 defects, 0 smells, 2 nitpicks.

Verdict: clean. S1 and N1, N3 and N4 are fixed as claimed, N2 is rightly left, and the detector mutation now fails by its own named error.
