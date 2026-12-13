# F-304, Browser consumer proof outside the workspace

**Status**: approved
**Epic ref**: E17.11
**Sprint**: S52
**Estimate**: 1w in the backlog. Re-sized at design to 4 d, provisional, see "Approach"
**Implementer**: a Claude agent for every part, the template, the runner, the gate wiring and the native byte producer. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).

Every repository `file:line` was read on `sprint/s52` at `7b70c908`. The migration target was read, read only, at `/data/projects/dicom-tools/frontend`, branch `feature/operator-workspace`, HEAD `a885d19a`. The earlier draft is `.claude/scratch/s50-designs/R6.md`, read on `sprint/s49` at `c0f27333`. F-300 and F-301 were drafted in parallel. Each name they own is marked **A1** to **A8** under "Sibling interfaces, reconciled", and every row is now settled against the approved F-299, F-300 and F-301 plans of the 2026-12-08 design round.

## Normative source, transcribed

- HLD section 24, `docs/hld/21-worker-protocol.md:29`, quoted in a table cell to keep its punctuation verbatim:

  |  |
  |----|
  | Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas. Decode workers never touch the GPU; the render worker never decodes. |

- Decision D3, CLAUDE.md: "Pixels never cross the boundary."
- The embedding policy, `docs/lld/typescript-packaging.md:407-415`, F-228: "An embedding page that loads the Ocelli worker and the wasm module needs exactly four directives, and it needs the same header on every response, the worker script included", and the marked block

  ```text
  Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
  ```

  and `:428-431`: "the worker's wasm compile obeys the worker response's policy, not the page's. A header on the HTML document alone leaves the worker unrestricted in Chromium".
- The tier C byte rule, `crates/ocelli-render/src/colour.rs:578-589` (`display_index`): the tier C channel store "compares with the exact half, so the float just below a tie stays on the lower byte, and since F-239 it sends an exact tie to the even byte."
- HLD 18.2, `docs/hld/15-lut-chain.md`, character for character:

  ```text
  // PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
  // c' = c - 0.5 ; w' = w - 1
  // x <= c' - w'/2 -> ymin
  // x > c' + w'/2 -> ymax
  // else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
  ```

  and the HLD 18.3 table rows for centre 40, width 400, LINEAR: `-160 -> 0.000`, `40 -> 127.819`, `240 -> 255.000`, `-60 -> 63.910`.
- HLD 18.1: `Modality(sv.0 * slope + intercept)`.
- The view mapping, `docs/lld/viewport.md:25-42`: "Image space origin is the top-left corner of texel `(0, 0)`." "1. Spacing scales the offset from the centre. Column millimetres scale x. Row millimetres scale y." "4. Scale is `fit_scale * zoom`." "The scale is the largest one that places the axis-aligned bounds of the transformed image inside the canvas. The leftover margin is split equally on that axis." And `:44-47`: the raster "divides the device position by the device pixel ratio first, then multiplies `(css_x, css_y, 0, 1)` by it and truncates with `i32` toward zero."
- Inventory need 23, `.claude/scratch/migration-target-inventory.md`: "Runtime-loaded, same-origin, no-CDN distribution (vendored assets)."
- CLAUDE.md hard rule: "No patient data in git, ever." The corpus lives under ignored `corpus/data`.

## Answered decisions this plan reuses

- **The RGB frame is synthetic.** INDEX.md routine choice 7, taken at its recommendation by the operator on 2026-12-03 (decision 5): "adding a licensed real RGB row if one is found in S50, else the synthetic `sc_rgb_interleaved.dcm` and say so." Confirmed by the operator on 2026-12-08 in the S52 design round. Re-checked on 2026-12-08: `corpus/manifest.tsv` has 145 rows, 44 real. The real rows are 27 CT, 15 MR, 1 DX and 1 US, and the one US row is tagged `greyscale-8bit`. No real colour row and no PT row were added in S50 or S51. **So this proof draws a real CT and the synthetic RGB frame `synthetic/sc_rgb_interleaved.dcm`, and the backlog row's clause "a real RGB frame" is not met.** It is an open evidence gap, AC17, because the corpus has no real colour row. It is not a passed criterion and is never reported as one.
- **Exact byte equality with the native tier C producer.** INDEX.md routine choice 26, recommendation taken: "exact byte equality between the browser and the native tier C producer".
- **Option A.** Ocelli draws into the caller's element, CPU raster on every tier (operator, 2026-12-02).
- **No publication.** Publishing is F-308 through `/release`.

## What the existing proofs already do, and what this story adds

Four proofs exist. None draws an image.

