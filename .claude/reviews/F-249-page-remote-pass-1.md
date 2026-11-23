# F-249 slice 4, page remote Headers branch, independent review pass 1

Reviewer: independent Claude reviewer, microscope pass, 2026-11-21.

## Tree reviewed

- Worktree `/private/tmp/ocelli-s48-f265-f202-composition`, staged index.
- `git write-tree` is `3150599be18ebfe5101b6dafa16c8c3e554402db`, as stated.
  It was the same after every mutation and after the gate runs, and the
  working tree had no unstaged difference at the end.
- `604ea598` is a tree object, not a commit, so the diff was taken as
  `git diff --cached 604ea598`. Beyond the files named for this slice, the
  staged diff against that tree also carries `docs/lld/dicom-ingest.md`
  (the F-250 `POST /metadata/compare` paragraph) and
  `docs/lld/feature-availability.md` (the compare and copy tier sentence).
  Both are F-250 text and were not judged here.
- Plan: the canonical
  `/Users/atulsharma/Documents/projects/tensorbee/ocelli/.claude/plans/F-249-design.md`.

## Commands and exit codes

All runs used `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f265-f202-composition/target`,
one at a time.

| Command | Exit | Note |
|---|---|---|
| `bin/ocelli.sh wasm-decode` | 0 | pkg-decode rebuilt |
| `node examples/folder-viewer/tests/browser/metadata.mjs` | 0 | remote 82 rows, parse count 1 after two opens, refusals wrong-uid, InvalidValue, not-staged, not-image, glue armed, armed, production, spawns 0 then 1 |
| `node examples/folder-viewer/tests/browser/compare.mjs` | 0 | |
| `bin/ocelli.sh gate viewer-browser` | 0 | ALL GREEN |
| `npm run test` | 0 | 81 files, 1773 passed |
| `bin/ocelli.sh gate lint` | 0 | ALL GREEN |
| `cargo test -p ocelli-folder-viewer` | 0 | 568 passed, 0 failed |
| `python3 scripts/prose_check.py --staged` | 0 | 200 files clean |
| `python3 scripts/guard_census.py` | 0 | |
| `pin_and_size_check.check_decode_size()` and `check_decode_exports(pkg-decode)` | 0 | both return no problem, size equals baseline |

Every implementer claim in item 1 holds.

## Findings, ranked

No defect.

### Smells

**S1. The trap probe artefact is never rebuilt once it exists.**
`examples/folder-viewer/tests/browser/metadata.mjs:930` to `:931`,
`ensureTrapProbe` returns early when `ocelli_wasm.js` and
`ocelli_wasm_bg.wasm` are present under
`crates/ocelli-wasm/target/decode-trap-probe`. Failure scenario: a later
change to `crates/ocelli-wasm/src/remote.rs` or to the metadata walk leaves
the probe module at its old build. The trap context then runs the old
module, and the respawned pair's rows at `:1191` come from the probe glue's
second armed instance (`{ stage: 2, walk: 0 }`), which forwards `metadata`
to the probe build, not to the production module. So the "respawned pair
shows rows" assertion and the stage-trap assertion can be green over a
stale artefact. Evidence: the artefact on disk is dated 20:49 today and the
code path has no freshness check. The wasm-decode build, by contrast, is
rebuilt by the gate every run. A rebuild every run, or a check that the
probe is newer than the crate sources, would close it.

**S2. The page-owned trap guard is dead code twice over, not once.**
`examples/folder-viewer/src/page.html:11622`. The coordinator's Q1 ruling
accepts that the state is unreachable. It is also fully subsumed by the
check two lines above it, `:11618`: `remotePairPoisoned` sets `pair.dead`
and deletes the pair from `remotePairs` (`:4002`), so any owner whose spawn
matches `remoteHeadersTrapped.spawn` already fails `remoteStillOwner` and
shows the same sentence before the trapped check is read. Deleting the guard
changes no observable behaviour on any path, which is why only the text
check in `trapSource()` (`metadata.mjs:1252`) holds it. Mutation evidence:
removing the `remoteHeadersTrapped = null` clear in `remoteStageReply`
survives every browser case. This is recorded for the coordinator's plan
amendment, so the amendment can say the guard is defensive against a future
lifecycle change, not against any current path.

**S3. AC10's "before and after a settled draw" is not established.**
The canonical AC10 evidence column names "the browser refusal and retry
case, before and after a settled draw". Every refusal case in
`observeRemote` opens the sheet after `remoteState(page, SHOWN)`, and no
case waits for, or asserts the absence of, the render worker's `settle`
reply before opening. Whether the first open lands before the settle is
left to timing. Failure scenario: a defect that only shows while the
initial presentation batch is outstanding would not be caught.

