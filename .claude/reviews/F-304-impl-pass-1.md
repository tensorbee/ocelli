# F-304 review, implementation, pass 1

**Reviewed**: the staged change set in `/data/projects/ocelli-f301` (branch `work/f-304-claude`) against HEAD `e087b1ab`, staged tree `9494e9f0b8498f389d4bc606de273a7a285954cd`, 15 files. The whole story was read. Self-test mutations ran in a private `git worktree` under the reviewer scratch directory, built by applying the staged patch to `e087b1ab`, which gave the same tree hash. That worktree is removed. The F-304 index was not touched (its tree hash is unchanged after the pass). Leak and type probes ran on a `--keep` consumer directory, which is removed.
**Author / reviewer**: author is the F-304 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or any earlier record.
**Plan**: `.claude/plans/F-304-design.md`
**Result**: 1 defect, 2 smells, 3 nitpicks

## Acceptance challenged

- **AC3, a type that resolves only inside the workspace.** Not tested by the author. In the kept consumer, `node_modules/@ocelli/core/dist/stack-view.d.ts` was given `import type { WorkspaceOnly } from "../../../../packages/core/src/workspace-only"` and `StackDisplay.invert` was typed with it. The template's `tsc --noEmit -p .` exits 0. With `--skipLibCheck false` it exits 1 with TS2307. The unmodified install passes `--skipLibCheck false` with exit 0. See D1.
- **AC2, a resolution that leaks to the workspace.** Not tested by the author. The kept app's `vite.config.mjs` was given `resolve.alias` for `@ocelli/core` pointing at `/data/projects/ocelli-f301/packages/core/dist/index.js` and rebuilt. Both AC2 checks still pass: the three `@ocelli/*` real paths lie inside the temp directory and no built file names the repository. See S1. A symlinked `node_modules/@ocelli/*` is caught by `realpathSync`, by reading.
- **AC5, a violation raised inside a worker.** The in-run control is a blob worker on the page, which proves only the page observers. A reviewer probe reused `watchPolicy` verbatim on a page whose dedicated worker runs `eval("1")`, then `fetch` to another origin, under the same policy. Both produced `worker ContentSecurityPolicyIssue` through `Target.sendMessageToTarget`, and a clean worker produced none. The worker path is live. See N2.
- **AC14 under a real interrupt.** The self-test only interrupts a probe that holds an empty directory. Two real `--floor` runs were sent SIGINT, one when the Chromium line printed and one when AC10 printed (inside `vite dev` setup). Each exited 130, its `ocelli-stack-consumer-*` directory was gone and its Chromium child was dead. The three mutation runs that failed also left no directory.
- **AC13 generation path.** `corpus/data` exists in this worktree, so `--floor` read the files rather than generating them. `scripts/corpus_synth.py --case` for the three cases, run separately into scratch, gives SHA-256 values equal to their `corpus/manifest.tsv` rows. The synthetic CT is not uniform: 240 distinct stored values, 0 to 3824, window 40/400, so its 16 points discriminate.

## The departures

