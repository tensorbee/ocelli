# S52 completion metadata, review pass 2

Reviewer: independent, non-author. Change: the staged completion set against
HEAD 6fdd31b3 (`git diff --cached`), 33 files, completing F-299, F-300 to
F-306, F-310 and F-313 to F-318. Nothing in the canonical worktree was
written. Mutations ran in a detached worktree and a copy under
`review-S52-completion-p2/`, both removed or kept outside the repo.

**S52 completion metadata pass 2: 1 defect, 3 smells, 3 nitpicks**

## Pass 1 findings, each re-checked

- **D1 fixed and holds.** `FETCH_CODES` now holds `voi-lut`, `modality-lut`
  and `reconstruction-busy` (`stack-decode.worker.ts:135-147`), the public
  `FetchRefusal` carries all three (`stack-workers.ts:133-152`), and the
  feature availability row now says the packaged workers forward by name.
  Mutation: deleting `"reconstruction-busy"` from `FETCH_CODES` turned the
  new `replies reconstruction-busy by name` test red, 1 failed of 27.
  `RemoteStaging::decode_staged` (`remote.rs:1407-1495`) preserves the staged
  instance on every one of the three, and the test proves the retry makes no
  second fetch and no `release_body`.
- **S1 fixed.** `pixel-pipeline.md:335-342` now states the narrowing and the
  three `Constant` cases, matching `range_window.rs:113-153`.
- **S2 fixed.** `public-api.md:717-721` names `InvalidOptions` for a non-object
  group, a non-record `fetch.headers` and a second pool.
- **S3 fixed.** `CHANGELOG.md:769` and `:816` carry the narrowed wording.
- **S4 fixed.** The F-301 and F-304 BACKLOG rows carry "Owed at done".
- **N1, N2, N3, N5 fixed.** N4 fixed for `public-api.md`, `dicom-ingest.md`,
  `typescript-packaging.md` and `dicomweb.md`, headers and README rows agree.

## Defects

