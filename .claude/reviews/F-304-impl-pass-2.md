# F-304 review, implementation, pass 2

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-304-claude`) against HEAD `e087b1ab`, staged tree `b9045072efd3cb7a4b83faa4e2240cbca8bdb446`, 16 files. The whole story was read, with the pass 1 fixes read and executed first. Bypass experiments ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `e087b1ab` (same tree hash), with an untracked instrumented copy of the runner so AC1's clean-tree rule still held. That worktree is removed. The F-304 index was not touched.
**Author / reviewer**: author is the F-304 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or any earlier record.
**Plan**: `.claude/plans/F-304-design.md`, with its Implementation notes
**Result**: 0 defects, 2 smells, 1 nitpick

## Pass 1 fixes, verified

- **D1, fixed.** `--mutate workspace-type` exits 1 at the second run, `tsc --noEmit -p . --skipLibCheck false` (`stack-consumer.mjs:879`), with `TS2307` at `stack-view.d.ts(1,36)`. The first run passes, so the red comes from the new run and not from a syntax error in the edited declaration. The unmutated `--floor` passes both runs.
- **S1, partly fixed.** `--mutate alias` exits 1 at `AC2: the build resolved modules from the repository`. Two routes remain open, see S1 and S2 below.
- **S2, fixed.** `mutateFile` asserts the search text is present, the self-test proves the refusal, and `:995-998` exits 1 after a mutated run that passes. The exit path was read, not driven, since driving it needs a mutation that survives.
- **N1, fixed.** The runner header and the LLD cite `colour.rs` `preset_index` (`:453-466`), which states the 1024-wide ramp for grey LINEAR and LINEAR_EXACT. The plan's Implementation notes record the AC8 amendment and its bound. `0.5 + 255 / 1023` holds by reading `rampByte`: the bin's value lies within `255 / 1023` of `y`, then rounds by at most 0.5. Measured 0.481 (floor CT) and 0.671 (multi-frame frame 1).
- **N2, fixed, and the probe is under the same policy.** `/probe/eval-worker.js` is answered by `hostHandler` inside `listen(..., { "Content-Security-Policy": policy })`, the same header map that every app worker response carries and that `headerless` asserts. A standalone Chromium 151 probe with the same policy and the same CDP wiring gave: classic worker with the header, `worker ContentSecurityPolicyIssue`. Module worker with the header, the same. Classic and module worker without the header, no issue, so the eval ran. A clean worker with the header, no issue. So Chromium enforces each dedicated worker's own response policy, the probe discriminates, and a module worker such as the app's two reports through the same observer.
- **N3, fixed.** The plan's Implementation notes add `crates/ocelli-wasm/src/lib.rs` to Writes.

## Acceptance challenged

- **AC2, a leak through a path under the repository that resolves outside it.** Not tested by the author. In the private worktree `node_modules/@ocelli/react` was made a symlink to another checkout (`/data/projects/ocelli-f301/packages/react`), the same topology as this project's worktrees, whose `node_modules` links to the canonical checkout (`readlink -f /data/projects/ocelli-f301/node_modules/@ocelli/core` is `/data/projects/ocelli/packages/core`). The alias mutation then pointed `@ocelli/react` at `<root>/node_modules/@ocelli/react/dist/index.js`. Vite realpaths it, every `@ocelli/react` module and the `@ocelli/core` modules it pulls in, `stack-decode.worker.js` included, came from the other checkout, and the run printed `AC2: all 157 module ids the build resolved, worker bundles included, are outside the repository` and the second AC2 line. See S1. Aliasing `@ocelli/core` the same way was refused, but only by the unrelated `AC2: the recorder saw no worker module` assertion.
- **AC2, the clean graph.** A clean `--floor` build's ids outside the consumer directory are exactly one, `\0vite/modulepreload-polyfill.js`. So refusing every absolute id outside the consumer is feasible with no allowlist beyond virtual ids.
- **AC3, a `paths` entry in the template's `tsconfig.json`.** Named in pass 1's S1 trigger and not addressed. On a kept consumer, `compilerOptions.paths` mapping `@ocelli/core` and `@ocelli/react` to the repository's `packages/*/dist/index.d.ts` gave exit 0 for both `tsc` runs, and `--listFiles` named 64 files under the repository and none under `node_modules/@ocelli`. See S2.
- **Not reproduced as bypasses.** A `file:` dependency on a repository directory installs as a symlink, which Vite realpaths into the repository, so the current check catches it in the canonical checkout (by reading, Vite's default `preserveSymlinks: false`). A runtime `import(/* @vite-ignore */ url)` cannot reach the repository, because the host answers only `dist`, the vendored copy and `/files/`. Both become live with `resolve.preserveSymlinks: true` or a symlink below `node_modules/@ocelli/<name>`, which `realpathSync` of the package root does not see. Realpathing each recorded id closes that too.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `node packages/core/browser/stack-consumer.mjs --self-test` | F-304 worktree, tree `b9045072` | now | 0 |
| `node packages/core/browser/stack-consumer.mjs --floor` | same | now | 0, AC1 to AC12, both AC5 controls, 86 module ids, 31 responses, 5 worker targets |
| `--floor --mutate workspace-type` | private worktree, same tree | now | 1, `TS2307` from the `--skipLibCheck false` run |
| `--floor --mutate alias` | same | now | 1, `AC2: the build resolved modules from the repository` |
| Alias of `@ocelli/react` through a root-relative symlink into another checkout | private worktree, instrumented untracked runner copy | now | both AC2 lines printed, run reached the browser stage |
| Alias of `@ocelli/core` the same way | same | now | 1, but at `the recorder saw no worker module` |
| Clean build, ids outside the consumer | same | now | one, `\0vite/modulepreload-polyfill.js` |
| `tsconfig` `paths` to the repository's declarations, both `tsc` runs with `--listFiles` | kept consumer, removed after | now | 0 and 0, 64 files under the repository, 0 under `node_modules/@ocelli` |
| Worker CSP probe, classic and module, with and without the header, and a clean worker | standalone Playwright script in scratch | now | issue with the header, none without, none for clean |
| `npx eslint` over the kit, `readme.mjs`, the runner, `eslint.config.js` | F-304 worktree | now | 0 |
| `npx tsc --build --force` | same | now | 0 |
| `bin/ocelli.sh gate prose`, `unsafe`, `bindgen` | same, `.venv` first on PATH | now | 0 each |
| `bin/ocelli.sh gate packages` | same | now | 0 |
| `cargo clippy -p ocelli-wasm --features decode-worker --all-targets -- -D warnings` | same | now | 0, warnings only from the vendored `ritk-codecs` crate |

Not exercised: `gate viewer-browser`, `viewer-browser-hosted` and the full `gate guards` (excluded by the lead). `--corpus` and `--mutate invert`, `frame-zero`, `producer-dpr` were not rerun, pass 1 ran them and none of their code changed in the fix round. The exit 1 of a mutated run that passes was read, not driven. The equipped Mac rerun, AC16. AC17 stays open.

## Smells

### S1, the module id recorder refuses only ids that start with the repository path

**Where**: `packages/core/browser/stack-consumer.mjs:884`, and the claim at `docs/lld/typescript-packaging.md:362-364`.
**Trigger**: any module the build loads from outside the consumer directory but not under `root`, for example an alias written under the repository that realpaths into another checkout, the standing topology of every worktree here, or a sibling checkout named directly.
**Expected**: pass 1's regression, "refuse any id outside the consumer directory". The installed tarballs are the only legitimate source of `@ocelli/*` code.
**Actual**: reproduced above. `@ocelli/react` and the `@ocelli/core` modules behind it, worker included, came from another checkout, and the run printed that all 157 ids are outside the repository and continued.
**Mechanism**: the check is a lexical prefix test against one path, while the claim it supports is that the build used only what it installed. A run from a worktree, which is how every story here is built, compares against the worktree and not against the checkout its `node_modules` points at.
**Smallest regression**: realpath each absolute id (strip `\0` and the query first) and refuse every one not under `consumer + sep`, keeping only non-path virtual ids. Mutation: the `@ocelli/react` alias above, or the existing `alias` mode pointed at `<root>/node_modules/@ocelli/core/dist/index.js` from a worktree, must go red at that assertion rather than at the worker-presence one.

### S2, AC3 passes when the template's types resolve from the repository through `paths`

**Where**: `packages/core/browser/stack-consumer.mjs:875-880`.
**Trigger**: a `compilerOptions.paths` entry in the template's `tsconfig.json` mapping `@ocelli/*` to the workspace, the other half of pass 1's S1 trigger. F-306 publishes this template as a worked example, so the edit is one a reader can make.
**Expected**: AC3 type-checks the template against the installed declarations, and a check that reads workspace types instead fails.
**Actual**: both `tsc` runs exit 0 with every `@ocelli` declaration read from the repository and none from `node_modules/@ocelli`.
**Mechanism**: the runs check that the types are consistent, never where they came from, the same gap S1 closed for the bundler and not for the type checker.
**Smallest regression**: add `--listFiles` (or `--explainFiles`) to the second run, capture it, and refuse any listed file whose real path is outside the consumer directory. Mutation: a `--mutate paths` mode that adds the mapping must exit 1.

## Nitpicks

- **N1.** The AC5 summary at `stack-consumer.mjs:775` counts every response, the worker probe's included, as carrying the policy, but `headerless` was asserted at `:749`, before the probe ran. The probe's header comes from the same `listen` map, so the sentence is true by construction and unchecked by the run. Assert `headerless` again after the probe, or count responses at `:749`.
