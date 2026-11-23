# F-274 and F-279 composition, independent review, pass 4, and the F-248 slice

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database, plus reads of the brief, the GLM handoff, the
observation log and GLM's unstaged self-review notes. No build, no cargo, no
node, no browser.

# Part A, composition pass 4, tree `7a8cc938` over `b7813d72`

## What moved

`git diff-tree -r b7813d72 7a8cc938` names exactly four paths:
crates/ocelli-dicom/Cargo.toml, docs/hld/DEVIATIONS.md,
examples/folder-viewer/src/page-region.test.ts and
examples/folder-viewer/tests/browser/window-link.mjs. All four are
disclosed. forget.mjs and page.html did not move. Item 4 is answered.

## 1. Pass 3 N1, N2 and S2

Correct. window-link.mjs lines 45 to 46 now read "The remote-owner control is
the one F-202 interaction this suite exercises, through a sandbox
`remoteOwns`", a line comment, so the intermediate block-comment slip is not
in this tree. Splitting D-26's rationale column on sentence boundaries and
diffing b7813d72 against 7a8cc938 shows one sentence removed from position 7
and one added as the final sentence, after "The recorded number does not
close gate A4.", now ending "measured at 3,073,895 bytes against the
3,090,962 byte ceiling of `ci/wasm-video-size.json`". The Cargo.toml comment
says the same with the file named and the gate no longer claimed as run.

## 2. The forget.mjs listener

forget.mjs is unchanged since pass 3, so the reading there stands: the
`requestfailed` handler (288 to 296) writes `failed <errorText>` into
`lateStatus`, the consumer at line 84 still treats anything but 410 as a
problem, and no assertion moved. It is a faithful observation and nothing
more. The bisection account (green at 6134e92e, late red from 19896d50,
hide red from 7dbb77f5) is consistent with the listener's own message,
`failed net::ERR_ABORTED`, naming F-202's folder-change abort. Relaxing the
late check is an operator decision and is correctly left open.

## 3. page-region.test.ts

