# F-202 slice V3, independent review pass 2: 0 defects, 1 smell, 1 nitpick, verdict not clean

Reviewed tree: HEAD `f3fb710e`, "F-202, slice V3 fix round 1, the refetch and window text true to the page, the folder viewer probe's worker-policy case, both probes run and recorded, the probe worker in the typed lint block, and the LLD sentences corrected", over `b769bc9a`. Read against `.claude/reviews/F-202-sliceV3-pass-1.md`, `.claude/scratch/F-202-completion-audit.md`, `.claude/scratch/F-202-sliceV-extract.md`, and AC10's and AC13's rows in `.claude/plans/F-202-design.md` (`:1793`, `:1796`).

## Defects

None.

## Smells

- **S1. The probe headers' run records cannot be AC10's "story evidence", and the AS_BUILT completion entry must carry the runs.** Both headers say the AC10 row's "story evidence" is "not a file this slice's write set carries, so the runs are recorded here instead" (`examples/folder-viewer/csp-probe.mjs:5` to `:18`, `examples/viewer-react/csp-probe.mjs:56` to `:65`). The records give a date, a host, the Chromium version and the results, which match what I observed below. They name no source identity and no build chain: no tree or commit, and no record of which `pkg`, `pkg-decode` and `packages/core/dist` builds were served. `.claude/WORKFLOW.md:106` to `:109` says the build chain, source identity and execution results of explicit target suites "belong in the feature evidence", and `.claude/commands/complete-feature.md` condition 6 needs each acceptance row met by its declared evidence. The precedent is F-228's AS_BUILT entry (`docs/sprints/AS_BUILT.md:5839`), which records both probes' results against a named source proof hash in its Verification field. A record inside a tracked source file also goes stale silently the moment the probe or the served code changes, with nothing to show it. The headers are harmless as provenance notes, but "instead" overstates them. AC10 stays open until F-202's AS_BUILT entry records both runs with the tree they ran on and the module builds they served. The header wording should not tell the completer that the evidence is already recorded.

## Nitpicks

- **N1.** `use.html` 5.6 says a frame "whose Pixel Value Transformation Sequence carries a Modality LUT Sequence, at the frame's own group, the shared functional group or the top level, is refused". At the top level the Modality LUT Sequence (0028,3000) stands bare, not inside a Pixel Value Transformation Sequence. `frame_has_modality_lut_sequence` (`crates/ocelli-dicom/src/frame_presentation.rs:329` to `:339`) resolves it through `resolve_element`'s top-level fallback (`:76` to `:85`), which reads the attribute itself. The refusal is described correctly. Only the containment wording is wrong for the top-level case.

## Pass 1 findings, closure

