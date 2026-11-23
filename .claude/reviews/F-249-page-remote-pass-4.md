# F-249 slice 4, page remote Headers branch, independent review pass 4

Reviewer: independent Claude reviewer, microscope pass, 2026-11-21.

## Tree reviewed

- Worktree `/private/tmp/ocelli-s48-f265-f202-composition`, staged index.
- `git write-tree` is `1b69bd8b77df9f73f629578f490efc697f1926d5`, as stated,
  before the gate runs, after them and after every mutation. `git diff
  --stat` of the working tree was empty at the end.
- Diff taken as `git diff e435533e 1b69bd8b`. Four files: `more.html`,
  `page.html`, `page-remote.test.ts`, `metadata.mjs`.
- Rulings: the canonical plan's last three sections (remote wasm slice,
  page remote pass 1, page remote pass 2). The pass 3 rulings are not in the
  canonical plan yet, so they were reviewed as the brief states them. See N2.

## Commands and exit codes

All with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f265-f202-composition/target`,
serially, from one script. No browser check needed a re-run.

| Command | Exit | Note |
|---|---|---|
| `bin/ocelli.sh wasm-decode` | 0 | |
| `node examples/folder-viewer/tests/browser/metadata.mjs` | 0 | remote 82 rows, parse count 1, refusals wrong-uid, InvalidValue, wrong-uid, wrong-uid, not-staged, not-image, traps glue armed x4, spawns 0 then 1 |
| `node examples/folder-viewer/tests/browser/compare.mjs` | 0 | |
| `node examples/folder-viewer/tests/browser/dicomweb.mjs` | 0 | |
| `bin/ocelli.sh gate viewer-browser` | 0 | ALL GREEN |
| `npm run test` | 0 | 81 files, 1776 passed |
| `bin/ocelli.sh gate lint` | 0 | ALL GREEN |
| `cargo test -p ocelli-folder-viewer` | 0 | 568 passed, 0 failed |
| `python3 scripts/prose_check.py --staged` | 0 | 200 files clean |
| `python3 scripts/guard_census.py` | 0 | |

## Pass 3 findings

| Finding | Status | Evidence |
|---|---|---|
| S1 token test unwitnessed | Closed | clears at `page.html:11560` (local `openHeaders`) and `:11858` (`closeModal`), token test kept at `:11716`. The browser case at `metadata.mjs:1370` to `:1384` goes red under IM1 with "a trap on cell B's pair changed cell A's open local sheet". The redundancy reasoning holds, see below |
| N1 canvas fault Checks ruling has no assertion | Closed | `page-remote.test.ts:2905` to `:2907` assert `checks.sheet` null and neither `paintChecks` nor `checksNow` called |
| N2 More Worker section | Closed | `more.html:580` to `:582` now say local folders decode in the local process and Display draws a DICOMweb instance through the browser workers, which agrees with the F-202 row at `:183` |
| N3 "Checking." over an empty cell | Closed | `page.html:11725` to `:11735`. The page has no no-file sentence: `#checks-message` is empty in the markup (`page.html:1076`), `#checks-wrap` is `hidden`, and `openHeaders` returns before opening on a cell with no image, so "empty message, hidden table" is the only pre-file state that exists. The branch reproduces it exactly. Unit case at `page-remote.test.ts:2910` goes red under IM2 and O4 |
| N4 trap evidenced by the failure line | Closed for that case | `metadata.mjs:1354` to `:1357` count trap replies before the post and require a new one with keys `["kind","code"]`. The new stale-record trap at `:1378` is still evidenced by FAILED and the glue count only, which is what N4 described and is acceptable for a case whose subject is cell A |
| N5 filter wipes the sentence | Closed | `headerSentence` at `page.html:1565`, written only in `showHeaderMessage` (`:11768`), reset in both openers (`:11569`, `:11623`), repainted at `:11794`. Browser cases on both routes: local refusal at `metadata.mjs:656` to `:673`, remote D6 at `:1366` and `:1368`. O3c goes red on all three |

### S1, the three guards, traced on every path

`headerToken` is written at exactly three sites: `++headerToken` in the
local `openHeaders` (`:11561`), `++headerToken` in `openRemoteHeaders`
(`:11617`), and `headerToken += 1` in `closeModal` (`:11857`).
`remoteHeadersSheet` is written at five: the declaration, the local open
clear, the remote open's replacement (`:11630`), the release's own clear
(`:11723`) and the `closeModal` clear. Every token write sits beside a clear
or a replacement of the record, so whenever the token moves the record is
already null or new. The modal is hidden only by `closeModal` (the close
button, the backdrop click and Escape at `:11281` all route there) and shown
only by the two openers. Hence:

- close then local open: all three guards protect.
- local open without a close (reachable only if `#headers` keeps keyboard
  focus behind the overlay and the active cell changes by keyboard): the
  local-open clear and the token test protect.
- close then remote open: the record is replaced, no guard is needed.
- no sequence moves the token without clearing the record, and none clears
  the record without moving the token.