| Proof | Where | What it shows | Gate |
|---|---|---|---|
| Node consumer | `scripts/package_check.py` `check_consumer` (`:671-764`) | three tarballs installed in a temp directory outside the workspace, `loadCore` plus `ocelli_version()`, render and decode modules told apart by `apply_commands`, types under `bundler` and `node16` | `packages`, floor |
| README examples, static | `packages/core/browser/readme.mjs --check` | the installed README's JavaScript parses and imports only public entries | `packages`, floor |
| README examples, browser | `packages/core/browser/readme.mjs` with no argument (`:84-205`) | Vite builds the README examples against local tarballs, Chromium loads the wasm, an aborted wasm request shows `CoreLoadFailed`, a two-row QIDO | none. F-294 AC3 ran it by hand. `grep -n readme.mjs bin/ocelli.sh` finds nothing |
| CSP probe | `examples/viewer-react/csp-probe.mjs` | the strict policy's minimality, every-response rule, blob refusal, one decode in a probe-owned worker | pure parts in `npm run test`, inside the workspace, not from tarballs |

This story adds: a bundled React app built from the installed tarballs with the target's own bundler versions and base path, the packaged decode and render workers started from inside `node_modules/@ocelli/core/dist`, the strict policy on every response, Part 10 files loaded by URL, and drawn pixels checked two ways. It reuses `readme.mjs`'s install and static-server code by moving it into a shared module rather than copying it, and it puts the browser run in a gate, which the README browser proof never was.

## What the specification does not cover

1. **How a bundled app reaches a worker inside a dependency.** A1 says the workers are constructed as `new Worker(new URL("./stack-*.worker.js", import.meta.url), { type: "module" })`, the `packages/core/src/video.ts` pattern. Whether Vite 8's build and its dev-server dependency pre-bundling keep that URL valid for a file inside `node_modules/@ocelli/core/dist` is not stated anywhere in the repository. AC6 measures both modes.
2. **How the app serves `@ocelli/wasm`.** The target serves its imaging library from `/vendor/` and the app from `/app/` (`frontend/vite.config.ts` `base: '/app/'`, `../src/dicom_tools/viewer/app.py`). Decision: the template copies `node_modules/@ocelli/wasm/dist` to `public/vendor/ocelli-wasm/`, builds with `base: '/app/'`, and passes the two glue URLs through A2's `StackModuleUrls`. That is the shape the port will use.
3. **Which bundler.** The workspace has Vite 7.3.7. The target locks Vite 8.4.0, `@vitejs/plugin-react` 6.3.0, React and React DOM 18.3.1 and TypeScript 7.0.2 (`frontend/package-lock.json`). Decision: the template pins exactly those five, so the proof runs on the target's toolchain. They install from the registry into the temp directory, as `check_consumer` already installs `dcmjs`. Transitive versions are not locked, and the runner prints every resolved top-level version as part of its evidence identity.
4. **Which policy.** The target's own header (`app.py:332-347`) is a superset, directive by directive, of the strict embedding policy: `script-src` adds `'unsafe-inline'` and `blob:`, `worker-src` adds `blob:`, `connect-src` is `'self'`. A source list that permits more never refuses what a smaller one permits. Decision: test under the strict policy only. A pass there implies a pass under the target's.
5. **The expected bytes.** Two observations, kept separate because they prove different things. Internal consistency: the browser bytes equal the native tier C producer's (routine choice 26). Independent correctness: sampled pixels equal values the runner computes from the file with PS3.3 formulas and the mapping in `docs/lld/viewport.md`, never from Ocelli code.
6. **The native producer.** No native entry today draws one Part 10 file at a chosen CSS extent through the same decode and `Session` raster the wasm render worker uses. `compare produce` (`tools/oracle/src/produce_current.rs`) reproduces cornerstone's reference views from a reference run and samples with cornerstone's coverage offsets, so it is the wrong producer. Decision: an ignored native test, `crates/ocelli-wasm/tests/consumer_bytes.rs`, driven by environment variables. F-301's approved plan provides no equivalent (A7).
7. **Where the run is gated.** INDEX.md routine choice 27 left the arm to the gate owner, and routine choice 21 left F-301's `stack.mjs` arm to the lead and gate owner. Decision, to be coordinated with F-301 so both land in the same arm: the floor variant joins `viewer-browser-hosted`, whose CI job already has the Rust toolchain, `wasm-pack`, Python with `uv sync`, and Playwright Chromium (`.github/workflows/ci.yml:506-540`). The corpus variant joins `viewer-browser`. The `packages` arm stays browserless. The F-301 draft puts `stack.mjs` in `workflow-gate.sh` for both scopes, which agrees.

