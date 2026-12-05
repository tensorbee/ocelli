# F-203 slice C1 pass 6 and slice C2a pass 4

Reviewed fix round 4 (c79d83c6) in the detached checkout `ocelli-wt/f203c-rev`
against `.claude/reviews/F-203-sliceC1-pass-5-and-C2a-pass-3.md`, the section
"Lead rulings after slice C2a review pass 2" of `.claude/plans/F-203-design.md`
and the coordinator's plan fix b8fe1308. I also read slices C1 and C2a whole,
`git diff 72c290f5..c79d83c6 -- crates scripts ci docs`. This is a review only
and nothing was fixed. Every mutation and every temporary probe test was
applied in place, run, and restored with `git checkout`. Every C1 probe run
went through `scripts/guard_probe.py`, which builds its own disposable sandbox,
or through the `WasmPaths` unit fixture. No `--accept` flag ran against the
real tree. `git status` shows only this file beside the untracked `.venv` and
`node_modules` that were already there.

## Part (a), slice C1 pass 6

### Pass 5 findings

**N1, closed for mpeg2, the same shape left on volume and video. See N1
below.** The commit adds `Probe.expect_absent`
(`scripts/guards/catalogue.py:134`) and a matching refusal in `run_probe`
(`scripts/guard_probe.py:376-384`). `pins.mpeg2-accept-bindings` declares
`expect_absent="re-baselined"` (`catalogue.py:11436`). Its builder now also
plants a healthy decode package, so the path scan is clean and the export gate
is the only thing between the refusal and the write. Measured:
- I reverted only the write gate at `scripts/pin_and_size_check.py:1444`, back
  to `if args.accept_mpeg2 and not path_problems:`. The probe went red as a
  HARNESS failure: "the output also contains 're-baselined' ... the side
  effect the probe exists to prevent happened beside the refusal". The unit
  test `test_mpeg2_accept_refuses_missing_bindings_without_writing_its_record`
  also went red.
- The clean tree passes, with control green.

**The outside-the-slice finding on `check_mpeg2_size`, closed.**
`check_mpeg2_size` computes `bindings` first (`pin_and_size_check.py:1182`)
and joins it onto all four early returns. I removed each `+ bindings` in turn:

| Mutation | Red |
|---|---|
| R1, no-.wasm return | `test_mpeg2_bindings_refusal_survives_a_missing_module`, and `pins.mpeg2-module-absent-bindings` red as "not at the declared refusal" |
| R2, absent-record return | `test_mpeg2_bindings_refusal_survives_a_missing_record` |
| R3, unmeasured return | `test_mpeg2_bindings_refusal_survives_an_unmeasured_record` |
| R4, tolerance return | `test_mpeg2_bindings_refusal_survives_a_wrong_tolerance` |

The R1 test calls `check_mpeg2_size()` directly, so the path scan cannot
supply the sentence. It asserts exactly two problems. The other three go
through `main --with-size`, and there the path scan already demands the d.ts.
They still go red under their mutation, though, so each one is pinned.

### Defect

None.

### Smell

**S1. `scripts/guard_probe.py:376-384`. The new `expect_absent` refusal is watched by nothing, so deleting it quietly brings back the pass 5 N1 hole.**
- **What changed.** The commit adds a harness refusal and lists it in the
  `probe-runner` entry's `refuses` text (`catalogue.py:18263-18266`). The
  census now counts 1777 refusals, one more than pass 5, and the new site is
  claimed at entry level by `probe-runner`'s `claims=("*",)`.
- **What watches it.** `probe-runner` has two probes, `self-test` and
  `a-guard-that-refuses-nothing`. `SELF_TEST_PROPERTIES`
  (`guard_probe.py:400-411`) still lists ten properties, and none of them
  plants a probe whose red output carries its `expect_absent` sentence.
- **Failure scenario, measured.** I changed line 376 to
  `if False and probe.expect_absent and ...`. Both `probe-runner` probes
  stayed green and `--self-test` still printed 10 properties. The census still
  read 0 watched by nothing. Then I also reverted the mpeg2 write gate. With
  both changes, `pins.mpeg2-accept-bindings` reported "red for its declared
  reason" while the record was rewritten. That is exactly the state pass 5 N1
  described, and no harness check stops it.
