# F-249 slice 4, page remote Headers branch, independent review pass 3

Reviewer: independent Claude reviewer, microscope pass, 2026-11-21.

## Tree reviewed

- Worktree `/private/tmp/ocelli-s48-f265-f202-composition`, staged index.
- `git write-tree` is `e435533ee9f6dd56f164258ad66b2d5da4a71177`, as stated.
  It was the same after the gate runs and after every mutation, and
  `git diff --stat` of the working tree was empty at the end.
- Diff taken as `git diff 11404840 e435533e`. Six files: `more.html`,
  `page.html`, `page-remote.test.ts`, `page-waveform.test.ts`,
  `metadata.mjs`, `tests/preview.rs`.
- Rulings: the canonical plan's last section, "Lead amendment after the page
  remote slice review pass 2, 2026-11-21".

## Commands and exit codes

All with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f265-f202-composition/target`,
serially, one script. No browser check needed a re-run.

| Command | Exit | Note |
|---|---|---|
| `bin/ocelli.sh wasm-decode` | 0 | |
| `node examples/folder-viewer/tests/browser/metadata.mjs` | 0 | remote 82 rows, parse count 1, refusals wrong-uid, InvalidValue, wrong-uid, wrong-uid, not-staged, not-image, traps glue armed, armed, armed, spawns 0 then 1 |
| `node examples/folder-viewer/tests/browser/compare.mjs` | 0 | |
| `node examples/folder-viewer/tests/browser/dicomweb.mjs` | 0 | |
| `bin/ocelli.sh gate viewer-browser` | 0 | ALL GREEN |
| `npm run test` | 0 | 81 files, 1775 passed |
| `bin/ocelli.sh gate lint` | 0 | ALL GREEN |
| `cargo test -p ocelli-folder-viewer` | 0 | 568 passed, 0 failed |
| `python3 scripts/prose_check.py --staged` | 0 | 200 files clean |
| `python3 scripts/guard_census.py` | 0 | |

## Pass 2 findings

| Finding | Status | Evidence |
|---|---|---|
| S1 in-flight evidence survives a vacuous hold | Closed | the predicate and `renderHeld.length > 0` are re-asserted after `refusalRetry` (`metadata.mjs:1175`). Pass 2's M5 re-run is now red, "the remote draw settled during the in-flight refusal and retry run" |
| N1 rows stay after a fault once painted | Closed | `remoteHeadersRelease(true)` (`page.html:11707`) replaces painted rows with D6, empties `headerRows`, and returns Checks to the local file. The trap-after-rows browser case is red under O1, O3 and O5 below |
| N2 canvas fault leaves a pending request | Closed | `remoteCanvasFault` calls `remoteHeadersRelease(false)` (`page.html:3286`) after the pair is dead and only for the matching owner. The new unit case is red when the call is removed |
| N3 Display relies on the disabled button | Closed | `remoteDisplay` refuses while `remoteOwner` is set (`page.html:2601`), unit case red when removed |
| F-202 More row "Not yet" | Closed for that row | `more.html:183` reads Partial and names what works. See N2 below for the section that still contradicts it |

### The lead's N2 reading, verified

After a canvas fault the cell keeps its failure card, `remoteDisplayed`
stays true and the owner stays, so `remoteOwns` is still true for that cell.
Checks keeping `CHECKS_REMOTE` is then correct: the cell is still a remote
cell, the badge stays hidden through `syncChecksBadge`'s `remoteOwns` test,
and a local file's report would describe a picture the cell is not showing.
The sheet is left consistent on every later path I traced:

- Show local after the fault with the sheet open. Unreachable by click,
  because `#modal` is a fixed full-screen overlay (`page.html:591`), but the
  logic holds anyway: `remoteRelease` calls `remoteHeadersRelease(true)`,
  the sheet record kept by the `local === false` branch still carries the
  live token, `painted` is false, and the local branch returns Checks to the
  cell's file and nulls the record.
- Show local after closing the sheet. `closeModal` bumps `headerToken`, so
  the stale record fails the token test and nothing is painted.
