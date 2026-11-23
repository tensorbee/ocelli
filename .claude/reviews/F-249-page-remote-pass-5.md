# F-249 slice 4, page remote Headers branch, independent review pass 5

Reviewer: independent Claude reviewer, microscope pass, 2026-11-21.

## Tree reviewed

- Worktree `/private/tmp/ocelli-s48-f265-f202-composition`, staged index.
- `git write-tree` is `00649b29f66d4fe4ce284edeec7a5f6abea94967` before the
  runs, after them and after every mutation. `git diff --stat` of the working
  tree was empty at the end, and `page.html` and `metadata.mjs` compared
  byte-identical with copies saved before any mutation.
- `git diff 1b69bd8b 00649b29` touches one file,
  `examples/folder-viewer/tests/browser/metadata.mjs`, 73 insertions and 2
  deletions. The `page.html` diff between the two trees is empty, so it is
  byte-identical.
- Rulings: the canonical plan's section "Lead amendment after the page
  remote slice reviews pass 3 and pass 4", which now records the pass 3
  rulings and the pass 4 S1 and N1 ruling.

## Commands and exit codes

All serial, with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f265-f202-composition/target`.
No timing check failed, so nothing was re-run.

| Command | Exit | Note |
|---|---|---|
| `node examples/folder-viewer/tests/browser/metadata.mjs` | 0 | main 82 rows, deep64 90, cap 4097, remote 82 rows parse count 1, refusals wrong-uid, InvalidValue, wrong-uid, wrong-uid, wrong-uid, not-staged, not-image. The extra wrong-uid is the new case's first sheet |
| `npm run test` | 0 | 81 files, 1776 passed |
| `bin/ocelli.sh gate viewer-browser` | 0 | ALL GREEN |
| `python3 scripts/prose_check.py --staged` | 0 | 200 files clean |
| `python3 scripts/guard_census.py` | 0 | |

## Pass 4 findings

| Finding | Status | Evidence |
|---|---|---|
| S1 opener resets unwitnessed | Closed | local case `metadata.mjs:679` to `:722`, remote case `:1244` to `:1264`. O1 and O2 now go red, see Mutations |
| N1 pending sheet emptiness unpinned | Closed | both cases count rows while the reply is held and again under filter input. O3b goes red on both routes |
| N2 pass 3 rulings absent from the plan | Closed | the plan's last section records every pass 3 ruling and the pass 4 one |

### Check 1, the two new cases

- **Holding.** The local case routes `**/headers` and, once `xyRefuse` is
  false, pushes the route into `xyHeld` without fulfilling it. It polls up
  to 5 s for a held route and reports "Y's /headers request was never held"
  otherwise, so a request that escaped the hold cannot pass silently. The
  pending count and the filter count are read before the loop that fulfils
  the held routes with `[]`. The remote case sets `__meta.hold = true`
  before the click and waits for `held.length === 6`. The harness holds a
  `metadata` reply by not calling the page's handler (`:869` to `:872`), and
  the case reads both counts before it hands `held[5]` to the handler with
  `rows: "[]"`. The first remote sheet's `rewrite` is one-shot (`:845` to
  `:846`), so the second post is the true triple and the held reply is a
  real current reply.
- **Earlier sentence absent.** `:721` requires that the table text after
  the empty reply not include `LOCAL_REFUSAL`, and `:1264` requires that it
  not include `WRONG_UID`.
- **What "0 rows" counts.** Both count `#header-rows tr`, every row in the
  table body. `showHeaderMessage` (`page.html:11767`) paints its sentence as
  a `tr` with one `td` inside `#header-rows`, so a stale sentence or the
  fallback is counted. It is not the `tr[data-kind]` selector, which would
  have missed the sentence row. The cases are not vacuous, and the mutants
  report exactly "1 rows" with the sentence text.
- **Root folder.** `writeFolders` now adds an `xy` subfolder, but every
  `openFolder` and `remotePage` opens a named subfolder and waits for
  "1 series.", and the row counts in the notes are unchanged from pass 4.

### Check 2, the held index