- **Fix.** Add an eleventh self-test property. It runs a probe that declares
  `expect_absent` against a fake guard that exits 1 and prints both the
  expected sentence and the absent one, and it requires `run_probe` to return
  "fail".

### Nitpicks

**N1. `scripts/guards/catalogue.py:11384-11401`. `pins.volume-accept-bindings` and `pins.video-accept-bindings` still cannot see the write.**
- **Measured.** I reverted the volume write gate (`pin_and_size_check.py:1446`)
  and then the video gate (`:1442`). Both probes still reported OK, red for
  their declared reason. The unit tests did catch both:
  - Volume: `test_volume_accept_refuses_leaking_bindings_without_writing_its_record`
    and `test_volume_accept_names_a_leak_once_with_size` went red.
  - Video: `test_video_accept_refuses_missing_bindings_without_writing_its_record`
    went red.
- **The one-line fix works.** As a trial I added
  `expect_absent="re-baselined"` to both probes. Each went red as a HARNESS
  failure with its gate reverted and stayed green on the clean tree. Their
  sandboxes already have a clean path scan, so neither needs the mpeg2
  probe's extra decode package.
- **Why the notes matter.** Both notes claim the write is skipped. The
  volume note says "the record's artifact_sha256 never certifies a module
  whose bindings carry the render-only export", and the video note says "the
  write is skipped when the bindings check refuses". The probes do not
  measure that.
- **Severity.** You asked whether leaving these out is a smell. I rate it a
  nitpick, the same as pass 5 N1. The write is pinned by unit tests that run
  in the same `guards` gate, so no write can regress unseen. The cost is that
  the probe and its note overstate what the probe sees. The mechanism now
  exists, so either add the field or say in each note that the unit test
  pins the write.

**N2. `scripts/pin_and_size_check.py:1216`. The success path recomputes the bindings instead of using `bindings`.**
- `check_mpeg2_size` computes `bindings` at `:1182`, then ends with
  `problems.extend(check_video_exports(MPEG2_PKG, "mpeg2", MPEG2_EXPORTS))`.
  That reads the d.ts and js a second time.
- `check_volume_size` (`:746`) and `check_video_size` (`:1029`) both end with
  `problems.extend(bindings)`.
- The answer is the same today. The two copies could drift if one call's
  arguments change, so use `problems.extend(bindings)`.

## Part (b), slice C2a pass 4

### Pass 3 findings

**D1, closed.** `evict_for` (`crates/ocelli-wasm/src/volume.rs:636-687`) now
works in three steps:
1. It collects the filtered candidates and stable-sorts them by `last_used`.
2. It sums them until `resident - freed + needed <= budget`.
3. If even all of them free too little, it returns `ResidencyExceeded` with
   `bytes = resident + needed` before touching the table or the ring.
   Otherwise it truncates to the chosen prefix, removes those positions
   highest first, and pushes one evicted event each.

Nothing fallible runs after `evict_for` in `construct` (`:511-523`), and a
refused construct changes no residency's `last_used`, so "resident state
untouched" holds.

- **The review's case.** The committed test
  `a_construct_whose_evictable_residencies_free_too_little_refuses_without_evicting`
  (`:2749`) is exactly that case:
  - Budget 30. Viewport 1 holds series 80 (8 bytes) and viewport 2 holds
    series 81 (16 bytes). Viewport 1 then constructs series 82 (16 bytes).
  - The answer is 0.
  - The ring carries one event, kind refused, viewport 1, code 22.
  - `residency_holds(80)` is `(own_id, [1])` and `residency_holds(81)` is
    `(other_id, [2])`.
  - The staged set stays at 2.
- **Mutation back to one at a time.** I spliced 6f3597bd's `evict_for` body
  over the new one. Only that test went red: "only the refused event, never an
  evicted event first", left 2, right 1. The other 98 tests passed.