So no single guard is ever the only protection, removing any one or both
clears stays green (R1, R2), and only removing all three goes red (IM1). The
implementer's reasoning is correct and no further test is needed.

### N5, the reset scenario the brief asked for

A refusal sentence, then a successful open, then a filter that matches
nothing: the opener resets `headerSentence` to "" and `headerRows` to `[]`,
the reply sets `headerRows` to the walk, and the filter takes the normal
path with "no matches". Even without the reset the `headerRows.length` test
skips the sentence once rows exist, so this exact sequence is safe twice
over. The reset does matter in two other states, see S1 below.

## New findings, ranked

No defect.

### Smells

**S1. The two opener resets of `headerSentence` are load-bearing and no test
kills either.** `page.html:11569` and `:11623`. O1 and O2 each remove one,
and every vitest file and `metadata.mjs` stay green. Failure scenario
without the local reset: Headers on file X is refused, so the sheet reads
X's refusal text. Close, select file Y, open Headers. The opener's own
`paintHeaderRows()` at `:11571` finds `headerRows` empty and the stale
sentence set, and paints X's refusal over Y's sheet while Y's request is in
flight, and any filter input during that wait repaints it again. If Y's
reply is a valid empty array, `paintHeaderRows()` at `:11607` keeps X's
refusal sentence permanently over Y's sheet. The remote reset has the same
shape: a remote refusal, close, a remote open whose request is pending shows
the old refusal until the reply lands. Today's code is right. A case that
opens a refused sheet, closes, opens a second sheet with its reply held, and
asserts the table is empty would kill both.

### Nits

**N1. Nothing pins the pending sheet as empty.** `page.html:11794`. O3b
drops the `headerSentence` conjunct, so every open paints the fallback "the
headers could not be read" while its request is pending, and both suites
stay green. The same case S1 asks for would cover it. O3a, which drops the
`headerRows.length` conjunct, also survives, but it is equivalent today:
`showHeaderMessage` is only ever called with `headerRows` empty (the openers
clear it, the release clears it before the sentence, the reply and refusal
paths run before rows exist), so no state has both rows and a sentence.

**N2. The pass 3 rulings are not in the canonical plan.** The canonical
`F-249-design.md` ends with the pass 2 amendment. The keep-the-token-test
ruling for S1, the pre-file Checks state for N3 and the filter sentence for
N5 (which also changes the local route, beyond the slice's remote branch)
exist only in the implementer's report. A short pass 3 amendment would keep
the plan the record of what was decided.

## Item 3, duplicate declarations

818 column-zero `function`, `async function`, `let`, `const`, `var` and
`class` declarations in `page.html`, which is pass 3's 817 plus
`headerSentence`. No duplicate name and no multi-name declaration.

## Mutations

Each was applied to the worktree `page.html` by exact-string replacement
(each old string asserted unique), the commands were run, then the original
was copied back from a saved copy and checked with Python `filecmp.cmp`,
shallow off, and a final `cmp` against a pristine copy taken before the
batch. Every restore was byte-identical. No git checkout, restore or stash
was used. `metadata.mjs` rebuilds the release viewer, which embeds
`page.html` through `include_str!`, so each browser run saw the mutant.

| # | Mutation | Site | Command | Result |
|---|---|---|---|---|
| IM1 | all three S1 guards removed (implementer's) | `:11560`, `:11716`, `:11858` | metadata.mjs | red, "a trap on cell B's pair changed cell A's open local sheet" |
| IM2 | no-file branch reverted to the pass 3 code (implementer's) | `:11725` | vitest | red, the no-file case, `paintChecks` called |
| R1 | both clears removed, token test kept (implementer's) | `:11560`, `:11858` | vitest, metadata.mjs | green both, as reported |
| R2 | token test removed, clears kept (implementer's) | `:11716` | vitest, metadata.mjs | green both, as reported |
| O1 | `headerSentence = ""` removed from the local opener (own) | `:11569` | vitest, metadata.mjs | **survives both**, S1 |
| O2 | `headerSentence = ""` removed from the remote opener (own) | `:11623` | vitest, metadata.mjs | **survives both**, S1 |
| O3a | repaint condition becomes `if (headerSentence)` (own) | `:11794` | vitest, metadata.mjs | survives, equivalent today, N1 |
| O3b | repaint condition becomes `if (!headerRows.length)` (own) | `:11794` | metadata.mjs | **survives**, N1 |
| O3c | repaint disabled, `if (false)` (own) | `:11794` | vitest, metadata.mjs | vitest green, metadata red: "AC7: filter input over a refusal shows "0 rows" then "0 rows"", "AC10: filter input removed the remote sentence", "AC10: clearing the filter removed the remote sentence" |
| O4 | no-file branch keeps the remote Checks sentence (own) | `:11733` | vitest | red, "expected 'Conformance checks run on local files…' to be ''" |

## Verdict

Not clean. No defect, and all six pass 3 findings are closed. One smell (S1,
the two opener resets of `headerSentence` are load-bearing and unwitnessed)
and two nits (N1 the pending sheet's emptiness is unpinned, N2 the pass 3
rulings are absent from the canonical plan).
