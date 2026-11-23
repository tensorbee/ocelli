# F-275 design review, pass 2

**Reviewed**: coordinator repair, SHA-256
`3730207feb8e61861e4b9bc4f07b1ceb4bc7947fa6f4d5b951b1b5d58fd2ee62`.
**Reviewer**: separate Codex reviewer, independent of the coordinator repair.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded repair review.

Pass 1 D1 is resolved. askSeriesWindow returns both the window and the
actual nonempty-id File identities from its accepted request round.
ensureSeriesWindow owns the final changedFiles and cache-generation check
immediately before synchronous seriesWindows.set, with no intervening await
or deferred callback. A newly invalid answer retries within the same shared
job, so joined consumers do not observe a premature terminal result. Each
discard must identify a previously uncounted refused File and monotonically
advance a local Set. No progress takes the existing sticky refusal path,
without adding a third refusal-map writer.

The new AC12 schedules markChanged between the early response guard and the
consuming commit continuation, asserts no stale map write, one re-ask with
the refused file excluded, and a fresh final commit. Repeated markChanged
adds no round. The held-request and held-response cases remain separate.
The keep policy for a window already committed before the change remains
intact. New-open cacheGeneration still prevents the former open's answer
from committing.

Independently executed a Node microtask algorithm probe with a queued change
after async answer preparation and before the consumer resumes. It exited
0, producing two asks, only the fresh answer in writes [2], and one refused
File in the progress Set. Two consumers awaited the same pending job. This
is a probe of the proposed algorithm, not browser acceptance of an
implementation that has not been written.

Re-read actual ensureSeriesWindow, askSeriesWindow and their shared-job
ownership on product HEAD 0f6e455843abd6e35ed82b0da1fd1242adba009a. The
repair moves the authoritative check to the actual map writer. Scope's
opening paragraphs and Approach explicitly name ensureSeriesWindow and
answer metadata. The old exclusive Nothing-else-in-the-page claim and
internal-to-askSeriesWindow-only footer are removed. The final in-scope
bullet explicitly names both guards, retry and submitted File identities.
The final AC12 punctuation edit changes no timing requirement.

No new operator choice is needed. This confirms the race repair and adjacent
retry/join/open boundaries. It does not replace the browser AC12 or the
other acceptance controls. Focused reads and the Node probe exited 0. No
browser, GPU, product test, mutation or verification profile ran. No patient
data, corpus data or F-273 plan was opened. No plan/product edit, staging or
commit was performed.