**D1. The AC16 script's docstring says every path segment is encoded, and three are not. An unencoded identifier with a space crashes the script with a traceback that prints the identifiers.**
- Where: `scripts/target_part10_check.py:37-38` ("Each path segment is
  encoded as JavaScript's `encodeURIComponent` encodes it") and `:5-14` ("no
  URL, no identifier"), against `:93-94` and `:99-100`, where `item`,
  `index` and `subject` are interpolated raw.
- Trigger: `--assurance-series "cand 1" "Subject 7731" 2` against any server.
- Expected: the segment sent as `Subject%207731`, and in any case only the
  two booleans or `not observed` printed.
- Actual: `http.client.InvalidURL: URL can't contain control characters.
  '/api/assurance/candidates/cand%201/series/Subject 7731/files/2'`. The
  exception is a `ValueError`, not `URLError` or `OSError`, so `fetch` does
  not catch it, and the traceback prints the candidate and subject on
  stderr. Observed with `.venv/bin/python` and a local server.
- Contract: the plan's AC16, "a script that prints only the two booleans per
  route", and the script's own encoding claim. A `?` or `#` in a subject
  would instead silently fetch a different path.
- Fix: pass `item`, `index` and `subject` through `component`, and widen the
  `fetch` catch to `ValueError` (or `http.client.InvalidURL`) as
  `unreachable`.
- Smallest regression: a test with `SUBJECT = "s 12"` asserting the path
  `/api/assurance/candidates/cand-4411/series/s%2012/files/2` and an output
  free of `s 12`. The current tests use identifiers with no reserved
  character, so they cannot see it.

## Smells

**S1. Without pydicom the AC16 script reports every route `unknown`, which its docstring defines as an unreadable body.**
- Where: `scripts/target_part10_check.py:130-137`. `import pydicom` sits
  inside `try ... except Exception`, so an `ImportError` becomes `None`.
- Trigger: the documented invocation, `python3 scripts/target_part10_check.py`
  (docstring `:44` and AS_BUILT F-299 "Notes for future sessions"). Bare
  `python3` on this host has no pydicom, and
  `python3 -m unittest scripts/tests/test_target_part10_check.py` as the
  lead's brief asks fails to import for the same reason, while
  `.venv/bin/python` runs 10 of 10 green.
- Observed with pydicom masked from `sys.modules`: every route prints
  `dicm_at_128=true no_float_pixel_data=unknown`, exit 1. The exit code is
  safe, but the operator reads "the body does not parse" for well-formed
  files, the one observation AC16 exists to make.
- Fix: import pydicom at module top so a missing dependency fails loudly,
  and name `.venv/bin/python` in the usage line and the AS_BUILT note.

**S2. Three mutation counts in the F-299 AS_BUILT entry are backed by no record.**
- Where: `docs/sprints/AS_BUILT.md:9229-9231`, "went red 3 of 3 for AC14
  ..., 7 of 7 for the AC16 script and 4 of 4 for the named refusals".
- The other mutation claims in the batch cite a tracked review file. These
  cite nothing, and the scratchpad they came from is wiped on restart. "4 of
  4" for three refusal codes is not derivable from the tree. The brief's rule
  is that every number in an entry is backed by the tree or a cited record.
  I reproduced the kind of claim independently (one `FETCH_CODES` mutation
  red, four AC16 script mutations red: redirect handler, exit code, float
  check, preamble offset), so the claim is plausible, not false.
- Fix: cite this completion review as the record, or delete the counts and
  keep "each went red".

**S3. CURRENT_SPRINT's "Open rows owned by the operator" names one story, while the ledgers owe the operator four.**
- Where: `docs/sprints/CURRENT_SPRINT.md:73-84`.
- The section lists only F-310's AC2, AC5 and AC10. BACKLOG rows 479, 481
  and 484 mark F-299 AC16, F-301 AC24 and AC25, and F-304 AC16 and AC17 as
  "Owed at done ... to the operator", and the AS_BUILT entries say the same.
  A heading that reads as the list is the place the S52 close and the S53
  opener will look, and three stories' open rows are not on it.
- Fix: add one bullet each for F-299 AC16, F-301 AC24 and AC25, and F-304
  AC16 and AC17, or retitle the section to F-310's Mac rows.

## Nitpicks

**N1.** `docs/lld/README.md:45`, the `migration.md` row lacks F-306, which
`migration.md:3` lists and which this batch completes. The README asks for
header and row "in the same hand". Older drift (F-120, F-296, F-297, F-246,
F-270, F-277, F-298, F-309) is outside this batch.

**N2.** F-299 AS_BUILT "Deviations from the design plan" says the plan's LLD
impact was amended to drop `errors.md` and add `dicom-ingest.md`. The staged
plan also adds `typescript-packaging.md`, which "LLD updated" and "Crates /
packages modified" also omit, though its header and README row carry F-299.

**N3.** The new worker test is titled "posts nothing", and asserts only that
one frame exists after the retry, through `vi.waitFor`. An explicit
`expect(frames).toHaveLength(0)` after the refused reply would pin it.

## What was checked and held

- **Commands.** Root `npm test`: 96 files, 2581 tests, exit 0. `npx tsc
  --build --force` exit 0. `npm run lint` exit 0. `prose_check.py --staged`
  OK over 22 files. `backlog_check.py` OK, 341 F-IDs, 256 done.
  `gen_sprint_plan.py --check` OK. `deviation_check.py` OK, 39 deviations.
  `sync_agent_skills.py --check` OK. `.venv/bin/python -m unittest
  scripts/tests/test_target_part10_check.py` 10 of 10. The bare `python3`
  form fails to import, S1.
- **page-video.test.ts.** At HEAD the file fails 24 of 79, with the staged
  file 79 of 79. `segEditKeyed` is a real page function (`page.html:7166`)
  that F-313 extracted and `segEditRevision` now calls, and `segStaleNotice`
  is a top-level `let` defaulting to null (`page.html:1969`), each declared
  once. A sandbox gap, not a product bug.
- **AC16 script.** GET only, cookie from the environment through
  `add_unredirected_header`, redirects refused through `_NoRedirect` (a 302
  prints `http 302` and the second server sees nothing), output carries no
  URL, identifier or cookie for the tested identifiers. Four mutations went
  red as listed in S2.
- **AC14 row.** The server listens on 127.0.0.1, so the `localhost` probe is
  cross-origin and refused by `connect-src 'self'`. The `/csp/` mount serves
  the package, workers and glue under the same policy. `MONO` is
  `0, 40, ..., 255`, matching the logged line. `workflow-gate.sh:60` runs the
  default mode. Not run, per the brief.
- **F-299 entry.** Every Rust and TS test name resolves in the tree. The core
  vitest subset is 67 files and 1578 tests as stated. c786b373 exists. The
  +2623 at 0df8ccab matches 6fdd31b3's attribution. "No gate runs
  `test_target_part10_check.py`" is true, no `bin/ocelli.sh` arm names it.
- **F-310 entry.** Every test and probe name resolves. 0bd24461 carries the
  WORKFLOW.md change, so "AC16's separate commit was not met" is stated in
  the plan deviation section and is honest. The plan's other AC16 clause,
  `sync_agent_skills.py --check`, passes. Review passes 3 and 5 say 0
  defects and 0 smells. The capability record for tree e181baaf exists and
  matches the entry (linux, none, unavailable, profile `equipped`, four
  cases). The five LLD headers and README rows carry F-310. "Windows is
  refused by name until F-312" matches `bin/ocelli.sh:865`.
- **Ledgers.** CURRENT_SPRINT, SPRINT_TRACKER and BACKLOG agree on all 15 as
  done. Tracker actuals are "not measured".

## Not exercised

No browser or GPU gate. AC14 was read, not run. The target frontend was not
read, so whether it encodes `item`, `index` and `subject` is not known, and
D1 stands on the script's own claim and on the crash. The CHANGELOG lines for
F-300 to F-306 and F-313 to F-318 were checked in pass 1 and only re-read here.
