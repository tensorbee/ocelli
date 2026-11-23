# F-248 pagehide repair, slice 2, independent review, pass 2

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database, plus the brief and GLM's handoff. No build,
no cargo, no node, no browser. Tree `687408ac` over slice 1's `87d76d59`.

## What moved

Two paths, as the brief allows: page.html (two comment edits, 17 lines) and
histogram.mjs (three label edits, 23 lines). No executable line changed. The
hide case's three catches are unchanged at histogram.mjs 1590, 1593 and 1604
and still name their wrong implementations: asks after the pagehide with
the frames and files asked, files posted after the pagehide, and a census
that did not return to the second page's count.

## N1 and N2

Done as asked. The askHistogram comment (10797 to 10800) states why `heldId`
is present: the drawn gate needs a committed grey, a grey needs a post, and
`markChanged` drops the entry only for a file `ensureFile` then refuses. All
three are true against the page (10794, 4251, 6351 to 6357). histogram.mjs
labels the zero-ask check as F-248's settle-cancel rule and the post count
and census as F-226's contract at the suite header (99 to 102), the section
header (1531 to 1535) and above the assertions (1584 to 1587).

## S1, the reasoning for keeping openFiles alive

Checked clause by clause against the page.

- No `pageshow` handler, no `persisted` read, no `unload` or `beforeunload`
  listener exist (grep over page.html). The only return-time code is the
  `focus` listener's `probeActive` (1822, 6297 to 6338), which reads one
  byte of each file to detect a change and posts nothing. True.
- "Beacon-forgotten ids heal through the 410 re-posts this check would
  otherwise refuse." The mechanism exists: the preview (4326 to 4330),
  headers (4352 to 4356), inspect (7920 to 7925), region (7994 to 8000),
  value (8799 to 8805), measure (9134 to 9140) and series-window `repost`
  (6155) paths each delete `filePosts` on 410 and call `ensureFile` again,
  and `ensureFile` refuses only a file outside `openFiles`. True.
- "ensureFile alone cannot tell a left page's empty set from a new open's."
  True in effect, imprecise in wording: `ensureFile` never reads `openIds`.
  The real reason is that it has no capture point, so the `ids === openIds`
  comparison `postFile` and the ask make is unavailable to it. **N1.**

**S1. The rule the comment states is followed by one of eight late askers.**
"A caller that must not post after the beacon captures openIds and refuses
the replaced set" describes `askHistogram` alone. The seven 410 re-post
paths listed above have no capture and no `current()`, so between a
pagehide and any restore each of them, on reading 410 for an id the beacon
forgot, deletes `filePosts` and re-posts under the new `openIds`, which is
the histogram's defect in seven other places. GLM's handoff sentence
"`ensureFile` returns a held id without posting" holds only until that 410
branch runs. F-226's contract (forget.mjs header, "the page must not post A's
file again", and nothing posted after the beacon) binds every one of them.
The hide cases in forget.mjs and histogram.mjs do not exercise them, because
no preview, inspect or region ask is in flight at the dispatch, so the
suites' green is not evidence about them. Keeping `openFiles` alive makes
`ensureFile` unable to be the single refusal point, and that choice has to be
paid for in each late asker or reversed. Either way it belongs in F-226's
ledger, with the seven line references above, not only in a comment.

**S2. The premise that decided between the two repairs is unverified.** The
viewer serves every response, the page included, with `Cache-Control:
no-store` (serve.rs 3021). In Chromium, the browser the suites run, that
header was the canonical back/forward cache blocker until 2024 and remains
conditional. No plan (F-202, F-226, F-248) or LLD mentions a restore, and
the only occurrence of "back/forward cache" in the tree is the comment GLM
wrote. The brief posed the premise and GLM answered it faithfully, so this
is the coordinator's to carry: whether a restored viewer page must heal
lazily (and so post after its own beacon, which F-226's words forbid) or
must re-open, is an operator decision. Until it is made, the comment's "on
purpose" records a purpose nobody has approved. If the answer is "no
restore", the simpler repair stands: pagehide replaces `openFiles` too, and
`ensureFile` becomes the single fact for every late asker at once.

## fetchChecks

`pumpChecks` (10931 to 10950) asks `fetchChecks` for `checks.due`, the file
the checks debounce selected, which in every observed run is the drawn
file and so has a `filePosts` entry. The 410 branch at 11001 re-sends with
the file as the body and posts nothing. The hole GLM names, a never-posted
`checks.due` after the pagehide, has no capture point and no held id, is not
covered by any stated rule (the comment names a pattern `fetchChecks` does
not apply), and is narrow. It should be recorded with S1's seven paths as
one item for F-226 or F-248, since the fix is the same capture in each.

## Verdict

N1 and N2 are done and true. The S1 comment is accurate about what the page
does and about why `openFiles` survives, but it states a rule seven of the
page's eight late askers do not follow, and it rests on a bfcache restore
that the page's own `no-store` header makes doubtful and that no plan names.
Nothing executable moved, so the suites' rerun tests slice 1's behaviour.

0D/2S/1N