- **Earlier behaviours.** Each mutation was restored after its run.

  | Mutation | Red in the committed suite |
  |---|---|
  | MA, hold filter always true | 3: the new test, `a_volume_other_cells_hold_survives_a_refused_over_budget_construct` (held volumes kept, which also covers the three-cell no-loop case) and `a_volume_only_the_constructing_viewport_holds_is_evicted_for_its_own_construct` (sole holder) |
  | MB, most recent first (`Reverse(last_used)`) | 3: `a_residency_held_by_nobody_is_evicted_first` (unheld first), `an_adopt_refreshes_the_recency_the_eviction_reads` and `a_third_series_exceeding_the_summed_budget_evicts_the_least_recently_used` (LRU order) |
  | MC, `break` removed, so every candidate is evicted | the same 3 as MB |
  | ME, `truncate` removed | the same 3 as MB |
  | MD, victims removed in ascending position | none, see S1 |

- **Comments.** All four comments the review named are now true of the code:
  - The module doc (`:37-42`) says eviction chooses its victims first and a
    refused construct evicts nothing.
  - The construct comment (`:507-510`) says "even all the evictable
    residencies together free too little".
  - The `evict_for` doc (`:614-635`) has the new paragraph. Its first
    paragraph's "evicting the least recently used first until ... fit"
    still describes the chosen prefix truly.
  - The `volume_construct` doc (`:1155-1161`) says the refused event is the
    only event a refusal lands.

**S1, closed by the coordinator in b8fe1308, and true of the code.**
- **`:611-614`.** The plan now says the resident volumes stay within
  `VOLUME_RESIDENCY_BYTES` and that the peak can reach about twice that.
  - `evict_for` either fits `resident + needed` under the budget or refuses.
  - The adopt path adds no bytes.
  - The constant is pinned by `BUDGET_IS_256_MIB` (`:1662`).
  - The new volume exists before eviction runs (`:502-512`), which is the
    reason the plan gives for the peak.
- **`:1035`.** The state-table row now says a later stage of a staged index
  replaces the slot. `stage` does exactly that: it finds the index and
  overwrites `*slot` (`:380-385`). The only remaining mention of code 1 is
  the retirement note at `:124`.
- **`:1446`.** The worker-path list now names "the replacement of a restaged
  index and `DuplicatePosition`" and "the residency budget pin test over the
  resident volumes". No sentence in the plan still claims the repeated-index
  refusal or a peak equal to the budget.

### Defect

None.

### Smell

**S1. `crates/ocelli-wasm/src/volume.rs:678-686`. No test evicts two residencies in one construct, so the new removal order is unpinned. Getting it wrong evicts the wrong residency and sends an evicted event naming one that is still resident.**
- **Why the order matters.** The one-at-a-time sweep re-scanned the table
  after every removal, so a position was always current. The new code
  removes positions it took before any removal, so it must remove them
  highest first. The line `sort_by_key(|&(position, ..)| Reverse(position))`
  does that and is correct. No test fails if it is wrong.
- **Measured with a temporary test, since removed.**
  - Setup: budget 36. Viewport 1 constructs series 30, 31 and 32, 12 bytes
    each, ids 1, 2 and 3. Then viewport 1 constructs series 34 at 24 bytes,
    which needs two victims.
  - Correct code: 30 and 31 are gone, 32 keeps id 3, and two evicted events
    carry ids 2 and 1.
  - MD, ascending removal: 30 and **32** are gone, and 31 is still resident
    with id 2. The two events still say ids 1 and 2 were evicted.
  - The committed suite passes all 99 under MD.
- **Why it matters.** The table is not filtered at removal time. Under MD a
  shifted index can therefore remove a residency another viewport holds,
  which is the one thing the lead ruling forbids. The event then tells the
  page a different volume went. No voxel is wrong, but the pressure row would
  re-stage a series that is still resident and leave the evicted one
  unnoticed.
- **Fix.** Commit the two-victim case above. Put a non-victim residency after
  the victims in the table, and assert which residencies remain and which ids
  the events carry. CLAUDE.md asks that a new test would fail if the code
  were wrong, and this line is the new code.