The new remote case consumes `held[5]` (length 6). Between it and the
release case, `refusalRetry` and the render hold push nothing into
`__meta.held`, which only collects `metadata` replies while `hold` is set,
and `hold` is reset by the harness on the first held reply. So the release
case's `hold = true` and click produce `held[6]`, its wait for length 7
matches its own reply, and `__deliver` takes the last entry, which is that
reply. The release case still asserts the sentence and that the late reply
paints nothing, and it is green.

## New findings, ranked

No defect. No smell.

### Nits

**N1. The new failure messages print the whole table text.**
`metadata.mjs:721` and `:1264` interpolate `#header-rows` `textContent`
into the problem line. Failure scenario: a regression that let the
held reply's original `rows` through on the remote route, rather than the
`"[]"` copy, would fail `:1264` and write every row of the staged instance,
including the AC18 sentinels planted as its Patient Name and Patient ID
(`:752` to `:754`), to the suite's stdout. The values are synthetic, so no
patient data is at stake, but the harness states at `:824` that rows are
never logged, and every other failure line in the file names a count or a
single sentence. Printing the row count and whether the earlier sentence
was found would keep the diagnosis.

**N2. Neither case proves the empty reply was taken.** After the `[]`
reply both cases read the same DOM a still-pending sheet shows, and the
local case only waits 200 ms after fulfilling. A dropped empty reply and an
accepted one look identical, so the "a valid empty reply shows no earlier
sentence" half proves less than its comment says. Today this costs nothing:
with both resets in place the two states are equivalent on screen, and the
pending half already kills O1, O2 and O3b. An assertion such as
`remoteHeaders === null` on the remote route would make the second half
stand on its own.

## Check 5, the whole slice against 604ea598

Read in full: `README.md`, `more.html`, `page-waveform.test.ts`,
`page.html`, `dicomweb.mjs`, `preview.rs`, and the remote and local cases
of `metadata.mjs`. Nothing new beyond the nits.

- No `console` call was added to `page.html`. The rows are parsed once from
  JSON text and never logged, and no sentence names a UID or a value.
- A stale reply cannot paint. `remoteHeadersReply` requires the pending
  request, the pair, the id, the request token, the sheet token, the remote
  epoch, the owner and its decode generation, `remoteDisplayed` and the UID
  triple before it touches `headerRows`. A refusal goes through
  `pair.pending` and the `remoteHeaders === request` test. Every
  `headerToken` move sits beside a clear or a replacement of
  `remoteHeadersSheet`, as pass 4 traced.
- No row is quietly wrong. The remote rows are the walk's own array, and
  the filter repaints the sentence rather than an empty table, on both
  routes. Each opener now starts with no sentence and no rows.
- The README, More and dicomweb.mjs text agree with the behaviour, including
  the F-202 row now reading Partial with the remote Display route.

## Mutations

Each was applied to the worktree `page.html` by an exact-string replacement
that asserts the old string is unique, then `metadata.mjs` was run, which
rebuilds the release viewer embedding `page.html`. The original was copied
back from a saved copy and checked with `cmp` after each. No git checkout,
restore or stash was used.

| # | Mutation | Site | Result |
|---|---|---|---|
| O1 | `headerSentence = ""` removed from the local opener | `page.html:11569` | red, exit 1: "AC7: Y's pending sheet shows 1 rows, then 1 under a filter, not an empty table" and "AC7: Y's empty reply shows 1 rows, "synthetic refusal sentence"". Restored, cmp equal |
| O2 | `headerSentence = ""` removed from the remote opener | `page.html:11623` | red, exit 1: "AC10: the pending remote sheet shows 1 rows, then 1 under a filter, not an empty table" and "AC10: the empty remote reply shows 1 rows, "the staged instance is not the one displayed"". Restored, cmp equal |
| O3b | repaint condition becomes `if (!headerRows.length)` | `page.html:11794` | red, exit 1, on both routes: pending "1 rows, then 1", and the empty reply shows "the headers could not be read". Restored, cmp equal |

Each mutant is killed by the new cases alone, which is the coverage pass 4
asked for.

## Verdict

Not clean. No defect and no smell, and all three pass 4 findings are
closed. Two nits: N1, the new failure lines print the table text, and N2,
neither case proves the empty reply was taken.