Correct and red-capable. Both `vm` contexts define `remoteOwns`, the fixture's
keyed on a `Set`, the `copyWindow` context's a constant false with a comment.
The new case cites F-202 D1 ("the local window never reaches a cell a remote
frame owns"), marks the owner's cell remote and asserts no notice, no choice
bump (`windowChoice` stays 2, the fixture's initial), no library load, no
fetch, no choose. Against the composed `applyRegion` (page.html 7998 to
8033) with only the entry guard at 7999 removed: the image is monochrome, the
origin matches, so line 8011 bumps `windowChoice` to 3 and line 8013 calls
`loadLibrary`, then `still()` at 8012 refuses the rest. Two of the five
expectations go red, which is the right shape: the entry guard is what keeps
a remote cell from paying for a library load it will never use.

**Part A: 0D/0S/0N**

# Part B, the F-248 repair slice, tree `87d76d59` over `b7813d72`

Two paths, as the brief allows: page.html (41 lines) and histogram.mjs (157
lines). Read against the brief, the handoff, `.claude/plans/F-248-design.md`
(the settle rule at 722, the 410 re-post at 995, AC8 at 1169), forget.mjs's
header contract, and the page's `ensureFile`, `postFile`, `keepId`,
`beginOpen` and pagehide handler.

## Is the guard the existing fact or a new state

The existing fact. `postFile` (page.html 4265 to 4282) already captures
`const ids = openIds`, keeps the id through `keepId(ids, id)` and throws
`abortError()` when `ids !== openIds`. GLM's `current` (10793 to 10794) is
that same closure plus `openFiles.has(image.file)`, which is `ensureFile`'s
own refusal at 4255. No flag, no counter, no new field on `histogram`. The
entry guard at 10796 adds one inference: an id this page still holds in
`filePosts` that `openIds` no longer names means the beacon ran. The
inference is sound on this tree because the two structures move together
everywhere else: `postFile` adds to both, `markChanged` (6341 to 6346)
deletes from both, and `keepId` forgets an id whose open moved. The 410
branch is the only place that deletes from `filePosts` alone, and it now
does so only under `current()`.

## Is the closure over openIds correct given pagehide replaces the set

Yes, and it is the only thing that can carry the fact. The pagehide handler
(1810 to 1819) replaces `openIds` but not `openFiles`, so `openFiles.has`
stays true after the beacon and `ids === openIds` is the discriminator.
`beginOpen` (4233 to 4241) replaces both, so a new open fails `current()` on
either clause. A `current()` captured before the beacon is false after it,
and one captured after the beacon by an ask that starts late is caught at
the entry guard because `filePosts` still names the forgotten id.

**S1 (pre-existing, outside GLM's diff, same defect class).** `ensureFile`'s
comment at 4253 to 4254 says "A file of an open the page has left is not
posted again", but with `openFiles` surviving pagehide that is true of a new
open and not of the beacon. Any other `ensureFile` caller reaching a file
with no `filePosts` entry after a synthetic pagehide posts it under the new
`openIds`, which is exactly what the histogram did before this slice.
`fetchChecks` (10977, `ensureFile` at 10988) is such a caller. Not observed
in the log, because the drawn file always has a post, but the comment
promises more than the code keeps. Either pagehide also does `openFiles =
new WeakSet()`, or if `openFiles` is kept alive for a bfcache restore (so
the previews' 410 re-post heals a restored page), the comment should say so
and name the entry-guard pattern GLM used as the rule for late askers.

**N1.** The entry guard relies on `heldId` being present for a drawn image.
It is, because the drawn gate (10786) requires a committed grey and a grey
requires a post, and `markChanged` removes the entry only for a file
`ensureFile` then refuses. The comment at 10787 to 10792 should say so in one
clause, since a reader who removes the drawn gate for another reason would
reopen the post without any test naming it.

## The new histogram.mjs case

Derivation. The header block (93 to 107) and `observeHide` (1533 to 1602)
take two expectations from forget.mjs's contract (its header, lines 1 to 20,
"F-226 AC13 to AC15"): no `POST /file` after the beacon and `GET /held`
returning to the second page's count. Those are F-226's words. The third
expectation, no `POST /histogram` after the pagehide, is not in that
contract: an ask that reads 410 and then correctly declines to re-post would
satisfy F-226 and fail this check. It is the repair's own design choice (the
timer cancel, mirroring the plan's remote-frame rule at 1117 and AC9) and a
good one, but the comment should label it as the repair's rule rather than
fold it into the forget suite's.

**N2.** Label the zero-ask assertion as F-248's settle-cancel rule, with the
F-226 contract covering the post count and the census.

Red against the pre-repair page. `HISTOGRAM_SETTLE_MS` is 300 (page.html
1185). The case waits for `histogram.timer !== 0` after the scrub, dispatches
pagehide in the same `evaluate` as the pending read, then pauses 800 ms and
calls `panelSettled`. A surviving timer fires at 300 ms, `observedPage`'s
route counts the ask (704 to 705), so the request check fires first, then
the post counter, then the census, each with its own message. The census
poll alone could break early on a momentary equality before the re-post
lands, which the comment at 1587 to 1588 does not acknowledge, but the two
counters precede it so the case is not vacuous. The pending read refusing to
assert when the timer already fired is the right guard against a vacuous
pass. On the repaired page `panelSettled` returns at once (timer 0, issued
null) and the three checks hold.

## GLM's third open question

After the post-ask bail at 10833 to 10836 the function reaches
`histogramCommitTarget`, `response.text()` or `response.json()`, and the
paint. None of those calls `ensureFile`, `send` or `fetch`. A pagehide in
that gap can at most draw a 200 reply on a page that has left, which under
a real pagehide nobody sees and under the synthetic dispatch changes no
census. Nothing posts. GLM's decision not to bump the generation in the
handler, recorded in its notes (lines 52 to 56), is right for this slice.

## Item 2 of the handoff

The serial arithmetic holds against the log: `d4a` is the batch's last post,
`d4b` is the 410 re-post, and the `/conformance d4b` 410 then 200 posts
nothing because `fetchChecks`' 410 branch (10990) re-sends with the file as
the body. The suite's 3,401st id and the census's fourth frame are one
event.

**N3.** The brief and the task name "F-213's contract in forget.mjs". The
file's own header, GLM's comment at 10787 and the backlog agree it is F-226
AC13 to AC15 (F-213 is the window presets and region window story, whose
`fetchRegion` pattern the 410 branch copies). GLM's label is the correct one.

**Part B: 0D/1S/3N**

# Combined

Part A is clean. Part B's repair is correct, built from the existing
`postFile` closure and `ensureFile` refusal rather than new state, red
against the pre-repair page through three independent catches, and leaves
nothing that posts after the bail. The one smell is the base's `ensureFile`
comment promising a pagehide refusal that only `openIds` carries.

0D/1S/3N
