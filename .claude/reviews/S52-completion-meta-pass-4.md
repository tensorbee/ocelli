# S52 completion metadata, review pass 4

Reviewer: independent, non-author. Change: the staged completion set against
HEAD 6fdd31b3 (`git diff --cached`), 36 files, completing F-299, F-300 to
F-306, F-310 and F-313 to F-318. Nothing in the canonical worktree or the
index was written. Mutations and probes ran on copies under
`review-S52-completion-p4/` in the session scratchpad.

**S52 completion metadata pass 4: 1 defect, 0 smells, 0 nitpicks**

## Pass 3 findings, each re-checked

- **D1 fixed for the scheme-less base.** `fetch` builds the `Request` inside
  the `try` (`scripts/target_part10_check.py:121-125`). The unittest run is
  12 tests, OK. Mutation: moving the `Request` line back above the `try` in a
  scratch copy turns
  `test_a_base_without_a_scheme_is_not_observed_and_prints_nothing` red
  (ERROR), the other eleven stay green. So the test bites.
- **S1 fixed.** BACKLOG F-305 carries "Owed at done: AC6, the overlay's drag
  offset at ratio 2, to the operator from the equipped Mac batch" and F-314
  "Owed at done: AC12, an oracle comparison on an XA row, unavailable until
  the corpus holds an XA or RF row, owner the operator". Both match
  CURRENT_SPRINT's "Open rows owned by the operator".
- **S2 fixed.** AS_BUILT F-299 says "twelve tests", and the file holds 12
  `def test_` and the run reports 12.
- **N1 fixed.** "Crates / packages modified" names "TypeScript packaging"
  among the LLDs, and the amendment sentence adds `typescript-packaging.md`.

## Defects

**D1. `http.client.InvalidURL` is not a `ValueError`, so a base with a space or a control character in its path escapes `fetch` as a traceback that prints the identifiers.**
- Where: `scripts/target_part10_check.py:132-134`. The comment says
  "ValueError covers http.client.InvalidURL". On this host's Python 3.12.3
  `InvalidURL.__mro__` is `InvalidURL, HTTPException, Exception`, with no
  `ValueError`.
- Trigger: `--base 'http://127.0.0.1:8000/a b' --study SECRETID b c`. Output
  ends `http.client.InvalidURL: URL can't contain control characters.
  '/a b/files/SECRETID/b/c.dcm?view=orig' (found at least ' ')`. A newline
  in the base's path does the same. `http://exa mple`, `http://\x01x` and
  `http://host:badport` also traceback, printing only the host or port.
- Expected: "not observed (unreachable)" per route, exit 1, no identifier.
  Actual: uncaught traceback carrying the accession, series and SOP.
- Contract: F-299 AC16 and the docstring, "prints two booleans per route and
  nothing else from the file: no URL, no identifier". Third raise site of
  the class pass 2 D1 and pass 3 D1 found.
- Fix: catch `http.client.HTTPException` beside `URLError`, `OSError` and
  `ValueError`, and correct the comment. Or validate `--base` once in `main`
  (scheme http or https, a netloc, no whitespace or control character, a
  numeric port) and refuse it by name without echoing a path.
- Smallest regression: extend the scheme-less base test with
  `"http://127.0.0.1:1/a b"` and `"http://127.0.0.1:1:x"`, assert code 1 and
  no identifier on either stream.

## Probes that held

- Argparse errors (`--study` with two values, an unknown flag) exit 2 and
  print only usage and the flag name, no value.
- An empty `--study "" "" ""` prints `not observed (unreachable)` and exits 1.
- `http://[::1` (ValueError, now caught), `http://h:99999`, `http://h:-1`,
  `file:///etc`, `ftp://...`, a base whose path carries an identifier, and a
  base with a trailing space all print the plain lines.
- A cookie containing `\n` or `\r\nX: ...` against a live local server
  answering 200: `putheader` raises `ValueError`, caught, `not observed`, the
  cookie is never printed.
- A lone surrogate in a segment raises `UnicodeEncodeError` from `component`
  in `main`. The message gives positions only, no value, and argv cannot
  carry one on a UTF-8 locale, so not reported.

## Commands

Root `npm test`: 96 files, 2581 tests, exit 0. `npx tsc --build --force`
exit 0. `npm run lint` exit 0. `prose_check.py --staged` OK over 25 files.
`backlog_check.py` OK, 341 F-IDs, 256 done. `gen_sprint_plan.py --check` OK,
300 planned. `deviation_check.py` OK, 39 deviations. `guard_census.py`
exit 0.

## Ledgers

For all 15 stories (F-299, F-300 to F-306, F-310, F-313 to F-318), and also
F-298 and F-309: BACKLOG status `done` with sprint S52, CURRENT_SPRINT table
`done`, one SPRINT_TRACKER row each (`:297-313`), one AS_BUILT entry each
(`:7868-9174`). The owed rows agree across BACKLOG and CURRENT_SPRINT for
F-299 AC16, F-301 AC24 and AC25, F-304 AC16 and AC17, F-305 AC6, F-310 AC2,
AC5 and AC10, and F-314 AC12.

## Not exercised

No browser or GPU gate. The migration target was not run. The CHANGELOG and
LLD prose were checked in earlier passes and not re-read line by line here.
