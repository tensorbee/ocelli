F-203 slice C2b, pass 5: 0 defects, 1 smell, 1 nitpick.

Verdict: not clean.

Reviewed HEAD e2034299 in `ocelli-wt/f203c` against
`.claude/reviews/F-203-sliceC2b-pass-4.md` and the section "Lead rulings
after slice C2b review pass 3" of `.claude/plans/F-203-design.md`. HEAD is
the coordinator's own fix round, so it was reviewed as an implementer's.
This is a review only and nothing was fixed. Every mutation was applied in
place, run and restored with `git checkout`. `git status` shows only this
file beside the untracked `.venv` and `node_modules` that were already
there, and no `target/` was left inside the worktree.

## Part (a), the pass 4 findings

| Finding | State | Evidence |
|---|---|---|
| D1, `setCpuInterpolation` | Closed | Declared in `VOLUME_EXPORTS` beside its CPU canvas siblings (`pin_and_size_check.py:757-759`). `gate wasm` now builds all five packs, passes the three wasm32 clippy lines, and stops only on the absent `ci/wasm-volume-size.json`. `python3 -m unittest scripts/tests/test_pin_and_size_check.py` passes. |
| S1, the upload resets | Open, see S1 below | The recovery row now ticks after `rebind_stored` and expects `Unavailable` (`volume.rs:7854-7862`). Deleting only `rebind_stored`'s reset (`graph.rs:2719`) left all 5 ignored rows GREEN. Deleting it together with `install_recovered`'s reset (`graph.rs:4791`) turned `the_recovery_rebind_does_not_refuse_stored_needs_rebind` red on "the rebound row was drawn before its upload". The row watches the pair, not the `rebind_stored` reset. |
| S2, the gpu gate's description | Closed | The `--list` row names the volume worker GPU rows (`bin/ocelli.sh:93`). WORKFLOW.md names F-203's selection and says "All three selections" (`.claude/WORKFLOW.md:194-196`). `gate docs` and `prose_check.py` are clean. |
| N1, the plane-less row | Closed in the test, see N1 below | The row is renamed `a_plane_less_row_is_never_drawn_and_its_target_stays_untouched`, and its comment and message say the target keeps the device's zero and the page's cell background shows through. |
| N2, the sample-set equalities | Closed | Both comments now say the equality only pins that the residency records the stack-position sample, and that the two-extreme windows are the evidence (`volume.rs:7480-7484`, `:7542-7544`). |
| N3, `TooManyFrames` | Closed | It refuses as `VolumeRefusal::StackPositions` (`volume.rs:1083`). |
| N4, the `Unavailable` and `tick` docs | Closed | Both name the missing binding and the stored row with no upload (`graph.rs:303-305`, `:4827-4830`). |

### The S1 remainder the brief asked about

- **`install_recovered`'s own reset does not matter on its own.** After it
  every GPU slot is `None`, so `viewport_encodable` and the tick read
  `rebound` false and answer `Unavailable` whatever the flag says. A stored
  row gets its slot back only through `rebind_stored`, because `rebind`
  refuses `StoredNeedsRebind` whenever `state.stored` is `Some`
  (`graph.rs:2592-2594`), and a fresh `register_stored` resets the flag
  itself (`graph.rs:2259`). So once `rebind_stored`'s reset is watched,
  `install_recovered`'s is redundant by construction. That half needs no
  test.
- **The other direction is the one that matters**, and the fix does not
  watch it. See S1.

### N1, the ruling's intent

- **The code matches the intent.** A plane-less row is not scheduled, its
  surface is never acquired or presented, and the canvas shows its initial
  transparent bitmap. The page's `.cell` is `background: #000000`
  (`examples/folder-viewer/src/page.html:239`), so the cell reads black
  and never the neutral window's white. That is what the ruling protects.
- **The ruling's literal words are wrong.** No clear runs for that cell.
  The graph's `wgpu::Color::BLACK` clear only happens inside an encoded
  pass, which this row never gets. The lead should correct the ruling's
  "the render graph's black clear" to "the untouched target, which shows
  the page's black cell background". The test asserting `[0, 0, 0, 0]` is
  the right evidence for that corrected sentence.

### The whole-slice pass, `git diff 4c72c5ba~1..HEAD`

- **The shared graph change.** `stored_uploaded` has exactly four writers:
  `Registry::register` (false), `register_stored` (false), `rebind_stored`
  (false), `upload_stored_present` (true), plus `install_recovered`
  (false). `gpu_binding_ready` reads it only for `PassKind::Stack` with
  `state.stored` `Some`, so a caller-view row stays ready, and the ray,
  slab and overlay arms are unchanged. The tick, `encode_frame` and
  `viewport_encodable` all pass the same state.
