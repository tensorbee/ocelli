# F-202 slice S, pass 1, the decode size record accept path (AC11)

- Branch `work/f-202-glm-s49`, worktree `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`
- HEAD `372553f0`, reviewed as `git diff HEAD~1`
- `git write-tree` = `26194d11c4cbfac4a789618ea35eb33a4524189d` (same before and after the review)
- Scoped clean-tree check: `git diff HEAD~1 --name-only | xargs git status --short --` empty before and after. `git status --short` identical before and after.
- Mutations ran on a full rsync copy under `rev-f202S/copy`, never in the worktree. The real `scripts/pin_and_size_check.py` was compared with `cmp` against the pristine copy after the run. `--accept-decode-size` and `accept_decode_size()` ran only against the copy's record.

## Commands and exits

| Command | Exit | Result |
|---|---|---|
| `python3 -B -m unittest discover -s scripts/tests -p test_pin_and_size_check.py` | 0 | Ran 82, OK |
| `python3 scripts/pin_and_size_check.py` | 0 | OK pins |
| `bin/ocelli.sh gate pins` | 0 | ALL GREEN |
| `bin/ocelli.sh gate prose` | 0 | 2003 files clean |
| `bin/ocelli.sh gate guards` | 0 | 611 refusal probes red for their reason, 46 accept, 163 controls green, 286.6s |
| `bin/ocelli.sh wasm-decode` in the copy, `CARGO_TARGET_DIR` in scratch | 0 | `pkg-decode/ocelli_wasm_bg.wasm` 2,410,896 bytes |
| `accept_decode_size("review probe")` in the copy | refused | "Nothing moved to re-baseline", record byte-identical |
| `check_decode_size()` in the copy on that build | refused | "decode size record carries no gzip figure" |

## Findings

### H1, High. The integration accept the slice relies on is refused, and nothing can then turn gate wasm green

- `scripts/pin_and_size_check.py:719` (no-op refusal) with `:656` (missing gzip refusal).
- Trigger: the F-202 branch changes no decode-module Rust (only a comment in `crates/ocelli-wasm/Cargo.toml`), so `bin/ocelli.sh wasm-decode` rebuilds a 2,410,896 byte module, exactly the recorded `bytes`. Measured in the copy.
- Expected: the one integration accept writes the raw and gzip figures, as the commit message and AC11 ("re-measured and re-baselined once ... raw and gzip") require.
- Actual: the accept refuses the no-op, and the gate refuses the record for its missing gzip figure. The only way out is a hand edit of the record, which is the silent budget edit AC11 forbids.
- AC11 says both "refuses an accept whose built module still matches the recorded bytes" and "re-baselined once ... raw and gzip". On this tree the two contradict, so this needs a lead ruling, not only a code fix. A natural reading: a record with no level 9 gzip figure is incomplete rather than unmoved, so the no-op refusal applies only when the record already carries `gzip_bytes` at `gzip_level` 9.
- Smallest regression: a `DecodeSize` test whose record lacks `gzip_bytes` and whose `bytes` equal the built module, asserting the accept writes the measured gzip figure.

### M1, Medium. A gate that silently rewrites the decode record is not caught

- `scripts/tests/test_pin_and_size_check.py:482` (`gate()` helper).
- Trigger: mutation M1 makes `check_decode_size` write `bytes=size` back to the record after judging it. All 82 tests pass.
- Expected: "a silent budget edit" is in AC11's wrong-implementation column, so some test must go red.
- Smallest regression: in `gate()`, read the record bytes before `check_decode_size()` and assert them unchanged after.

### M2, Medium. A widened ceiling multiplier survives on both ceilings, and so does an off-by-one at the boundary

- `scripts/pin_and_size_check.py:637` (raw) and `:670` (gzip), `:674` (`>`).
- Trigger: M3 (`1 + 2 * tolerance` on gzip), M4 (same on raw) and M20 (`>=` for `>`) all survive. The over-ceiling tests use half the figure, so any multiplier below 2 passes them.
- Expected: AC11 names "a widened tolerance". The record field and the `TOLERANCE` constant are pinned (M2, M22, M23 killed), but the arithmetic is not.
- Smallest regression: boundary tests per ceiling: a built figure of `int(recorded * 1.05)` passes and one byte more is refused.

### M3, Medium. `DecodeSize` does not isolate the render, video and mpeg2 budgets, so a regression writes the repository's render budget

- `scripts/tests/test_pin_and_size_check.py:474` patches only `ROOT`, `DECODE_PKG` and `DECODE_BUDGET`.
- Trigger: M13 (accept also writes `BUDGET`). `DecodeSize` stayed green, its "render unchanged" assertion reads a fixture file nobody writes, and the run overwrote the copy's real `ci/wasm-size-budget.json` with a decode record. Only `WasmPaths.test_decode_accept_writes_only_its_own_record_when_clean` killed it.
- Expected: a unit run never writes a tracked record, and the render-unchanged check in `DecodeSize` can fail.
- Smallest regression: patch `BUDGET`, `VIDEO_BUDGET` and `MPEG2_BUDGET` into the fixture directory, with the existing render assertion then aimed at the patched path.

### M4, Medium. D8's catalogue probes are absent, and the census count was moved instead

- `scripts/guards/catalogue.py:10677` (the `pins` guard) and `ci/guard-probe-budget.json` (`entry_sites.pins` 104 to 108).
- Plan D8: "The pins entry gains a probe per new `pin_and_size_check.py` refusal, and the `refuses=` text of the `pins` and `decode-graph` entries is updated." Plan line 2709 to 2711 names four: gzip over its ceiling, a missing gzip field, a no-op accept, a missing decode export. The level refusal and the missing `--cause` refusal are two more.
- Actual: no `pins.decode-gzip-*` or accept probe, `refuses=` still lists only the raw decode ceiling and tolerance. `gate guards` is green because `entry_sites` is a count and was re-recorded, and the `uncovered` bucket stays 0 because the file is claimed with `"*"`. So a green gate does not show these refusals are probed.
- Smallest regression: one `Probe` per new refusal with its declared message fragment, plus the `refuses=` text.

