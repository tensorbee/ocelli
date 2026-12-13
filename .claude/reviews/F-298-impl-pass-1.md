# F-298 review, impl pass 1

**Reviewed**: staged tree `e59f818817f219abc2cba89f7873d15e570c0231` from `git write-tree`, HEAD `ac11cf4f` plus the staged change set. No unstaged tracked changes. This report is the only file the pass wrote.
**Author / reviewer**: the author is the F-298 implementer. The reviewer is an independent Claude Opus 5.5 subagent that wrote none of the story's plan, code or documents.
**Result**: 4 defects, 0 smells, 3 nitpicks

## The implementer's four adaptations, judged

1. **The scope phrase exemption in `release.md`.** Accepted. The plan keeps "run `cargo publish`" in the forbidden-elsewhere sentence, and the exemption blanks that one phrase once, inside the paragraph that carries "This is the only command allowed to create". The probe `packages.release-cargo-scope` goes red when the exemption is widened to the whole paragraph (mutant M4 below). A narrower hole remains, see N2.
2. **The milestone table keeps M13 and M14 to M18.** Not accepted, see D1. The plan says rows M1 to M21 are replaced.
3. **RELEASE.md's preflight gains the pin and size, `publish = false` and remote tags items.** Accepted. Both lists now carry the same eleven items in the same order (table below). The new item 5's claim that no development profile runs `--require-redistribution` holds: `grep` finds no caller of that flag in `bin/ocelli.sh` or `scripts/`.
4. **Probes added to the existing `packages` guard entry.** Accepted. The entry is keyed to `scripts/package_check.py`, which is where the check lives, the budget moved from 52 to 62 for five probes with five controls, and `python3 scripts/guard_census.py` exits 0.

## AC3 to AC5 walk

Every sentence in `docs/RELEASE.md`, `.claude/commands/release.md`, `.claude/commands/release-notes.md` and `docs/lld/release-policy.md` that names crates.io, `cargo publish`, `cargo info`, a crate or a registry was read. Outside the two deferred blocks, the only mentions are the deferral itself, the forbidden-elsewhere scope sentences in both documents (each now followed by "runs `npm publish` only" or "nothing in this command runs cargo against a registry"), the approval line saying crates.io is deferred, the refused situation for a crate publish, and the release-notes rule. None implies a crates.io publish. `README.md`, `AGENTS.md`, `WORKFLOW.md`, `docs/lld`, `docs/runbooks`, `use.html` and `more.html` carry no `cargo publish`, `cargo info` or `cargo add`. `use.html:192` stays true until F-308, as the plan says.

AC3, old to new `release.md` preconditions: tag form 1 to 1, clean branch 2 to 2, `gate --all` 3 to 3, `check-commit --require-corpus` 4 to 4, `--require-redistribution` and `--scan-wasm-paths` 5 to 5, release notes 6 to 7, cargo dry run 7 to the deferred block, `npm pack` and `release_wasm.py HEAD` 8 to 6, `publish = false` 9 to 8 (allowlist now the npm order), expired deviations 10 to 10, remote tags 11 to 11 unchanged, new `npm view` E404 and scope rights 9. Nothing was dropped. Cross-references were renumbered: "publish step 4" in item 6, "preflight 6" in publish step 4, and the `release-wasm` guard limit's "preflight item 6".

AC4: publish order is push branch, tag, push tag, `@ocelli/wasm` from the verified `.tgz`, `@ocelli/core`, `@ocelli/react`, GitHub release. Approval names the three packages and says crates.io is deferred. After-checks are `npm view` for each package and the tag SHA. Failure text covers both partial states and retains the tag. The dependency claims match `packages/*/package.json`: core peer-depends on `@ocelli/wasm` 0.1.0, react depends on `@ocelli/core` 0.1.0.

AC5:

