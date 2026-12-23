# The Ocelli development workflow

This document is the canonical reference for how work lands in this codebase.
It is opinionated and load-bearing. **When in doubt, this file wins over any
other document except `docs/hld/`**, which is normative on what to build.
This file is normative on how.

It works identically under Claude Code, Codex and OpenCode. The `.claude`
directory name is historical, not an ownership marker: plans, reviews, commands
and handoffs are agent-neutral tracked artefacts. Codex loads `AGENTS.md` and
the generated adapters under `.agents/skills/`. OpenCode loads the same
adapters as skills and its slash commands from the generated
`.opencode/commands/`.

## The one thing this project is actually about

**The dangerous defect in medical imaging is not the crash, it is the pixel
that is quietly wrong** (`docs/hld/12-workspace-and-build.md`, Part II
preamble). Everything below is shaped by that. A green test suite is not
evidence, a plausible screenshot is not evidence, and an agent's confidence is
not evidence. The oracle is evidence, and a hand-computed fixture citing a
DICOM section is evidence.

The HLD's own worked example: at the centre of a soft-tissue CT window, VOI
LINEAR and LINEAR_EXACT differ by 0.32 of 255. **That is invisible to a human
comparing screenshots and immediately visible to a pixel diff.** It is the
whole argument for building the oracle before the code it validates.

## Normal sprint automation

```text
1. /run-sprint                     Design every unfinished F-ID first
2. answer consolidated questions   One decision round, then autonomy
3. autonomous execution            Safe parallel waves, or serial at width 1
4. consolidated verification       Full sprint profile over final staged union
5. sprint-review loop              Fix and repeat until substance is clean
6. /close-sprint SNN --next SMM    Merge, tag, next sprint
```

**Steps 4 and 5 run once, after every story is completed or carried.** The
operator set this on 2026-11-06. Before that point a story gets its own review
loop and the feature profile at its integration tree, and nothing more. Do not
run the sprint profile, `gate --sprint` or a whole-sprint review while any story
is still open, because the next integration makes that evidence stale and the
work is repeated.

`/run-sprint` stops after a clean sprint review. It never merges to `main`,
never creates a tag and never publishes. **It does not stop before that.**
Ending a turn with sprint work outstanding and no blocking question is a defect
in the run, not a checkpoint. An operator typing "keep going" means the rule
was broken.

Readiness is evidence about one exact tree, not a durable green flag. Each
whole-sprint review records its counts and `git write-tree`. Each sprint-profile
verification records the same identity. `close-preflight` accepts only a clean
latest review and a passing latest verification for the current HEAD tree, with
no staged, unstaged or untracked changes. Any remediation therefore requires a
new verification and a new whole-sprint review.

A story that cannot finish for an external or dependency reason is `carried`,
not `completed`. The close preflight accepts that state only when the story has
a non-empty reason under `## Carried forward from SNN` in
`CURRENT_SPRINT.md`. Carried stories do not require a feature review because no
implementation is being claimed.

## Preparation and evidence boundaries

`/prepare-sprint` performs read-only source inspection and writes intake,
detailed plans and handoffs only. It stops before product implementation,
verification receipts and Git publication. It does not invoke `/run-sprint`
or change `/complete-feature --prepare`'s worker-handoff contract.

Every design maps affected consumers, shared providers and caller-specific
policy, then numbers observable acceptance criteria and their evidence stage.
For risky combinations, name the plausible wrong implementation each control
rejects. Review must challenge at least one acceptance claim through a
consumer or lifecycle combination the original tests did not establish.
Shared constructors alone do not prove shared refusal policy.

Review identities name actual participants. The author does not supply their
own independent approval. If an independent reviewer is unavailable, preserve
the concrete diff, checks and handoff, and leave completion open.

Keep implementation, acceptance, independent review and verification as
separate claims in handoffs. Each claim names its source identity and evidence.
A green gate does not supply independent review. A clean bounded review does
not supply an unavailable measurement. An author of shared preparation can
review a different author's repair, while their own changed material still
requires another reviewer. These are host responsibilities unless a backing
tool explicitly enforces them.

Acceptance handoffs distinguish failed behavior, missing implementation and
unavailable external observations. Keep each row's disposition and next owner
explicit. A missing host does not account for an unimplemented runner, canvas
binding or candidate producer. Native substitutes and actual wasm/browser
observations remain distinct, especially where ownership tokens differ.

Use audit findings to refine the canonical instructions continuously. In the
existing review or handoff, connect the finding to its permanent regression
and the instruction that should prevent recurrence. If that instruction
already covers it, identify the missed execution step rather than adding a
duplicate rule. New guidance needs independent review and adapter sync.
Distinguish an observed failure from a preventive gap. Missing implementation
needs a concrete next action, not only a repeated statement that it is open.