### L1, Low. `GZIP_LEVEL` is not a declared constant in the ratchet

- `scripts/pin_and_size_check.py:260`, compare `scripts/guards/catalogue.py:20232` (`TOLERANCE`, `tunable=True`).
- Lowering it changes what every gzip figure means. The unit tests would catch it (M8 killed), but the constant census would not put it in front of a reviewer.

### L2, Low. The chain is close to the render shape but not the same, and the docstring is wrong on the chained path

- `scripts/pin_and_size_check.py:694` and `:742` to `:756`.
- The render chain entries carry `story`, `from`, `to`, `delta`, `delta_fraction`, `cause`, `previous` (and free-text fields). Decode entries have no `story`. On the first accept the whole outgoing record (`bytes`, `tolerance`, `note`) nests as `previous`, which is a record and not an entry. On later accepts the outgoing record's `note`, `gzip_bytes` and `artifact_sha256` are dropped, and only its `rebaselined` entry is kept. So "the outgoing certification nests under its previous" is true only for the first accept.
- `ci/wasm-size-budget.json` is byte-identical to HEAD~1 (`git diff HEAD~1 -- ci/wasm-size-budget.json` empty).

### L3, Low. `entry_sites.licences` 123 to 132 is not this slice's change

- `ci/guard-probe-budget.json:341`. This diff does not touch `scripts/licence_check.py`, so the nine sites came from slice L. The repair is needed for `gate guards` to be green, but the commit message does not mention it. Also, the concurrent licence edits will move this number again.

### L4, Low. The commit message says the path "refuses stale or no-op accepts"

- The code correctly never refuses a stale record, because staleness is what makes an accept legitimate. The message states the opposite of AC11 for the stale half.

### L5, Low. The note doubles the full stop when the cause ends in one

- `scripts/pin_and_size_check.py:733`, `"Cause: " + cause + ". "`. The test fixture's cause produced `rows.. The gzip`.

### L6, Low. `pins.decode-size-ceiling` cannot tell which ceiling went red

- `scripts/guards/catalogue.py:10921` expects `"decode wasm module is"`, which both the raw and the gzip refusal start with.

### Info

- Python's level 9 gzip of the real module is 1,032,595 bytes, equal to `gzip -9 -n`. The old note's 1,032,615 is `gzip -9` with the filename header. Consistent, but the figures differ by 20 bytes if anyone compares them.
- `--accept-decode-size` alone needs the render `pkg` built too, because the F-281 path scan runs first and refuses a missing `pkg`.
- `guard_probe.py` control change: justified and minimal. Without a level 9 gzip figure in the planted record, every `pins` control would go red on the new missing-gzip refusal. The figure is computed from the planted bytes, not copied.

## Question 2, the gate on the real tree

Confirmed: with the real record and a real 2,410,896 byte build, `check_decode_size` refuses "no gzip figure", so `gate wasm` is red until the record gains one. The gate applies the raw and gzip ceilings, each recorded figure times 1 + TOLERANCE, and refuses a stale record nowhere (M11 killed). Refusing a missing gzip field is in the plan (line 2711), so the red gate alone is as specified. The defect is H1: on this tree the accept that should clear it refuses.

## Mutation table

| # | Mutation | Result | Killed by |
|---|---|---|---|
| M1 | gate rewrites the decode record after judging | SURVIVED | none |
| M2 | accept writes tolerance 0.1 | killed | accept record tests |
| M3 | gzip ceiling `1 + 2 * tolerance` | SURVIVED | none |
| M4 | raw ceiling `1 + 2 * tolerance` | SURVIVED | none |
| M5 | accept copies previous gzip figure | killed | accept record tests |
| M6 | accept measures at level 6 | killed | accept record tests |
| M7 | gate measures at level 6 | killed | within-tolerance, stale tests |
| M8 | `GZIP_LEVEL = 6` | killed | accept and gate tests |
| M9 | gate uses recorded gzip as built | killed | gzip over ceiling |
| M10 | hard no-tolerance gzip ceiling | killed | within-tolerance test |
| M11 | gate refuses a stale record | killed | stale and raw ceiling tests |
| M12 | no-op refusal removed | killed | both no-op tests |
| M13 | accept also writes the render budget | killed, only via `WasmPaths` | `DecodeSize` vacuous, see M3 finding |
| M14 | accept skips the export check | killed | render feature set, missing export |
| M15 | gate passes a missing gzip figure | killed | missing gzip test |
| M16 | gate ignores gzip level | killed | level subtests |
| M17 | main drops the `--cause` requirement | killed | cause test |
| M18 | accept bypasses the pre-write path scan | killed | leaking package test |
| M19 | chain always nests the whole record | killed | chained-entry test |
| M20 | gzip `>=` for `>` | SURVIVED | none |
| M21 | no-op compares sha, not bytes | killed | both no-op tests |
| M22 | `TOLERANCE = 0.10` | killed | several |
| M23 | gate ignores the record tolerance field | killed | widened tolerance test |

The real script `cmp` equal to the pristine copy after every run.

## Counts

1 High, 4 Medium, 6 Low, 3 Info. 23 mutations, 19 killed, 4 survived (M1, M3, M4, M20).

## Verdict

Not clean. H1 blocks the slice's own integration plan and needs a ruling on AC11's no-op clause. M1 to M4 are test and catalogue gaps against AC11's wrong-implementation column and plan D8.
