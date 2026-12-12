# S52 completion metadata, review pass 3

Reviewer: independent, non-author. Change: the staged completion set against
HEAD 6fdd31b3 (`git diff --cached`), 35 files, completing F-299, F-300 to
F-306, F-310 and F-313 to F-318. Nothing in the canonical worktree or the
index was written. Mutations and probes ran on copies under
`review-S52-completion-p3/` in the session scratchpad.

**S52 completion metadata pass 3: 1 defect, 2 smells, 1 nitpick**

## Pass 2 findings, each re-checked

- **D1 fixed for the path segments.** `routes` passes every segment of all
  four routes through `component` and `fetch` catches `ValueError`
  (`scripts/target_part10_check.py:130`). The docstring's account of the
  frontend matches `dicom-tools/frontend/src/pages/AssuranceRefinement.tsx`
  on `feature/operator-workspace`, read only: `BASE` encodes the candidate id
  with `encodeURIComponent` (`:218`), `fileUrl` and `seriesFileUrl`
  interpolate `item`, `subject` and `index` raw (`:221`, `:230`) and append
  `frame=`. The backend route list in `tests/viewer/test_permissions.py`
  matches the four route shapes. Hostile segments probed on every route
  against a local recording server: `a/b`, `q?x`, `#h`, `é中`, `..`, the
  empty string, `\n`, `\r\nX: y`, `%2F`, ` ;` and NUL. Each was sent
  percent-encoded (`%2F`, `%3F`, `%23`, UTF-8 bytes, `%0A`, `%0D%0A`,
  `%252F`, `%00`), no crash, and no identifier on stdout or stderr. `..`
  and the empty segment are sent as `..` and `//`, as `encodeURIComponent`
  would send them, which is the frontend's own behaviour and leaks nothing.
  Mutation: leaving `subject`, `index` unencoded on the series route turned
  `test_every_assurance_segment_is_encoded_and_none_reaches_output` red
  (errors=1 of 11). But see D1 below, the `--base` half is still open.
- **S1 fixed.** `import pydicom` is at module top (`:56`), the usage names
  `.venv/bin/python`, as does AS_BUILT `:9304`. `.venv/bin/python -m
  unittest scripts/tests/test_target_part10_check.py` ran 11 of 11.
- **S2 fixed.** AS_BUILT `:9241-9246` drops the three counts, keeps the
  author's mutations as "each went red", and cites pass 2 for "one
  `FETCH_CODES` mutation and four AC16 script mutations". Pass 2's "What was
  checked" says exactly that.
- **S3 fixed in CURRENT_SPRINT.** `CURRENT_SPRINT.md:73-100` lists F-310
  AC2, AC5, AC10, F-299 AC16, F-301 AC24 and AC25, F-304 AC16 and AC17,
  F-305 AC6 and F-314 AC12. Each agrees with its AS_BUILT entry (`:8158-8165`,
  `:8400-8404`, `:8476-8479`, `:8713-8715`, `:9160-9165`) and its plan row.
  No further open S52 row found: F-300 AC20 and F-303 AC15 were closed by the
  operator's re-baseline ruling and 6fdd31b3, and F-300 AC18 and F-299 AC14
  are Linux development rows whose Mac rerun is the sprint verification's,
  not an acceptance row. See S1 below for the BACKLOG half.
- **N1 fixed.** `docs/lld/README.md:45` carries F-306, matching
  `migration.md:3`.
- **N2 partly fixed.** "LLD updated" now names TypeScript packaging and the
  plan's LLD impact adds it. See N1 below.
- **N3** carried to the sprint review as the lead stated.

## Defects

**D1. A `--base` without a scheme still crashes the AC16 script with a traceback that prints the accession, series and SOP.**
- Where: `scripts/target_part10_check.py:119`. `urllib.request.Request(url,
  method="GET")` is built before the `try`, and its constructor raises
  `ValueError("unknown url type: %r" % full_url)` for a URL with no scheme.
  The comment at `:131-132` says a malformed URL is "never a traceback that
  would print it", which is true only for errors raised inside `open`.
- Trigger: the operator types `--base localhost`, `--base http//127.0.0.1:8000`
  or an empty `--base`, with `--study ACC-7731 1.2.840.99 1.2.840.100`.
