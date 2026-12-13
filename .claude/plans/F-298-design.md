# F-298, First release on npm only

**Status**: approved
**Epic ref**: E19.16
**Sprint**: S52
**Estimate**: 1w in the backlog. Re-sized at design to 2.5 d, provisional, see "Approach"
**Implementer**: a Claude agent, per operator decision 6 of 2026-12-03 ("Owner: Claude, since it is release policy") and the S52 design round of 2026-12-08 (no GLM). Every change is reviewed by a separate Claude agent who is not its author.

Every repository `file:line` below was read on `sprint/s52` at `7b70c908`. There is no earlier draft. INDEX.md finding 1 and operator decision 6 describe the story.

## Normative source, transcribed

### HLD section 1, `docs/hld/01-purpose-and-scope.md`, "Naming" (normative)

|  |
|----|
| Crates take the ocelli- prefix; published packages use the @ocelli npm scope. |

| Namespace | Status | Action |
|----|----|----|
| crates.io \`ocelli\` | Free | Reserve it; the whole \`ocelli-\*\` prefix space is open |
| npm \`@ocelli\` scope | Free | Claim it. Publish scoped only — see next row |
| npm \`ocelli\` (unscoped) | Taken | An unrelated Playwright reporter. Do not contest it |

Quoted character for character inside table rows, which the voice rules treat as data.

### The operator's decisions

- 2026-12-02, recorded in `.claude/scratch/S50-S52-release-plan-draft.md`: "The first release is 0.x on npm only." Goal line: "Publish `@ocelli/wasm`, `@ocelli/core` and `@ocelli/react` 0.1 on npm ... crates.io follows later."
- 2026-12-03, INDEX.md operator decision 6: "Finding 1: a new story R8 amends the release policy, docs/lld/release-policy.md and the release command for an npm-only 0.1. Owner: Claude, since it is release policy."
- INDEX.md finding 1, transcribed: "`docs/RELEASE.md` 'What is published' and `.claude/commands/release.md:83-91` publish crates.io first, and preflight item 5 requires `cargo publish --workspace --dry-run`. An npm-only 0.1 needs that policy, `docs/lld/release-policy.md` and the command amended, and no story owns it. The M1 row ('0.1.0 ... Nothing is ported') also no longer describes what 0.1 will claim. No version bump is needed."

### The current policy text this story amends, `docs/RELEASE.md`

- `:3-6`: "Ocelli publishes to two registries from one repository: the `ocelli-*` crates to crates.io, and the `@ocelli/*` packages to npm. They version together and release together, and a version skew between the shell and its module is not a supported configuration."
- `:16`: "| M1 | 0.1.0 | The namespace is reserved and the oracle exists. Nothing is ported. |"
- `:21-24`: "The first publish at M1 is there to reserve `ocelli` on crates.io and `@ocelli` on npm, both of which HLD section 1 records as free and worth claiming. Publishing early is cheap and losing a namespace is not recoverable."
- `:36-38`: "**crates.io, in dependency order:** `ocelli-core`, `ocelli-geom`, `ocelli-pixel`, `ocelli-codec`, `ocelli-dicom`, `ocelli-cache`, `ocelli-volume`, `ocelli-render`, `ocelli-compute`, `ocelli-seg`, `ocelli-viewport`."
- `:40`: "**npm:** `@ocelli/wasm`, then `@ocelli/core`, then `@ocelli/react`."
- `:54-59`: "npm publishes **after** crates.io, because the crates and the packages version together and a failed crate publish should stop the release before anything reaches npm. Within npm, `@ocelli/wasm` publishes first ... Order the irreversible steps from most recoverable to least."
- `:63-64`: "It is the only thing permitted to create or push a `v*` tag or run `cargo publish` / `npm publish`."
- Preflight `:96-98`: "5. `cargo publish --workspace --dry-run` succeeds with path patches ..."
- "After publication" `:128-130`: "Verify `cargo info <crate>@X.Y.Z` and the owner for every crate, `npm view @ocelli/<pkg>@X.Y.Z` for every package ..."
- `:134-136`: "If the crate publish succeeds and npm fails, retain the tag, report the exact state, and fix forward with a patch version."

### The current command, `.claude/commands/release.md`

- `:2` description: "Publish a prepared and reviewed version to crates.io and npm."
- `:8`: "**This is the only command allowed to create or push a `v*` tag, run `cargo publish`, or run `npm publish`.**"
- Preconditions 7 (`:42-44`, the cargo dry run) and 9 (`:57-58`, "`ocelli-wasm` is `publish = false`, and no test-only or private package is in either allowlist").
- Final approval `:67`: "the exact package set for both registries".
- Publish step 4 (`:83-85`), crates.io in dependency order, and step 5 (`:86-94`), npm "after crates.io because ...".
- After (`:102`): "`cargo info <crate>@X.Y.Z` and the owner, for every crate in the set."
- `:110-112`: "If crates.io succeeds and npm fails, **retain the tag** ..."

`.claude/commands/release-notes.md` names no registry. `docs/lld/release-policy.md` names no crates.io step, and says "The workspace version stays 0.1.0" and "`/release` publishes it [`@ocelli/wasm`] before `@ocelli/core`".

## What the specification does not cover

1. **An npm-only release.** HLD section 1 says "Reserve it" for crates.io and does not order the two registries. The two-registry order is this repository's policy, not the HLD's. Deferring every crates.io publish departs from the HLD's "Reserve it" action, so it is deviation D-37 (Open question 1, answered).
2. **How the crates.io list survives the deferral.** Decision: keep the dependency-ordered crate list in `docs/RELEASE.md` under a "Deferred" heading with the condition that lifts it, so the first crates.io release does not re-derive it.
3. **Version numbering across the gap.** Decision: the crates and the packages still version together. A crate version that npm used while crates.io was deferred is simply never published to crates.io. The first crates.io release publishes the then-current workspace version. No crate is ever published at a version below one npm has already used.
4. **Whether the 11 library crates gain `publish = false`.** Decision: no. `/release` stops running `cargo publish`, which is the control that matters. Marking 11 manifests and later unmarking them is churn on files other stories own, and `publish = false` already means "never" in this repository (`ocelli-wasm`, `ocelli-native`, `ocelli-oracle`, `docs/RELEASE.md:42-50`).
5. **npm scope ownership.** HLD section 1 says the scope must be claimed. Nothing in the repository proves the publishing account can publish under `@ocelli`. Decision: a new preflight item asks npm directly, and the measurement is an external prerequisite for F-308 owned by the operator.
6. **The milestone table.** M2 to M12 never released. Decision: the table states that no version was published before M22, that 0.1.0 is the first publish at M22, and that the 1.0.0 gate is unchanged.
7. **Release notes for a partial registry set.** Decision: one rule in `release-notes.md`, that the notes name the registries the release publishes to and carry a `Known limitations` line for a deferred registry.

## Problem and reproducer

Reproducer: follow `.claude/commands/release.md` for `v0.1.0` at any S52 or S53 HEAD. Preflight 7 runs `cargo publish --workspace --dry-run`, publish step 4 publishes eleven crates to crates.io before any npm step, and the after-checks require `cargo info` for every crate. The operator's decision is npm only, so either the command is disobeyed or crates are published against the decision. F-308 (S53) cannot run until this changes. Current behaviour is therefore a policy defect, not missing code.

What is measured today, 2026-12-08:

- `curl https://crates.io/api/v1/crates/ocelli` and `.../ocelli-core` both return 404. The names are free.
- `https://registry.npmjs.org/@ocelli%2fcore` returns 404 and a scope search returns no package. Nothing is published. Whether an npm organisation named `ocelli` exists, and who owns it, could not be read without an authenticated account.
- `git tag -l 'v*'` prints nothing. `Cargo.toml:20` and all three `package.json` files say 0.1.0. No version bump is needed.
- `scripts/package_check.py:52` already packs exactly `["core", "react", "wasm"]`. No gate packs or publishes a crate. So "the packages gate follows the amended list" is a binding between that list and the policy document, not a change of what is packed.
- There is no scripted release preflight. The preflight is prose in `release.md` and `docs/RELEASE.md`, plus `scripts/release_wasm.py` (item 8) and `scripts/pin_and_size_check.py --require-redistribution` (item 5).

Every place that assumes crates.io first, the complete list:

| Place | Assumption |
|---|---|
| `docs/RELEASE.md:3-6` | two registries, released together |
| `docs/RELEASE.md:16`, `:21-24` | 0.1.0 reserves the crates.io namespace |
| `docs/RELEASE.md:36-38`, `:47` | the crates.io publish list |
| `docs/RELEASE.md:54-59` | npm after crates.io |
| `docs/RELEASE.md:63-64` | `/release` runs `cargo publish` |
| `docs/RELEASE.md:96-98` | preflight 5, the cargo dry run |
| `docs/RELEASE.md:128-130`, `:134-136` | after-checks and failure handling for crates |
| `.claude/commands/release.md:2`, `:8` | description and scope line |
| `.claude/commands/release.md:42-44` | precondition 7, the cargo dry run |
| `.claude/commands/release.md:57-58` | precondition 9, "either allowlist" |
| `.claude/commands/release.md:67`, `:72` | approval names "both registries", crates.io has no unpublish |
| `.claude/commands/release.md:83-94` | publish steps 4 and 5 |
| `.claude/commands/release.md:102`, `:110-112` | `cargo info` and crates-then-npm failure |
| `.agents/skills/release/SKILL.md`, `.opencode/commands/release.md` | generated copies of the above, regenerated only |
| `examples/folder-viewer/src/use.html:192` | "There is no package on npm and no crate on crates.io." True until F-308. Not changed here |

Not assumptions, checked and left alone: `scripts/package_check.py:133` ("the crates and the packages version together", still true), `scripts/release_wasm.py` (builds the wasm cold with cargo, no publish), `scripts/pin_and_size_check.py` and `scripts/licence_check.py` (crates.io as a dependency source, not a publish target), `WORKFLOW.md` ("`/release` additionally requires `--require-corpus`", still true, so `WORKFLOW.md` is not touched and its "When this file changes" sequence does not apply).

## Scope, API and compatibility

In scope: `docs/RELEASE.md`, `.claude/commands/release.md`, `.claude/commands/release-notes.md` (one rule), `docs/lld/release-policy.md`, the regenerated adapters, and one consistency check in `scripts/package_check.py` with its guard catalogue entry. Deviation D-37 was written to `docs/hld/DEVIATIONS.md` with this plan's approval, so the story cites it and does not write the register.

Non-goals: publishing anything (F-308), a version bump (none needed), the CHANGELOG `v0.1.0` section (F-308), `use.html` (F-308 updates it after publication), any crate manifest.

### The amended policy, in outline

`docs/RELEASE.md`:

- Opening paragraph: Ocelli publishes the `@ocelli/*` packages to npm. The crates and the packages share one version. crates.io publication, the reservation of the `ocelli` name included, is deferred under D-37 until a release story lifts it.
- Milestone table: rows M1 to M21 replaced by one sentence that no version was published before M22. New row `| M22 | 0.1.0 | First publish, npm only. A 2D stack viewer that draws into the caller's element on the CPU route, for an app moving off cornerstone-core 2.6.1. No crate is published. |`. The 1.0.0 paragraph is unchanged.
- "What is published": an npm list inside a marked block, in publish order,

  ```text
  <!-- ocelli:npm-publish-order -->
  1. @ocelli/wasm
  2. @ocelli/core
  3. @ocelli/react
  <!-- /ocelli:npm-publish-order -->
  ```

  then "crates.io, deferred" inside `<!-- ocelli:crates-deferred -->` markers, holding the existing dependency-ordered list, the lifting condition (a release story that lifts D-37), the statement that no placeholder crate reserves the name meanwhile, and the name-squatting risk with the 2026-12-08 measurement.
- The registry order paragraph becomes: within npm, `@ocelli/wasm` first, then `@ocelli/core`, which peer-depends on it, then `@ocelli/react`, which depends on `@ocelli/core`. The "most recoverable to least" rule stays.
- Preflight: item 5 (cargo dry run) moves into the deferred block. New item: for each package, `npm view @ocelli/<pkg>@X.Y.Z version` reports E404, and `npm whoami` names an account that can publish to the `@ocelli` scope (`npm access list packages @ocelli` or `npm org ls ocelli <user>`). A version already on the registry is refused, never treated as success.
- After publication: `npm view @ocelli/<pkg>@X.Y.Z` for each of the three and the GitHub release tag and SHA. `cargo info` moves into the deferred block.
- Failure: if `@ocelli/wasm` publishes and `@ocelli/core` fails, retain the tag, report the exact package and error, fix forward with a patch version. The same for `@ocelli/react` after `@ocelli/core`.

`.claude/commands/release.md` mirrors those items exactly, renumbered, with its description "Publish a prepared and reviewed version to npm. crates.io publication is deferred, see docs/RELEASE.md. The only command that creates a v* tag or publishes anything." Its scope line keeps "run `cargo publish`" in the forbidden-elsewhere list, because no other command may ever run it.

`.claude/commands/release-notes.md` gains under "Rules": "**Name the registries.** The notes say which registries this release publishes to. A registry the policy defers gets a `Known limitations` line, so a Rust user does not look for a crate that is not there."

### The consistency check, `scripts/package_check.py`

```python
def release_policy_problems(release_md: str, command_md: str) -> list[str]:
    """docs/RELEASE.md's npm order is the packed set, and /release runs no cargo publish."""
```

- Reads the `ocelli:npm-publish-order` block of `docs/RELEASE.md`. Refuses unless it names exactly `@ocelli/` plus each of `PACKAGES`, once each, in the order `wasm`, `core`, `react`.
- While `docs/RELEASE.md` carries the `ocelli:crates-deferred` block, refuses any `cargo publish` or `cargo info` in `.claude/commands/release.md` outside a matching `ocelli:crates-deferred` block in that file.
- Refuses a missing or duplicated marker in either file.
- Runs in `main()` before the build, so a policy drift fails fast and needs no `node_modules`. Its message names the file, the marker and the offending line.

The order rule is the publish order, not `PACKAGES`' pack order. `PACKAGES` stays `["core", "react", "wasm"]` because pack order does not matter.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| `/release vX.Y.Z` (F-308) | `.claude/commands/release.md` | operator's separate go | three npm publishes, tag, GitHub release |
| Codex and OpenCode `/release` | `.agents/skills/release/SKILL.md`, `.opencode/commands/release.md` | generated, never hand-edited | the same text |
| `gate packages` (floor) | `scripts/package_check.py` `release_policy_problems` | every run, before the build | refusal naming the drift |
| `gate guards` | `scripts/guards/catalogue.py` entry and probe | every floor run | the refusal still refuses |
| `gate deviations` | `scripts/deviation_check.py` | D-37, declared at approval | row declared and cited |
| `/release-notes vX.Y.Z` | `.claude/commands/release-notes.md` | F-308 drafts | `Known limitations` names the deferred registry |
| Unchanged: `release_wasm.py`, `pin_and_size_check.py --require-redistribution` | as today | preflight items | unchanged |

## State transitions and invariants

The story edits instructions, not code state. The release it governs is stateful and irreversible, so the amended sequence is stated here as the invariant the edited text must hold.

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| clean reviewed HEAD, no `v*` tag | preflight | every item green, approval report lists three npm packages and "crates.io deferred" | any red item refuses before any push, nothing changes |
| preflight green | operator's go | branch pushed, tag created and pushed | tag push failure reported exactly, no publish |
| tag pushed | `npm publish <verified wasm .tgz>` | `@ocelli/wasm@X.Y.Z` live | failure stops before `@ocelli/core`, tag retained |
| wasm live | `npm publish` core, then react | both live | failure: tag retained, fix forward with a patch |
| a version already on npm | preflight | refused by the new `npm view` item | nothing pushed |
| any state | a step that would run `cargo publish` | not reachable, the command has none outside the deferred block | `release_policy_problems` refuses the command text |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---|---|---|---|---|
| the `v*` tag | `/release` step 2 | the tag name | pushed to `origin` | never moved or deleted, a failed publish keeps it |
| each npm version | `/release` npm steps | `@ocelli/<pkg>@X.Y.Z` | `npm view` returns it | a repeat publish of the same version is refused by the registry and by the new preflight item, and is reported as a failure |
| the verified wasm tarball | `release_wasm.py HEAD` | its SHA-256 in `target/release-wasm` | `npm publish <file>` | republishing a rebuilt file is not allowed, the verified file is the one published |

The story itself commits documents only. Its own recovery is the normal review loop.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | `docs/RELEASE.md` names the npm set `@ocelli/wasm`, `@ocelli/core`, `@ocelli/react` in that publish order inside the marked block, and keeps the eleven-crate list, in its existing dependency order, inside the deferred block with the lifting condition, D-37 cited, and no placeholder crate publication | AC6's check over the real file (positive control), reviewer reads the block | Deleting the crate list, so the first crates.io release re-derives the order. Leaving "npm publishes after crates.io" outside the deferred block | implementation, reviewer |
| AC2 | The milestone table has no row claiming a crates.io namespace reservation and has the M22 0.1.0 row as specified. The 1.0.0 paragraph is byte-identical | reviewer diff of `docs/RELEASE.md` | A 0.1.0 row that still says "The namespace is reserved" | implementation, reviewer |
| AC3 | `release.md` preconditions contain no cargo dry run outside the deferred block, keep every other existing item (tag form, clean branch, `gate --all` with equipped verification, `check-commit --require-corpus`, `--require-redistribution` and `--scan-wasm-paths`, release notes, `npm pack` and `release_wasm.py HEAD`, `ocelli-wasm` `publish = false`, expired deviations, remote tags), and add the `npm view` E404 item and the scope-rights item | reviewer item-by-item walk of the old and new lists, recorded in the review file | Dropping an unrelated preflight item while removing the cargo one. Treating an existing npm version as success | implementation, reviewer |
| AC4 | `release.md` publish order is push branch, tag, push tag, `@ocelli/wasm` from the verified `.tgz`, `@ocelli/core`, `@ocelli/react`, GitHub release. Final approval lists the three npm packages and says crates.io is deferred. After-checks are `npm view` for each package and the tag SHA. Failure text covers wasm-published-core-failed and core-published-react-failed | reviewer walk, plus AC6's `cargo` refusal | An approval prompt naming crates the release will not publish. A failure rule that deletes the tag | implementation, reviewer |
| AC5 | `docs/RELEASE.md` and `release.md` agree item for item on the preflight and publish order | reviewer cross-read, one table in the review file mapping each RELEASE.md item to its release.md number | The two documents drifting, the defect F-237 already fixed once | reviewer |
| AC6 | `release_policy_problems` returns no problem for the amended files. Three negative cases, each built from the amended files with one change: (i) the npm block also names `@ocelli/example-viewer`, refused as "names a package package_check does not pack". (ii) `@ocelli/core` listed before `@ocelli/wasm`, refused as "publish order". (iii) `cargo publish --workspace --dry-run` restored as a precondition outside the deferred block, refused as "runs cargo while crates.io is deferred". A fourth, a missing marker, refused as "marker". Each negative names its own reason, so a stale-file failure cannot pass for it | new guard catalogue entry with a probe per negative case, `bin/ocelli.sh gate guards`, then `gate packages` positive | A check that passes because it read no block. A check keyed on `PACKAGES` order instead of publish order | implementation |
| AC7 | `python3 scripts/sync_agent_skills.py` regenerates the release adapters and `--check` exits 0. `gate skills` passes | command exit codes | Hand-editing a generated adapter | implementation |
| AC8 | `release-notes.md` carries the registry rule | reviewer | A rule with no concrete instruction | implementation, reviewer |
| AC9 | `docs/lld/release-policy.md` lists F-298, states the npm-only policy and the deferral, and keeps every F-237 sentence | reviewer | Rewriting F-237's build-id text while editing nearby | implementation, reviewer |
| AC10 | D-37 exists in `docs/hld/DEVIATIONS.md` with the HLD section 1 text, what Ocelli does and why, and `python3 scripts/deviation_check.py` exits 0 with this plan, `docs/RELEASE.md` and `docs/lld/release-policy.md` citing it | `gate deviations` | A document citing an undeclared row. A deferred block that omits the reservation | approval wrote the row, implementation cites it |
| AC11 | `python3 scripts/prose_check.py --staged` passes over every edited document | `gate prose` | An em-dash or prose semicolon in the new text | implementation |
| AC12 | The scope-rights measurement: the operator runs `npm whoami` and the scope command from the new preflight item on the publishing account and records the answer before F-308 | external observation, recorded in the F-308 plan | Assuming the scope is held because the name was free in 2023 | external, operator, before F-308 |

## Approach

Slice A, documents: rewrite the listed sections of `docs/RELEASE.md`, then make `release.md` match it item for item, then the `release-notes.md` rule and `docs/lld/release-policy.md`. Slice B, the check: `release_policy_problems` in `scripts/package_check.py`, called from `main()` before `npm run build`, its catalogue entry and probes in `scripts/guards/catalogue.py`, `python3 scripts/guard_census.py --record` if the census asks for it. Slice C, adapters: `python3 scripts/sync_agent_skills.py` then `--check`.

Rejected alternatives:

- A new `scripts/release_preflight.py` that runs the whole preflight. The preflight is deliberately prose plus two scripts, and a runner is a larger change than the story. It would also have to run `gate --all`.
- Marking the eleven crates `publish = false`. See "What the specification does not cover" item 4.
- Keeping the cargo dry run as an advisory item. An advisory that can fail without blocking is the shape `AGENTS.md` refuses for gates.

Size: slice A 1 d, slice B 1 d including probes and census, slice C and review fixes 0.5 d. Provisional 2.5 d against the backlog's 1w (5 d). The backlog figure predates the finding that `package_check.py` already packs exactly the three packages.

## Dependencies, write ownership and resources

- Declared: none. Source-level: none. F-308 (S53) depends on this story.
- Writes: `docs/RELEASE.md`, `.claude/commands/release.md`, `.claude/commands/release-notes.md`, `docs/lld/release-policy.md`, `scripts/package_check.py`, `scripts/guards/catalogue.py`, the census record if `--record` changes it, `.agents/skills/release/SKILL.md`, `.agents/skills/release-notes/SKILL.md`, `.opencode/commands/release.md`, `.opencode/commands/release-notes.md` (generated). `docs/hld/DEVIATIONS.md` is not written by the story, because D-37 was added at approval.
- Shared files: `scripts/package_check.py` may also be touched by F-300 (tarball rows for the shipped workers) and F-304. This story's change is one function and one call, so merge order does not matter, but each story must integrate by three-way merge, not by file list. `scripts/guards/catalogue.py` is a frequent shared file.
- No GPU, no browser, no corpus.

## Verification and evidence reuse

Focused: `python3 scripts/package_check.py --no-publish-dry-run`, `bin/ocelli.sh gate guards`, `python3 scripts/guard_census.py`, `python3 scripts/sync_agent_skills.py --check`, `python3 scripts/prose_check.py --staged`, `python3 scripts/deviation_check.py`. Final: the feature profile at the integration tree, `gate --floor` on this Linux host. The story needs no GPU and no corpus, so a Linux run is complete evidence for it.

Development verification runs on Linux. If a profile runs `gate corpus`, the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in the evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks. Equipped sprint verification later covers it with the rest of the sprint. Any edit to the four documents or the check invalidates the receipt.

The policy text is not exercised by any run before F-308. The evidence that the text is right is the reviewer's walk (AC3 to AC5) and the check (AC6). F-308's own preflight is the first execution.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none, no runtime code
- unsafe: none
- Tier A (WebGPU): n/a, release policy
- Tier B (WebGL2): n/a, release policy
- Tier C (CPU): n/a, release policy

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | AC6, the four refusals and the positive control | guard catalogue probes for `release_policy_problems`, `scripts/guards/catalogue.py` |
| integration | AC6 positive over the real files, AC7 | `gate packages`, `gate skills` |
| review | AC1 to AC5, AC8, AC9 | `.claude/reviews/F-298-*-pass-N.md` |

No pixel or geometry arithmetic, so no fixture.

## Parity surface covered

None. Release policy has no row in `docs/hld/B-parity-surface.md`.

## Deviations

D-37: crates.io publication, the reservation of the `ocelli` name included, is deferred until a release story lifts it, against HLD section 1's "Reserve it". Written to `docs/hld/DEVIATIONS.md` with this plan's approval.

## LLD impact

`docs/lld/release-policy.md`: F-298 added to "F-IDs that contributed", one paragraph for the npm-only policy, the deferral under D-37 and the consistency check.

## User-facing documentation impact

No change in S52. `README.md` has no install-from-registry text (`grep -n 'npm install @ocelli' README.md` is empty), and `examples/folder-viewer/src/use.html:192`, "There is no package on npm and no crate on crates.io", stays true until F-308 publishes. F-308 updates that sentence and the README install section. `more.html`: no change.

## Open questions

1. **The deviation for deferring crates.io.** Answered by the operator, 2026-12-08, S52 design round: option (a), "Accept all recommendations". crates.io publication, the namespace reservation HLD section 1 asks for included, is deferred until a release story lifts it, recorded as D-37. Option (b), a placeholder `ocelli` crate at F-308, is not taken. What it changed: D-37 was written at approval, AC1 names the deferred block's lifting condition and the absence of a placeholder, AC10 is unconditional, the write set no longer includes `docs/hld/DEVIATIONS.md`, and the Deviations section cites D-37.

Answered earlier, not reopened: npm only, crates.io later (operator, 2026-12-02). Owner Claude (operator, 2026-12-03, decision 6). Every slice implemented by a Claude agent and every change reviewed by a separate Claude agent who is not its author, no GLM (operator, 2026-12-08, S52 design round).
