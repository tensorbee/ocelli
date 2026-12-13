# S52 completion metadata, review pass 5

Reviewer: independent, non-author. Change: the staged completion set against
HEAD 6fdd31b3 (`git diff --cached`), 37 files, completing F-299, F-300 to
F-306, F-310 and F-313 to F-318. Nothing in the canonical worktree or the
index was written. Probes and the mutation ran on copies under
`review-S52-completion-p5/` in the session scratchpad.

**S52 completion metadata pass 5: 2 defects, 2 smells, 1 nitpick**

## Pass 4 finding, re-checked

- **D1 fixed.** `fetch` now maps every `Exception` other than `HTTPError` to
  `(None, None)` (`scripts/target_part10_check.py:130-137`). The unittest run
  is 12 tests, OK. Mutation: narrowing the clause back to
  `(urllib.error.URLError, OSError, ValueError)` in a scratch copy turns
  `test_a_base_without_a_scheme_is_not_observed_and_prints_nothing` red
  (ERROR), the other eleven stay green.
- **The catch-all hides no false close.** A programming error inside `fetch`
  or `no_float_pixel_data` can only yield "not observed" or `unknown`, both of
  which keep AC16 open, and `test_well_formed_files_on_every_route_pass`
  drives the real 200 path end to end, so such an error would turn that test
  red rather than pass silently.

## Whole-script trace, argv to output

- `fetch`: `response.read()` on a truncated body raises `IncompleteRead`, on a
  huge body `MemoryError`, on a stall `TimeoutError`, all caught. A 3xx goes
  through `_NoRedirect` to `HTTPError`, caught, printing the code only. A
  non-200 2xx returns its status. `file:` and `data:` bases return a response
  with `status` None and print `unreachable`.
- `is_part10`: a body under 132 bytes slices short and compares false, no
  raise.
- `observe`, `main`: no raise site of their own beyond `print` (a closed pipe
  gives `BrokenPipeError` with no value in it).
- Three paths still print or send what the docstring says they do not, D1, D2
  and S2 below, and one reports `true` for a body that does not parse, S1.

## Defects

### D1. The cookie and the identifiers go to any configured HTTP proxy

- Path: `scripts/target_part10_check.py:119`,
  `urllib.request.build_opener(_NoRedirect)`.
- Trigger: `http_proxy` set in the environment, as is common on a managed
  machine, or on macOS a system HTTP proxy, which `urllib` reads through
  `_scproxy` with no environment variable at all.
- Expected: the docstring, "the session cookie never travels to another URL"
  and "without the data leaving the operator's machine".
- Actual: `build_opener` installs the default `ProxyHandler`, and even with
  `--base http://127.0.0.1:8000` and no `no_proxy` the probe proxy received
  `GET http://127.0.0.1:8000/files/A/B/C.dcm?view=orig` with
  `Cookie: session=k3y-5ecret`, every route. The script printed
  `not observed (http 502)` and gave no sign the request left the host.
- Contract: F-299 AC16's prerequisite, the operator's data read on the
  operator's machine, and the script's own cookie promise.
- Fix: `build_opener(urllib.request.ProxyHandler({}), _NoRedirect)`.
- Smallest regression: start a second local server as the proxy, set
  `http_proxy` to it in the patched environment, run `main`, assert the proxy
  saw nothing and the target saw the request.

### D2. An argparse usage error echoes the identifiers

- Path: `scripts/target_part10_check.py:184`, `parser.parse_args(argv)`.
- Trigger: a mistyped flag or a fourth value, for example
  `--studyy ACC7731 1.2.3 1.2.4` or `--study ACC7731 1.2.3 1.2.4 extra9`.
- Expected: a refusal naming the problem without a value, as the docstring
  promises "no identifier" in the output.
- Actual: stderr carries
  `error: unrecognized arguments: --studyy ACC7731 1.2.3 1.2.4`, exit 2. Pass
  4 recorded argparse errors as printing "only usage and the flag name, no
  value", which holds for a short `nargs` but not for unrecognized
  arguments. Same class as passes 2 to 4's D1, a malformed input printing
  identifiers.
- Fix: a parser subclass whose `error` prints usage and a fixed message, or
  `parse_known_args` and a refusal that counts the extras without echoing
  them.
- Smallest regression: run `main` with an unknown flag carrying the test's
  `ACC` and `SOP` under `redirect_stderr`, catch `SystemExit`, assert code 2
  and neither identifier on either stream.

## Smells

### S1. A body that does not parse reports `no_float_pixel_data=true`

- Path: `scripts/target_part10_check.py:145-152`.
- Trigger: a 200 whose body is the preamble and `DICM` alone (132 bytes), or
  the test's `GOOD` cut 2 bytes short, cut before (7FE0,0010), or cut inside
  its header. pydicom reads each leniently without raising.
- Expected: the docstring, "`unknown` when the body ... does not parse,
  because a claim about an unreadable body is no claim".
- Actual: every one prints `dicm_at_128=true no_float_pixel_data=true`, and
  seven such routes exit 0, "AC16 observed on every route". AC16's column
  assumes well-formed target files, so this needs a malformed target to
  matter, hence a smell, but it is the one direction that closes the row
  falsely.
- Fix: return None unless `file_meta.TransferSyntaxUID` is present and the
  data set holds (7FE0,0010), the element `stage_part10` will draw.
- Smallest regression: the 132-byte body and `GOOD[:-2]` each print
  `no_float_pixel_data=unknown` and exit 1.

### S2. pydicom warnings copy bytes of the body to stderr

- Path: `scripts/target_part10_check.py:148`, `pydicom.dcmread`.
- Trigger: a Part 10 body whose (0002,0010) is not a valid UI, or whose
  (0008,0005) is an unknown term.
- Actual: stderr carries `UserWarning: Invalid value for VR UI:
  'SMITH^JOHN-TS'` or `Unknown encoding 'SMITH7731'`, the element's bytes
  verbatim. (0002,0003) with a bad value was not converted and did not leak.
- Expected: the docstring, "no byte of the body".
- Low likelihood, since those two elements rarely hold an identifier.
- Fix: wrap the read in `warnings.catch_warnings()` with
  `simplefilter("ignore")` and raise the `pydicom` logger's level for its
  duration.
- Smallest regression: serve a body whose Transfer Syntax UID is a
  distinctive non-UID string and assert it is absent from stderr.

## Nitpicks

- N1. A segment carrying invalid UTF-8 (`$'A\xff7731'`) reaches `component`
  as a lone surrogate and exits by `UnicodeEncodeError` traceback. The
  message gives the position only, no value. Pass 4 said argv cannot carry
  one on a UTF-8 locale, but `surrogateescape` lets it. Catching it in
  `main` as a usage refusal would close the last traceback.

## Commands

`.venv/bin/python -m unittest scripts/tests/test_target_part10_check.py`:
12 tests, OK. Root `npm test`: 96 files, 2581 tests, exit 0.
`prose_check.py --staged` OK over 26 files. `backlog_check.py` OK, 341
F-IDs, 256 done. `gen_sprint_plan.py --check` OK, 300 planned. tsc and lint
not re-run, no TypeScript changed since pass 4.

## Not exercised

Browser and GPU gates, the corpus gate, macOS `_scproxy` behaviour (inferred
from the `urllib` source path, the Linux probe used `http_proxy`), and an
HTTPS base.