| Item | `docs/RELEASE.md` | `release.md` |
|---|---|---|
| tag and workspace version | 1 | 1 |
| sprint branch, clean tree | 2 | 2 |
| `gate --all` with corpus and oracle | 3 | 3 |
| `check-commit --require-corpus` | 4 | 4 |
| `pin_and_size_check.py` both flags | 5 | 5 |
| `npm pack` and `release_wasm.py HEAD` | 6 | 6 |
| CHANGELOG section and `--check` | 7 | 7 |
| `publish = false`, no private package in the npm order | 8 | 8 |
| `npm view` E404 and scope rights | 9 | 9 |
| no expired deviation | 10 | 10 |
| remote tags fetched, tag absent | 11 | 11 |
| npm publish order | wasm, core, react (marked block) | steps 4, 5, 6 |
| deferred crate steps | preflight before `npm pack`, publish after tag push, after, failure | the same four, same positions |

## Acceptance challenged

- **AC6's "a check that passes because it read no block".** Replacing the entirely-missing-marker refusal with `return []` (M7) left all five probes and controls green. See D2.
- **The marker claim in the LLD.** Deleting only the two `ocelli:crates-deferred` comment lines from `docs/RELEASE.md`, with the D-37 prose left in place, and restoring the cargo dry run in `release.md` returns no problem. See D3.
- **Untested cargo spellings.** `cargo +stable publish -p ocelli-core` and `cargo --locked publish` restored as a precondition are not refused. `cargo\tpublish` and `cargo` wrapped onto the next line are. See N1.

## Evidence

| Command / selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `release_policy_problems` over the real files | staged tree | now | `[]` |
| `python3 scripts/sync_agent_skills.py --check` | staged tree | now | 0, 42 Codex and 19 OpenCode files match. Adapter hashes equal `sha256sum` of both canonical sources |
| `python3 scripts/prose_check.py --staged` | staged tree | now | 0, 5 files clean |
| `python3 scripts/deviation_check.py` | staged tree | now | 0, 37 deviations |
| `python3 scripts/guard_census.py` | staged tree | now | 0 |
| The five `packages.release-*` probes and controls, run from the catalogue's own `Invoke` objects in a scratch copy | staged files copied to the scratchpad | now | all five refuse with their expected text, all five controls exit 0 |
| M1 unpacked-name refusal disabled | scratch copy | now | `release-npm-unpacked` red, others green |
| M2 order refusal disabled | scratch copy | now | `release-npm-order` red |
| M3 `NPM_PUBLISH_ORDER` set to pack order | scratch copy | now | every control red |
| M4 whole scope paragraph exempt | scratch copy | now | `release-cargo-scope` red |
| M6 whole command skipped | scratch copy | now | `release-cargo-deferred` and `release-cargo-scope` red |
| M5b duplicated markers accepted (`closes[-1]`, no count check) | scratch copy | now | **all green** |
| M7 entirely missing npm marker returns `[]` | scratch copy | now | **all green** |
| M8 missing command deferred marker accepted | scratch copy | now | all green, declared unprobed in the limit |
| `gate guards`, `gate packages` | | not run, per the brief | |

## Defects

### D1, the milestone table keeps M13 at 1.0.0 after the first publish moved to M22

**Where**: `docs/RELEASE.md:16-22`.
**Trigger**: read the table against `docs/sprints/SPRINT_PLAN.md:614` (M13, S40 to S41) and `docs/sprints/AS_BUILT.md` ("Closing S41 completes M13 and does not publish").
**Expected**: the plan, "rows M1 to M21 replaced by one sentence that no version was published before M22", then the M22 row, with the 1.0.0 paragraph unchanged.
**Actual**: the new sentence "No version was published before M22" is followed by M22 at 0.1.0 and then by M13 at 1.0.0 and M14 to M18. M13 closed eleven sprints before M22 without publishing, so the row claims a release at a milestone boundary that has already passed, and it now sits below a 0.1.0 row whose milestone comes after it. The table no longer describes a cadence anyone can follow.
**Contract**: the approved plan's milestone decision and AC2, and microscope section 3, a false claim in prose.
**Smallest fix**: apply the plan as written and drop the M13 and M14 to M18 rows. The 1.0.0 paragraph, which the plan keeps byte-identical, still states the gate.