1. **AC8 grey equals the ramp byte.** The ramp is real behaviour: `crates/ocelli-render/src/colour.rs:453-466` sends grey LINEAR and LINEAR_EXACT through `reference_ramp_index` (`:515-545`). The runner's `rampByte` is a restatement of cornerstone3D's ramp, not a call into Ocelli, and it agrees with the Rust clamp at both ends by reading. `255 * bin / 1023` has no exact half (`170 bin = 341 (2k + 1)` has an even left side), so the tie rule never applies. Its self-test row from `pixel-pipeline.md` was recomputed by hand: x 0.5 gives y 19.615, bin 78, byte 19, and x 6 gives y 235.385, bin 945, byte 236. `linear` is HLD 18.2's formula and its self-test is HLD 18.3's four LINEAR rows. Stored values come from the consumer's own dcmjs. So the expected values are independent of the code under test. The plan's "within 0.5 of y" would refuse a correct build: the multi-frame frame 1 measured 0.671 from y and the corpus CT 0.564. The change is sound, see N1 for its citation and the unamended plan.
2. **AC11 status from the server log.** Sound. `ShowResult`'s `refused` arm is `{ status, index, code }` (`packages/core/src/stack-view.ts:112`), with no HTTP status to read.
3. **The invert mutation.** Acceptable. It went red at `AC8 RGB: texel (0, 0) ... drew (255,255,255)`. The windowed-colour discriminator survives as the self-test's `Math.round(linear(134, 127.5, 255)) === 135` against the hand value 134.
4. **`FramePayloadIdentity` re-export.** `Session::apply_frame_commands_with_aspect` (`session.rs:1299`) was already `pub` and took this `pub` type, which was unnameable outside the crate. The re-export completes that signature. It is not an npm surface, `ocelli-wasm` is not published to crates.io, and no Rust API pin exists to update. No docs or pin needed. See N3.
5. **`/vendor/ocelli-wasm/`.** This is the plan's own decision (item 2 of "What the specification does not cover"). AC4 observed all four glue and module files answered 200 there.
6. **Dev mode without the policy.** Acceptable and recorded in `docs/lld/typescript-packaging.md`. AC6 still compares dev's bytes with the build's, both views, and passed.
7. **`@types` pins.** `@types/react` 18.3.32 and `@types/react-dom` 18.3.7 equal the target's `frontend/package-lock.json`, read only. AC3 prints both.

**`workflow-gate.sh`.** The F-304 hunk is three added lines after the F-301 block. `git merge-file` of the canonical F-310 working copy (read with `cp`, no git command run there) and the staged F-304 copy over the `sprint/s52` base merges with 0 conflicts. F-310's nearest hunk is the `equipped-native` test about twenty lines below.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `node packages/core/browser/stack-consumer.mjs --floor --keep` | F-304 worktree, tree `9494e9f0` | now | 0, AC1 to AC12 lines printed, Chromium 151.0.7922.34, 30 responses all carrying the policy, 4 worker targets |
| `node packages/core/browser/stack-consumer.mjs --corpus` | same, real `ct_cmb_mml/00000001.dcm` sha256 `1e2d4ef2` | now | 0, AC8 at most 0.564 from y, AC9 equal over 48000 pixels |
| `--floor --mutate invert`, `frame-zero`, `producer-dpr` | same | now | 1 each. AC8 RGB at texel (0, 0). AC10 frame 1 at texel (2, 13). AC9 192000 against 768000 bytes |
| `--self-test` | same | now | 0 |
| Self-test mutations M1 `rampByte` returns `Math.round(y)`, M2 `centre = c`, M3 hand value 124 to 125, M4 `floor` to `round` in the bin, M5 the signal handler's `rmSync` removed | private worktree | now | 1 each, each restored |
| Two `--floor` runs sent SIGINT at the Chromium line and at AC10 | F-304 worktree | now | 130 each, directory removed, Chromium child dead |
| `tsc --noEmit -p .` with a workspace-only type import in an installed `.d.ts` | kept consumer | now | 0. With `--skipLibCheck false`, 1. Clean install with `--skipLibCheck false`, 0 |
| Vite `resolve.alias` of `@ocelli/core` to the repository, rebuilt | kept consumer | now | builds, AC2's real-path and string checks both pass |
| Worker CSP probe, `watchPolicy` copied, modes clean, eval, fetch | scratch probe | now | worker issue observed for eval and fetch, none for clean |
| `corpus_synth.py --case` for the three cases | scratch output | now | all three digests equal their manifest rows |
| `npx eslint` over the kit, `readme.mjs`, the runner, `eslint.config.js` | F-304 worktree | now | 0 |
| `npx tsc --build --force` | same | now | 0 |
| `bin/ocelli.sh gate prose`, `unsafe`, `bindgen`, `packages` | same | now | 0 each |
| `node packages/core/browser/readme.mjs` (AC15 browser mode) | same | now | 0, `CoreLoadFailed` after the abort, two studies |
| `cargo clippy -p ocelli-wasm --features decode-worker --all-targets -- -D warnings` | same | now | 0 |
| `cargo test -p ocelli-wasm --features decode-worker --test consumer_bytes` | same | now | 0, 1 ignored, so the `test` gate gains nothing |