**S4. More reads Implemented while the canonical AC10 still holds a
sentence nothing can satisfy.** `examples/folder-viewer/src/more.html:178`
and the index mark at `:234`. AC10 still says "Opening Headers after the
trap posts nothing and shows that sentence directly". Under Q1 that state is
unreachable and the coordinator will record an amendment, but the canonical
plan carries no such amendment yet (no "slice 4" or release-on-trap entry).
Implemented is correct only once that amendment lands. See Q3 below.

### Nits

**N1. Two echo checks in `remoteHeadersReply` have no red test.**
`page.html:11666` `reply.id !== request.id` and the page-side half of
`:11667`, `request.token !== headerToken`. Removing either leaves
metadata.mjs green. Both are equivalent mutants while the worker echoes
correctly, because the request token already distinguishes requests, so
this is a test gap and not a behaviour gap. The plan's mandatory checks are
the token, both generations and the triple, which are all killed.

**N2. `Object.hasOwn` replaced by `in` survives.** `page.html:11656`. Only
a code equal to an `Object.prototype` name such as `constructor` would show
a function as text. No worker code has that shape, so this is a missing
assertion, not a reachable defect.

**N3. The remote AC12 case does not vary a resolved tier, because the
remote route resolves none.** `examples/folder-viewer/src/render-worker.js:9`
says the worker draws through the CPU raster on every tier and never calls
`resolvedTier`. The lead amendment after slice 2 review pass 1 moved the
tier-variant case to the remote half "where a tier resolves", which is not
true of the landed F-202 route. The bare context (`metadata.mjs:1137`,
`--disable-3d-apis --disable-gpu` plus the page-realm `navigator.gpu`
removal) is still a fair proxy, but the init script reaches the page realm
only, not the workers. The amendment's premise wants a correction, not the
test.

**N4. A reply whose echoed `requestToken` alone is wrong leaves the request
pending.** `page.html:11667` returns without clearing `remoteHeaders` or the
`pair.pending` entry, so the sheet stays empty with no sentence until the
next open or release. This only happens with a misbehaving worker, and the
plan says such a reply is dropped, so it is conformant. Noted because AC10
names "a silent empty table" as a failure mode.

**N5. Prose.** `README.md:552` wraps mid-sentence at "A refusal names its"
with a short line, and the more.html sentence "Any other failure, a worker
fault or a Show local while the rows are still coming reads ..." reads as a
list where the verb's subject is unclear. No em-dash and no prose semicolon
in any added line of the slice.

**N6. Out of slice.** `more.html:177`, the F-245 row, still says "remote
image display is not available yet", which F-202 made false. Not F-249's
row.

## Claims verified

1. Every command in claim 1 exits 0, with the counts claimed (1773 and 568).
2. Mutations, below.
3. AC18 holds, and the check is not vacuous: the rows carry both sentinels
   (`noSentinel` asserts it), and a `console.log` planted in the page and a
   second one planted inside the decode worker each turn the suite red, so
   Playwright's page `console` capture does reach the worker's console.
4. The local Headers path is byte-identical after its first line. The only
   hunk in `openHeaders` inserts the four-line remote branch after the
   signature. The old first statement `if (!remoteLocalAction(...))` is
   unchanged, and its release side effect is unreachable from the remote
   branch, because the branch runs only when `remoteOwns` is true, where
   `remoteLocalAction` returned false anyway.
5. Duplicate top-level declaration scan over `page.html`: 816 column-zero
   `function`, `async function`, `let`, `const`, `var` and `class`
   declarations, no duplicate name, and no multi-name declaration.
6. Q2: the probe traps inside wasm. `panic_probe_trigger`
   (`crates/ocelli-wasm/src/lib.rs:157`) is an `assert!` over a
   `black_box(false)` under `panic = "abort"`, so it is an `unreachable`
   trap. The decode worker poisons only on `instanceof
   WebAssembly.RuntimeError` (`decode-worker.js`, `guarded`), and the suite
   asserts the plain `{ kind, code }` trap reply arrived, so a JS throw could
   not satisfy it. The glue's `default()` resolves the probe wasm through the
   probe glue's own `import.meta.url`, which the route serves.

## Mutations

Each was applied to the worktree file, the suite run, then the original
bytes copied back from a saved copy and checked with `cmp`. No git checkout,
restore or stash was used.

