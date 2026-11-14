# F-281 design review, Codex pass 1

**Reviewed**: coordinator's recovered round 4 repair including operator decision,
SHA-256 `88111e6c716bcc99440489f312b011ae362a3c27d6997f1095e22e94e0e9c0ec`.
Product source HEAD is `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
**Author / reviewer**: GLM authored earlier draft, coordinator repaired it,
this separate Codex agent independently reviewed the repair.
**Result**: 3 defects, 0 smells, 2 nitpicks. Keep draft pending repair.

## Acceptance challenged

The release preflight was checked for preservation of redistribution refusal,
not just addition of the new scan. The native-remap observation was checked
for whether it can detect its own failed build. The operator decision was
compared with every remaining open-question and claimed dependency condition.

## Evidence

| Command / source | Executed now / prior | Exit and observation |
|------------------|----------------------|----------------------|
| `shasum -a 256` of plan | Executed now | 0, reviewed hash above |
| `rg` and targeted full paragraphs for each recovered brief item | Executed now | 0, remaining conflicts listed below |
| pin_and_size_check.py main and cargo-tree path | Read now | main invokes vendor checks before size, supporting the stated standalone-scan distinction |
| release_wasm.py cold_digests and stage.mjs build/stage boundary | Read now | 0, concrete scan insertion sites and current cwd/environment behavior confirmed |
| catalogue.py limit text and release.md preflight item 5 | Read now | 0, generated runbook source and redistribution command remain identifiable |
| ci/guard-probe-budget.json entry_sites | Read now | runner 7 and release-wasm 16 are existing counts, not post-change evidence |
| Projection arithmetic in revised F-241 discussion | Recomputed from prior measurements | 2207285 + 104499 to 104714 = 2311784 to 2311999, margin 5650 to 5865 |

No wasm build, cargo-tree failure experiment, probe, release harness or size
measurement was rerun. Sizes, 193 home hits, 34 no-toolchain probes and the
126-commit attribution remain historical observations from named prior rounds.

## Defects

### D1, open questions contradict the operator's settled decisions

The new Operator decision paragraph resolves all three F-281 choices. Open
questions still says the F-241 decision is reopened, asks whether to keep the
third module, assigns the answer to the next question round, and says AC7
cannot close while re-baseline approval is deferred. Those are no longer the
current unblock conditions.

Mark OQ1 and OQ2 answered with the operator's 2026-11-14 decision. Preserve
options as historical rationale if useful, but remove claims that another
answer is needed. Record exact landing measurement as remaining evidence,
separate from the already authorized baseline policy. F-241's module stays
separate and its old size-rule branch is not reopened.

### D2, release command change is still called a sentence correction

The Write ownership paragraph around lines 969 to 972 says the last two
files, release.md and lint_policy_check.py, join only for sentence corrections.
Release preflight item 5 actually gains a second executable command. The
recovered DF4 instruction explicitly required correcting that description.

Name release.md as a command change with its existing redistribution command
retained and a separate scan-only command added. Keep adapter regeneration
from the new amendment paragraph as required execution. The lint-policy
source sentence can remain a prose correction. This is a false scope claim,
not a request for broader workflow changes.

### D3, AC10 native build observation hides cargo's exit status

The Verification snippet runs cargo build through tee and then greps its log.
It never reads cargo's own exit code. A failed native build can have printed
rustc lines without the remap flag, satisfying both subsequent observations.
AGENTS explicitly prohibits using the end of a pipeline as command status.

Capture the cargo exit immediately, using zsh pipestatus[1] if retaining the
pipeline, or run cargo with log redirection and inspect that command's status
before reading the log. Require successful native compilation as well as
nonzero rustc invocation count and absence of remap flags.

## Nitpicks

N1, S1's Compatibility note about CARGO_BUILD_RUSTFLAGS is missing. It is
correctly absent from the new refusal conditions, but the brief asked to state
that it does not replace the command-line target array, alongside untracked
build.rustflags. Also make the AC14 instruction to set PWD=str(source)
unambiguously apply to production cold-build subprocess environments, not
only to the scratch harness invocation.

N2, N4's target-directory limitation is absent. State that its prefix is
neither explicitly remapped nor a separately scanned pattern, the historical
measurement found zero target-directory hits, and expansion of that scope is
a non-goal. Do not present that historical zero as a current build receipt.

## Recovered brief disposition

DF1's standalone no-toolchain scope, vendor-check caveat, pins.range example,
34 historical invokes and proposed follow-up are present. DF2's mixed-base
projection and thin margin are corrected and labelled projected, not built.
DF3 retains both preflight commands and missing OpenJPH notice refusal, and
corrects packages/prepack scan coverage. DF4 correctly names catalogue.py as
the runbook source, but D2 remains in the write-set prose.

S1's set-even-empty environment refusal and empty controls are present.
CARGO_BUILD_RUSTFLAGS is removed from refusals, with its missing compatibility
note recorded as N1. S2's scripts/tests exclusion and flag-free probe expectation
are present. S3's real cold_digests scratch refusal is present. S4's moving
counts, shell runner probe and execFileSync throw are explicit. S5's no-cargo/
no-rustc probe verification instruction is present. S6's right-boundary-only
wasm matching, left-glued negative case and historical 193-hit caveat are
present. N1's five measurements are enumerated. N2 still has some historical
line citations, but section-based current coordination is identifiable. N3
has the PWD instruction with the clarification noted above. N4 is missing.
N5's host-independent marker or explicit home injection is present.

## Verified clean

The scan-only entry avoids unrelated cargo vendor checks and provides the
intended floor probe. The proposed wasm matcher distinguishes a longer home
name from a left-glued actual home path. Text matching retains its prior
boundary policy. Accept mode refuses before baseline mutation, ordinary mode
retains other refusals, optional pkg discovery is open rather than hardcoded,
and all publish surfaces scan before their irreversible local staging/hash
steps. Redistribution verification is preserved. The F-241 projection now
uses matching bases and does not pass as a combined build observation.

## Limitations and handoff

No patient data or F-273 plan was opened or searched. No product or plan edits,
staging or commits were performed. The coordinator should clear the stale
question conditions and command-scope claim, repair the command-status check,
and add the two bounded compatibility notes. Exact sizes and all acceptance
controls remain implementation-stage obligations after the design is approved.
