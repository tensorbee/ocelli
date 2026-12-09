# F-304 review, implementation, pass 3

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-304-claude`) against HEAD `e087b1ab`, staged tree `9c16f4d1be096c803964020ced5740d7aa147266`, 16 files. The whole story was read, pass 2's fixes were executed, and AC coverage was judged as a whole against the migration target `/data/projects/dicom-tools/frontend` (branch `feature/operator-workspace`, HEAD `a885d19a`, read only). Probes ran on a `--keep` consumer directory, which is removed. No private worktree was needed. The F-304 index was not touched.
**Author / reviewer**: author is the F-304 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or any earlier record.
**Plan**: `.claude/plans/F-304-design.md`, with its Implementation notes
**Result**: 0 defects, 2 smells, 2 nitpicks

## Pass 2 fixes, verified

- **S1, fixed.** `outsideConsumer` (`stack-consumer.mjs:543-551`) realpaths every id and refuses any outside the consumer, allowing only `vite/modulepreload-polyfill.js`. `--floor --mutate symlink-alias` and `--mutate alias` each exit 1 at `AC2: the build resolved modules from outside the consumer`, the recorder's own assertion and not the worker-presence one. Neither left an `ocelli-stack-consumer-*` or `ocelli-other-checkout-*` directory.
- **S2, fixed.** The second `tsc` run carries `--listFiles` (`:926`). `--floor --mutate paths` exits 1 at `AC3: tsc read files from outside the consumer`. The clean run reads 130 files, 57 of them from the installed `@ocelli/core`. TypeScript 7's library files live in `@typescript/typescript-linux-x64` inside the consumer, so the `node_modules/typescript` exception is not what admits them, and it admits nothing else.
- **N1, fixed.** `headerless` is asserted again after the probe worker (`:790`), and the probe request itself is asserted (`:789`).

## AC coverage on the current tree

| AC | Evidence now | Note |
|----|--------------|------|
| AC1 | `--floor` prints the build id naming HEAD `e087b1ab`, tree `9c16f4d1`, clean. `--self-test` refuses an edited and a dirty build id | |
| AC2 | both lines printed, 86 ids. Three mutations red | |
| AC3 | seven pins printed, both `tsc` runs pass, `workspace-type` (pass 2) and `paths` red | |
| AC4 | seven request lines, each 200, both workers from `/app/assets/` | |
| AC5 | 31 responses with the policy, 5 worker targets, both controls live | the AC10 page is outside the CDP session, N1 |
| AC6 | dev bytes equal build bytes, no `optimizeDeps.exclude` | not under `StrictMode`, S1 |
| AC7 | `shown` and `kind` for both views | |
| AC8 | floor at most 0.481, corpus 0.564 from y, RGB hand values exact | the formula self-test is not run by any gate, S2 |
| AC9 | CT, RGB and multi-frame equal the native producer, 48000 pixels each | |
| AC10 | one request without `frame=`, frame 1 passes, frame 0 fails at texel (5, 17) | |
| AC11 | refused `http`, server 404, bytes unchanged | |
| AC12 | background at every pixel 500 ms after the slow answer, `InvalidStateError` | |
| AC13 | `--floor` and `--corpus` exit 0 here. This worktree has `corpus/data`, so the generation branch did not run end to end. `corpus_synth.py --case` for the three cases writes `synthetic/<path>` under `--out`, the layout `fixtures` joins (`:368`), with digests equal to the manifest | |
| AC14 | no directory left after five runs, three of them failing. `--self-test` covers failure and interrupt | |
| AC15 | `gate packages`, see Evidence | |
| AC16, AC17 | the operator's, accepted | |

## The consumer against the migration target

- **Toolchain.** The target's lock has Vite 8.4.0, `@vitejs/plugin-react` 6.3.0, React and React DOM 18.3.1, TypeScript 7.0.2, `@types/react` 18.3.32 and `@types/react-dom` 18.3.7. The template pins the same seven and AC3 prints each installed version.
- **tsconfig.** Identical option for option, except that the target adds `types: ["vite/client", "@testing-library/jest-dom/vitest"]`, a `paths` entry for `@/*` and `vite.config.ts` in `include`. Without `types` the template admits every installed `@types` package, which could hide a declaration needing Node globals that the target would refuse. Checked: the consumer installs only `@types/react`, `react-dom` and `prop-types`, no `@types/node`, so it is no looser today.
- **Vite config.** `base: '/app/'` and the `/files` and `/vendor` proxy match. The target sets `build.assetsInlineLimit: 0`, the template keeps Vite's default. An inlined asset would be a `data:` URL the strict policy refuses, so the template is the stricter of the two.
- **The entry.** The target renders `<StrictMode><App /></StrictMode>` (`frontend/src/main.tsx:23-27`), and the template does not. See S1.

## Acceptance challenged

- **AC6 under the target's `StrictMode`.** Not tested by the author or by any repository test (`grep -rn StrictMode packages/react/src` finds nothing). On a kept consumer, the template's render was wrapped in `StrictMode` and `vite dev` driven with both panes. Unmutated: both panes `shown`, one canvas each, screenshots identical to the plain run. Then the installed `@ocelli/react/dist/useStackView.js` had `created.destroy()` removed from its cleanup, and `vite dev --force` run both ways. Plain: both panes `shown`, the same bytes as unmutated, so the proof as shipped passes this regression. Strict: three `the host element is already enabled` page errors, no canvas in either pane, nothing drawn. That is the S53 port's first `npm run dev`.
- **AC8's arithmetic in the gate.** `run()` never calls `selfTest()`, and `--self-test` is in no gate arm, npm script or CI job. See S2.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `node packages/core/browser/stack-consumer.mjs --floor --keep` | F-304 worktree, tree `9c16f4d1` | now | 0, AC1 to AC12 lines, Chromium 151.0.7922.34, 31 responses, 5 worker targets |
| `--corpus` | same, real `ct_cmb_mml/00000001.dcm` | now | 0, AC8 0.564, AC9 equal, AC10 0.671 |
| `--floor --mutate symlink-alias`, `paths`, `alias` | same | now | 1 each, at the AC2, AC3 and AC2 outside-consumer assertions |
| `--self-test` | same | now | 0 |
| `StrictMode` probe, `vite dev`, plain and strict, unmutated and with `created.destroy()` removed | kept consumer, scratch script | now | unmutated both draw identical bytes. Mutated, plain draws and strict throws three times and draws nothing |
| `corpus_synth.py --case` for the three floor cases | scratch output | now | layout `synthetic/...`, digests equal the manifest |
| `tsc --listFiles` on the kept consumer | same | now | no `@types/node`, 130 files |
| `npx eslint` over the kit, `readme.mjs`, the runner, `eslint.config.js` | F-304 worktree | now | 0 |
| `npx tsc --build --force` | same | now | 0 |
| `bin/ocelli.sh gate prose`, `unsafe`, `bindgen` | same, `.venv` first on PATH | now | 0 each |
| `bin/ocelli.sh gate packages` | same | now | 0, `ALL GREEN`, tree unchanged at `9c16f4d1` afterwards |

Not exercised: `gate viewer-browser`, `viewer-browser-hosted` and the full `gate guards` (excluded by the lead). The floor generation branch end to end, since `corpus/data` exists here. `--mutate invert`, `frame-zero`, `producer-dpr` and `workspace-type` were not rerun, pass 1 and pass 2 ran them and their code did not change. `readme.mjs` browser mode, run in pass 1, and the kit is unchanged since. The equipped Mac rerun, AC16. AC17 stays open.

## Smells

### S1, the consumer does not render under `StrictMode`, which the migration target does

**Where**: `packages/core/browser/stack-consumer/src/main.tsx:111`.
**Trigger**: any regression in how `@ocelli/react` or `@ocelli/core` survives React's mount, unmount and remount of an effect on the same host element, for example a cleanup that no longer destroys the view or a `destroy` that no longer releases the host.
**Expected**: the consumer is the stand-in for `dicom-tools/frontend`, whose `src/main.tsx:23-27` renders `<StrictMode>`, and AC6 claims `vite dev` draws both views. A regression that breaks the target's dev mode fails the proof.
**Actual**: reproduced above. With `created.destroy()` removed from the installed `useStackView.js`, the template as shipped draws both views byte-identical, and the same template under `StrictMode` throws `the host element is already enabled` and draws nothing. The unit test in `OcelliStackView.test.tsx` mocks the view, so the real host bookkeeping under a remount is checked nowhere.
**Mechanism**: the template copies the target's toolchain and layout but not its entry, and `StrictMode` changes the effect lifecycle only in dev, the one mode AC6 adds.
**Smallest regression**: wrap the template's render in `<StrictMode>`. Unmutated it passes (checked above). Mutation: remove `created.destroy()` from the installed `useStackView.js` in a new `--mutate` mode, and AC6 must exit 1.

### S2, AC8's formula self-test is never run before use

**Where**: `packages/core/browser/stack-consumer.mjs:987-1039` and `:1048-1049`, `examples/folder-viewer/tests/browser/workflow-gate.sh:54`, `package.json:25`.
**Trigger**: an edit to `linear`, `rampByte`, `rgbRamp` or `canvasToImage` that moves the expectation, made together with a matching change in the raster, or alone where it still happens to pass on the sampled points.
**Expected**: plan AC8, "The runner's formula self-tests against the four HLD 18.3 LINEAR rows before use". The independent half of the proof is only independent while its arithmetic is pinned to HLD 18.3 and `pixel-pipeline.md`.
**Actual**: `run()` never calls `selfTest()`. `--self-test` appears in no gate arm, no npm script and no CI job, while the peer proofs' self-tests run in CI (`npm run test:video:cpu`, `ci.yml:467`). The gate runs only `--floor` or `--corpus`, so the HLD 18.3 rows, the ramp row and the AC1 and AC14 negative cases are checked only when someone runs them by hand.
**Mechanism**: the self-test was written as a separate mode and never wired.
**Smallest regression**: call the arithmetic part of `selfTest()` at the start of `run()`, or add `node packages/core/browser/stack-consumer.mjs --self-test` before line 54 of `workflow-gate.sh` and to `test:consumer`. Mutation: `rampByte` returning `Math.round(y)` must fail the gated command, not only the manual one.

## Nitpicks

- **N1.** AC5's observers cover only the first page. The AC10 page (`stack-consumer.mjs:720`) runs the same app under the policy, but its `__violations` are never read and the CDP session is attached to `page` alone, so its workers are unobserved. It loads the same bundle, so this is unlikely to hide anything. Read `mfPage`'s `__violations` before closing it, or say that AC5 covers the first page.
- **N2.** The plan's Implementation notes (`F-304-design.md:262`) still say the recorder "refuses a module resolved from the repository" and name only `workspace-type` and `alias`. Since pass 2 it refuses anything outside the consumer, the `tsc` run lists files, and `paths` and `symlink-alias` exist. The LLD is current.