- Reopening Headers after the fault. `remoteOwns` is true, so
  `openRemoteHeaders` runs, `remoteStillOwner` fails on the dead pair and D6
  shows. No post.
- `painted` cannot be true under a canvas fault in practice, because only a
  waveform raises `waveform-record` and a waveform's metadata is refused
  `not-image`. The sheet then keeps that refusal sentence, which is still
  true.

`remoteDisplayed = false` and `remoteOwner = null` are written only in
`remoteRelease`, `remoteFailOwner` (owner not displayed), `remoteCanvasFault`
(owner not displayed) and `remotePairDisposeAll` (pagehide, and a persisted
pageshow calls `remoteRelease`). None of them leaves remote rows or the
remote Checks sentence over a local cell.

## New findings, ranked

No defect.

### Smells

**S1. The token test in `remoteHeadersRelease` is load-bearing and no test
kills it.** `page.html:11710`. Mutation O2 removes `sheet.token !==
headerToken`, and every vitest file and `metadata.mjs` stay green.
`remoteHeadersSheet` is not cleared on close or by a local open, so after
any remote sheet that painted, a stale record with `painted: true` stays.
Failure scenario without the test: a remote frame in cell B, its sheet
opened and painted, then closed. Cell A, local, becomes active and its local
sheet is opened. While that sheet is open, B's pair traps (an asynchronous
release, which the overlay does not block). `remoteRelease` calls
`remoteHeadersRelease(true)`, which then wipes A's local rows with "the rows
could not be read. Display again and reopen the sheet." and points
`checks.sheet` at B's file under A's sheet. Today's code is right. The
guard is simply unwitnessed, as pass 1's page-side token was before its
case was added. A unit case that opens a local sheet over a stale painted
record and releases would kill it.

### Nits

**N1. Nothing asserts that a canvas fault keeps the remote Checks
sentence.** `page-remote.test.ts:2881`. Mutation O4 turns
`remoteHeadersRelease(false)` into `(true)`, and the unit case goes red only
by `ReferenceError: checks is not defined`, because the harness lacks the
Checks globals. No assertion states the behaviour the lead accepted. An
assertion on `checks.sheet` staying null, or on `paintChecks` not being
called, would make that ruling a test.

**N2. The More Worker section still says ordinary images have no browser
worker route.** `more.html:580` reads "Ordinary images decode in the local
process", `:581` reads "Partial. Ordinary images decode in the local process
and their browser worker route remains unfinished", and `:582` reads
"Ordinary image display still uses native decoding". The corrected F-202 row
at `:183` now says Display draws a DICOMweb instance through the browser
decode and render workers. The section is not in this diff and the local
folder half of each sentence is true, but the same page now gives two
accounts of one route. This is F-202's prose.

**N3. A release over a remote cell with no local image leaves Checks on
"Checking."** `page.html:11718` to `:11721`. `remoteDisplay` needs only
`vp.dom`, so a remote frame can go into an empty cell. When it is released
with its sheet open, `displayedImage(sheet.vp)` is null, `checks.sheet`
becomes null and `paintChecks` writes "Checking." with nothing being
checked. Found by reading, not exercised in the browser. Low reach, since
only an asynchronous trap releases with the sheet open.

**N4. The trap-after-rows case proves the trap through the failure line,
not the trap reply.** `metadata.mjs:1325`. The case waits for
`FAILED`, which only `remotePairPoisoned` writes, and the glue counter
proves an armed third instance was served. A diagnostic run (D1) showed the
third trap reply really arrives after the post with id 999997, so the wasm
trap is real today. The trap-reply assertion at `:1280` uses `find` and so
covers the first trap only.

**N5. The filter check leaves the sheet without its sentence, which is
pre-existing.** `page.html:4303`. Any filter input repaints `headerRows`,
so after D6 the sheet shows an empty table and, once the filter is cleared,
no sentence at all. The same holds after every `showHeaderMessage` on the
local route, so this round did not introduce it. The new case asserts only
that no row comes back, which is what the amendment asked for.

