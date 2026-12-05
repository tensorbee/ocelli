# F-202 slice V3, independent review pass 1: 2 defects, 5 smells, 4 nitpicks, verdict not clean

Reviewed tree: HEAD `b769bc9a`, "F-202, slice V3, the Use book and README for the worker decode route, the LLD brought to current reality, D-34 and D-35 marked integrated, and the React probe's decode-in-worker case", over `db2e83c2`. Read against `.claude/scratch/F-202-completion-audit.md`, `.claude/scratch/F-202-sliceV-extract.md` (AC10 and AC13) and the plan's `## LLD impact` and `## User-facing documentation impact` sections.

## Defects

- **D1. The Use book's refetch paragraph and `docs/lld/dicomweb.md`'s "the panel says so" describe a sentence the panel does not show.** `use.html` section 5.6 says that after the take "a retry needs a genuine refetch ... and until then the panel reads 'The staged remote instance is no longer held. Fetch the instance again.'" `dicomweb.md:210` says a re-display "needs a genuine refetch and the panel says so". On the tree, a successful take sets `remoteStagedMeta = null` (`page.html:2734`), so Display is disabled (`:2567`). Show local then runs `remoteRelease`, which ends with "The DICOMweb panel is idle." (`:2296`). The "no longer held" sentence is written only at `:2717` and `:2731`, when the provider has already lost the body or the take fails, which is before any transfer. The sentence that actually asks for a refetch is the trap sentence, "The remote workers failed. Fetch the instance and display it again." (`remotePairPoisoned`, `:4262`). The plan's documentation impact names it as "the refetch trap sentence" (`F-202-design.md:2511`), and the Use book never mentions it. A reader who follows the book waits for a sentence that never appears and is not told what a worker trap reads.
- **D2. AC10 is still open: the folder-viewer probe has no worker-policy case and no run of it is recorded.** AC10's evidence column (`F-202-design.md:1793`) reads "the two probe scripts run explicitly per their own headers with the built modules and recorded in the story evidence". Its failure column includes "claiming the decode case without running it", and its stage column reads "Integrated, both probes". Write set item 20 (`:2015`) names "`examples/folder-viewer/csp-probe.mjs`, the worker-policy case", and the Tests table's guard and probe row (`:2403`) lists that file. On this tree `examples/folder-viewer/csp-probe.mjs` is unchanged since `e729d82b`. Its only policy assertions are about the page (`:68` and `:269`, no `'wasm-unsafe-eval'` on the page), and no case fetches `/render-worker.js` or `/decode-worker.js` or reads their response header. `csp.rs`'s unit tests pin the string, but they are not the probe evidence the row declares. The React probe's run is not recorded on the tree either. I ran it for this review (below), and it is green.

## Smells

- **S1. `docs/lld/feature-availability.md:202` says "the decode side stages and parses the body and rasterizes on the CPU".** The decode worker stages, parses and decodes, then transfers the samples (`decode-worker.js:1003` to `:1012`). The CPU raster runs in the render worker (`render-worker.js:9`, `bindCpuCanvas`, `publishCpuCanvas` and `publishCpuColor` at `:56` and `:114`). The tier answer is still right. The sentence names the wrong component.
- **S2. `docs/lld/typescript-packaging.md:193` to `:198` says the decode worker "transfers each fresh buffer to the render worker ... and nothing is posted back to the page".** The record copy is parsed in the decode worker and never transferred (`decode-worker.js:977` to `:978`). Only the samples and the mask go into the transfer list (`:1003` to `:1012`). The facts message is posted to the page as well as to the port (`post(factsMessage)`, `:1022`), and the page receives it (`page.html:4312`). The same file's `:492` form, "no `ArrayBuffer` travels from either worker back to the page", is the true one, and so is the Use book's 5.1 sentence.
- **S3. The section 5.6 window paragraph leaves out the automatic window.** It says the route resolves the frame's own window "from the top level or a per-frame functional group", and that "a frame whose own window cannot be used draws at the displaying cell's request window". `remote.rs:1186` to `:1220` computes the automatic window over the frame's own samples (window source 1, LINEAR_EXACT) when no usable stored pair exists. The page uses the cell's request window only when that automatic window is refused, which is window source 2 (`page.html:3181` to `:3188`), and the initial replay draws the record's window otherwise (`:3708`). A reader of the paragraph as written expects a frame that stores no window to draw at the request window or be refused with `window`. It draws its automatic window.
- **S4. The section 5.1 addition calls the two wasm builds "the leaf modules the workers import".** The workers' leaf imports are the `@ocelli/core` modules `/lib/ocelli-core/bulk.js`, `panic.js`, `load.js`, `options.js` and `ocelli-error.js` (`decode-worker.js:187` to `:191` and `:300` to `:304`, with the same shape in `render-worker.js`), and the plan's 5.1 item asks for "the leaf-module imports" (`F-202-design.md:2509`, and `:895` on why the workers get no import map). The sentence names neither these modules nor why the workers need them. The README's new prerequisite sentence also names only the two wasm builds. The remote path needs `npm run build -w @ocelli/core` too, and without it the workers' imports answer `X-Ocelli-Error: library` (`serve.rs:1044`).
- **S5. The probe worker bypasses the lint design the plan approved, and `eslint.config.js` now says something false.** Approach (`F-202-design.md:1880` to `:1905`) puts `examples/viewer-react/probe-decode-worker.mjs` in the typed block's `files` and `allowDefaultProject`, with the worker globals named and `ocelli/no-wasm-memory-view` at `error` for all three worker files. The implementer used `globalThis.` instead and left the config alone. `npx eslint --print-config examples/viewer-react/probe-decode-worker.mjs` shows `no-undef` alone: no memory-view rule, no typed parse and no named globals. A `globalThis.postMesage` typo would therefore lint clean. In this file it would only show up as the probe's 30-second timeout. The typed block's comment (`eslint.config.js:264` to `:267`) still says "the decode probe script is a later slice's file and joins the same lists when it exists". The file exists and has not joined, and no lead ruling replaced the plan's design. The `globalThis` edits in `csp-probe.mjs` (`new globalThis.Worker`, `globalThis.setTimeout`, both inside `page.evaluate`) behave the same and are only cosmetic.

