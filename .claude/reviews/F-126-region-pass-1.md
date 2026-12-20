# F-126 review, pass 1

**Reviewed**: Staged tree `f3d778f74a72af63b2e3e6d5a2a33e8b4c6e1838`
against `6b3c85ee972c54de823f168c0f7043ea6fee2f8f`, 23 paths, no unstaged
source. This review is outside that tree.

**Author / reviewer**: Codex lead / microscope_one. I did not author the
implementation or its tests.

**Result**: 3 defects, 0 smells, 0 nitpicks

## Acceptance challenged

For AC2 I treated a 2 by 2 by 2 cube as three bits per index. A face
neighbour changes exactly one bit. Starting at each seed, seven rounds
of adding eligible neighbours suffice to visit any connected component
of these eight vertices. I compared that result with CPU growth for all
256 eligibility masks and eight seeds, including rejection without
changing the output for every ineligible seed. The production logic
passed. D1 concerns the ability of the permanent fixtures to detect a
regression.

For AC3 I carried the native scalar provider's masked zero into the
default range of 0 to 100. A seed on that sample must refuse and a
retry on its eligible neighbour must leave the padding clear. The
production logic passed. The permanent guards miss the mutation in D3.

## Evidence

Darwin arm64, rustc 1.97.1. For the isolated Rust probes I assembled
the staged Region type, classification and traversal functions and the
four region tests verbatim, substituting a local three-variant error
enum for the GPU-linked error type. Each mutation used fresh source in
a temporary directory. No checkout or index edits were needed.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `git diff --cached --quiet f3d778f7 && git diff --quiet && git diff --check 6b3c85ee f3d778f7` | Reviewed files | Now | 0 |
| `rustc --edition=2024 --test -`, run four region tests and cube separately | Isolated CPU source, original and restored | Now | 0 for both, 2,048 cube cases |
| Same, weaken negative row guard | D1 mutation | Now | 0 on permanent fixtures, 101 on cube |
| Same, change inclusive high bound to exclusive | AC1 mutation | Now | 101 on permanent fixtures, indices 1 and 4 missing in modality island |
| Same, drop validity from output assignment | D3 mutation, two adjacent samples | Now | 0 on permanent fixtures, 101 on padded seed, both 0 after restoration |
| Python extract row headers between schedule markers from `git show f3d778f7:examples/folder-viewer/src/more.html` | More schedule | Now | 0, S47 to S50 only |
| `node --test examples/folder-viewer/tests/browser/{segmentation-case-receipts,workflow-coverage}.test.mjs` | Synthetic control, canvas and scope tests | Now | 0, 46 passed |
| `cargo test -p ocelli-compute --test gpu -- --ignored --test-threads=1` | Author logs s57-gpu and s57-oracle | Prior | First log shows three failures, later log shows three passed including region mask reuse. No independent hardware run |
| `segmentation.mjs --editing` on release viewer | Author log s57-browser4 and handoff | Prior | Author records 0, Tier C, three growth actions, history and stale reply checks |

## Defects

### D1, the plane seam is untested

**Where**: `crates/ocelli-compute/tests/region.rs:54` and
`crates/ocelli-compute/tests/gpu.rs:287`.

**What**: Neither multilayer fixture places an eligible last-row
sample immediately one row stride before an eligible first-row sample
on the next plane. The wrong link can survive both expected masks.

**Why it is wrong**: F-126 AC2 requires detecting plane wrap on CPU
and equipped GPU. HLD section 31 requires the fallback to preserve the
answer.

**Evidence**: Replacing `if c > 0` with
`if c > 0 || (step == w && i >= w)` passed all four permanent CPU
tests. The independent cube found the first difference at bits 0x14,
seed index 4. The mutant selected 2 and 4. Only 4 is connected.

**Scope and regression**: The staged CPU and shader guards are correct
on inspection. Add a literal 2 by 2 by 2 fixture at both entry points
with eligible indices 2 and 4 and seed [0, 0, 1]. Require only bit 4.
The equivalent shader mutation was not run on hardware.

### D2, the schedule introduction claims a missing row

**Where**: `examples/folder-viewer/src/more.html:1224`.

**What**: The text says the scheduled showcase table includes S57.
Its generated rows stop at S50.

**Why it is wrong**: AC8 and the user documentation requirement
distinguish the workflow matrix from the showcase schedule.

**Evidence**: The row extraction returned S47, S48, S49 and S50.
F-126 appears in the earlier comparison table.

**Scope and regression**: New wording in the staged viewer guide.
Describe the four scheduled sprints and keep S57 in the comparison
table. Recheck the text against the generated section.

### D3, the padding test accepts a missing validity check

**Where**: `crates/ocelli-compute/tests/region.rs:26`,
`examples/folder-viewer/src/segmentation.rs:2068` and the provider
at `examples/folder-viewer/src/serve.rs:1682`.

**What**: The masked sample in the compute test is NaN, which already
fails the range check. The editor supplies zero for padding, but the
HTTP fixture uses 40 to 41 and seeds an eligible sample.

**Why it is wrong**: AC3 requires a padded seed refusal. Padding must
remain a barrier even when its replacement value lies inside the range.

**Evidence**: Dropping `ok &&` from the classification output passed
the four permanent tests. For values [0, 40], validity [false, true],
empty labels and range 0 to 100 the mutant accepted seed zero and
returned [1, 1]. Restoring the guard returned GrowError::Seed with
unchanged output. Retrying on index 1 produced [0, 1].

**Scope and regression**: Staged test coverage. Exercise the masked
seed using the default limits and follow it with a successful adjacent
seed. At the HTTP boundary use the padded column and check the refusal
and preserved history.

## Smells

None found.

## Nitpicks

None.

## Verified clean

The CPU probe covered both directions of each axis and seed refusal.
I traced the shader's decreasing parent links, logical binding sizes,
caller-owned submission, shared scratch limits and device checks.
The editor reuses stored-value padding and modality conversion before
classification. The candidate grid precedes history construction and
publication. I traced slice and stack scope through gesture capture,
source ordering, geometry and unit checks, duplicate and stale requests,
undo, redo and the existing export consumer. README and Use describe
the controls and barriers. The More workflow leaf and receipt registry
distinguish Tier C canvas evidence from the Tier A library kernel.

## Limitations and handoff

I did not rerun physical GPU, oracle, browser, full native or wasm
checks. Receipt unit tests alone cannot establish live canvas behaviour.
The lead owns remediation, equipped execution and renewed verification.
A fresh pass must review the replacement tree and replay the two
surviving mutations. This pass does not establish sprint readiness.
