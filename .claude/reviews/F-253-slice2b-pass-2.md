F-253 slice 2b pass 2: 1 defects, 0 smells, 3 nitpicks.

Reviewed `git diff HEAD^ HEAD` at 5ce58d35 against pass 1
(`.claude/reviews/F-253-slice2b-pass-1.md`) and "Lead rulings after slice 2b
review pass 1, 2026-11-29" in `.claude/plans/F-253-design.md`.

## What holds

- **D1 closed.** The AC16 row now reads the target after the Average stage and
  after `set_slab_blend(Mip)`. Recomputed in f32 with correctly rounded steps:
  `2100.0 * 0x3571C0F8 + 0x44E7C2FC` rounds to `0x44E7C30B` and `2372.5` to
  `0x44E7C30E`, fused or unfused. LINEAR_EXACT is PS3.3 C.11.2.1.3.2, which is
  the section the row cites and the arm `voi.wgsl:100` runs (the ruling's
  "C.11.2.1.2.1" is LINEAR, which this chain does not use). MIP: `x - c` is
  `-0.0045166015625` (37 ULP of `2^-13`), divided by `0x3C23D70A` gives exactly
  `-0.45166015625`, display `12.32666015625`, red `0.04833984375` (`0x3D460000`).
  Average: `(0 + a1 + a2) / 2` is `0x44E7C30C`, `x - c` is `-0.0047607421875`,
  quotient `-0.47607421875`, display `6.10107421875`, red `0.02392578125`
  (`0x3CC40000`). Both literals round to those bits. The shader reduces then
  windows once (`slab.wgsl`, `reduced` then `lut_chain`), matching the doc. The
  `set_voi` change is now ticked and asserted `Submitted`.
- **D2, partly.** The uncompiled blend, the no-binding slab row and the stack row
  each have a row asserting the refusal, an unchanged counter and identity, and a
  tick that submits nothing new. The tier C case is the defect below.
- **D3 closed.** `held_slab_clears_when_a_rebind_recreates_the_slot` and
  `held_slab_clears_when_a_recovery_installs`.
- **S1 closed.** An unknown id refuses `SlabError::Upload(UploadError::UnknownViewport)`
  before the binding check (`graph.rs:4834`), with a row.
- **S2 closed.** Three samples at 2.5 mm, `5.0_f32` bits, and the `2S + 1`
  derivation in the doc is true.
- **S3 closed.** The `held_slab` row pins the tag on the same-pixels branch and
  the stamp in `set_slab_blend`.
- **N3 closed.** Both the equal branch (`graph.rs:4721` to `4726`) and the
  same-pixels branch (`4750`) rewrite `tag.plane` from a `Some` request, with
  assertions for each.
- **N1, N2 closed.** The module note and the handover row say the frame-texture
  drop is not natively observable. `transfer_fixture_exemption` moves the
  exemption, and the grouping assert's comment names `move_surface`. A temporary
  tick appended to the handover row submitted one viewport with the transfer and
  tripped the grouping `debug_assert` at `graph.rs:5296` without it, so the note's
  claim is true (but see N1 below).
- **Existing rows unchanged.** The test diff touches only the AC16 row and the
  `held_slab` row bodies and appends new rows. In `graph.rs` the handover tests
  changed only in doc comments.
- **Mutations, each restored with `git checkout` of `graph.rs` only.** Red:
  the pass blend left unchanged in `set_slab_blend` (fails at `slab.rs:2093`
  reading `0.023925783` for the MIP frame), the uncompiled-blend check, the
  no-binding check (two rows), the unknown-id check, the `held_slab` clear in
  `rebind` and in `install_recovered`, `tag.blend` on the same-pixels branch,
  `binding.stamp.blend` in `set_slab_blend`, `tag.plane` on each equal branch, and
  `sample_count` for `sample_count - 1` in `slab_thickness_mm`. Green: the tier C
  check in `set_slab_blend` (D1 below) and the `held_slab` clear in
  `rebind_stored` (N3 below).
- **Runs, all green**: `bin/ocelli.sh test ocelli-render`, `bin/ocelli.sh gate
  gpu`, `bin/ocelli.sh clippy ocelli-render`, `bin/ocelli.sh fmt`,
  `cargo test -p ocelli-wasm --no-default-features --features volume-worker`,
  `python3 scripts/prose_check.py`.

## Defects

### D1. The tier C refusal is reachable natively and still has no row

`crates/ocelli-render/tests/slab.rs:2412` to `2420`, against `graph.rs:4828` and
`graph.rs:5170`.

The new doc says no tier C graph can be built natively because
`RenderGraph::new` refuses tier C, so `set_slab_blend`'s tier C check is
unreachable. The first half is true. The conclusion is false:
`install_recovered` assigns `self.tier = recovered.caps.tier` (`graph.rs:5170`),
and `Recovered` and `Caps` have only public fields. A temporary probe built a tier
A graph, called `install_recovered` with
`Recovered { caps: Caps { tier: Tier::Cpu, ..*context.caps() }, graph: None }`,
and `set_slab_blend` returned `Err(TierCUnavailable)`. With
`if false && self.tier == Tier::Cpu` at `graph.rs:4828` the same probe returned
`Err(Upload(UnknownViewport))` and went red, while the committed suite stays
green under that mutation. `present_slab`'s tier C row does not call
`set_slab_blend`, so it cannot pin this check.

Failure scenario: a later edit reorders or drops the tier check. On a graph whose
tier is C, a blend change on a row with a slab binding would mark dirt and return
`Ok`, so the refusal the ruling requires is not named and nothing catches it.

Fix: add the row the ruling asks for. Stage a slab on tier A, call
`install_recovered` with the context's caps and `tier: Tier::Cpu`, assert
`set_slab_blend(slab, BlendMode::Mip)` is `Err(SlabError::TierCUnavailable)` and
that `slab_stagings` did not move, and correct the doc to say how the row reaches
tier C.

## Nitpicks

### N1. No committed row ticks after a seam-driven move

`crates/ocelli-render/src/graph.rs:2780` and the module note at `8004` to `8013`.

Removing the `transfer_fixture_exemption` call leaves the whole suite green,
because no row ticks after `move_surface` in the handover row. The note's claim
that such a tick is safe is true by the probe above but unpinned. Fix: append one
`graph.tick(&context)` to
`the_surface_handover_moves_the_bound_state_and_marks_the_target_camera` and assert
it submits, which also observes the camera mark through a frame.

### N2. The AC16 row's doc says every frame is read and one is not

`crates/ocelli-render/tests/slab.rs:2006` to `2007`.

"Each change still draws one frame, and each frame is read" is false for the
frame after `set_voi(pair_b)`, which is ticked and not read. Fix: say the blend
frames are read and the window frame is counted, or read it.

### N3. The `held_slab` clear in `rebind_stored` has no row

`crates/ocelli-render/src/graph.rs:2967`.

Removing `state.held_slab = None` there stays green. The ruling named only
`rebind` and `install_recovered`, so this is outside it. If a slab row can be
registered with an owned texture, a row like `held_slab_clears_when_a_rebind_recreates_the_slot`
through `rebind_stored` would pin it. Otherwise a one-line comment saying no slab
row reaches `rebind_stored` would do.
