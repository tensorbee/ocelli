# F-274 design review, Codex pass 1

**Reviewed**: coordinator's recovered round 6 repair in the design worktree,
SHA-256 `1c96f16ee0178f868319f12d1fca76a010604f23eaf7a5f21de867792a2f6b79`.
Product HEAD is `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
**Author / reviewer**: GLM authored the earlier draft, the parent coordinator
applied recovered repairs, and this separate Codex agent reviewed them.
**Result**: 3 defects, 0 smells, 2 nitpicks. Keep draft pending repair.

## Acceptance challenged

The CPU target with an existing VOI LUT Sequence was followed through image
construction, default viewport, setVOICPU and getVOILut. The empty-function
mutation was checked separately from the top-level-function mutation, because
those are different controls with different expected browser outcomes.

This is a bounded audit of every recovered round 6 brief item and conflicting
statements elsewhere in the plan. It supplies no implementation receipt.

## Evidence

| Source / command | Executed now / prior | Exit and observation |
|------------------|----------------------|----------------------|
| `shasum -a 256` of reviewed plan | Executed now | 0, hash above |
| `rg` of every brief phrase and AC/pin/mutation site in plan | Executed now | 0, missed replacements listed below |
| Pinned cornerstone createImage.js 310 to 330 and getDefaultViewport.js 38 to 47 | Read now | VOI LUT retained on image and CPU viewport, synthesized pixel-range window when numeric pair absent |
| Pinned StackViewport.js 1061 to 1093 and getVOILut.js | Read now | Numeric range changes width/centre, not viewport.voiLUT, sequence takes precedence in CPU LUT build |
| Pinned StackViewport.js 1599 to 1600 | Read now | voiLUTFunction is read to construct voiRange |
| Pinned StackViewport reset and _getVOIRangeForCurrentImage | Read now | Reset derives current image range |
| Plan copy body, guard, AC7/9/12/17 and mutation lists | Read now | Actual empty guard exists in proposed body, AC12 row does not inventory it |

All files are installed source or synthetic fixture descriptions. No browser
run, arithmetic mutation or original measurement was rerun in this pass.

## Defects

### D1, historical CPU statements still contradict the repaired contract

**Where**: round 3 S1 around lines 197 to 202, and the repeated CPU departure
statements around 134, 257, 1358 and 1369.

The round 3 passage still says the CPU path draws a received range linearly
whatever the target stores. That is false for a target retaining a VOI LUT
Sequence. Several passages still call SIGMOID source the only CPU departure,
then separately mention the VOI LUT target departure. The recovered DF-A
instruction required replacing these statements, not appending the correct
exception elsewhere.

Qualify the linear behavior and the claimed departure set at every site.
State that CPU targets without VOI LUT Sequence draw the received range
linearly, while a sequence target keeps that LUT and Ocelli instead applies
the copied pair. The new Deviations introduction is correct, but it cannot
make the conflicting historical claims true.

### D2, voiLUTFunction is still described as never read

**Where**: round 4 DF1 around line 252, Normative worked example around 568,
and Deviations around 1365.

All three say the CPU fallback's stored voiLUTFunction is never read.
StackViewport.js 1599 destructures it and line 1600 passes it to
getVOIRangeFromWindowLevel. The brief explicitly requested the narrower,
correct statement that it is never read by the CPU LUT build. Replace all
three broad claims with that bounded claim.

### D3, AC12 does not contain its newly claimed guard evidence

**Where**: actual AC12 row around 1062, versus Verification around 1213.

The row still contains only the older copy/map/Reset pins. It omits the
unknown-function row with its list preserved and fn empty, the guard inside
fileWindowNumbers, and the wrong implementation that resolves empty through
knownFunction. Verification says AC12 includes those observations, while the
Tests table supplies them separately. Move them into the numbered row as
SM-B required so the acceptance inventory is authoritative.

The guard-deletion mutation paragraph also says every browser control stays
GREEN while AC17 stays RED either way, without identifying the second
mutation. Guard deletion alone leaves AC17 GREEN because its frame function
is valid. Reading the top-level function instead of the frame row makes AC17
RED with or without the guard. State those two experiments separately and
retain the intended AC12 failure reason.

## Nitpicks

N1, the callback description around line 375 still says the target keeps its
own function without the requested GPU-path qualifier. Add that qualifier,
keeping the CPU render behavior separately described. SM-A's mixed-SIGMOID
cases and the statement that SIGMOID to SIGMOID matches are otherwise present.

N2, the round 6 inventory cleanups are incomplete. The F-279 line reference
says 824, while the actual override assignment in this reviewed plan is 833.
Prefer the stable branch description or a verified current reference. The
explicit dropped-fn mutation list still omits AC7 even though a preceding
paragraph adds it. Its top-level-function mutation explanation says the
row's fn is empty, while the brief requested that the scan's top-level
windowFunction is empty. Keep the actual frame-resolved row distinguished
from the wrong field the mutation reads.

## Brief disposition and missed repairs

DF-A is partially repaired, D1 records remaining contradictions. SM-A is
substantively repaired. SM-B is partially repaired, D3 records its missing
numbered inventory and ambiguous mutation sentence. SM-C's source-Reset
pixel-range divergence is present and matches the pinned code. N-A, N-B and
N-C remain in the sites named by N2. N-D remains in D2 and N1. The new
round 5 amendment heading and summary are present.

## Verified clean

The substantive intended repair is coherent: Ocelli uses the copied pair on
D as target, sends no pair from D as source, and names both differences from
the CPU fallback and synthesized source default. The empty-function guard is
in the proposed helper. SIGMOID to SIGMOID is no longer listed as a GPU
departure. AC9 retains a mixed LINEAR_EXACT to SIGMOID discriminator. The
new Deviations opening correctly qualifies the VOI LUT target behavior.

## Limitations and handoff

No patient data or F-273 plan was opened or searched. No product/plan edits,
staging or commits were made. The next repair is deletion or qualification
of the remaining conflicting prose and consolidation of the actual AC12
row and mutation list. The underlying measured numbers remain historical
receipts, not observations executed by this reviewer now.
