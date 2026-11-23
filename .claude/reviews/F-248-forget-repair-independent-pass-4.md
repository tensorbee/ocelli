# F-248 pagehide repair, slice 4, independent review, pass 4

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database, plus the brief and GLM's handoff. No build,
no cargo, no node, no browser. Tree `c1c9c5a9` over slice 3's `e10cb7f8`.

## What moved

Two paths, as the brief allows: page.html (one loop condition and a
four-line comment, 6 lines) and histogram.mjs (103 lines, a second act in
`observeHide`, a `status` parameter on `releaseHeld`, a `mainProblems` arm,
the header and the summary line). The pagehide handler and `askHistogram`
are unchanged from slice 3.

## S1, the batch worker

Correct and complete. The test `opened === openIds` sits in the `while`
condition (4814), which is evaluated before each `countedFilePost` (4827),
so a pagehide landing between two posts stops the next one before it
leaves. A post already out when the beacon lands returns, takes the
`response.ok` branch (the handler bumps no generation), and reaches
`keepId(opened, id)` at 4846, where `opened !== openIds` forgets the id
through `forgetIds` (4247 to 4248), the same shape as `postFile`'s own
post-await check. The next loop test then exits. GLM's reason for not
bumping `currentGeneration` holds: the probe loop (6318), `readDocuments`,
the series-window asks and `prepareVideoRow` key on the generation, and a
bump in the handler would retire all of them, a wider change than the smell
carried.

No other direct poster remains. `countedFilePost` has exactly two callers
on this tree: `postFile` at 4278, reached only through `ensureFile`'s
`openFiles` check, and the worker at 4827, now behind this loop test. Every
other request that carries a file does so as a body form that the process
parses without holding (serve.rs `headers_route` 2618, `held_or_body_json`
2643, `waveform_route` 1046 to 1050, read in pass 3).

**N1.** After the beacon the worker still records the forgotten id in
`filePosts` (4844 to 4845), pushes the row into `found`, and once the
workers drain, `groupSeries(found)` renders the partial open on a page that
has left. Harmless under F-226 (the id is forgotten, nothing is held) and
visible only under a synthetic dispatch, but a `return` after the `keepId`
when `opened !== openIds`, mirroring the generation branch at 4835 to 4839,
would make the worker's two exits read the same.

## S2, the in-flight case

**Is the held ask past `ensureFile` at the dispatch.** Yes. `observedPage`
installs the route before the folder load, `holdFirst` matches
`x-ocelli-frame === "1"`, and the route handler runs only when the page's
`fetch("/histogram")` is issued, which in `askHistogram` happens at `send(id)`
(10817) after `ensureFile` returned the held id (10816) and after the entry
`current()` passed. `awaitHeld(held.page, held.seen, 1)` (869 to 872) blocks
until `seen.held` reaches 1, so the dispatch cannot run while the ask is
still in the settle timer. The timer is 0 by then (10781), so the handler's
`clearTimeout` is inert and the case exercises the handler's `openFiles` line
alone, which is what the smell asked for.

**Does the 410 reach the page's branch.** Yes. `releaseHeld(null, 410)` (798
to 806) fulfils the held route with status 410 and no upstream fetch, so the
page's `fetch` resolves with `response.status === 410` (10818). Nothing
aborts it: the pagehide handler calls `retireSignal`, `closeFolderVideo` and
`remotePairDisposeAll`, none of which touches an `AbortController`, and
F-202's folder-change abort is not on this path because no folder changes.
On this tree `current()` at 10827 reads the emptied `openFiles`, so no
delete and no re-post, the post-ask `current()` drops the reply and clears
`histogram.issued`, and `panelSettled` seals it.

**Red against a page without the handler's `openFiles` line.** Yes.
`current()` is true, 10828 deletes `filePosts`, `ensureFile` finds the file
in the live `openFiles` and posts it, `send` goes out again, and the route
counts a second ask. The request counter, the post counter and the census
each fire, and the 800 ms pause outlasts the post and the re-ask.

**Red against the pre-repair page.** Yes, the same branch with no guard.

**Not red against slice 1's capture page.** Slice 1's guard (its page.html
10793 to 10796) was `const ids = openIds` with `current = () => ids ===
openIds && openFiles.has(image.file)`. The capture is the Set reference,
compared by identity, and the pagehide replaces that reference, so slice 1's
`current()` is false at the 410 and it does not re-post. The case is green
there, which is what pass 3 predicted ("both hide cases are green" against
slice 1). GLM's header (116 to 120) and the second act's comment (1636 to
1640) name "slice 1's ask with a capture of the open's set taken at schedule
time, whose capture stays populated across the pagehide" as a rejected wrong
implementation. That describes a copy of the set's contents, which slice 1
never made.

**S1. The case claims a red it does not have.** A test's statement of which
wrong implementations it rejects is evidence the reviewer leans on, and this
one is false for the second of its two names. The assertions themselves are
right and the first name (no handler line) is a true red. Correct content:
replace the slice 1 sentence in both places with the pre-repair page, "an
ask whose 410 branch deletes `filePosts` and re-posts with no open guard",
or with a guard that copies `openIds`' members rather than its reference,
and say that slice 1's identity capture is not rejected because it, too,
saw the replacement.

**Labels.** The header and the act's comment tie the 410 to AC13 (a
forgotten id answers 410), the refused re-post to AC14 and the census to
AC15 of F-226, and the first act to F-248's settle-cancel rule. forget.mjs's
header states those three as the contract, so the derivation is from the
suite's words, not from the page.

## Verdict

S1 of pass 3 is closed by the right one-line test at the right place, with
every poster accounted for. S2 of pass 3 is closed by a case that is truly
in flight past `ensureFile`, truly reaches the 410 branch, and is red
without the handler line and against the pre-repair page. Its header
wrongly claims a red against slice 1's capture page, which saw the
replacement by reference and was never the wrong implementation.

0D/1S/1N
