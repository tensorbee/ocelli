# F-248 pagehide repair, slice 5, independent review, pass 5

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database, plus the brief and GLM's handoff. No build,
no cargo, no node, no browser. Tree `022e8005` over slice 4's `c1c9c5a9`.

## What moved

Two paths, as the brief allows: page.html (one new branch and a reworded
comment in the batch worker, 15 lines) and histogram.mjs (28 lines, all
comment). No assertion, helper or wiring in histogram.mjs changed: the
diff's two hunks are the suite header's `hide` paragraph (117 to 127) and the
second act's comment (1639 to 1644). The pagehide handler, `ensureFile` and
`askHistogram` are unchanged from slice 3.

## S1, the in-flight case's named wrong implementations

Both places now read true. The three named rejections are the page with no
handler line (its live `openFiles` never empties, so the 410 branch at
10827 re-posts), the pre-repair page (a 410 branch that deletes `filePosts`
and re-posts with no guard), and a guard that copies `openIds`' members
rather than its reference (the copy stays populated across the replacement).
Each re-posts the file and re-asks, so the request counter, the post counter
and the census each catch all three, as the header says. The sentence that
slice 1's identity capture is not rejected because it, too, saw the
replacement matches slice 1's guard (`ids === openIds`, compared by
reference) and pass 4's reading. The false claim is gone from both places.

## N1, the worker's exit after a replaced set

Placement. The new branch (page.html 4839 to 4847) sits directly after
`countedFilePost` returned (4829) and after the generation branch (4834 to
4838), before the `!response.ok` check. That is after the post, on every
reply, which is where the generation branch also sits. For a non-ok reply
the `X-Ocelli-File` header is absent, `keepId` returns on an empty id
(4245), and nothing is counted, which is right for a page that has left.

Forgetting. `keepId(opened, id)` with `opened !== openIds` takes
`forgetIds([id])` (4247), so a post already out when the beacon landed is
forgotten by a second `/forget` request, as before.

Not recorded, not rendered. The branch returns before `filePosts.set`
(4854 to 4855), before `prepareVideoRow` and before `found.push` (4858), so
the forgotten post has no `filePosts` entry a late asker could read and no
row for `groupSeries` to render. The other workers exit at their next loop
test (4815). Rows collected before the pagehide are still grouped after
`Promise.all`, since the handler bumps no generation, which is the
pre-existing behaviour and holds nothing.

Same exit. The generation branch and this branch have identical bodies, one
`keepId` and one `return`, and the comment above the loop (4810 to 4814) now
describes both.

Callers. `readFolder` returns no value. Its two callers are the folder
input's change handler (1803), fire-and-forget, and `openSynthetic` (4771),
which awaits it as a statement. Nothing reads a result, so nothing depends
on the render the branch no longer performs for that one post.

GLM's ground holds: F-226's contract is that nothing is posted after the
beacon and nothing stays held, and the branch leaves the page with no entry
for the forgotten post rather than one a late asker would have to be
refused on.

## Verdict

This pass is clean. Both findings of pass 4 are closed as asked, no
assertion moved, the new branch sits where the finding placed it with the
same exit as its neighbour, and no caller depends on what it stopped doing.
The F-248 repair, slices 1 to 5, is ready to compose onto the composition.

0D/0S/0N