Cross-target verification includes the explicit suites required by `/verify`
for the changed boundary or canvas path, alongside the normal profile. Their
build chain, source identity and execution results belong in the feature
evidence. Default test discovery is not evidence for an excluded target suite.
Completion requires the acceptance inventory, not only a clean repair pass.

Completion metadata is part of the checked tree. After ledger, LLD, status or
plan edits, stage the final owned content, run affected checks and the required
profile, then record evidence. Use real staging, never intent-to-add. Set
OCELLI_AGENT or pass --agent. Do not reuse a receipt across a tree change.
Invalidate an existing receipt before a verification attempt, so a failed
rerun cannot leave the previous green receipt applicable. Record sprint
failures in run state as failures, not as successes with a prose caveat.

Before closure, `close-preflight` compares scratch membership with the
allocation and completed states with backlog status. A matching receipt does
not replace that inventory. Intake added after init still needs an explicit
run-state reconciliation that keeps existing feature progress and history.

## Atomic feature rhythm

```text
1. /design F-XXX             Write the design plan against docs/hld/
2. /start-feature F-XXX      Mark in-progress, create test stubs
3. /implement-feature F-XXX  Code, tests and the user-facing documents
4. /microscope F-XXX         REPEAT until zero defects and zero smells
5. /verify                   The gate
6. /complete-feature F-XXX   Ledgers, LLD, commit with the provenance trailer
```

## Where things live

| Artefact | Location | Written by | Lifetime |
|----------|----------|-----------|----------|
| Specification | `docs/hld/*.md` | Hand, through a reviewed design plan | Permanent |
| Deviations from it | `docs/hld/DEVIATIONS.md` | Hand, via a design plan | Permanent |
| Backlog status | `docs/sprints/BACKLOG.md` | `/complete-feature`, `/sync-status` | Live |
| Sprint roadmap | `docs/sprints/SPRINT_PLAN.md` | Hand-curated | Live |
| Sprint allocation | `docs/sprints/allocation.json` | Hand, with backlog and plan checks | Live |
| Active sprint | `docs/sprints/CURRENT_SPRINT.md` | `/sync-sprint SNN` | Per sprint |
| Velocity log | `docs/sprints/SPRINT_TRACKER.md` | `/complete-feature` | Append |
| Completion log | `docs/sprints/AS_BUILT.md` | `/complete-feature` | Append-only |
| Release notes | `CHANGELOG.md` | `/release-notes` | Append |
| Design plans | `.claude/plans/F-XXX-design.md` | `/design` | Tracked |
| Review findings | `.claude/reviews/F-XXX-<aspect>-pass-N.md` | `/microscope` | Tracked |
| Sprint run state | `.claude/scratch/SNN-run.json` | `scripts/sprint_workflow.py` | Gitignored |
| In-flight notes | `.claude/scratch/F-XXX-progress.md` | Hand, between sessions | Gitignored |
| Verify evidence | `.claude/verify-ledger.json` | `/verify` | Gitignored |
| Parallel handoff | `.claude/handoffs/F-XXX-ready.md` | `/complete-feature --prepare` | Temporary, tracked |
| Living architecture | `docs/lld/*.md` | `/complete-feature` step 9 | Evolves |
| Corpus manifest | `corpus/manifest.tsv` | `scripts/corpus_check.py --add` | Live |
| Codex adapters | `.agents/skills/` | `scripts/sync_agent_skills.py` | Generated, tracked |
| OpenCode commands | `.opencode/commands/` | `scripts/sync_agent_skills.py` | Generated, tracked |

## The gate

`/verify` is the completion gate. `bin/ocelli.sh gate --list` shows what each
gate covers. Four profiles:

- **`--floor`**, everything needing no GPU and no corpus. This is what CI runs.
- **`--sprint`**, everything in `--all`. It carried one bootstrap exception,
  which was named here, implemented in `bin/ocelli.sh` as `s01_pre_oracle`, and
  applied only on S01 while F-010 remained pending: the absent oracle was a
  named skip, because S01 built the corpus the oracle needs and contained no
  port code. **F-010 built the oracle, so the exception is gone.** The function
  was removed rather than left with a condition that can no longer be true,
  because a dead exception is a live misreading. The two profiles are now the
  same set of gates.
- **`--all`**, the floor plus every gate outside it. This is what a human runs
  before a release.
- **named gates**, the inner loop.

