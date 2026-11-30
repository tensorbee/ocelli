F-253 slice 2b pass 3: 0 defects, 1 smells, 0 nitpicks.

Reviewed `git diff HEAD^ HEAD` at f4455b54 against pass 2
(`.claude/reviews/F-253-slice2b-pass-2.md`) and "Lead rulings after slice 2b
review pass 2, 2026-11-30" in `.claude/plans/F-253-design.md`.

## What holds

- **D2, tier C, closed.** `a_set_slab_blend_after_a_tier_c_recovery_refuses_and_stages_nothing`
  stages on tier A, installs `Recovered { caps: Caps { tier: Tier::Cpu, ..*context.caps() }, graph: None }`
  and asserts `Err(SlabError::TierCUnavailable)` and an unmoved
  `slab_stagings`. With `if false && self.tier == Tier::Cpu` at `graph.rs:4828`
  it goes red at `slab.rs:2664`.
- **The doc no longer calls the case unreachable.** The section note at
  `slab.rs:2416` says how `install_recovered` reaches tier C, which is true
  (`install_recovered` assigns the tier from `recovered.caps`).
- **Citation.** The LINEAR_EXACT blend rows cite PS3.3 C.11.2.1.3.2
  (`slab.rs:594`, `1612`, `1882`, `2015`). The C.11.2.1.2.1 citations left at
  `752` to `1022` sit on the `linear_chain` LINEAR rows, where they are right.
  The tree already had this before the fix round, so nothing needed changing.
- **Tick after the move, closed.** With the `transfer_fixture_exemption` call
  at `graph.rs:2780` removed, the handover row goes red at the grouping
  `debug_assert` (`graph.rs:5296`).
- **`rebind_stored`, closed.** With `state.held_slab = None` at `graph.rs:2967`
  removed, `held_slab_clears_when_a_rebind_stored_recreates_the_slot` goes red at
  `slab.rs:2872`.
- **The unknown-viewport row's doc comment is intact.** It is byte-identical to
  HEAD^, all seven lines.
- **No other existing row changed.** The test diff touches only two doc
  comments, the AC16 row's doc and the refusal section note, and appends two
  rows. In `graph.rs` the handover row gains a doc paragraph and one trailing
  tick.
- **Mutations**, each restored with `git checkout` of `graph.rs` only. All
  three were red.
- **Runs, all green**: `bin/ocelli.sh test ocelli-render`, `bin/ocelli.sh gate
  gpu`, `bin/ocelli.sh clippy ocelli-render`, `bin/ocelli.sh fmt`,
  `python3 scripts/prose_check.py`.

## Smells

### S1. The AC16 doc names the wrong pixels for the window-change frame

`crates/ocelli-render/tests/slab.rs:2007` to `2009`.

The new text says the frame after `set_voi(pair_b)` is "counted, not read: its
pixels are pair B's under the new window, which the neighbouring rows pin".
That is false. The same doc says the window change moves the staged rescale
pair, so the slab is stale, and a stale slab draws a clear-only pass.
`the_stale_slab_clears_and_recovers_on_a_restage` pins exactly this with the
same `pair_b` (`slab.rs:1340` to `1356`), and it reads `(0, 0, 0, 1)`, not pair
B's pixels. A temporary probe that read the AC16 target after that tick got
`[0.0, 0.0, 0.0, 1.0]`, bits `[0, 0, 0, 0x3F800000]`. `slab.rs` was then
restored from a copy taken before the probe.

Why it matters: a reader who trusts the doc thinks a window change on a slab row
redraws the staged slab under the new window. In fact it blanks the cell until a
re-stage. That is the quietly-wrong-pixel claim this project guards against, and
it is written into a test's own description.

Fix: say the window-change frame is the stale clear colour, which
`the_stale_slab_clears_and_recovers_on_a_restage` pins. Or read it here and
assert `(0, 0, 0, 1)`.
