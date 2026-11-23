# F-249 slice 4, page remote Headers branch, independent review pass 2

Reviewer: independent Claude reviewer, microscope pass, 2026-11-21.

## Tree reviewed

- Worktree `/private/tmp/ocelli-s48-f265-f202-composition`, staged index.
- `git write-tree` is `1140484055e38617de807693e7930bb02c80a051`, as stated.
  It was the same after the gate runs and after every mutation, and
  `git diff --stat` of the working tree was empty at the end.
- Diff taken as `git diff 3150599b 11404840`. Eight files: `README.md`,
  `more.html`, `page.html`, `page-remote.test.ts`, `page-waveform.test.ts`,
  `dicomweb.mjs`, `metadata.mjs`, `tests/preview.rs`. The staged mpeg2 rename
  is not in that diff and was not judged.
- Rulings: the canonical plan's last section, "Lead amendment after the page
  remote slice review pass 1, 2026-11-21".

## Commands and exit codes

All with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f265-f202-composition/target`,
serially, one script.

| Command | Exit | Note |
|---|---|---|
| `bin/ocelli.sh wasm-decode` | 0 | |
| `node examples/folder-viewer/tests/browser/metadata.mjs` | 0 | remote 82 rows, parse count 1 after two opens, refusals wrong-uid, InvalidValue, wrong-uid, wrong-uid, not-staged, not-image, traps glue armed, armed, production, spawns 0 then 1. The probe was recompiled by wasm-pack in the run |
| `node examples/folder-viewer/tests/browser/compare.mjs` | 0 | |
| `node examples/folder-viewer/tests/browser/dicomweb.mjs` | 0 | the corrected F-245 snapshot matches the served More |
| `bin/ocelli.sh gate viewer-browser` | 0 | ALL GREEN |
| `npm run test` | 0 | 81 files, 1773 passed |
| `bin/ocelli.sh gate lint` | 0 | ALL GREEN |
| `cargo test -p ocelli-folder-viewer` | 0 | 568 passed over ten binaries, 0 failed |
| `python3 scripts/prose_check.py --staged` | 0 | 200 files clean |
| `python3 scripts/guard_census.py` | 0 | |

## The implementer's settle argument

Claim: a pending remote request implies the current owner, and
`remoteRelease` already settles it, so `remotePairPoisoned` needs no settle
of its own. Verified on every path.

- `openRemoteHeaders` (`page.html:11611` to `:11625`) posts only to
  `remotePairs.get(remoteOwner.spawn)` after `remoteStillOwner`, so
  `request.pair` is the owner's pair at post time.
- `remoteHeaders` stays non-null only while `vp.remoteDisplayed` is true,
  and `remoteDisplayed` goes false only inside `remoteRelease` (`:2192`),
  which settles first (`:2167`).
- Every other `remoteOwner` change is unreachable while a request is
  pending: `remoteFailOwner` (`:2574`) and the waveform path (`:3288`) clear
  the owner only when `remoteDisplayed` is false, `remoteDisplay` (`:2676`)
  is reached only through a button disabled while an owner exists (`:2473`),
  and `remotePairDisposeAll` (`:4011`) runs at pagehide, after which a
  persisted pageshow calls `remoteRelease` (`:2051`).
- A trap on the owner's pair: `remotePairPoisoned` (`:3983`) calls
  `remoteRelease`, which settles and shows D6. Mutation M7 proves the
  browser trap-while-pending case now depends on that settle alone.
- A trap on a pair that is not the owner's while a sheet request is
  pending: the request's pair is the owner's, so the trapped pair is some
  other idle pair. No release runs and the request is untouched, which is
  right, because its own pair is alive and will reply. The removed
  `remoteHeadersSettle(pair)` returned early on `request.pair !== pair` in
  exactly this case, so no behaviour changed.
- A failed post in `openRemoteHeaders`: `remotePost` poisons, the poison
  releases and settles, and the local `if (!posted && remoteHeaders ===
  request)` then finds null. One sentence, no double settle.

The one pair-kill path outside `remotePairPoisoned` is `remoteCanvasFault`,
see N2. The removed settle never covered it, so this round did not regress
it.

## Pass 1 findings

| Finding | Status | Evidence |
|---|---|---|
| S1 probe never rebuilt | Closed | `ensureTrapProbe` removes the probe dir and rebuilds, and the log shows wasm-pack compiling it |
| S2 dead trap guard | Closed | `remoteHeadersTrapped`, its guard, its clear and `trapSource()` are gone. The duplicate scan shows 815 declarations, one fewer than pass 1 |
| S3 settled-draw evidence | Partly closed | The in-flight run exists and really has a draw pending when the sheet opens, but the assertion that says so is satisfied without the hold. New S1 |
| S4 unreachable AC10 sentence | Closed | The amendment replaces it, and the trap case now asserts cell A is local and paints local rows with no decode post |
| N1 id and page-side token unkilled | Closed | M1 and M2 red |
| N2 `Object.hasOwn` | Closed | M3 red, the sheet showed `function Object() { [native code] }` |
| N3 AC12 tier wording | Closed | metadata.mjs header and More now claim only the page realm and nothing about the workers' tier |
| N4 wrong token alone stays pending | Closed | it now settles with D6, M4 red |
| N5 prose | Closed, with new N1 | |
| N6 F-245 More row | Closed | row and dicomweb.mjs snapshot agree, and the sentence is true |

## New findings, ranked

No defect.

### Smells

**S1. The in-flight assertion is sampled once, before the sheet opens, and
the natural render latency satisfies it.**
`examples/folder-viewer/tests/browser/metadata.mjs:1167`. The predicate
runs right after the first held render reply, and never again during
`refusalRetry` (`:1169`). Mutation M5 made the hold vacuous (the reply is
recorded in `renderHeld` but delivered at once), and the whole suite stayed
green. A diagnostic run showed why: under M5 a `settle` RPC is still
outstanding when `:1167` samples, so it reads true, but after the retry it
reads false. With the real hold it reads true both before the open and
after the retry, so today's evidence is genuine, but nothing would notice
if the hold stopped holding. Failure scenario: a later change to the
instrument's `onmessage` setter, for instance the page wiring the render
worker through `addEventListener` instead of the setter, lets the draw
settle before the sheet opens. The in-flight run then repeats the settled
run and AC10's "with a remote draw still in flight" is unevidenced while
green. Re-asserting the same predicate after `refusalRetry` returns, before
`__releaseRender`, would kill M5.

### Nits

**N1. More says the D6 sentence shows "after a worker fault", which holds
only while the rows are pending.** `examples/folder-viewer/src/more.html:493`.
The README form (`README.md:552` to `:555`) can be read with "while the
rows are still coming" scoping both cases, and that reading is right. The
More form detaches the qualifier and applies it to Show local only.
Behaviour: a trap after the rows painted, with the sheet still open, runs
`remoteRelease`, whose settle finds nothing pending. The sheet keeps the
remote rows and the remote Checks text over a cell that is now local. A
trap with the sheet closed gives local rows on reopen, as the next More
sentence says. Also, after a trap `remoteStagedMeta` is null, so the next
step is a fetch and then Display, as the status line says, but that is the
plan's registered sentence and not this round's text.

**N2. `remoteCanvasFault` kills a pair without settling a pending sheet
request.** `examples/folder-viewer/src/page.html:3261` to `:3270`. It sets
`pair.dead`, clears `pair.pending` and terminates both workers, but neither
releases nor settles. Failure scenario: Headers over a remote waveform
posts `metadata`, and the render worker's `waveform-record` canvas fault,
or the page's own call at `:3229`, lands before the decode worker's
`not-image` refusal. `remoteHeaders` stays set, no reply can come, and the
sheet reads "0 rows", the silent empty table. Waveform only, with a window
of one decode round trip. Pre-existing, and outside the removed settle's
reach too, so not a regression.

**N3. The settle argument rests on a disabled button.** `remoteDisplay`
(`page.html:2587`) does not refuse an existing owner itself. If it ever ran
with one, `remoteOwner` would be replaced at `:2676` without a release, and
a trap on the old pair would no longer settle its pending request. No UI
path reaches this today (`:2473`). Recorded so the next change to Display's
gating knows the sheet depends on it.

## Item 6, the F-202 More row

`more.html:183` reads "Not yet. Ordinary images decode in the local
process. The image worker route is unfinished." The badge is false today.
The viewer decodes and renders a displayed DICOMweb instance through the
browser decode and render workers end to end. The corrected F-245 row two
lines up says so, and the F-249 row, marked Implemented, depends on it.
"Unfinished" is literally defensible while F-202 is in progress in the
backlog, and local folders do still decode in the local process. But a
`none` badge on a route that works contradicts its neighbours on the same
page. `Partial`, with what remains named, would be the true state. This is
F-202's row and outside this slice.

## Other checks

- **Duplicate declarations in `page.html`.** 815 column-zero `function`,
  `async function`, `let`, `const`, `var` and `class` declarations, no
  duplicate name, no multi-name declaration, and no `remoteHeadersTrapped`
  left anywhere under `examples/folder-viewer`.
- **Item 4.** With the real code, a render `commands` entry is pending
  before the sheet opens and is still pending after the retry, with one
  reply held. The assertion as written would not fail if it were not, see
  S1.
- **Item 5.** README and More match the behaviour. The refusal sentence
  names the three codes. A trap releases the cell to its local image
  through `remoteRelease`, and Headers then takes the local branch. The
  F-245 sentence about Display in the active cell matches `remoteDisplay`'s
  `target || activeViewport()`. The AC12 sentence claims only the page
  realm. The exception is N1.
- **New red cases derive from the amendment.** The id case adds 2 to the
  echoed id. The corrupt-token case expects D6 and then no paint from the
  genuine reply. The `constructor` case injects a status refusal. The
  page-side token case holds both the remote reply and the local `/headers`
  route, so a remote paint would be visible before the local one.

## Mutations

Each was applied by exact-string replacement to the worktree file and
metadata.mjs was run, then the original was copied back from a saved copy
and checked with `cmp`. Every `cmp` passed. No git checkout, restore or
stash was used.

| # | Mutation | Site | Result |
|---|---|---|---|
| M1 | id term removed (implementer's) | `page.html:11659` | red, "a reply with a stale id painted 82 rows" |
| M2 | page-side `request.token !== headerToken` removed (implementer's) | `page.html:11664` | red, "a remote reply for an earlier sheet painted over the local sheet" |
| M3 | `Object.hasOwn` to `in` (implementer's) | `page.html:11646` | red, "the code constructor reads function Object() ..." |
| M4 | settle on the corrupt-token path removed (own) | `page.html:11661` | red, "a wrong request token reads 0 rows" and "the reply after a corrupt one painted" |
| M5 | held render made vacuous: recorded, delivered at once (own) | `metadata.mjs:782` | **survives**, S1 |
| M6 | a second `metadata` post on any spawn after the first (own) | `page.html:11636` | red, only through "the respawned pair did not show the remote rows", the new post count |
| M7 | `remoteHeadersSettle()` removed from `remoteRelease` (own) | `page.html:2167` | red, release while pending and trap while pending both read "0 rows" |
| D | diagnostic, the in-flight predicate logged before the open and after the retry, real code and M5 | `metadata.mjs:1169` | real: true, true. M5: true, false |

## Verdict

Not clean. No defect. One smell (S1, the in-flight evidence does not
survive a vacuous hold) and three nits (N1 More wording, N2 the
pre-existing canvas-fault settle gap, N3 the settle invariant's dependence
on a disabled button). Separately, the F-202 More row's "Not yet" is false
today and belongs to F-202.
