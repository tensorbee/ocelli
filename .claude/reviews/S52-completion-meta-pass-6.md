# S52 completion metadata, review pass 6

Reviewer: independent, non-author. Change: the staged completion set
(`git diff --cached`), with the delta since pass 5 being the restructured
`scripts/target_part10_check.py`, its 22 tests, and the F-299 AS_BUILT test
count. Nothing in the canonical worktree or the index was written. Probes and
mutations ran on copies under `review-S52-completion-p6/` in the session
scratchpad.

**S52 completion metadata pass 6: 0 defects, 0 smells, 1 nitpick**

## Pass 5 findings, re-checked

- Warnings and logger leak: closed. `quiet_pydicom` ignores warnings and
  disables the `pydicom` logger around the whole read
  (`scripts/target_part10_check.py:199-210`), and `check` runs under stdout
  and stderr sinks (`:317-318`). A non-UID Transfer Syntax gives `unknown`
  with nothing quoted.
- Body that does not parse reported `true`: closed for the cases pass 5
  named. A native Pixel Data cut 1 or 2 bytes short is `unknown` through
  `cut_short`, two pixel elements and no pixel element are `unknown`.
- Invalid UTF-8 argv: refused with the fixed `NOT_TEXT` line (`:355-361`).
- AS_BUILT says twenty-two tests, and the run is 22.

## (1) Leak and host

- Every stdout line goes through `say`, whose vocabulary is labels plus a
  closed set of outcomes, the verdicts, fixed usage lines and a `HELP` built
  from the parser alone. Turning the check off in a copy makes
  `test_a_line_outside_the_vocabulary_is_withheld` red.
- `direct_opener` holds no ProxyHandler, no redirect handler and no
  file, FTP or data handler. The cookie is an unredirected header. Adding
  `HTTPRedirectHandler` in a copy makes `test_a_redirect_is_not_followed` red.
- `main` catches `BaseException` outside the sinks and prints one fixed line.
  No path found that prints a URL, identifier, cookie or body byte.
- `component` leaves `.` unencoded as `encodeURIComponent` does, so a `..`
  segment reaches the operator's own server literally. Same host, not a leak.

## (2) False true/true, weighed hardest

Probed `is_part10` then `no_float_pixel_data` directly:

| Body | Result |
|------|--------|
| HTML with `DICM` at 128 | dicm true, unknown |
| Pixel Data only inside a sequence | unknown |
| Float, Double Float | false |
| Float plus Pixel Data | unknown |
| Pixel Data top level, Float inside a sequence | true, correct |
| Transfer Syntax not a UID | unknown |
| Native EVRLE, Implicit, Big Endian, cut 1 to 100 bytes or halved | unknown |
| Encapsulated JPEG, JPEG 2000, RLE, cut 7 or more bytes | unknown |
| Encapsulated, cut 1 to 4 bytes | true, see N1 |
| Deflated, cut 1 byte | true, see N1 |
| Any file plus 3 trailing junk bytes | true, see N1 |

A real server truncation does not reach the parser in any case, since
`response.read()` raises `IncompleteRead` on a short Content-Length or chunked
body and `fetch` reports `unreachable`.

## (3) Real files not wrongly refused

All 147 corpus files from `corpus/manifest.tsv` (read-only) come back
`dicm_at_128=true no_float_pixel_data=true`, covering 25 transfer syntaxes:
Implicit, Explicit LE and BE, Deflated, RLE, JPEG Baseline, Extended and
Lossless, JPEG-LS, JPEG 2000, HTJ2K, JPEG XL, MPEG and HEVC video, and the
multiframe rows. The strict parse refuses no well-formed file in the corpus.

## (4) Readability

One writer, one opener, one parse function with three named rules mirrored
in the module docstring, and comments at each catch-all saying why. An
operator can read it top to bottom in one sitting.

## Mutations, each in a scratch copy

| Mutation | Red test |
|----------|----------|
| `cut_short` always false | `bodies_that_do_not_parse_are_unknown`, cut 1 and cut 2 |
| `say` accepts every line | `a_line_outside_the_vocabulary_is_withheld` |
| `HTTPRedirectHandler` added | `a_redirect_is_not_followed` |
| Transfer Syntax check removed | `a_transfer_syntax_that_is_not_a_uid_is_unknown_and_unquoted` |
| `len(present) != 1` relaxed to `< 1` | `bodies_that_do_not_parse_are_unknown`, two pixel elements |
| verdict accepts `unknown` | six subtests of `bodies_that_do_not_parse_are_unknown` |

## Nitpicks

- N1. `scripts/target_part10_check.py:22-24` says parsed means no top-level
  element was cut short, but three bodies that are not byte-exact Part 10
  still read `true`: encapsulated Pixel Data missing 1 to 4 bytes of its
  Sequence Delimitation Item's length, a deflated body missing its last byte,
  and any body with under 8 trailing junk bytes. In each the Pixel Data value
  pydicom reads is complete (the deflated case was compared equal to the
  untruncated read), so both AC16 facts still hold and no false close
  follows. Not blocking. A docstring clause naming trailing bytes and the
  delimiter as outside the rule would make the claim exact.

## Commands

`.venv/bin/python -m unittest scripts/tests/test_target_part10_check.py`:
22 tests, OK. `python3 scripts/prose_check.py --staged`: OK over 27 files.
pydicom 3.0.2.

## Not exercised

An HTTPS base, macOS proxy discovery, the browser and GPU gates, the corpus
gate, and Ocelli's own `stage_part10` against the N1 bodies.