## Sibling interfaces, reconciled

Each row was an assumption from an earlier draft and is now settled by the approved plan named in its source column. A name changed in a later review changes the template, not the design.

| # | Interface | Source | Consequence here |
|---|---|---|---|
| A1 | The decode and render workers ship in `@ocelli/core/dist` and are started from a relative `new URL(..., import.meta.url)`, the decode pool by `openStackDecodePool` and each view's render worker by `startStackRenderWorker` | F-300 approved, scope items 1 and 10 | AC4 and AC6 test that construction |
| A2 | The host names the two module URLs, `StackModuleUrls { render, decode }`, in `openStackDecodePool`'s options, because `@ocelli/core` imports no wasm glue | F-300 approved, `packages/core/src/video.worker.ts:11-12` | the template passes them once, to the pool |
| A3 | A typed facts record with `kind` of `"monochrome"` or `"rgb"` | F-300 approved, `FrameFacts` | AC7 reads it |
| A4 | `createStackView`, `<OcelliStackView>`, one `StackDecodePool` from `openStackDecodePool` shared by both views, one render worker per view (D-36), `StackDisplay`, `ShowResult` with `status` `shown`, `superseded` or `refused` | F-300 and F-301 approved, routine choice 17's name `StackView` | the template's two views take the same pool. The backlog title says "StackViewport", routine choice 17 says `StackView` |
| A5 | A stack entry names the 0-based frame of a multi-frame file, `StackEntry = FrameSource { url, frame }` | F-299 and F-301 approved, the operator's frame-selection answer of 2026-12-08 | AC10 builds `{ url, frame }` from a target-style URL |
| A6 | `view.clear()` blanks the canvas and refuses late frames by epoch | F-301 approved, `clear()` and `clearCpuCanvas` | AC12 |
| A7 | A native entry can draw a file through the remote decode route and `Session::draw_committed_mono` and `draw_committed_rgb` at a given CSS extent and device pixel ratio. `Session` is public (`crates/ocelli-wasm/src/lib.rs:112`), its draws are native-callable (`session.rs:1421`, `:1436`), and `remote` is a public module (`lib.rs:136`). F-301's approved plan provides no such producer, so this story writes `consumer_bytes.rs`. Whether one native test may enable both the `render-worker` and `decode-worker` features is for the implementer to establish | `crates/ocelli-wasm/tests/remote_display.rs` drives `Session` natively | if not, the producer is two calls joined by the decoded sample buffer |
| A8 | The view honours Pixel Spacing in its mapping, `docs/lld/viewport.md` step 1, for the secondary capture RGB frame as for CT, through F-300's aspect forwarding (F-300 AC22) | `docs/lld/viewport.md`, F-300 and F-301 approved | AC8's positions depend on it. Were it not honoured, AC8's RGB positions would move to square texels: image 20 by 12 units, fit scale 10, texels 10 by 10 px, image 120 px tall with a 60 px margin above, so texel `(i, j)` is sampled at `(10 j + 5, 60 + 10 i + 5)`. The expected values do not change |

Declared dependencies are F-300 and F-301. **F-299 is a source-level dependency the backlog omits**, because every frame here loads by URL (INDEX.md finding 8 said the same of R6).

## Problem and reproducer

Reproducer: `npm pack` the three packages, install them in an empty directory, write a Vite app that shows a CT by URL. Today it cannot: the `@ocelli/core` tarball carries only the video workers, there is no published call that creates a canvas and starts workers, and the React binding renders a `div` with `drawing: "unavailable"` (`packages/react/src/useOcelliViewport.ts`, `TIER_C_DRAWING` at `packages/core/src/viewport.ts:54`). After F-299, F-300 and F-301 the calls exist, and no test shows that an app outside the workspace, built by the target's bundler under a same-origin policy, can use them. A failure here would first surface in S53's trial port, which is the defect class CURRENT_SPRINT.md names: "A public API that passes its own tests and fails the app that calls it."