- **D1 closed.** `page.html:2295` writes "The DICOMweb panel is idle." at the end of `remoteRelease`, and the Show local handler calls it (`:4360` to `:4361`). `:4262` writes "The remote workers failed. Fetch the instance and display it again." in `remotePairPoisoned`, after `remoteRelease`, so it is the final line. It is written only when the trapped pair is the current owner's (`:4260`). The pair is deleted (`:4270`), so the next Display spawns a fresh one (`:2623`). The "no longer held" sentence is at `:2717` and `:2731`, the two pre-transfer failures, and the Use book now says exactly that ("If a Display attempt finds the staged body already gone"). `remoteStagedMeta = null` after the take (`:2734`) disables Display (`:2567`) until a fetch sets it again (`:2435`). `use.html` 5.6 and `dicomweb.md:207` to `:214` match.
- **D2 closed as code. AC10 is open as evidence, see S1.** `assertWorkerPolicy` fetches `/render-worker.js` and `/decode-worker.js` and pins each response's parsed policy to `WORKER_POLICY`. It uses an exact directive-set and per-directive deep equality, so `'wasm-unsafe-eval'` must be present and nothing weaker or extra may appear. The worker case asserts the worker policy and not the page policy. The page half stays in `assertPolicy`, now sharing `parsePolicy`, with its exact set and its `wasm-unsafe-eval` refusal unchanged. `WORKER_POLICY` equals `csp::worker_policy()` (`csp.rs:67` to `:69`). Mutation: `worker_policy` was given an extra `'unsafe-eval'` in `script-src`, and the release viewer was rebuilt by the probe. The probe exited 1 with `/render-worker.js: script-src`, actual `'self' 'unsafe-eval' 'wasm-unsafe-eval'` against expected. I restored the file with `git checkout`. Both probe runs below match their header records line for line.
- **S1 closed.** The `feature-availability.md:201` to `:205` sentence now matches `decode-worker.js:968` to `:1023` (stage, parse, decode, transfer) and the render worker's CPU raster.
- **S2 closed.** The `typescript-packaging.md:193` to `:201` sentence matches the code. Samples, record and optional mask are copied with `exportDecodedFrame` (`decode-worker.js:974` to `:996`). The record is parsed in the worker and not transferred (`:977` to `:978`). Only samples and mask are transferred (`:1002` to `:1011`). Facts go to both the port and the page (`:1020` to `:1021`).
- **S3 closed.** The 5.6 window paragraph matches `remote.rs:1185` to `:1220`. The automatic window is computed over the frame's own samples with LINEAR_EXACT and window source 1. The refused case is window source 2, and only then does the page use the request window or refuse with `window` (`page.html:3181` to `:3188`). The resolution order (own group, shared group, top level) matches `resolve_element`.
- **S4 closed.** The 5.1 addition names the five `/lib/ocelli-core/` leaf modules the decode worker imports (`decode-worker.js:187` to `:191`, `:300` to `:304`). It also says why the workers import them: a module worker gets no import map, and `index.js` reaches `dcmjs` through `tid1500.ts` and others, which only the page's import map at `page.html:7` resolves. The render worker's set (`render-worker.js:370` to `:387`) is a superset, as "its own leaf set beside them" says. The README now names `npm run build -w @ocelli/core` and `/lib/ocelli-core/`, and its `library` sentence matches `serve.rs:1039` to `:1046`.
- **S5 closed.** `npx eslint --print-config examples/viewer-react/probe-decode-worker.mjs` now shows the typed parser, the file in `allowDefaultProject`, the same 19 named worker globals and `ocelli/no-wasm-memory-view` at 2. Its rules and globals are identical to `decode-worker.js`'s printed config. Mutation through `--stdin --stdin-filename`: `postMesage` is red under `no-undef`. The probe worker now uses the bare `self` and `postMessage`, and the `eslint.config.js` comment is true. The allowance list is unchanged.
- **N1 closed.** The overlay row now says the remote route draws the frame's presentation mask. That matches the decode worker's mask export and transfer and the render worker's acceptance.
- **N2 closed.** D-34 and D-35 read "completion pending F-202's close". Only those two clauses changed in `docs/hld/`.
- **N3 closed.** The `csp-policy.test.ts` message now says the `ok` assertion catches a refused compile. `drawnByteLength` is asserted at 4. The offset-68 comment cites the route's record layout and the WebAssembly specification's little-endian order.
- **N4 closed.** In `use.html`, the window wording no longer calls a Modality LUT Sequence part of a window (see N1 for the remaining containment detail). `codecs.md:1143` now reads "a registry built from the same six registrations", which matches `remote.rs:1907` to `:1912` against `preview.rs:2617` to `:2622`. `build-targets.md:100` to `:102` separates the `wasm` module reply from the `library` reply, which matches `serve.rs`.

## Verified clean

- The diff touches README, `DEVIATIONS.md`, five LLD files, `eslint.config.js`, the two probes, the probe worker, `csp-policy.test.ts`, `use.html` and the pass 1 report. No page script, no Rust file and no ledger (BACKLOG, tracker, AS_BUILT, sprint state, verify ledger) changed.
- `assertPolicy` keeps its exported signature, and nothing outside the probe calls it.
- No story ID appears in an added README or `use.html` sentence.

## Commands

All run with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202v3-rev`. `NODE_OPTIONS` named a missing preload module, so node commands ran under `env -u NODE_OPTIONS`.
- `npm run lint`: exit 0.
- `npx tsc --build --force`: exit 0.
- `npx vitest run examples/viewer-react`: 11 files, 48 passed.
- `node examples/folder-viewer/csp-probe.mjs`, bounded with `with-timeout.sh 590`: exit 0, seven PASS lines (pages, worker-policy, tampered, compressed 7 rows, region, save, no-wasm-unsafe-eval), Chromium 151.0.7922.34. Equal to the header record.
- The same probe with `worker_policy` mutated: exit 1, red at `/render-worker.js: script-src`. Restored.
- `node examples/viewer-react/csp-probe.mjs`, bounded with `with-timeout.sh 300`: 15 passed, 0 failed, 0 not run. `decode-in-worker` read "samples 4 (one f32 modality sample), parse_count 1, page without 'wasm-unsafe-eval', worker and module with it, 9 requests, no render module, no violation". Equal to the header record.
- `python3 scripts/deviation_check.py`: OK, 35 deviations.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2116 files.
- `cargo test -p ocelli-folder-viewer`: 646 passed, 0 failed.
- The folder-viewer tests again wrote `target/f216-runs/corpus-identity.txt` at the worktree root, which is gitignored. I removed it.
- `git status` matches what I found: the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