Not exercised: `gate viewer-browser` and `gate viewer-browser-hosted` (excluded by the lead), so the gate arm ran only by reading and by the merge simulation. The full `cargo test -p ocelli-wasm` (the only library change is the re-export, which clippy compiled). The runner's own generation branch end to end, since this worktree has `corpus/data`. The equipped Mac rerun, AC16. AC17 stays open.

## Defects

### D1, AC3's type check cannot reject a type that resolves only inside the workspace

**Where**: `packages/core/browser/stack-consumer/tsconfig.json:13` (`"skipLibCheck": true`), run by `packages/core/browser/stack-consumer.mjs:827`.
**Trigger**: an `@ocelli/*` declaration file that imports a type from a path or package present only in the workspace, for example a `.d.ts` that names `../src/...` or an unpublished internal package.
**Expected**: AC3 "Wrong implementation rejected: ... Types that resolve only inside the workspace". The template's `tsc --noEmit` fails.
**Actual**: under `skipLibCheck` the TS2307 inside the declaration file is suppressed, the type becomes `any`, and `tsc` exits 0. Reproduced above. `package_check.py`'s Node consumer (`:765`) sets the same option, so nothing in the repository rejects this.
**Contract**: plan AC3, and microscope section 2, a check that passes both ways.
**Consumers**: S53's port, which would meet `any` where the API promises a type.
**Smallest regression**: keep the target's `skipLibCheck` for the template's own check, and add a second run `tsc --noEmit -p . --skipLibCheck false`, which the clean install passes today (measured, exit 0). Mutation: the workspace-only import above must make it exit 1.

## Smells

### S1, AC2 passes when the build resolves `@ocelli/core` from the repository through a config alias

**Where**: `packages/core/browser/stack-consumer.mjs:814-817` and `:836-841`.
**Trigger**: a `resolve.alias` in `vite.config.mjs`, or a `paths` entry in the template's `tsconfig.json`, pointing at the workspace. Either is a one-line edit, and F-306 publishes this template as a worked example.
**Expected**: the proof refuses a build whose modules came from outside the temp directory.
**Actual**: the real paths of `node_modules/@ocelli/*` are still inside the temp directory, and the built output names no repository path because Vite embeds none. Reproduced above, both checks pass.
**Mechanism**: the two checks observe the install and the output text, never the module graph, so the proof can run green on the workspace's code while printing AC2.
**Smallest regression**: record every resolved module id during `vite build` (a small plugin's `load` or `moduleParsed` hook, or `build.manifest` plus the module ids) and refuse any id outside the consumer directory. Mutation: the alias above must go red.

### S2, a mutation that does not apply exits 0

**Where**: `packages/core/browser/stack-consumer.mjs:795-802` and `:932`.
**Trigger**: `main.tsx` reformatted so `"invert: false"` or `"frame: frame ? Number(frame[1]) : 0"` no longer matches. `String.replace` leaves the text unchanged.
**Expected**: a mutation run that does not fail is reported as a failure.
**Actual**: the run passes and prints `OK: ... under mutation X, which should have failed` with exit 0. The project merges on exit codes, so a surviving mutation reads as green.
**Mechanism**: F-306 includes `src/main.tsx` by reference, so the next edit to it can silently retire two of the three mutations.
**Smallest regression**: assert that each replacement changed the file, and `process.exit(1)` after the run when `MUTATE !== null`. Mutation: edit the search string to one that does not occur and confirm exit 1.

## Nitpicks

- **N1.** The runner's header (`stack-consumer.mjs:13-14`, `:89-93`) and `docs/lld/typescript-packaging.md:354` cite `pixel-pipeline.md`'s D14 paragraph for the LINEAR ramp. That paragraph (`:343-352`) records the ramp for the percentile LINEAR_EXACT window only. For LINEAR the ramp is cornerstone parity, stated at `colour.rs:453-460`. Cite that. The approved plan's AC8 still says "within 0.5 of the real-valued `y`", which a correct build fails (0.671 measured), so the plan wants the amendment recorded.
- **N2.** The AC5 control proves only the page observers. A worker-side control (a worker that calls `eval`) would keep the worker path proven by the run itself rather than by this review's probe.
- **N3.** `crates/ocelli-wasm/src/lib.rs` is not in the plan's "Writes" list. The re-export itself is harmless, see departure 4.