- **Other stored writers.** `refill_modality_table` and the table fill in
  slot creation write the modality table, not the stored samples.
  `write_slot`, the only stored-sample write, is reached only through
  `upload_stored_present`. No other stored-texture writer needs to set the
  flag.
- **Callers outside the volume module.** `tier_b.rs`, `gpu_candidate.rs`
  and every ocelli-render test upload before their first tick, and all of
  ocelli-render's ignored rows passed under `gate gpu` at pass 4 with the
  same graph code.
- **A note, not a finding.** In `upload_stored_present`, when the extent
  changes `replace_stored` recreates a zero texture and the flag keeps its
  old `true` until the write lands. A failed `write_slot` after that would
  leave a drawable zero texture. Every input `write_stored_samples` checks
  is validated before `replace_stored` runs, so the window is unreachable
  today. It is the same pre-existing ordering as the registry extent.
- **Canvas.** The `cfg(volume-worker)` split, the `rebind_steps` seam and
  the placeholder views read correctly. `volume-worker` implies
  `render-worker` and no shipped module enables both `volume-worker` and
  a stack-route consumer.

## Part (b), new findings

### Smells

**S1. `graph.rs:2719`, `rebind_stored`'s `stored_uploaded = false`. The reset the fix round names as watched is watched only jointly with `install_recovered`'s.**
- **Measured.** With only the `rebind_stored` reset replaced by a comment,
  `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib -- --ignored --test-threads=1`
  passed 5 of 5. With both resets removed, the recovery row went red. The
  commit message's "the rebind upload reset watched" and the brief's
  "rebind_stored always follows it and resets too" describe the opposite
  coverage from what the mutation shows.
- **Why it matters.** `rebind_stored` is public in a crate every route
  shares and does not refuse an occupied slot (`graph.rs:2660-2690`).
  `crates/ocelli-render/tests/upload.rs:476` and `tests/surface.rs:296`
  already call it on a live device. Without its own reset, a row that
  uploaded and is then rebound on a live device keeps the flag true over
  the recreated zero texture and draws the neutral window, the white the
  S4 ruling forbids "after `rebind_stored`".
- **Fix.** Tick after a `rebind_stored` on a live device, with no
  `install_recovered` before it, and assert `Unavailable`. Either extend
  one of the two ocelli-render GPU rows above or add the tick to a volume
  row that rebinds without recovery. Confirm by deleting only
  `graph.rs:2719`'s reset. The recovery row's new assertion can stay as
  the after-recovery evidence.

### Nitpicks

**N1. `graph.rs:1128`, `:5268`, `:6372` and `F-203-design.md:1934-1938`. Three docs and the ruling still say the cell shows "the render graph's black clear".**
- The fix round reworded the GPU row only. The `stored_uploaded` field
  doc, the `gpu_binding_ready` doc and the host test's doc still name a
  clear that never runs for that cell, which is pass 4's N1 left in the
  shared crate.
- **Fix.** Reword the three docs to the untouched target, and have the
  lead correct the ruling's sentence as described under "N1, the ruling's
  intent" above.

## Verified clean

- **Mutations run by this pass.**
  - `rebind_stored`'s reset alone removed: green, which is S1.
  - Both resets removed: red, the recovery row.
- **No `unsafe`** in the diff.
- **Commands**, all with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 130 lib (5 ignored) plus 5 and 4 pass |
  | the same with `-- --ignored --test-threads=1` | 5 pass on a real adapter |
  | the same with `decode-worker` | 20, 23, 2 and 8 pass |
  | `decode-worker` with `-- --ignored --test-threads=1` | 0 ignored, 0 run |
  | `cargo test -p ocelli-wasm` | 69 plus 5 and 4 pass |
  | `cargo test -p ocelli-render` | 285 pass, 140 ignored |
  | `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
  | `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
  | `cargo fmt --all --check` | clean |
  | `python3 -m unittest scripts/tests/test_pin_and_size_check.py` | OK |
  | `bin/ocelli.sh gate wasm` | all five packs built and the wasm32 clippy lines clean, then fails only on the absent `ci/wasm-volume-size.json`. Video is 3,090,195 against a 3,090,962 ceiling, unchanged from pass 4 |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2112 files |

F-203 slice C2b, pass 5: 0 defects, 1 smell, 1 nitpick. Not clean.
- **Pass 4's D1, S2 and N2 to N4** are closed, and `gate wasm` stops only
  on the absent volume size record.
- **S1** is still open. The recovery row watches the two resets jointly,
  and `rebind_stored`'s own reset on a live device is watched by nothing.
- **N1** is closed in the test. The ruling's "black clear" and three
  graph docs need the lead's correction to "the untouched target over the
  page's black cell".