## Nitpicks

- **N1.** `docs/lld/feature-availability.md:33`, the overlay row, still says "The remote route exists and applies no shutter or overlay yet, and F-247's remote half is carried to S49". On this tree the decode route builds the frame's mask (`remote.rs`, `build_frame_mask`), and the render worker accepts it (`render-worker.js:396` to `:415`). It is F-247's sentence, but it sits in a file this slice says it brought to current reality, in a sentence about the remote route.
- **N2.** D-34 and D-35 now open with "F-202 is integrated, completion pending this story's close". A register row has no "this story". "F-202's close" is the unambiguous form, and either way the wording changes again at completion.
- **N3.** The probe case's evidence is weaker than its messages say. Under the mutation below, the compile was refused and `violations` was still `[]`, so a refused wasm compile fires no `securitypolicyviolation` in the worker. The `csp-policy.test.ts` message "silence under the policy is evidence and not an unread channel" therefore overstates what the collector shows, and the `ok` assertion is what catches the refusal. The case asserts `samples`, which is `decode_staged`'s return, but not the reported `drawnByteLength`. `probe-decode-worker.mjs` cites "PS3.5's byte order on wasm32" for the facts record's offset 68. The record's layout is the route's own, and wasm32 is little-endian by the WebAssembly specification, not by PS3.5.
- **N4.** Wording. In `use.html` 5.6, "An instance whose window names a VOI LUT Sequence or a Modality LUT Sequence" is inaccurate: a Modality LUT Sequence is not part of a window, and the check is per frame, own group, shared group, then top level. `codecs.md:1143`'s "the same registry the native preview uses" is a registry built from the same six registrations (`remote.rs:1905` to `:1914`, `preview.rs:2617`), not the same instance. `build-targets.md:99`'s "A listed file that is not on disk answers `X-Ocelli-Error: wasm`" uses "listed file", which `serve.rs:960` to `:971` uses for `LIBRARY_FILES`, and those answer `library`. The `wasm` code belongs to a missing module build.

## Verified clean

**README and Use book section 4**
- `library_reply` (`serve.rs:977` to `:1055`) serves the render module from `crates/ocelli-wasm/pkg` under `/lib/ocelli-wasm/` and the decode module from `pkg-decode` under `/lib/ocelli-wasm-decode/`. A missing build answers 404 with `wasm` and the message "Run bin/ocelli.sh wasm" or "wasm-decode". The test at `serve.rs:7004` pins both commands. `bin/ocelli.sh:845` to `:846` builds `pkg-decode` with `--no-default-features --features decode-worker`.

**Use book section 5.1, the two-worker shape**
- One decode Worker, one render Worker and one `MessageChannel` per pair (`page.html:2584` to `:2591`), with the canvas taken by `transferControlToOffscreen` (`:2597`).
- `port1` travels on the decode worker's first stage (`:2788`, `:2812` to `:2815`), and that stage is the first post to a new pair's decode worker. `port2` and the canvas travel together on the render worker's first stage (`:2957` to `:2972`).
- One body per Display. Commands are packed into one buffer per `requestAnimationFrame` flush (`:3033` to `:3038`, `:4052`).
- The decode worker posts frames to the port with a transfer list (`decode-worker.js:349` to `:355`), and it posts to the page with no transfer list (`:346`).