### Nitpick

None.

### Observations, not counted

- Under the new code, evicted events land highest table position first.
  That is ids 2 then 1 in the probe above, where the removed sweep landed
  them least recently used first. The plan does not say what order evicted
  events land in, and each event carries its own id, so this is not a
  finding. A page that read the event order as recency would see a change.
- `ResidencyExceeded.bytes` is now `resident + needed` taken before any
  eviction, which is what pass 3 asked for. No surface reads that field yet,
  because the status reply is slice D, so no test can pin it in this slice.

## Final read of C1 and C2a whole

I read `git diff 72c290f5..c79d83c6 -- crates scripts ci docs`. Fix round 4
touched only these files:
- `volume.rs`
- `pin_and_size_check.py`
- `catalogue.py`, `guard_probe.py` and `guard_census.py`
- the unit tests
- `ci/guard-probe-budget.json`, where `probe-runner` went from 20 to 21 for
  the new refusal site
- the regenerated runbook, which adds row 131 for
  `pins.mpeg2-module-absent-bindings` and renumbers the rows after it

Everything else is unchanged since pass 5 / pass 3 and I re-read it for
regressions. The construct, adopt, release and refusal paths interact with
the new `evict_for` as the ruling requires. The adopt path stamps recency and
adds no bytes. `release` drops a residency only on its last hold. The refused
path pushes exactly one event. Nothing new beyond the findings above.

## Verified clean

- **Commands.** All were run with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203crev`,
  which is deleted.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 99 lib plus 5 pass |
  | `cargo test -p ocelli-wasm --no-default-features --features decode-worker` | 20, 11, 2 and 8 pass |
  | `cargo clippy ... --features volume-worker --all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` dead-code warnings |
  | `cargo clippy ... --features decode-worker --all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` dead-code warnings |
  | `cargo test -p ocelli-wasm` | 69 plus 5 pass |
  | `rustfmt --check --edition 2024 crates/ocelli-wasm/src/volume.rs` | clean, the only `.rs` the commit changed |
  | `python3 -m unittest scripts/tests/test_pin_and_size_check.py` | 89 pass |
  | `guard_probe.py --only` on `pins.mpeg2-accept-bindings`, `pins.mpeg2-module-absent-bindings`, `pins.volume-accept-bindings` and `pins.video-accept-bindings` | each red for its declared reason, control green |
  | `python3 scripts/guard_probe.py --self-test` | OK, 10 properties |
  | `python3 scripts/guard_census.py` | exit 0, 1777 refusals, all claimed, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN, 645 refusal probes red for their reason, 46 accept probes green |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2061 files |

- **Mutations.**
  - Rust: the one-at-a-time splice, MA, MB, MC, MD and ME.
  - Python: the three accept write gates, R1 to R4, and the disabled
    `expect_absent` branch alone and combined with the mpeg2 gate revert.
  - Each went red or stayed green as stated above, and all were restored
    with `git checkout`.

F-203 slice C1, pass 6: 0 defects, 1 smell, 2 nitpicks.

Verdict, slice C1: not clean.
- **Closed.** Both pass 5 items are closed and measured. The mpeg2 accept
  probe now sees the write, and every `check_mpeg2_size` early return
  carries the bindings problem.
- **The smell.** The `expect_absent` refusal those fixes depend on is
  watched by nothing.
- **The nitpicks.** The volume and video accept probes still overstate what
  they see. The mpeg2 success path reads the bindings twice.

F-203 slice C2a, pass 4: 0 defects, 1 smell, 0 nitpicks.

Verdict, slice C2a: not clean.
- **Closed.** D1 is closed. A refused construct evicts nothing and lands only
  its refused event, and the one-at-a-time revert goes red. Every earlier
  eviction behaviour still holds under its mutation, and all four comments
  and the plan's S1 fix are true of the code.
- **The smell.** The new multi-victim removal order has no test, and getting
  it wrong silently evicts a residency the event does not name.