F-268 added a `docs` gate to the additive floor. It runs the workspace
documentation build with rustdoc lint denials for private and broken intra-doc
links, needing no GPU, corpus, or browser. The gate lives in `bin/ocelli.sh`,
which stays the authoritative definition, so this file records no gate count.

**No profile's gate list is written out here**, and that is deliberate.
`bin/ocelli.sh gate --list` prints every gate with its GPU column, and the
`--floor` exclusion list in `bin/ocelli.sh` is compared for set equality against
`scripts/ci_floor_check.py`'s `NOT_IN_FLOOR` by the `ci` gate, so the two
mechanisms cannot drift. A third copy in this file can, and the line above said
"the floor plus `corpus` and `oracle`" from S02 until S11 added a second GPU
gate, at which point it was wrong without anything noticing.

The `gpu` gate was added by F-037 and runs every `#[ignore]`d test in
`ocelli-render`. F-X003 adds the ignored native oracle candidate proof in
`ocelli-oracle::gpu_candidate`. F-203 adds the ignored volume worker GPU
rows in `ocelli-wasm` under the `volume-worker` feature. All three selections
run serially and require actual adapter evidence for their stated proof. The render selection is
deliberately not glossed as "the ones needing an adapter": most of them do, and
at least one is ignored because its MUTATION only dies where adapters exist
rather than because it needs one to run. It exists because
`cargo test --workspace` is the `test` gate and carries `needs_gpu = no`, so an
`#[ignore]`d test ran in **no profile at all**, including `--sprint`. A story
whose evidence is a GPU comparison would otherwise have closed green with that
evidence checked by nothing.

**One of the tests it sweeps up asserts nothing**, and the gate's own comment
says so rather than letting the count read as coverage:
`probe::tests::measures_a_fill_rate_on_this_machine` prints a fill rate for a
human recording a band in `ci/tier-thresholds.json`. It is not nothing, because
it drives `resolve` end to end on a real adapter and a panic there fails the
gate, and it is not evidence of correctness either.

The gate runs `--test-threads=1`, because the adapter is an exclusive resource.
`docs/sprints/CURRENT_SPRINT.md` says two workers running device tests
concurrently on one machine contend for the adapter and produce timeouts that
read exactly like rendering failures, and a gate opening several devices at once
is the same contention inside one process.

`gpu` is excluded from `--floor` under deviation **D-04** for exactly the reason
`oracle` is, and it is an ADDITION to the set CI does not run rather than a
weakening of anything CI does. A machine with no adapter resolves tier C, and
the tests there report that they did not apply and pass, which is D-07's honesty
rule rather than a gate pretending to have run.

### Independent development on Linux and macOS

Linux and macOS use the same checkout, commands and verification profiles.
On either host, use `gate --floor` during development and run the equipped
profile on that host for sprint or release verification. An equipped Linux
host can produce its own corpus, GPU, browser and comparison evidence and
finish the same verification and closure workflow. See the
[developer setup](../docs/DEVELOPER_SETUP.md) for local prerequisites.

Use the capability rules below for platform-native work. The Linux VA-API
preview is available for supported H.264 and HEVC streams. F-311 still
requires equipped Linux playback of both original 64 by 64 HEVC clips.
F-312 owns the Windows native backend and Windows verification port.

### Equipped viewer verification

For `gate --sprint` and `gate --all`, use an equipped host on Linux or
macOS: a physical GPU adapter, the approved local corpus and the approved
Chrome stable build. Export `OCELLI_F262_EQUIPPED=1` and set
`OCELLI_F262_CHROME_VERSION` to the approved four-part version. The
viewer gate checks that version against the installed browser on every
equipped host, from `Info.plist` on macOS and from `--version` on Linux.
Equipped macOS tests launch Chrome headlessly and verify the physical
adapter in their device cases. Equipped Linux tests that need a window
to resolve the physical adapter keep their existing launch mode.

Native video is a per-host capability, deviation **D-38**. The gate asks
the built release viewer, `ocelli-folder-viewer --native-video-capability`,
and checks its answer against
`examples/folder-viewer/tests/browser/native-video-hosts.json`. No
environment variable can add a backend. The answer picks the profile:

- `equipped-native` for macOS with VideoToolbox and Linux with VA-API. It
  runs 62 commands, including the native Scrubber. On Linux, install the
  libva development files before building and use a driver that can decode
  the native test streams.
- `equipped` is the profile for an eligible host whose table entry declares
  `none`. It runs the 61 portable commands with every equipped binding and
  seals the native Scrubber as unavailable by name.

