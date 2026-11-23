# F-241 Part 10 held-support browser review, pass 1

Two defects, zero smells, zero nitpicks. Repair required.

Codex root and independent reviewer review_f241_identity examined the first
complete B1a source snapshot against accepted tree
`9b0e70a820e3895b6cb42ee7acb99d4393c46665`. The reviewed browser source has
SHA256 `27e80ff824340b36bc50049b149a8e23ac19ff94f00d2fe8493b90620c8057ea`.
This is a preliminary snapshot review while author checks run, not approval
of a final staged tree. Native, CPU and compiled providers are unchanged.

## D1, preservation is weaker than the claimed current-state witness

The test qualifies B's sample5 before releasing A's real support answer.
After A settles16, it checks only the embedded code. It collects shownIndex
without asserting it. Its epoch assertion compares a historical opened-log
entry with the value copied from that entry, which cannot establish the
current worker epoch.

Retain B's qualified publication and full metadata. After A's refusal, use
the observation-only witness with no recovery show and require unchanged
DOM/worker extent, hash, producer revision and presented index, public
shownIndex5 and full metadata. Require exactly the expected frame callback.
A real unchanged resize can then supply a current production acknowledgement
with B's epoch, changed:false and index5 without decoding or repairing the
bitmap. Record zero decoder-call delta and unchanged physical publication.
Do not replace this with a new epoch getter or second module instance.

## D2, the supplied worker is not terminated

The final cleanup calls source.close but claims that the supplied worker is
terminated. VideoSource ownsWorker is false for a caller-supplied factory,
so close does not terminate this worker. Explicitly terminate that worker
after observations. Browser shutdown at the end of the suite is a separate
lifetime boundary. No observed process leak is claimed by this source review.

## Confirmed scope and next evidence

The wrapper calls the actual support query first, holds its original answer
and releases that same object. The held notice captures the originating
request before the query, uses a separate control namespace and forwards
production replies unchanged. B's sample5 distinguishes the four-sample seed.
Independent comparison confirms all32 earlier check blocks are unchanged,
with one added case. No runtime result is supplied by that comparison.

GLM received the findings during author verification. Preserve intermediate
results, repair within browser/video.mjs, stage and rerun the final exact
source. Root will independently replay after browser/server cleanup and
review the final identity. Other B1 cases, B2/B3, public API repair, library
and folder work, measurements and whole-feature integration remain open.
