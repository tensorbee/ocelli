# F-245 temporary acquisition coordinator independent review

Date: 2026-11-16. Author: GLM through OpenCode. Independent reviewer: Codex /root/review_f265. Codex root concurs with the four findings after checking their finalization and classification paths.

Disposition: changes required. Counts: 4 defects, 0 smaller issues, 0 nitpicks.
This does not approve acquisition or whole F-245. Root final review and the
otherwise-idle availability question remain outstanding.

Reviewed source /private/tmp/S48-F245-reviewed-acquire.py,1132 lines, SHA256
442bb90135609e6f256ebb11432f5d69c770628aa9c79736bd19587bcfe49bf6.
Hash rechecked unchanged before this report. Read the full coordinator, root
initial five findings and follow-up, latest100 preparation-log lines, and
pinned prebuild/runtime identity records. Did not read corpus/data or any
prepared image payload, run preflight, launch children or acquire evidence.

## Defects

D1. Recorded validation problems can still certify exit0.
Lines433-434 append an incorrect tool problem and461-463 append a missing
host_class_key problem, but neither makes classification invalid. With an
otherwise valid exact-five-subject release record and expected runtime
versions, validate_run_json returns comparison_clean and classify_final with
bench exit0 returns(0,ok) for each malformed record. Reproduced both using
pure in-memory records, alongside a valid positive control. Reject every
validation problem, or explicitly set invalid for these fields, and retain
both cases through the final classifier. This is the ordinary default
validator, not a hypothetical custom CLI path.

D2. A moved comparison and bench exit0 are incorrectly qualified.
Lines535-537 return comparison exit4 for any flagged record with exit0,
including has_moved=True. The coordinator's own stated harness contract says
exit0 means nothing moved, while moved results require exit1. Pure control:
one subject comparison=moved, four within, exact expected runtime/profile,
validate_run_json returns flagged and classify_final(True,False,0,flagged,
True) returns(4,flagged with exit0). An inconsistent record is invalid,
not a valid acquisition awaiting comparison judgement. Require exit1 for a
record carrying moved, and allow exit0 flagged only when no moved verdict is
present, such as incomparable/no_baseline. Preserve moved+exit1 and
incomparable+exit0 as positive controls.

D3. Initial sampler setup lies outside unconditional lifecycle containment.
Lines818-820 construct/sample/start the sampler before execution state,
signal handlers and the try at846. A thread-start exception, or interruption
in initial sampling after envelope creation, escapes without the concrete
invalid acquisition metadata promised by the failure contract. Reproduced
with an entirely in-memory FakePath and FakeSampler.start raising RuntimeError.
Fake effects were mkdir and the before-sample only, then the exception escaped
and no metadata write occurred. Popen was replaced by an assertion and never
called. Put sampler setup under the same outer lifecycle, initialize cleanup
state first, guard drain for an unstarted sampler and preserve an invalid
record for setup failure. This is a default acquisition lifecycle failure
point, though no real resource failure was provoked in review.

D4. Post-run identity omits actual browser executable revalidation.
Preflight calls check_browser_identity at415, which re-hashes the actual
recorded headless executable against its pinned identity. Finalization at
974-987 rechecks source, viewer binaries, fixtures, instrument modules and
pin-record bytes but never calls that browser check. Unchanged JSON pin
bytes and run.json version151.0.7922.34 do not prove its executable stayed
identical. A replacement with the same advertised version is untested by
this final check set. Recheck actual browser identity after the run and
include its result in identity_stable and recorded post-run checks. Challenge
it with an injected browser identity drift while the pin-record digest and
runtime version remain correct. Source-proven missing check, no executable
was mutated and no actual browser drift is asserted.

## Verified repair coverage and limits

Source inspection confirms the central requested repairs are present:
observation exits and write failures set sampler.failed, normal drain joins
or revokes future writes, failed ps inventory yields uncertainty, complete
owned-group termination runs after leader exit, needed signalling invalidates,
cleanup precedes after-sampling/postchecks, finalization catches its failures,
and timeout/interruption/unexpected exits cannot be overridden by run.json.
The exact five finite figures, release profile, runtime versions and supported
comparison verdicts are checked. Binary paths come from the pinned prebuild
records rather than a guessed target path. Before/after source trees and
static pins match the requested identities in the coordinator constants.

These are bounded source conclusions. Author claims of real survivor cleanup,
preflight fixture hashes and prior injected tests remain historical receipts,
not independently rerun evidence. Own commands performed Python AST parsing,
in-memory module loading, four pure validator/classifier cases and one
fully fake setup-failure control. All review commands returned their own0,
meaning the defect witnesses and valid positive control executed as described.
No benchmark, timing/HWM acquisition, browser/GPU, viewer, build, source/index
mutation or real process cleanup ran. No new security suite was introduced.
Only this temporary review report was written by the reviewer.