### D2, no probe rejects the wrong implementation AC6 names, a check that read no block

**Where**: `scripts/package_check.py:819` and `:806`, probe `packages.release-marker` at `scripts/guards/catalogue.py:16612`, limit at `:16664`.
**Trigger**: mutant M7 replaces the "marker is missing, so the npm publish order cannot be read" refusal with `return []`. Mutant M5b accepts a marker that opens or closes twice. All five probes and controls stay green under each.
**Expected**: AC6 lists "A check that passes because it read no block" as rejected, and the probe note claims "a check that read no block and found no problem would pass. It must refuse." The limit should name every refusal with no probe.
**Actual**: the probe removes only the closing marker, which reaches the count branch at `:806`, so the both-markers-absent branch at `:819` and the duplicate branch are never driven. The limit lists the missing command marker as unprobed and omits these two.
**Contract**: microscope sections 2 and 4, a guard that is not proved by its removal.
**Smallest regression**: two level-1 probes over the real files, one deleting both `ocelli:npm-publish-order` lines and expecting `marker is missing`, one duplicating the opening line and expecting `opens 2 time(s)`. Both go red under M7 and M5b respectively.

### D3, the LLD says a missing marker in either file is refused, and one is not

**Where**: `docs/lld/release-policy.md:21-22`, and the guard's `refuses` text at `scripts/guards/catalogue.py:16073`.
**Trigger**: in a copy, delete only the two `ocelli:crates-deferred` comment lines from `docs/RELEASE.md`, leaving its D-37 prose, and add `12. \`cargo publish --workspace --dry-run\` succeeds.` to the `release.md` preconditions.
**Expected**: per the LLD, "a missing or duplicated marker in either file" is refused.
**Actual**: `release_policy_problems` returns `[]` (`package_check.py:882` treats absence as the deferral lifted). Two HTML comments, not the policy text, are the lifting signal, so an edit that drops them silently disables the cargo refusal while the document still says crates.io is deferred.
**Contract**: microscope section 3.
**Smallest fix**: either make the LLD and `refuses` text say that the absence of the `docs/RELEASE.md` deferred block is read as the deferral lifted, or refuse when `docs/RELEASE.md` still cites D-37 as deferring crates.io without the marker. The second also closes the hazard, and wants a probe.

### D4, the LLD says the scope paragraph is exempt, and only one phrase is

**Where**: `docs/lld/release-policy.md:24-25`, "The paragraph that names `cargo publish` as forbidden to every other command is exempt".
**Actual**: `_cargo_problems` blanks only `run \`cargo publish\`,` once in that paragraph, and `packages.release-cargo-scope` proves a step appended to the paragraph is refused. Its own note says "the exemption is one phrase and not the paragraph".
**Contract**: microscope section 3.
**Smallest fix**: "The one phrase in `/release`'s scope paragraph that names `cargo publish` as forbidden to every other command is exempt".

## Smells

None.

## Nitpicks

- N1, `scripts/package_check.py` `_CARGO_REGISTRY`: `cargo +stable publish` and `cargo --locked publish` are not refused. `\bcargo\b[^\n`]*?\b(?:publish|info)\b` within one code span would catch them.
- N2, the exemption is keyed on the phrase anywhere in the paragraph holding the scope sentence. Removing the phrase from the scope sentence and writing "Then run `cargo publish`, for each crate." in the same paragraph returns `[]`. Anchoring on "push a `v*` tag, run `cargo publish`," would tie it to its position.
- N3, `packages.release-npm-order` expects `publish order is`, which the non-package-line refusal also prints ("inside the npm publish order is not a numbered"). The plan asks each negative to name its own reason. `and must be` is unique to the order refusal.

## Not exercised

`gate guards` and `gate packages` (another run is in progress and the brief forbids it), the build part of `package_check.py`, and any real `npm view`, `npm whoami` or `npm access` call. AC12 is the operator's. The probes were run through the catalogue's own `Invoke` objects in a scratch copy, not through the guard harness sandbox.