| Mutation | Site | Result |
|---|---|---|
| decodeGeneration echo check removed | `page.html:11670` | red, AC10 stale decodeGeneration painted |
| generation check removed | `page.html:11668` | red, AC10 stale generation painted |
| triple check, instance term removed | `page.html:11673` | red, AC10 stale instance painted |
| D6 fallback replaced by empty string | `page.html:11656` | red, InvalidValue reads "the headers could not be read" |
| requestToken echo term removed (new) | `page.html:11667` | red |
| page-side `request.token` term removed (new) | `page.html:11667` | survives, equivalent, N1 |
| id check removed (new) | `page.html:11666` | survives, N1 |
| `Object.hasOwn` to `in` (new) | `page.html:11656` | survives, N2 |
| `remoteHeadersSettle(null)` removed from `remoteRelease` (new) | `page.html:2169` | red, release while pending reads "0 rows" and the late reply painted |
| `syncChecksBadge` remote term removed (new) | `page.html:12735` | red, AC11 badge shows the local count |
| `remoteHeadersSettle(pair)` removed from `remotePairPoisoned` (new) | `page.html:3990` | red through `trapSource` only, the browser cases stay green because `remoteRelease` settles too |
| `remoteHeadersTrapped = null` removed from `remoteStageReply` (new) | `page.html:2815` | survives, S2 |
| `console.log(reply.rows)` in `remoteHeadersReply` (new) | page | red, AC18 |
| `console.log(rows)` in `runMetadata` (new) | `decode-worker.js` | red, AC18 |

After the last restore, `cmp` passed for `page.html` and `decode-worker.js`,
`git diff --stat` was empty and `git write-tree` was again
`3150599be18ebfe5101b6dafa16c8c3e554402db`.

## Coordinator questions

**Q1, verified.** The trapped state is unreachable on every path I traced.
`remotePairPoisoned` runs for a trap reply from either worker, a worker
`onerror`, and a failed post. When the poisoned pair carries the current
owner it calls `remoteRelease`, which clears `remoteDisplayed` on every
viewport, so the next Headers takes the local branch.
- A trap with no sheet open: the same release, then the local branch.
- A trap during stage: `remoteDisplayed` is not yet true, because
  `showRemoteFrame` has not run, and the release cancels the owner.
- Show local then Display: Show local releases, and Display is disabled
  while an owner exists (`remoteSyncActions`), so Display again always
  starts from a released state. `remoteDisplay` has one caller, the
  button. `remotePairEnsure` replaces a dead pair with a new spawn, so an
  old trap record can never match the new owner's spawn.
- A trap on an idle pair after Show local, for instance on its release
  RPC: there is no owner, and no viewport is remote.
In addition, per S2, even a matching record is caught first by
`remoteStillOwner`.

**Q3, conditionally acceptable.** Per AC:
- AC1 to AC8 and AC15: local half, browser cases green here.
- AC9: one post, envelope keys, echo, parse count 1 after two opens, no
  refetch and no `/headers` post, all green.
- AC10: the codes, the fallback, the stale drops, release while pending,
  trap while pending, cell B, respawn and stage trap, all green. Open: the
  unreachable sentence awaiting the amendment (S4) and the settled-draw
  evidence (S3).
- AC11 and AC18: green, mutation-killed.
- AC12: green, with N3.
- AC13: More and README updated, use.html:665 already names the decode
  module's parser link, the boundary demo sentence is resolved in
  `docs/lld/public-api.md:612`.
- AC14: Q5.
- AC16 and AC17: slice 3, not re-run here.
Implemented is right once the Q1 amendment is recorded in the canonical
plan and S3 is either evidenced or amended. Until then AC10 as written
has one sentence no test can satisfy.

**Q5, measured.** The rebuilt `crates/ocelli-wasm/pkg-decode/ocelli_wasm_bg.wasm`
is 2410896 bytes, and `gzip -9` gives 1032615 bytes. Plain `gzip` gives 1033725.
`ci/wasm-decode-size.json` records 2410896 with tolerance 0.05 and a note
naming 1032615 gzip -9. Both figures match exactly, and `check_decode_size`
reports the baseline 2,410,896 against a ceiling of 2,531,440.

## Verdict

Not clean. No defect, but four smells (S1 to S4) and six nits. S1 and S3 are
evidence gaps in the test. S2 and S4 are plan-side items the coordinator
already owns, and they should land with the Q1 amendment.
