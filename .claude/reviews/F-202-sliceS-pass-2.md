# F-202 slice S, pass 2, the decode size record accept path (AC11)

- Detached review checkout `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202-rev`, HEAD `0f0172b1`
- Reviewed `372553f0` plus the fix round `0f0172b1`, as `git diff 6c09ea46..0f0172b1 -- scripts ci docs` (the licence hunks there are slice L's `bb94b715` and are out of scope)
- `git write-tree` = `459317085b92eaaa770d47dddcd557c1bc6b277a` before and after the review
- `git status --short` before and after: only the pre-existing untracked `.venv`, `node_modules` and `tools/bench/node_modules`, plus this report
- Mutations ran in the review checkout, one at a time, each restored with `git checkout -- scripts ci` and the status checked clean after it. The worker worktree `f202` was not touched. The real `--accept-decode-size` was not run and no wasm was rebuilt.

## Commands and exits

| Command | Exit | Result |
|---|---|---|
| `python3 -B -m unittest scripts/tests/test_pin_and_size_check.py` | 0 | Ran 89, OK (82 at pass 1) |
| `python3 -B scripts/guard_probe.py --only <id>` for the five new probes and the retargeted `pins.decode-size-ceiling` | 0 each | each red for its declared reason, its control green |
| `python3 -B scripts/guard_census.py` | 0 | 1757 refusals in 103 files, all claimed, 740 probes, 0 watched by nothing |
| `bin/ocelli.sh gate guards` | 0 | 616 refusal probes red for their reason, 46 accept, 164 controls green, 243.9s, ALL GREEN |
| `python3 -B scripts/prose_check.py` | 0 | voice rules clean over 2004 files |
| `accept_decode_size()` in-process on a scratch copy of the real record, paths patched, a planted 2,410,896 byte module | 0 | completed the record, gate then green, a second accept refused as a no-op, real record `cmp` equal to HEAD |

## Pass 1 findings

| # | Status | Evidence |
|---|---|---|
| H1 | Closed | `scripts/pin_and_size_check.py:734` computes `incomplete` as no `gzip_bytes` or `gzip_level != GZIP_LEVEL`, and the no-op refusal at `:736` needs `not incomplete`. On a scratch copy of the real record (raw 2,410,896, no gzip figure) and a module of exactly those bytes, the gate refused "carries no gzip figure", the accept wrote `bytes` 2,410,896, the level 9 figure, `gzip_level` 9 and a `rebaselined` entry with `completion` and the whole outgoing record (`bytes`, `note`, `tolerance`) under `previous`, the gate then passed, and a second accept refused "Nothing moved". This is the lead ruling as written. Regression `test_accept_completes_an_incomplete_record_that_has_not_moved` covers both the missing figure and the level 6 figure. |
| M1 | Closed | `gate()` at `scripts/tests/test_pin_and_size_check.py:229` compares the record bytes before and after `check_decode_size()`. Mutations S15 and S16 below go red. |
| M2 | Closed | Four boundary tests, raw and gzip, at the ceiling and one byte over. S1 to S9 below all go red, including `>=` for `>` on both ceilings and a `+ 1` widening. |
| M3 | Closed | `fixture()` patches `BUDGET`, `VIDEO_BUDGET` and `MPEG2_BUDGET` into the fixture directory, and the accept test asserts all three byte-identical and the directory listing. S17 to S19 go red in `DecodeSize` itself as well as in `WasmPaths`. |
| M4 | Closed | Five probes added in `scripts/guards/catalogue.py`: `pins.decode-gzip-ceiling`, `pins.decode-gzip-absent`, `pins.decode-gzip-level`, `pins.decode-accept-noop`, `pins.decode-accept-cause-absent`, and the `pins` `refuses=` text now names all six new refusals. Each was confirmed red for its own reason by mutation P1 to P5 below. The runbook rows are regenerated. |
| L1 | Closed | `GZIP_LEVEL` is a `Constant` with `tunable=True` beside `TOLERANCE`, recorded in `ci/guard-probe-budget.json` with a digest, `constants_count` 57 to 58. |
| L2 | Closed | The `accept_decode_size` docstring now says the whole record nests only on the first accept, only the `rebaselined` entry nests later, and the decode entries carry no `story`. That matches the code and the H1 probe above. |
| L3 | Closed | The commit body names it: "The licences entry-site count moved with slice L." 132 to 134 follows `bb94b715`, and `gate guards` is green with it. |
| L4 | Open, N1 | See N1. |
| L5 | Closed | `cause_stop` at `:745`. `test_accept_does_not_double_the_full_stop_in_the_note` and mutation S20. |
| L6 | Closed for its stated scope, with N2 | The raw probe now expects `bytes, over the` and the gzip probe `bytes gzip at level`, so raw and gzip are told apart. P6 confirms the raw probe loses its fragment when the raw check is removed. The new fragment is shared with other modules, see N2. |

## Findings

### N1, nitpick. The fix round's body repeats the wording L4 flagged

- Commit `0f0172b1` body: "The decode size accept path refuses a stale accept and completes a record that lacks its gzip figure, which supersedes the wording of 372553f0."
- L4 said the code never refuses a stale record, because staleness is what makes an accept legitimate. The body that claims to supersede the old wording says "refuses a stale accept" again, while the function's own docstring says "Staleness is what makes an accept legitimate, so it is never refused here". What the code refuses is a no-op: a record that is complete and whose raw bytes are unmoved.
- Mitigation: AC11's own sentence "A stale record ... is refused only at accept time" carries the same ambiguity, so the body may be reading the AC literally. A published commit cannot be reworded without a rewrite. Fix it in the slice's completion commit body or the progress note: "refuses a no-op accept over a complete and unmoved record".

### N2, nitpick. `pins.decode-size-ceiling` now expects a fragment that is not specific to the decode module

- `scripts/guards/catalogue.py` probe `pins.decode-size-ceiling` expects `bytes, over the`. The same words end the render, video and mpeg2 raw refusals, at `scripts/pin_and_size_check.py:966`, `:1041` and `:1172`.
- Today it is sound, because the planted state keeps the render, video and mpeg2 modules at 1000 bytes. But pass 1's L6 traded one ambiguity (raw against gzip) for another (decode against render). A fragment specific to both, for example `byte baseline). Either reduce it or re-baseline the decode module`, would close both.

### N3, nitpick. The "only refusal" claims in the new probe states are false

- `_oversize_decode_gzip` says "the only refusal this state can produce is the gzip one", and the `pins.decode-gzip-absent` note says "the missing figure is the only refusal". Reproduced in a sandbox: all three new `--with-size` states also print `no .wasm found under crates/ocelli-wasm/pkg-mpeg2`, so the exit status is non-zero for that reason regardless. That is why mutations P1 to P3 report "got the exit status it wanted, but not at the declared refusal". The declared fragment is what proves the reason, so detection is intact.
- Inherited from `_healthy_decode_package`, whose docstring makes the same claim and plants no mpeg2 module. Either plant the mpeg2 module or drop the claim.

### N4, nitpick. The gzip boundary tests search with the implementation's expression and can error rather than fail

- `test_gate_passes_gzip_exactly_at_its_ceiling` and its one-byte-over sibling find `recorded` with `next(r ... if int(r * (1 + 0.05)) == built)`. The comment calls it a hand computation, but it is the gate's own arithmetic re-run.
- `int(r * 1.05)` skips one ceiling value in every 21 (20, 41, 62 and so on). The fixture's level 9 figure is 942 on this host, which is not skipped. A different zlib build that lands `built` or `built - 1` on a skipped value raises `StopIteration`, an ERROR and not a meaningful red. A literal recorded figure with its hand-computed ceiling would be the CLAUDE.md shape.

## Mutation table, unit suite

| # | Mutation | Result | Killed by |
|---|---|---|---|
| S1 | raw ceiling `1 + 2 * tolerance` | killed | raw one byte over |
| S2 | raw ceiling `1 + 1.01 * tolerance` | killed | raw one byte over |
| S3 | raw `>=` for `>` | killed | raw exactly at ceiling |
| S4 | raw ceiling check removed | killed | raw over ceiling, raw one byte over |
| S5 | gzip ceiling `1 + 2 * tolerance` | killed | gzip one byte over |
| S6 | gzip ceiling `1 + 1.01 * tolerance` | killed | gzip one byte over |
| S7 | gzip `>=` for `>` | killed | gzip exactly at ceiling |
| S8 | gzip ceiling `+ 1` | killed | gzip one byte over |
| S9 | raw ceiling `+ 1` | killed | raw one byte over |
| S10 | incomplete guard always False | killed | both completion tests |
| S11 | incomplete guard drops the level half | killed | completion test, level subtest |
| S12 | incomplete guard drops the figure half | killed | both completion tests |
| S13 | incomplete guard always True | killed | both no-op tests |
| S14 | `completion` entry never written | killed | both completion tests |
| S15 | gate writes the record back with `bytes` set to the built size | killed | stale-record and raw-over gate tests |
| S16 | gate writes the record back re-indented | killed | nine gate tests |
| S17 | accept also writes `BUDGET` | killed | `DecodeSize` accept test and `WasmPaths` |
| S18 | accept also writes `VIDEO_BUDGET` | killed | `DecodeSize` accept test and `WasmPaths` |
| S19 | accept also writes `MPEG2_BUDGET` | killed | `DecodeSize` accept test and `WasmPaths` |
| S20 | the full stop doubled again | killed | full stop test |

## Mutation table, probes

| # | Mutation | Probe | Result |
|---|---|---|---|
| P1 | gzip ceiling check removed | `pins.decode-gzip-ceiling` | harness FAIL, fragment absent |
| P2 | missing gzip figure passes | `pins.decode-gzip-absent` | harness FAIL, fragment absent |
| P3 | level check removed | `pins.decode-gzip-level` | harness FAIL, fragment absent |
| P4 | no-op refusal removed | `pins.decode-accept-noop` | harness FAIL, exited 0 |
| P5 | `--cause` not required | `pins.decode-accept-cause-absent` | harness FAIL, fragment absent |
| P6 | raw decode ceiling removed | `pins.decode-size-ceiling` | harness FAIL, fragment absent |

The tree was restored and checked clean after every row of both tables.

## Info

- The real `ci/wasm-decode-size.json` still has no gzip figure, so `gate wasm` stays red until the one integration accept, which this round now lets complete. Every sandbox `--with-size` probe on the real record also prints "carries no gzip figure" until then, and the fragments keep that from mattering.
- The `pins.decode-accept-noop` control and the cause-absent control share one key, a legitimate accept over a stale planted record (`scripts/guard_probe.py`), which accounts for the one new control (163 to 164).

## Counts

F-202 slice S, pass 2: 0 defects, 0 smells, 4 nitpicks.

Pass 1's H1, M1 to M4, L1 to L3, L5 closed, L6 closed for its scope, L4 open as N1. 26 mutations, 26 killed.

## Verdict

Clean of defects and smells. The H1 ruling is implemented as written and proven on a copy of the real record. The four nitpicks do not block: N1 is a commit-body wording to correct in the completion commit, N2 to N4 are probe and test hygiene.
