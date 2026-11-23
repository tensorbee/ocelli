# F-277 design review, pass 2

**Reviewed**: coordinator repair, SHA-256
`c08767d7ae924fd68c4c477d9d49b0e793a6a31bf05a2f20c747f33747e13564`.
**Reviewer**: separate Codex reviewer, independent of the coordinator repair.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded repair review.

Pass 1 D1 is resolved. Every new frame source-length prescription now uses
checked multiplication of sample count and container width. Overflow maps
through the length refusal to AutoWindowError::FrameRead and the viewer's
Decode token. AC6 explicitly covers a valid 2^31 by 2^31 description in a
32-bit container with an empty source, no huge allocation, no read and
unchanged output and pool capacity/content. On 64-bit usize the sample
count is 2^62 but its byte product is 2^64, so this discriminates the original
unchecked byte product. On a narrower target the earlier checked sample
count is already refused by the same public mapping.

Read the actual existing StoredPixelDescription sample_count and unpack
length checks, alongside the repaired new reader, public entry, caller map,
AC6 and approach descriptions. The full checked byte bound also constrains
the smaller strided container offsets. Source refusal must precede any pool
reservation or mutation to satisfy the explicit unchanged-capacity AC6.
The existing mid-read truncation and unreadable-padding plus short-source
Decode precedence remain in scope rather than being replaced by the new
numeric control.

Pass 1 D2 is resolved. Final verification now invokes the feature profile
on the staged integration tree. Sprint verification is expressly deferred
until every story is completed or carried, consistent with WORKFLOW.

The selected memory decision keeps 528,194,192 bytes and widens the pool
term while reducing the fixed allowance to 16 MiB. The release binary,
stacks and allocator-slack proof remains implementation acceptance. This
review does not establish that proof, authorize a higher budget or make the
required equipped-host measurement available.

Read-only commands exited 0. No product tests, benchmark, browser, GPU,
mutation or verification profile ran. No patient data, corpus data or F-273
plan was opened. No plan/product edit, staging or commit was performed.
