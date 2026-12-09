# F-304 review, implementation, pass 4

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-304-claude`) against HEAD `e087b1ab`, staged tree `cbb8ce6afd6d4b834c0cdea8393799020d5e3ac7`, 16 files. The whole story was read with a focus on pass 3's fixes. Points that passes 1 to 3 settled were not probed again. Probes ran on a `--keep` consumer directory, which is now removed. The F-304 index was not touched, and `git write-tree` still gives `cbb8ce6a` after every run.
**Author / reviewer**: author is the F-304 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or any earlier record.
**Plan**: `.claude/plans/F-304-design.md`, with its Implementation notes
**Result**: 0 defects, 0 smells, 1 nitpick

## Pass 3 fixes, verified

- **S1, fixed.** `src/main.tsx:111-116` renders `<StrictMode><App /></StrictMode>`. `devMode` (`stack-consumer.mjs:810-817`) spawns `vite` with `NODE_ENV` deleted from its environment. `--floor --mutate missing-destroy` exits 1. The positive evidence that dev React under StrictMode is really running is below.
- **S2, fixed.** `run()` calls `selfTest()` first (`:862`), before `fixtures`, `installPacks` and every `--mutate` edit. In the `missing-destroy` log the self-test's `OK:` line is line 1, before the `F-304 floor variant ... mutation missing-destroy` header and before any `npm pack`. `run()` is the only path for `--floor` and `--corpus`, so every mutate mode and the gate arm (`workflow-gate.sh:54`) pass through it.
- **N1, fixed.** The AC10 page gets its own `watchIssues` session (`:731`) and an empty `__violations` assertion (`:749-750`). The floor run now reports 9 attached worker targets, up from pass 3's 5, which is consistent with the second page's workers being observed.
- **N2, fixed.** The plan's Implementation notes describe the outside-consumer recorder, `--listFiles`, the four resolution mutations, StrictMode, the self-test and the AC10 observers. The LLD also names StrictMode, `missing-destroy` and the self-test.

## The lead's four questions

1. **AC6 runs development React under StrictMode. Confirmed with positive evidence.**
   - The leak is real. A scratch script that calls the consumer's own `vite.build()` in-process prints `NODE_ENV` `undefined` before and `production` after. Without the fix, the dev server would have inherited `production`.
   - The served bundle differs. On the kept consumer, `vite dev` with `NODE_ENV` unset serves `main.tsx` compiled through `_jsxDEV` from `react/jsx-dev-runtime` (7 call sites), and a `react-dom_client.js` with the development entry's `usingClientEntryPoint` wrapper. The same server with `NODE_ENV=production` serves no `jsxDEV` and the production `client.js`, which re-exports `createRoot` directly.
   - The double invoke is observed. In the `missing-destroy` run, every `the host element is already enabled` error carries a stack through `invokePassiveEffectMountInDEV`, `invokeEffectsInDev` and `commitDoubleInvokeEffectsInDEV`. That is StrictMode's dev-only remount, so the mutation goes red because of the remount and not because of something incidental.
2. **No other AC ran under the leaked `NODE_ENV=production` when it was meant not to.** Three things happen after `vite.build()` (`:967`). `drive` serves the built `dist`, which is production by intent and is what the target deploys. Static serving does not read `NODE_ENV`. `producerBytes` runs `cargo test` with `...process.env`, so it inherits `production`, but nothing under `crates/` or `examples/` reads `NODE_ENV`. `devMode` is the only Node child where `NODE_ENV` matters, and it is now cleared. Fixtures, AC1's Python, both `tsc` runs and `npm pack`/`install` all run before the build. `readme.mjs` runs `vite build` as a subprocess, so it cannot leak into its own process.
3. **missing-destroy goes red only through the 60 s timeout.** It does go red: `page.waitForFunction: Timeout 60000ms exceeded`, exit 1, 1 min 51 s against 51 s for a clean floor run. The cause is printed, but only because Vite 8 forwards the client's unhandled errors to its terminal and `devMode`'s `catch` dumps that output. The runner's own `errors` array, which holds the same message, is never reported, because the `waitCount` timeout throws before `assert.deepEqual(errors, [])` is reached. No regression can pass this way, so it is not a smell. See N1.
4. **The self-test runs before packing in every mode.** Confirmed above, from the code path and from the order of the log.

## AC coverage on the current tree

| AC | Evidence now | Note |
|----|--------------|------|
| AC1 to AC5, AC7 to AC12, AC14 | `--floor` and `--corpus` exit 0 on tree `cbb8ce6a`. Values match pass 3, and AC5 now reports 9 worker targets across both pages | |
| AC6 | byte-identical dev draw under StrictMode in development React, and `missing-destroy` is red | N1 |
| AC8 | the self-test runs first in the gate arm | |
| AC13 | unchanged since pass 3 | |
| AC15 | `gate packages` ALL GREEN | |
| AC16, AC17 | the operator's, accepted | |

## Acceptance challenged

- **Would AC6 have caught the remount regression before this pass's fix?** The `NODE_ENV=production` probe serves production React, where StrictMode never double-invokes effects. That confirms the implementer's account: pass 3's suggested StrictMode wrapper alone would not have been enough without clearing `NODE_ENV`, and `missing-destroy` would have passed. With the fix, it fails through the DEV double-invoke stack shown above.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `node packages/core/browser/stack-consumer.mjs --floor --keep` | tree `cbb8ce6a` | now | 0, 51 s, AC1 to AC12, 9 worker targets |
| `--floor --mutate missing-destroy` | same | now | 1, 1 min 51 s, self-test first, three `already enabled` errors via DEV double-invoke, then a 60 s timeout |
| `--corpus` | same, real CT | now | 0, AC8 0.564, AC10 0.671, AC6 identical |
| in-process `vite.build()` env probe | kept consumer, scratch script | now | `NODE_ENV` undefined before, `production` after |
| `vite dev`, `NODE_ENV` unset against `production` | kept consumer | now | dev serves `jsxDEV` and the development `react-dom/client`, production serves neither |
| `npx eslint` over the runner, the kit, `readme.mjs`, `eslint.config.js` | worktree | now | 0 |
| `npx tsc --build --force` | worktree | now | 0 |
| `bin/ocelli.sh gate prose`, `unsafe`, `bindgen`, `packages` | worktree, `.venv` first on PATH | now | 0 each, packages ALL GREEN |

A first `missing-destroy` attempt ran concurrently with the floor run and failed in `npm run build` of `@ocelli/wasm`, because both runs stage `packages/wasm/dist`. That was the reviewer's setup, not a story defect, and the serial rerun is the one recorded above. No `ocelli-stack-consumer-*` or `ocelli-other-checkout-*` directory remains.

Not exercised: `gate viewer-browser` and the full `gate guards` (excluded by the lead). The mutations `invert`, `frame-zero`, `producer-dpr`, `workspace-type`, `paths`, `alias` and `symlink-alias` were not rerun. Earlier passes ran them, and the only change on their path is the self-test call that runs ahead of them. AC16 on the Mac. AC17 stays open.

## Nitpicks

- **N1.** `missing-destroy`, and any regression that throws during mount in dev, fails as a bare `TimeoutError` after 60 s (`stack-consumer.mjs:842-843` through `waitCount`, `:452-458`). The cause, `the host element is already enabled`, reaches the log only through Vite's forwarding of client errors. The runner's `errors` array already holds it and is never printed on this path. A throw inside a worker, which Vite does not forward, would leave only the timeout. Smallest change: in `devMode`, race each `waitCount` against the first `pageerror`, or print `errors` in the `catch` beside `output`. The mutation would then fail in about a second with a message that names its cause.
