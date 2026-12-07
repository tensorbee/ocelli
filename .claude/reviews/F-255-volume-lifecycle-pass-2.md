# F-255 volume lifecycle, independent clearing pass 2

**Reviewer** Codex, independent of the implementation.

**Reviewed tree** `83900ec688c41c6f4de5df7b976d17b99fd2bcd7`.

**Viewer page blob** `b44750d1f374a7f03a24fa2cf23164e6a68f93a2`.

**Volume worker blob** `4863291f74ab6f4914297c521cc98cd76875d22b`.

**Result** Pass for the four lifecycle findings and joined local staging.
Zero open defects or maintainability findings in this bounded slice.
Whole-feature and equipped verification remain separate.

The five original controls reproduced the defects on frozen tree
`7820b1f005a3fe8f6c33a22ae1777a35961a7ef0` and passed both intermediate
tree `2303b87682435f9ac97518af77f185a6ef856f33` and the reviewed tree.

1. A fulfilled old local file read cannot remove same-key replacement
   staging or either of two live replacement cells' ability to construct.
2. A rejected old file read also leaves the replacement stage current and
   writes no obsolete failure status.
3. An old worker message and error cannot kill the replacement worker.
   An error from the current worker still terminates its own cohort.
4. Stack return after local construct and before page acknowledgment sends
   release for the original viewport, series and generation, keeps the
   other viewport's residency hold, and ignores the delayed old ACK.
   The probe sends the extracted real worker construct and release
   handlers through a controlled native hold set.
5. The registered lost-pointer-capture handlers leave a different
   pointer's ray drag alone and clear the matching drag.

Two additional controls reproduced same-worker joined-stage loss on
`2303b87682435f9ac97518af77f185a6ef856f33` and passed on the reviewed
tree. When the initiating cell leaves before its local file resolves,
one surviving same-series waiter sends the staged bytes using its own
viewport and generation. When the initiator leaves after post and before
acknowledgment, the existing valid series write completes for both live
waiters. The departed cell never constructs in either case. Replacement
stage ownership still checks the exact attempt.

The probes extract production page and worker functions from immutable
Git trees and provide controlled synthetic file reads, worker messages
and pointer events. No browser, GPU or build ran for this review.

Probe SHA-256
`2a3ad7de79f2ae1ca3117eb8004021a5c1719f358f9418b97c3da33806f25af8`.
Replay log SHA-256
`a8cfdd887ab1c7df9e74eb5a723a70e5afbcf64a3c1fc0b4adf4874d96a3e0bd`.
