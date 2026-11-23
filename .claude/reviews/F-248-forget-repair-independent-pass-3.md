# F-248 pagehide repair, slice 3, independent review, pass 3

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database, plus the brief and GLM's handoff. No build,
no cargo, no node, no browser. Tree `e10cb7f8` over slice 2's `687408ac`.

## What moved

One path, page.html, 22 insertions and 22 deletions. Two executable changes:
`openFiles = new WeakSet();` in the pagehide handler (1821) and
`askHistogram`'s guard reduced to `const current = () => openFiles.has(image.file)`
with `if (!current()) return;` at the entry
(10805 to 10806). The rest is the two comments and the 410 branch comment.
histogram.mjs did not move, so its three catches stand as in slice 2.

## The handler line

It runs after `retireSignal`, `closeFolderVideo` and `remotePairDisposeAll`,
none of which calls `fetch`, `ensureFile`, `countedFilePost`, `postFile` or
`sendBeacon` (grep over each body), and before the beacon at 1822. Nothing
between the start of the handler and the beacon can post. Correct order.

## Is ensureFile's refusal reached on every late path

`ensureFile` (4258 to 4274) returns a held id from `filePosts` first and
checks `openFiles` only for a file without one. Every 410 re-post path
deletes the `filePosts` entry before calling `ensureFile` again (preview
4330, headers 4356, inspect 7924, region 7999, value 8804, measure 9139,
series-window `repost` 6155, histogram 10827), so the second call reaches
`!openFiles.has(file)` and throws `abortError`. `fetchChecks` (10999) calls
`ensureFile` once and on 410 re-sends with the file as the body, and the
body forms hold nothing: `headers_route` parses `request.body` (serve.rs
2618), `conformance_route` goes through `held_or_body_json`, which parses
the body (2643), and `waveform_route`'s body form runs `prepare(&body)` and
replies `"body"` (1046 to 1050), none of them inserting into the held set.

**S1. One path posts without `ensureFile` and does not see the pagehide.**
The folder-open batch worker (4809 to 4851) posts through `countedFilePost`
directly, guarded by `generation === currentGeneration` and by
`keepId(opened, id)` with `opened` captured at `beginOpen`. The pagehide
handler bumps no generation, so a worker in flight at the beacon keeps
posting the remaining files and `keepId` forgets each id with a further
`/forget` request (4247, `opened !== openIds`). The census returns, so
forget.mjs's hide case, which dispatches only after all 3,400 posts, cannot
see it, but F-226's words are "nothing is posted after it", and a pagehide
during a large open posts and forgets every remaining file. One line closes
it: the worker's loop condition also tests `opened === openIds`, or the
handler bumps `currentGeneration`. Outside GLM's slice, named because the
coordinator asked for any poster outside `ensureFile`.

## Does removing the capture lose anything

No. The capture existed to see a replaced `openIds` while `openFiles` lived,
a state the handler now rules out: `openIds` and `openFiles` are reassigned
together in the whole page (1820 to 1821, 4241 to 4242) and nowhere else. An
ask past `ensureFile` when the beacon lands reads 410, `current()` at 10828
is false, so no delete and no re-post, and the post-ask `if (!current())`
drops the reply. Had `current()` been true there, the re-post would still
have met `ensureFile`'s refusal after the delete. Two independent stops where
slice 1 had one. `postFile` in flight across the beacon still forgets its own
id (`keepId(ids, id)` with the captured `ids`, 4289 to 4290) and throws.

## beginOpen

Unchanged (4237 to 4244): it replaces both sets and forgets the left ids, so
a new open is unaffected and re-admits its files after a pagehide.

## The old openFiles reference across an await

Every reader calls `openFiles.has(...)` on the live binding at the moment of
the check (1556, 1558, 1568, 1584, 1592, 1594, 4266, 5573, 5633, 6321, 6456,
10805). No reader copies `openFiles` into a local or passes it as an
argument, so no closure holds the old set across an await. The replacement
cannot be observed stale.

## The two comments

`ensureFile` (4258 to 4265): "moved on from ... beginOpen's forget" true,
"F-226's contract binds every asker ... after the pagehide beacon this page
posts nothing" true as the contract and true of every `ensureFile` caller
(S1 is the one poster outside it), "pagehide empties openFiles with openIds"
true, "the 410 re-post paths and fetchChecks included, and no caller needs a
capture of its own" true for the eight paths, the restore sentence names
the question as open with the operator. `askHistogram` (10797 to 10803):
"keeps no capture of its own" true, "pagehide empties openFiles with
openIds and a new open replaces both" true, "applied at the entry below and
again through current() after every await" true (10817, 10828, 10830,
10841). The handler comment (1812 to 1817) is true and names F-226.

## Would the suites still be red

Against the pre-repair page (slice 1's base), yes, as in pass 4: the timer
fires at 300 ms inside the 800 ms wait and the ask, the post and the census
each catch it. Against the slice 1 page with the capture, both hide cases
are green, as they were, because that page already satisfied the contract
for the histogram's own paths. Against a page with slice 3's `askHistogram`
and no handler line: histogram.mjs's hide case is **green**. Its timer is
pending and unsent at the dispatch, the cancel kills it, and no ask is in
flight to read 410, so `openFiles` is never consulted. forget.mjs's hide case
is red only if some preview or inspect ask happens to be in flight at the
dispatch, which is not arranged.

**S2. The load-bearing line of this slice is not pinned by a deterministic
case.** The one fact every late asker now meets is `openFiles` being empty,
and no case fails when it is not. `observedPage` already supports
`holdFirst`: hold frame 1's `/histogram` reply across the dispatch, fulfil it
with 410, and assert no `POST /file` follows and the census returns. That
case is red without the handler line (slice 3 `current()` reads a live
`openFiles`) and red against slice 1's base, and green on this tree.

## Verdict

The ruling is carried out correctly: one fact, met on every `ensureFile`
path, with nothing lost by dropping the capture and no stale-reference risk.
Two smells, both outside GLM's diff: the batch worker posts without
`ensureFile` and does not see the pagehide (S1), and no deterministic case
pins the new handler line (S2).

0D/2S/0N