- Expected: `not observed (unreachable)` per route, exit 1, no identifier.
- Actual: `ValueError: unknown url type:
  'localhost/files/ACC-7731/1.2.840.99/1.2.840.100.dcm?view=orig'` on
  stderr, the script stops after printing nothing. Observed with
  `.venv/bin/python` for all three bases. (`127.0.0.1:8000` without a scheme
  happens to parse `127.0.0.1` as a scheme and is caught inside `open`,
  clean.) `http://[::1` also crashes in the constructor, without identifiers
  in the message.
- Contract: F-299 AC16, "prints only the two booleans per route", and the
  docstring's "no URL, no identifier". Same class as pass 2 D1, a second
  raise site the fix did not cover.
- Fix: build the `Request` inside the `try`, or validate `--base` once in
  `main` with `urllib.parse.urlsplit` (scheme `http` or `https`, a netloc)
  and refuse it by name without echoing a path.
- Smallest regression: `main(["--base", "localhost", "--study", "s 1", "s 2",
  "s 3"])` under `redirect_stderr` returns 1 without raising, and neither
  stream contains `s 1`.

## Smells

**S1. The BACKLOG rows of F-305 and F-314 carry no "Owed at done", while CURRENT_SPRINT now names F-305 AC6 and F-314 AC12 as open rows owned by the operator.**
- Where: `docs/sprints/BACKLOG.md:485` and `:492`, against
  `docs/sprints/CURRENT_SPRINT.md:94-97`.
- F-299, F-301, F-304 and F-310's rows say "Owed at done" (pass 1 S4 added
  two of them for the same reason). CURRENT_SPRINT is rewritten when S53
  opens, so the BACKLOG row is the durable place the owed row survives, and
  for these two stories it says only `done`.
- Fix: append "Owed at done: AC6, the drag offset at ratio 2, to the
  operator from the equipped Mac batch" to F-305, and "Owed at done: AC12,
  unavailable until the corpus holds an XA or RF row, owner the operator" to
  F-314.

**S2. The F-299 AS_BUILT entry says "ten tests" for the AC16 script, and the file holds eleven.**
- Where: `docs/sprints/AS_BUILT.md:9239-9240`. `grep -c "def test_"
  scripts/tests/test_target_part10_check.py` and the unittest run both say
  11, the twelfth being pass 2 D1's regression test.
- A count beside the file that holds it went stale in the round that added
  the test, the shape CLAUDE.md keeps correcting.
- Fix: "eleven tests", or drop the count. If D1 above adds a test, recount.

## Nitpicks

**N1.** F-299 AS_BUILT "Crates / packages modified" (`:9213-9214`, "the
DICOMweb, DICOM ingest and public API LLDs") and "Deviations from the design
plan" (`:9298-9300`, "drop the `errors.md` change and add
`dicom-ingest.md`") still omit `typescript-packaging.md`, which "LLD updated"
and the staged plan now name.

## What was checked and held

- **Commands.** Root `npm test`: 96 files, 2581 tests, exit 0. `npx tsc
  --build --force` exit 0. `npm run lint` exit 0. `prose_check.py --staged`
  OK over 24 files. `backlog_check.py` OK, 341 F-IDs, 256 done.
  `gen_sprint_plan.py --check` OK, 300 planned. `deviation_check.py` OK, 39
  deviations. `guard_census.py` OK, 2103 refusals, 0 watched by nothing.
- **graph.rs comment.** Against the pinned `wgpu-types-30.0.1/src/limits.rs`:
  `Limits::default` has 16 sampled textures per stage and 64 KiB uniform
  binding (`:432`, `:440`), `downlevel_webgl2_defaults` 16 KiB (`:563`). The
  new wording is right, the old "WebGPU's 16 KiB minimum" was wrong.
- **serve.rs.** Rewrap only, no token changed.
- **Migration README row, CURRENT_SPRINT open rows, plan LLD impact.** As
  above.

## Not exercised

No browser or GPU gate. The target was not run, only its frontend and route
list read. The CHANGELOG lines for F-300 to F-306 and F-313 to F-318 were
checked in pass 1 and not re-read line by line here.