## Item 3, duplicate declarations

817 column-zero `function`, `async function`, `let`, `const`, `var` and
`class` declarations in `page.html`, which is pass 2's 815 plus
`remoteHeadersSheet` and `remoteHeadersRelease`. No duplicate name and no
multi-name declaration.

## Item 4, the trap-after-rows case

- The sheet is open and painted when the trap is armed: `recovered` comes
  from `openRemoteSheet`, which waits for painted `data-kind` rows and does
  not close the sheet, and `CHECKS_REMOTE` is asserted just before the post.
- The trap is inside wasm. The third served glue is armed `{ stage: 0, walk:
  2 }`, so its `metadata` export calls the probe build's real
  `panic_probe_trigger` on the second walk. The first walk was the
  `recovered` open, and the second is the direct post. D1 recorded trap
  replies `[1, 1, 1]`, the last one after post 999997.
- The filter is asserted. `(0010,0010)` matches rows in the walk, so the
  check is not vacuous: O3, which keeps `headerRows`, goes red with "the
  filter brought the released remote rows back".

## Item 5, the More sentences

- The F-202 row (`more.html:183`) matches behaviour. The Display button calls
  `remoteDisplay()` with no target, so it uses `activeViewport()`. It needs a
  fetched and staged instance. Local folders decode in the local process.
  See N2 for the Worker section.
- The Headers paragraph (`more.html:493`) is now true as written. D6 shows
  after a worker fault whether the rows were pending or painted, and after
  Show local while the rows are pending. Show local with the sheet open is
  unreachable by click. "A worker fault returns the cell to its local image"
  holds for a trap. A canvas fault is described elsewhere as a separate
  failure card, which this paragraph does not claim.
- The README's matching sentence (`README.md:552` to `:555`) is unchanged
  and agrees.

## Mutations

Each was applied by exact-string replacement to the worktree file, the
command was run, then the original was copied back from a saved copy and
checked with `cmp` (Python `filecmp.cmp`, shallow off). Every restore was
byte-identical. No git checkout, restore or stash was used.

| # | Mutation | Site | Command | Result |
|---|---|---|---|---|
| IMa | `remoteHeadersRelease(false)` removed from the canvas fault (implementer's) | `page.html:3286` | vitest remote and waveform | red, the canvas-fault Headers case |
| IMb | N3 owner refusal disabled (implementer's) | `page.html:2601` | vitest | red, "refuses a second display while an owner holds the pair" |
| IMc | held render made vacuous, recorded but delivered at once (pass 2's M5) | `metadata.mjs:783` | metadata.mjs | red, "the remote draw settled during the in-flight refusal and retry run" |
| O1 | `painted = true` line removed (own) | `page.html:11699` | metadata.mjs | red, "a trap after the rows painted reads 82 rows" and the filter line |
| O2 | `sheet.token !== headerToken` removed (own) | `page.html:11710` | vitest, then metadata.mjs | **survives both**, S1 |
| O3 | `headerRows = []` removed from the release (own) | `page.html:11713` | metadata.mjs | red, "the filter brought the released remote rows back" |
| O4 | canvas fault calls `remoteHeadersRelease(true)` (own) | `page.html:3286` | vitest | red only by `ReferenceError`, N1 |
| O5 | `paintChecks()` removed from the local branch (own) | `page.html:11719` | metadata.mjs | red, "after the trap the open sheet's Checks reads Conformance checks run on local files" |
| D1 | diagnostic, trap replies logged before the D6 wait | `metadata.mjs:1326` | metadata.mjs | green, trap replies `[1,1,1]`, last post 999997 |

## Verdict

Not clean. No defect, and all four pass 2 findings and the F-202 row are
closed. One smell (S1, the release's token test is reachable and unkilled)
and five nits (N1 the accepted canvas-fault Checks ruling has no assertion,
N2 the More Worker section contradicts the corrected F-202 row, N3
"Checking." over an empty cell after a release, N4 the third trap is
evidenced by the failure line rather than its reply, N5 the pre-existing
filter wipe of the sheet's sentence).