Changed since R6: `packages/wasm/dist` no longer exists in the tree, and `npm pack` of `@ocelli/wasm` rebuilds both modules in its `prepack` (`packages/wasm/scripts/stage.mjs`), so R6's "stale S48 module" risk (INDEX finding 20) is closed by the existing prepack and the `packages` gate's build-id refusal. R6 proposed a new `scripts/consumer_browser/` tree. F-294 has since added `readme.mjs` with the install and serve code this needs, so the plan extends that instead. The target moved too: since `a67271a8` (2026-12-03) its `imageIdFor` (`frontend/src/viewer/cornerstone.ts:214-219`) passes a trailing `frame=N` to the loader, which reads it as a 0-based frame index (the vendored loader's `ze(dataSet, frame)`), so the port needs frame selection by URL and AC10 proves it.

## Scope, API and compatibility

No library API change. In scope:

- `packages/core/browser/consumer-kit.mjs` (new): `installPacks`, the static server, the temp-directory lifecycle, moved out of `readme.mjs` with their behaviour unchanged. The server gains an optional header map, applied to every response.
- `packages/core/browser/readme.mjs`: imports the kit. No behaviour change.
- `packages/core/browser/stack-consumer/` (new, tracked, outside every workspace `tsconfig` and the ESLint TypeScript project, because it compiles only against installed tarballs): `package.json` with the five exact pins and the three `@ocelli/*` dependencies the runner fills with tarball paths, `vite.config.mjs` (`base: '/app/'`, the React plugin, and `optimizeDeps.exclude: ['@ocelli/core']` only if AC6 needs it), `tsconfig.json`, `index.html`, `src/main.tsx`.
- `src/main.tsx`: one `openStackDecodePool` of 2 workers shared by both views (A4, D-36), two `<OcelliStackView>` sharing one `StackDisplay` held in React state, the target's Split pattern (`frontend/src/pages/StudyPage.tsx:675-706`). Entries come from the page's query string, so one build serves every case. A target-style URL ending in `frame=N` is split into `{ url, frame }` by the same three lines `imageIdFor` uses, which F-306's guide gives the port, so the server still receives the URL without the frame part, as the incumbent's loader sends it. The page writes each `ShowResult` and each view's `facts.kind` into `data-` attributes the runner reads, and exposes the view handles for `clear()` and the late-load case.
- `packages/core/browser/stack-consumer.mjs` (new): the runner. Packs, installs, type-checks the template with TypeScript 7.0.2, builds, serves, drives Chromium from `tools/bench`'s Playwright, compares.
- `crates/ocelli-wasm/tests/consumer_bytes.rs` (new, `#[ignore]`, A7): reads `OCELLI_CONSUMER_FILE`, `_FRAME`, `_CSS_W`, `_CSS_H`, `_DPR`, writes the drawn RGB bytes to `OCELLI_CONSUMER_OUT`. Not run by `cargo test` without `--ignored`, so it adds nothing to the `test` gate.
- The fixtures: served at `/files/ct.dcm`, `/files/rgb.dcm`, `/files/mf.dcm`, each with `?_cb=1` as the target's URLs carry, plus `/files/missing.dcm` answering 404 and `/files/slow.dcm` answering after a release signal from the runner.
- Gate wiring in `examples/folder-viewer/tests/browser/workflow-gate.sh`: `--floor` in the hosted scope, `--corpus` in the full scope.

Frames by variant:

| Variant | CT | RGB | Multi-frame | Where |
|---|---|---|---|---|
| floor | `synthetic/ct_series_uniform/slice_000.dcm` | `synthetic/sc_rgb_interleaved.dcm` | `synthetic/ct_multiframe_perframe.dcm` | `viewer-browser-hosted`, CI |
| corpus | `real/ct_cmb_mml/00000001.dcm`, CC BY 4.0 | the same synthetic RGB | the same | `viewer-browser`, local and equipped |

The floor variant generates its three files with `scripts/corpus_synth.py --case` into the temp directory when `corpus/data` is absent and refuses unless each SHA-256 equals its `corpus/manifest.tsv` row. No DICOM is written into the repository.

Non-goals: publishing, Safari and Firefox (the matrix stays uncertified, `docs/lld/public-api.md` "Browser matrix"), GPU drawing, overlays (F-305 has its own browser rows), performance (F-301 measures cine and memory).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| the template app | installed `@ocelli/core`, `@ocelli/react`, `@ocelli/wasm` | `/app/` base, wasm under `/vendor/ocelli-wasm/`, strict policy | two drawn canvases, `data-` results |
| `stack-consumer.mjs` | `npm pack`, Vite 8.4.0, TypeScript 7.0.2, Playwright Chromium, `consumer_bytes.rs`, dcmjs from the consumer's own install | outside the workspace, temp directory | pass, or a named failure with counts |
| `readme.mjs` (unchanged consumer of a changed provider) | `consumer-kit.mjs` | as today | as today, AC15 |
| `viewer-browser-hosted` (CI) | `workflow-gate.sh` | floor frames only | gate exit code |
| `viewer-browser` (local, equipped) | `workflow-gate.sh` | corpus CT added | gate exit code |
| F-306's worked example | this template | the guide includes `src/main.tsx` by reference | an example that compiles and runs |

Owners: the runner owns expected values and comparison. The view owns rounding (`display_index`) and mapping. The runner never imports Ocelli code to compute an expectation.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| page loaded, no frame | `index` 0 for both views | each view fetches, decodes, draws, `ShowResult` `shown` | a load failure reports `refused` and draws nothing |
| view 1 showing CT | entry replaced by `/files/missing.dcm` | `refused` with `http` 404 | CT stays drawn, bytes unchanged (AC11) |
| view 1 showing CT | `/files/slow.dcm` requested, then `clear()` before the server answers | canvas blank, the slow frame refused by epoch | stays blank after the answer (AC12) |
| view 1 cleared | the CT entry again | draws again | n/a |

Invariant across views: one shared `StackDisplay` gives both views the same command values. Each view keeps its own frame and facts.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| temp consumer directory | the runner, `mkdtemp` under the system temp directory | the run | `rm` in `finally` | removed on success and failure, `--keep` prints it instead (AC14) |
| localhost port | the static server, port 0 | the run | `listen` resolves | closed in `finally` |
| Chromium | Playwright | the run | `launch` | closed in `finally` |
| packed tarballs | `npm pack` into the temp directory | their SHA-256, printed | install succeeds | a second run packs again, it never reuses a tarball from a previous tree |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | The runner packs the three packages from the current tree and refuses unless the installed `@ocelli/wasm/dist/build-id.json` names `git rev-parse HEAD`, the staged `git write-tree` and a clean tracked tree, by the rule `package_check.py` already applies | runner assertion, a negative self-test with an edited build id | Proving a module built from another tree | integration, Claude |
| AC2 | Every `node_modules/@ocelli/*` real path is inside the temp directory, and no file of the built `dist` contains the repository root path | runner assertion | A pass that came through the workspace link to `src/` | integration |
| AC3 | The installed top-level versions are exactly Vite 8.4.0, `@vitejs/plugin-react` 6.3.0, React 18.3.1, React DOM 18.3.1 and TypeScript 7.0.2, printed, and `tsc --noEmit` with that TypeScript passes over the template | runner | Proving on the workspace's Vite 7 only. Types that resolve only inside the workspace | integration |
| AC4 | The app is built with `base: '/app/'`, served at `/app/`, loads the glue and both `.wasm` files from `/vendor/ocelli-wasm/`, and starts both packaged workers from the built output, each request answered 200 | Playwright request log | A worker URL that only resolves at the root base. A glue that loses its sibling `.wasm` after hashing | integrated browser |
| AC5 | Every response carries the policy read from the `<!-- ocelli:csp -->` block of `docs/lld/typescript-packaging.md`, worker scripts included. The page records zero `securitypolicyviolation` events, the CDP `Audits` domain reports zero Content Security Policy issues for the page and every worker target, and no request leaves the test origin | Playwright listeners and a CDP session | A blob worker, an inline script, a CDN fetch. A header on the document only | integrated browser |
| AC6 | `vite build` then serve, and `vite dev`, both draw both views. If `vite dev` needs `optimizeDeps.exclude: ['@ocelli/core']`, the template carries it and the runner prints that it was needed, for F-306's setup section | runner, both modes | A worker that 404s under dependency pre-bundling, found by the port instead | integrated browser |
| AC7 | View 1 shows the CT at `/files/ct.dcm?_cb=1`, view 2 the RGB frame at `/files/rgb.dcm?_cb=1`. Each `ShowResult` is `shown`, and `facts.kind` is `monochrome` and `rgb` | page `data-` attributes | A view that resolves without drawing | integrated browser |
| AC8 | Independent samples, canvas 200 by 240 CSS at device pixel ratio 1, fit, file window. RGB (PS3.3 C.7.6.3.1.3, `PlanarConfiguration` 0, `Rows` 12, `Columns` 20, `PixelSpacing` `0.5\0.25`, so rows 0.5 mm and columns 0.25 mm): image 5 by 6 mm, fit scale 40 CSS px per mm, a texel 10 px wide and 20 px tall, no margin. Canvas pixel `(10 j + 5, 20 i + 10)` shows texel `(i, j)`, whose stored value is `R = floor(255 j / 19)`, `G = floor(255 i / 11)`, `B = floor((R + G) / 2)` (`scripts/corpus_synth.py` `rgb_ramp`). Hand values: `(0, 0)` gives `(0, 0, 0)`, `(5, 10)` gives `(134, 115, 124)`, `(11, 0)` gives `(0, 255, 127)`, `(0, 19)` gives `(255, 0, 127)`, `(11, 19)` gives `(255, 255, 255)`. Shown as stored, so each byte equals the stored value exactly. CT: 16 points at texel centres, expected byte from the file's stored value read by the consumer's own dcmjs, through HLD 18.1 and LINEAR (PS3.3 C.11.2.1.2, `ymin` 0, `ymax` 255), required within 0.5 of the real-valued `y`, a point within 0.001 of a half-integer excluded. The runner's formula self-tests against the four HLD 18.3 LINEAR rows before use | runner, element screenshot at device pixel ratio 1 with `--force-color-profile=srgb` | A colour frame windowed: LINEAR at centre 127.5 width 255 maps 134 to 134.53, byte 135, so `(5, 10)` goes red. LINEAR_EXACT used for a LINEAR file. Rows and columns swapped. Pixel Spacing applied the wrong way round | integrated browser, independent |
| AC9 | The two element screenshots equal, byte for byte over every pixel, the RGB bytes `consumer_bytes.rs` writes for the same file, frame, CSS extent and device pixel ratio. A difference reports its count, its first position and its maximum, and fails | runner calls `cargo test -p ocelli-wasm --test consumer_bytes -- --ignored` per frame | A wasm build that differs from the native raster. A packaged worker that picks a different publisher | integrated browser against native, consistency |
| AC10 | The target-style URL `/files/mf.dcm?_cb=1&frame=1` (the target's 0-based convention) becomes the entry `{ url: "/files/mf.dcm?_cb=1", frame: 1 }` and shows frame 1 of `synthetic/ct_multiframe_perframe.dcm`: AC8's CT rule over frame 1's stored values passes and over frame 0's fails at a named point. The server log shows one request, for the URL without `frame=` | runner | Frame 0 always. A 1-based index. The frame left in the fetched URL | integrated browser |
| AC11 | After view 1 draws the CT, its entry changes to `/files/missing.dcm?_cb=1`. `ShowResult` is `refused` with code `http` and status 404, and view 1's screenshot is byte-identical to before | runner | A refusal that blanks the view or draws a partial frame | integrated browser |
| AC12 | `/files/slow.dcm` requested in view 1, then `clear()` before the server answers. View 1's screenshot equals the template's fixed page background colour at every pixel, and stays so 500 ms after the server answers. Separately, setting `width = 0` on the view's canvas element, as the target's `blankCanvases` does (`frontend/src/session/clear.ts:29-39`), throws `InvalidStateError`. Both observations are printed for F-306 | runner, a page probe | A late frame drawn after a session clear, the PHI hygiene row. A guide that advises the target's width reset | integrated browser |
| AC13 | The floor variant runs with no `corpus/data`, generating its three files and refusing a digest that disagrees with the manifest. The corpus variant adds the real CT. Both pass on this Linux host | `node packages/core/browser/stack-consumer.mjs --floor` and `--corpus` | A proof that only runs on the operator's machine. A generated fixture that drifted from its manifest row | integration, CI and local |
| AC14 | After a pass, a failure and an interrupt, nothing the run created remains under the system temp directory or the scratchpad | runner exit check, a forced-failure self-test | A full disk on a CI runner | integration |
| AC15 | `readme.mjs --check` (in `packages`) and its browser mode still pass after the kit is factored out, and `package_check.py`'s consumer smoke is unchanged | `gate packages`, a manual `readme.mjs` run | A refactor that breaks F-294's proof | integration |
| AC16 | The equipped rerun: the floor and corpus variants pass on the operator's Mac in sprint verification. A Linux run is not claimed as equipped evidence | `gate --sprint` on the Mac | Substituting the Linux host | external, operator, sprint verification |
| AC17 | The backlog row's "a real RGB frame": open evidence gap, not met. The corpus holds no real colour row (`corpus/manifest.tsv`, 2026-12-08: 44 real rows, 27 CT, 15 MR, 1 DX, 1 greyscale US), so this story proves the packaged route on the synthetic `sc_rgb_interleaved.dcm` only. Prerequisite to close it: a licensed real RGB row added to the corpus, then the corpus variant reruns with it as view 2's frame | the corpus variant, once the row exists | Reporting the synthetic frame as the backlog's real RGB frame | open, owner the operator and the corpus owner. Not a passed criterion at this story's close |

## Approach

Order: 1. Move `installPacks`, the server and the temp lifecycle into `consumer-kit.mjs`, AC15 green. 2. The template and runner on the floor frames, AC1 to AC5 and AC7. 3. AC8's independent samples with the formula self-test. 4. `consumer_bytes.rs` or F-301's equivalent, then AC9. 5. AC6's dev mode. 6. AC10 to AC12. 7. The corpus variant and the gate wiring, AC13, AC14. Each comparison is shown red once by a deliberate mutation before it is trusted: a template that windows the colour view (AC8 red), a producer run at device pixel ratio 2 (AC9 red), frame 0 forced (AC10 red).

Rejected:

- Extending `examples/viewer-react`. It lives in the workspace and resolves `src/`, so it proves nothing about tarballs (`docs/lld/typescript-packaging.md` "Why the consumer install is outside the workspace").
- A new `scripts/consumer_browser/` tree as R6 proposed. `readme.mjs` already holds the install and serve code, and a second copy would drift.
- Serving the wasm through a Vite `?url` import. The glue fetches `ocelli_wasm_bg.wasm` beside itself, and a hashed glue loses its sibling.
- Reading pixels back through a worker message. That is a pixel getter across the boundary, D3. The browser's composited screenshot is the observation.
- `compare produce` as the native producer, for the reason in item 6 above.

Size: kit 0.5 d, template and runner 1.5 d, independent samples 0.5 d, native producer and AC9 0.5 d, dev mode and AC10 to AC12 0.5 d, corpus variant and gate wiring 0.5 d. Provisional 4 d against the backlog's 1w and R6's 2 to 3 d. The increase over R6 is the target's own toolchain and base path, the native producer, the multi-frame and clear cases, and the gate wiring R6 left open.

## Dependencies, write ownership and resources

- Declared: F-300, F-301. Source-level: F-299 (every load is by URL, and A5's `{ url, frame }`). Not F-305: the template has no overlay. F-306 depends on this story for its worked example.
- Safe order: after F-301 integrates. The kit refactor (step 1) can land earlier, since it changes no behaviour.
- Writes: `packages/core/browser/consumer-kit.mjs`, `packages/core/browser/readme.mjs`, `packages/core/browser/stack-consumer.mjs`, `packages/core/browser/stack-consumer/**`, `crates/ocelli-wasm/tests/consumer_bytes.rs`, `examples/folder-viewer/tests/browser/workflow-gate.sh`, the root `package.json` (`test:consumer` script), the ESLint and `tsconfig` excludes for the template directory, `docs/lld/typescript-packaging.md`, `README.md`.
- Shared: `workflow-gate.sh` with F-301 (`stack.mjs`), so one arm decision and serial edits. `scripts/package_check.py` is not written by this story.
- Exclusive resources: Chromium, a localhost port, the wasm build during `npm pack`. The pack builds both release modules, so the run is minutes long and is not added to `packages`.

## Verification and evidence reuse

Focused, on this Linux host: `node packages/core/browser/stack-consumer.mjs --floor`, `--corpus`, `--dev`, the self-tests, `cargo test -p ocelli-wasm --test consumer_bytes -- --ignored` with the floor files, `node packages/core/browser/readme.mjs`, `bin/ocelli.sh gate packages`, `bin/ocelli.sh gate viewer-browser-hosted`, `bin/ocelli.sh gate viewer-browser` without equipped mode. Final: the feature profile at the integration tree. Equipped verification later on the operator's Mac, AC16.

Evidence identity printed by every run: HEAD, the staged tree, each tarball's SHA-256, the resolved Vite, plugin, React and TypeScript versions, the Chromium version, the frame files and their SHA-256. Any change to `packages/*`, `crates/ocelli-wasm`, the template or the runner invalidates the result. The route claimed is the CPU raster, which is the same route on every tier, so the Linux Chromium run is real evidence for this story's claim. It is not equipped evidence and is not recorded as such.

Development verification runs on Linux. In `gate corpus` the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no. The runner reads the browser's composited screenshot, not a library getter, and the native producer is a test.
- Render-loop allocation: not touched
- unsafe: none
- Tier A (WebGPU): degraded, the packaged render worker draws through the CPU raster on every tier under Option A (A1). The run records the browser and makes no GPU claim
- Tier B (WebGL2): degraded, the same CPU raster, the same honesty
- Tier C (CPU): full, the route this story proves

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| browser | AC4 to AC12 | `packages/core/browser/stack-consumer.mjs` |
| fixture | AC8's expected values, hand-computed in this plan from PS3.3 C.7.6.3.1.3 and the `rgb_ramp` definition, and the runner's LINEAR self-test against HLD 18.3 citing PS3.3 C.11.2.1.2 | the runner's self-test and AC8 rows |
| integration | AC1 to AC3, AC13 to AC15 | the runner, `gate packages`, `gate viewer-browser-hosted` |
| open | AC17, the real RGB frame the corpus lacks | none until a real colour row exists |
| native | AC9's producer | `crates/ocelli-wasm/tests/consumer_bytes.rs` |

The arithmetic under test is F-300's and F-301's, and their fixtures carry it. AC8 is an independent check that the packaged path draws what the specification says, AC9 that it draws what the native raster draws.

## Parity surface covered

None directly. The STACK row of `docs/hld/B-parity-surface.md` is F-301's. This story proves the packaged route of it.

## Deviations

None.

## LLD impact

`docs/lld/typescript-packaging.md`: a "Browser consumer proof" section beside the Node consumer, naming the template, the pinned toolchain, the base path and vendor layout, the two comparisons, and the arm. `docs/lld/public-api.md` "Browser matrix" gains nothing, because one Chromium observation is not a certified row.

## User-facing documentation impact

`README.md`: the install section shows copying `@ocelli/wasm/dist` to a same-origin `vendor/` path, the two module URLs, and the policy header, as the template does. `examples/folder-viewer/src/use.html` and `more.html`: no change, the folder viewer does not use the packaged stack view.

## Open questions

None material and open. Answered by the operator, 2026-12-08, S52 design round, "Accept all recommendations":

- **The RGB frame.** The synthetic `sc_rgb_interleaved.dcm`. What it changed: the plan now states plainly that the backlog's "a real RGB frame" is not met because the corpus has no real colour row, recorded as the open evidence row AC17 with its owner and the prerequisite that would close it, never as a passed criterion.
- **Frame selection.** An explicit `{ url, frame }`, 0-based. What it changed: A5 is settled and AC10 builds its entry from a target-style URL.
- **Two views.** One render worker per view and one shared decode pool, D-36. What it changed: A1, A2 and A4 name `openStackDecodePool`, and the template's two views share one pool.
- **Implementers.** Every part is implemented by a Claude agent and reviewed by a separate Claude agent who is not its author, no GLM.

Answered earlier and reused: exact byte equality (routine choice 26, operator decision 5 of 2026-12-03). Routine choices made here and stated above: the target's toolchain pinned in the template, the strict policy only, the gate arms (coordinated with F-301), the native producer location.

## Implementation notes

Recorded after implementation review pass 1, 2026-12-09.

- **AC8, grey rule amended.** The row's "required within 0.5 of the real-valued `y`" is replaced by "each point draws exactly the cornerstone3D 1024-wide ramp byte of its LINEAR value". Grey LINEAR and LINEAR_EXACT draw through that ramp for parity with the reference, `crates/ocelli-render/src/colour.rs:453-460`, so a correct build lands up to `0.5 + 255 / 1023` from `y`. Measured: the multi-frame frame 1 at 0.671 and the corpus CT at 0.564, which the original rule would refuse. The runner restates the ramp from that description and checks it against the LINEAR_EXACT row of `docs/lld/pixel-pipeline.md`.
- **AC11.** `ShowResult`'s refused arm carries no HTTP status, so the 404 is read from the host's request log beside `code` `http`.
- **AC8 mutation.** The render worker never windows a colour frame, so "a template that windows the colour view" is unreachable through the API. The run uses `--mutate invert` instead.
- **AC3 and AC2 strengthened.** A second `tsc --noEmit --skipLibCheck false --listFiles` refuses a declaration that names a workspace-only type, and refuses any file it read whose real path is outside the consumer directory, TypeScript's own library files aside. It also requires at least one file from the installed `@ocelli/core`. A module id recorder on `vite build`, main and worker bundles, takes the real path of every id and refuses any outside the consumer directory, apart from a named list of Vite virtual ids. `--mutate workspace-type`, `paths`, `alias` and `symlink-alias` drive these red, the last through a link inside the consumer to a core outside it.
- **StrictMode.** The template renders under `StrictMode`, as the target's entry does, so dev mode mounts, unmounts and remounts each view on one host. `--mutate missing-destroy` removes the hook's `destroy()` and goes red.
- **The self-test runs first.** Every `--floor` and `--corpus` run, the gate arm's included, runs the `--self-test` arithmetic before anything else and stops if it fails.
- **AC5's observers** cover the AC10 page as well as the first, its `securitypolicyviolation` events and its CDP issues, workers included.
- **Writes, added.** `crates/ocelli-wasm/src/lib.rs` re-exports `FramePayloadIdentity`, which `Session::apply_frame_commands_with_aspect` takes and `consumer_bytes.rs` must name. The native producer runs with `--features decode-worker`.