A host whose viewer disagrees with the table in either direction is
refused, so a Mac whose build lost VideoToolbox cannot quietly run the
smaller profile. After an `equipped` run the gate prints
`UNAVAILABLE native-video on <host>`, and `verify_ledger.py record` for
the sprint and release profiles reads the run's record from
`target/viewer-browser/capability-<tree>.json`. The ledger entry, the
`unavailable=native-video@<host>` trailer field and the sprint run state
carry it. `/release` accepts it under D-38. `close-preflight` prints it
and requires equipped-native sprint verification if the sprint diff from
its merge base with local `main` changes a native video path from F-321.
Other sprints can close with the named unavailability. An unavailable
native-video receipt requires a resolvable comparison. Windows is refused
up front by name until F-312 ports the bash chain.

The standalone `gate viewer-browser` runs the portable browser scope when
equipped mode is unset. Ubuntu CI runs `gate viewer-browser-hosted` for the
CPU scope with verified synthetic fixtures. Both scopes leave native and
device evidence to the equipped verification.

The tier C stack cine, worker memory and overlay benchmark figures can be
recorded on equipped Linux or macOS in a foreground browser session. Use
the [benchmark procedure](../docs/lld/benchmarks.md#stack-view-cine-and-memory-f-301)
with the same approved Chrome and release modules. Compare against a
baseline from the same host class and instrument. The standalone paired
comparison has separate process memory and CPU collectors which currently
run on macOS. Record capability gaps by name until an equivalent Linux
collector is verified.

### Everything runs natively, and there is no container path

Ocelli needs wasm32 builds, a real GPU for WebGPU and a browser for the
oracle. A container gives it none of those. `bin/ocelli.sh` is the wrapper.

### CI runs no GPU and no corpus, and what replaces it

This is deviation **D-04**, recorded in `docs/hld/DEVIATIONS.md`, and it is a
real weakening of the HLD's design. HLD section 11 says every pull request
renders the corpus in CI, and decision D7 calls the oracle the reason
generation speed is an advantage rather than a liability.

Three mechanisms carry the load instead, and all three are mechanical:

1. **`/verify` records its result against the TREE hash** in
   `.claude/verify-ledger.json`.
2. **`.githooks/commit-msg` reads that ledger** for the staged tree and writes
   its provenance trailers. Pre-commit warns about a missing receipt and
   permits mid-story commits. Pre-push checks the head's trailer. A workflow
   record must describe actual executed gates, it does not run them itself.
3. **CI re-reads the trailer** on the pushed head with
   `scripts/verify_ledger.py check-commit`, asserts the trailer's tree matches
   the commit's tree, and fails on a red or missing corpus record. This costs
   no GPU and cannot be satisfied by intention.

`/release` additionally requires `--require-corpus`.

## Voice rules

Enforced by `scripts/prose_check.py` over `.claude/plans/`, `.claude/reviews/`,
`.claude/commands/`, `docs/sprints/`, `docs/lld/`, the root markdown, and
commit messages.

- **No em-dash.** Use a hyphen, a comma, or rewrite the sentence.
- **No prose semicolon.** Use a full stop or a comma.

**`docs/hld/` is exempt.** Those files are cut from the author's document with
nothing reworded, and editing a specification to satisfy a lint is the wrong
way round.

**`CHANGELOG.md` is not covered at all**, and that is worth stating precisely,
because the obvious reading of the sentence above is wrong. It is not that
released sections are exempt and unreleased ones are checked. The file is
absent from the checker's include list entirely, so nothing in it is checked,
`## Unreleased` included. S01 found a stale gate count sitting there for
exactly that reason. If the unreleased section should be covered, that needs
section-aware logic in `scripts/prose_check.py`, and it is a change to this
file rather than a one-line include.

## Source provenance, and the three projects nobody may open

This is `docs/SOURCE-POLICY.md` and it is sharper here than in an ordinary project:

> Translating source into Rust is a translation, which is an exclusive right of
> the copyright holder, so a copyleft licence blocks **reading**, not merely
> depending. Agent-assisted development sharpens this: exposure cannot be shown
> to be absent after the fact.

**dwv**, **Horos** and **Grok** must not be opened by a person or an agent
on this project, and **Grok** must not be depended on either.
`scripts/source_provenance_check.py` enforces all three. Where their ideas are worth
having, take them from the standard. dwv's annotations-as-SR is in DICOM PS3.3
and PS3.16, which is where dwv took it from.

In bounds to read and to depend on: cornerstone3D, dicom-rs, wgpu, VTK, ITK,
elastix, DCMTK, OpenJPEG, CharLS, OpenJPH, BlueLight,
dicom-microscopy-viewer, NiiVue, Neuroglancer.

`scripts/source_provenance_check.py` enforces this over every tracked text
file and every manifest. There is no allowlist.

## No patient data, ever

The corpus lives under ignored `corpus/data` behind a committed manifest
(`corpus/README.md`). `.githooks/pre-commit` refuses a staged DICOM by magic
bytes as well as by suffix, because `anon001` with no extension is a very
normal way to receive one. There is no allowlist and no escape hatch.

A set labelled de-identified can still carry burned-in pixel annotation, which
is why HLD story E22.3 exists. A repository that never contains DICOM cannot
leak one.

## Test taxonomy

Each design plan picks the applicable categories.

| Category | Proves | Where |
|----------|--------|-------|
| `unit` | Pure logic, no I/O | `crates/<crate>/src/*.rs` under `#[cfg(test)]` |
| `fixture` | Pixel and geometry arithmetic against hand-computed values citing a DICOM section | `crates/<crate>/tests/` |
| `property` | Round-trips within epsilon, e.g. canvas to world to canvas | `crates/<crate>/tests/` |
| `golden` | The rendered frame matches cornerstone3D over the corpus | `tools/oracle/` |
| `conformance` | Each transfer syntax decodes correctly | Published DICOM test corpora |
| `browser` | The boundary, workers and tiers under a real engine | `tools/oracle/`, Playwright |

**`fixture` is not optional for pixel arithmetic** (HLD 27.2 R3), and R2 says
why the others do not substitute: an agent asked to test a function will assert
what it does, not what it should do. The fixture derives from the specification
or the oracle, never from reading the implementation.

## Tolerance policy

Written down once, in `docs/hld/22-testing-and-tolerance.md` section 25.1, and
held. **A tolerance change is a pull request with a rationale, reviewed like
code.** Tuning tolerance per failure is how a suite stops meaning anything.

## Git workflow

Per-sprint branches off `main`, named `sprint/sNN`. Every F-ID commit lands on
the active sprint branch, never directly on `main`.

Commit message format, written by `/complete-feature`:

```text
F-XXX, {short title}

{one paragraph: what was built, why, and any non-obvious choices}

Tests, {summary}
HLD, {sections implemented}
Deviations, {D-NN rows, or "none"}

Ocelli-Verify: profile=... gates=... corpus=... tree=...
Ocelli-Generated-By: {agent}
```

The two trailers are HLD section 27.2 R6, the provenance requirement. They are
written by the commit-msg hook from the verify ledger, not by hand. **No agent
co-author trailer.**

## Parallel work

The normal mode is one active writer on `sprint/sNN`. When two agents work
concurrently:

1. The integrator keeps the canonical sprint worktree.
2. Workers use `work/<fid-lower>-<agent>` branches in separate worktrees, with
   the F-ID hyphenated exactly as written, so F-094 is `work/f-094-claude`.
3. `/claim-feature` before `/start-feature --claimed`.
4. Workers never edit sprint totals and never push the sprint branch.
5. `/complete-feature --prepare` writes a handoff, `/integrate-feature`
   consumes and removes it.
6. **Integrate with a three-way merge against the worktree's base commit,
   never a hand-picked file list.** A worker branch based before other stories
   landed cannot be merged by listing its files, and the failure is silent.

**A wave of one story runs serial**, in the canonical worktree, with no claim,
worker branch, worktree, handoff or integration step. The claim machinery
exists only to make concurrent work safe. At width one it protects nothing and
carries its own failure modes.

## Escalation triggers

| Signal | Response |
|--------|----------|
| F-ID consistently over 2x its estimate | Split into F-XXXa/b, update the backlog |
| The same review finding survives three passes | Surface to the operator, do not stop the loop |
| Corpus divergence with no recent code change | The corpus or cornerstone3D moved. Check digests before code |
| A tolerance needs widening to pass | Stop. This is a design-plan decision, not a fix |
| A feature works on one tier and differs on another | Stop. It reports unavailable, it does not quietly differ. D-07 |
| An `as` cast is added to make types line up | Stop. HLD 27.3 makes every cast a human review item |
| Sprint has no completion after four weeks | Replan, the scope or the split is wrong |
| A gate is disabled to get a build green | Stop. Disabling a gate is a WORKFLOW.md change |

## When this file changes

1. Note the trigger in the next AS_BUILT entry's "Notes for future sessions".
2. Update this file.
3. Update the affected `.claude/commands/*.md`.
4. Run `python3 scripts/sync_agent_skills.py` and then `--check`.
5. Commit the workflow change **separately** from any feature change, so the
   rationale is visible in `git log`.

Treat changes here like ADRs.
