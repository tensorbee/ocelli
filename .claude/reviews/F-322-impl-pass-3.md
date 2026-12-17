# F-322 review, pass 3

**Reviewed**: 106d86c2dd7f5ee63ccbe5b728f846cc433c5210 through staged
tree 9c4e772d352b33af3d104df7c94b6b8470366d78. Index and working tree
matched before this report. Delta from pass 2 at
6b05204b417c700348c77f8f0cb2c33a5a330557.

**Author / reviewer**: Codex root / independent Codex review agent.
I wrote the prior review record. My independent review covers the
author's implementation, plan amendment and comparator documentation.

**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC5 exposed a baseline failure on Linux. I checked whether the repair
changed the expected bytes or weakened the comparison, whether it chose
arithmetic from the replay host, and whether coverage still works for
different arrangements of the same number of samples. I compared both
candidate outputs with the same reference for a signed stack and both
three-plane reconstructions. The old producer provided the negative
control. All seven frames contain 1048576 bytes each.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| git diff 6b05204b 9c4e772d | Plan, prior review, comparator LLD and two Rust producer files | Now | 0, no product code, scoring or reference changes since pass 2 |
| Python read of both renderer fields from tools/oracle/out/run.json | Recorded stack and volume pages | Now | 0, both identify SwiftShader Device (Subzero) |
| Python comparison of raw bytes under tools/oracle/out against target/f322/candidate-diagnostic and candidate-subzero | Synthetic signed left-aligned CT, uniform and nonuniform CT series | Now | 0, old stack differed by 129 bytes. Each series differed by 0 axial, 909 coronal and 555 sagittal bytes. Repaired output matched every byte |
| Python enumeration of 256 values and all 16 sample masks | Pairwise average of each actual sample versus count formula | Now | 0, 4096 matches. Single rounding differs for 256 masks with values at one hit and 256 at three hits |
| ocelli_oracle-6984fa7c403825a4 subzero_resolves_two_pairs_then_the_pixel | Author's rebuilt debug test binary, both backends | Now | 0, one test passed after rebuild. Pre-rebuild filters selected zero tests and supplied no evidence |
| Author logs base-test.log and focused.log | Archived 82081338 and repaired producer, same equipped reference | Prior | 101 then 0 on three exact comparisons |
| Author release produce-subzero.log and compare-subzero.log | Linux recorded reference, candidate-subzero | Prior | Gate passed, 74 judged passes, 0 failures, 59 unmeasured and 0 absent. Aggregate hashes differ |

## Defects

None observed.

## Smells

None observed.

## Nitpicks

None observed.

## Verified clean

The stack looks up the recorded page renderer. The volume reads the
volume page independently. Missing and nonmatching strings preserve the
earlier arithmetic. The CPU stack and reformat share coverage math.
Only Subzero takes the separate float32 products and sums for ray origin
and sample position. The original assertions still require zero differing
bytes. The plan adds an exhaustive arithmetic test and keeps the full
candidate gate. The LLD describes the two arithmetic paths.

Pass 2 evidence remains applicable to the unchanged product and bench
files. AC1 isolated raster, copy and blit. AC2 checked packaged panels.
AC3 and AC4 covered the Cornerstone trial, matching coordinate landmarks,
loading indicator observations, stale replies, supersession and shared
step latency. AC5 also covered the prior browser and recovery checks.
AC6 recorded a 131072 byte cache peak and zero worker growth.

## Limitations and handoff

I did not recapture either backend or run a browser or GPU. LLVM coverage
has arithmetic test evidence here, with no new LLVM end-to-end replay.
The trial observations do not prove the absence of flicker on every
composited frame. The author owns staging, verification on the resulting
tree and sprint acceptance. This review alone does not certify those gates.