**Use book section 5.6, the rest**
- The local source refusal while a remote frame is shown (`page.html:4365` to `:4369`).
- The decode refusal sentence (`:3130`), and the window code refusal (`:3184`).
- The colour W/L, invert and preset refusals (`:3817`, `:3881`, `:8745`, `:8901`), and the domain refusal (`:8920`).
- The ICC notice reuses `iccWarning` through `remoteIccNotice` (`:5276` to `:5299`). ICC.1:2022 matches `crates/ocelli-pixel/src/icc.rs`.
- Choosing a local source releases the body and writes the idle line (`:2239` to `:2296`).

**The refusal ordering in `remote.rs`**
- The expected triple is checked at stage (`:742`) and again before decode (`:1072` to `:1078`).
- The transfer syntax is refused as `unsupported-syntax` in `prepare_instance`, through the registry (`:1621` to `:1631`), before `cache_frame_metadata` runs (`:767`).
- Both LUT sequences are resolved first in `resolve_frame_metadata` (`:369` to `:377`) and returned before decode (`:1102`).
- The window value-count check is the first step of the window closure (`:378` to `:382`) and is returned at `:1144`, before any automatic window. `dicomweb.md`'s ordering sentence holds.

**The decode size record**
- `ci/wasm-decode-size.json` records 2429812 raw and 1040926 gzip at level 9. Its chain runs 2410896, then 2415967 (F-202, 2026-11-25), then 2429812 (F-247, 2026-11-26). It names `--accept-decode-size` as its only writer.
- The built `pkg-decode/ocelli_wasm_bg.wasm` is 2429812 bytes, with sha256 `f67ad698...`, equal to `artifact_sha256`. The history in `build-targets.md` matches all four figures.

**The rest of the LLD**
- The three false sentences the audit named are corrected. `codecs.md:891` matches `licence_check.py:1361` and `ci/notices/sources.toml:112`. `build-targets.md:77` matches the record. `dicomweb.md:207` no longer says in progress.
- `frame-open.md`'s resolver list and rules match `crates/ocelli-dicom/src/frame_presentation.rs:70` to `:330`. Its call sites are complete: `preview.rs:34` to `:37`, `value.rs:16` and `:190`, and `remote.rs`. `series_open.rs`'s `resolved_text` is a local function of its own.
- `public-api.md` holds: no F-202 change exists in `packages/*/src`, and `holdSessionBytes` and `exportDecodedFrame` were exported from `index.ts:29` to `:30` by F-035. `typescript-packaging.md`'s codec-graph paragraph matches `csp-policy.test.ts:259` to `:304`, and "the embedding policy's directives without the `worker-src` pin" matches `csp::worker_policy` (`csp.rs:67` to `:69`) against the section 5.1 policy.
- All eight files carry F-202 in their F-IDs line. The seven content files carry Last updated 2026-11-28, and `docs/lld/README.md`'s index rows are updated.

**D-34 and D-35, and the fixed status sentences**
- Only each row's opening status clause changed. No other file under `docs/hld/` changed. `deviation_check.py` passes with 35 deviations.
- No story ID appears in any added README or `use.html` line, and no added sentence restates the 13 of 150 divergence. `more.html` is untouched by this commit, and the audit read it as matching.

**AC10, the React half**
- The case matches the Approach subsection's five routes, its policy split and its worker. `core-worker.ts` is unchanged.
- Mutation: the probe worker's response was served with `WITHOUT_WASM_EVAL` (`csp-probe.mjs:1173`). `decode-in-worker` went red with `CompileError ... 'unsafe-eval' is not an allowed source`, and the run read 14 passed, 1 failed. Restored with `git checkout`.

## Commands

All run with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202v3-rev`. `NODE_OPTIONS` named a missing preload module, so the node commands ran under `env -u NODE_OPTIONS`.
- `npm run lint`: exit 0.
- `npx tsc --build --force`: exit 0.
- `npx vitest run examples/viewer-react`: 11 files, 48 passed.
- `node examples/viewer-react/csp-probe.mjs`, bounded with `with-timeout.sh 300`: 15 passed, 0 failed, 0 not run. `decode-in-worker` read "samples 4 (one f32 modality sample), parse_count 1, page without 'wasm-unsafe-eval', worker and module with it, 9 requests, no render module, no violation".
- `python3 scripts/deviation_check.py`: OK, 35 deviations.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2115 files.
- `cargo test -p ocelli-folder-viewer`: 646 passed, 0 failed, over 13 binaries.
- The folder-viewer tests wrote `target/f216-runs/corpus-identity.txt` at the worktree root whatever `CARGO_TARGET_DIR` named. This is not an F-202 file. I removed it.
- `git status` matches what I found: the untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report.
