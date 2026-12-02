F-253 slice 4 pass 4: 0 defects, 1 smell, 0 nitpicks.

This pass reviews fix round 3, 783f4856 (`git diff HEAD^ HEAD`). It is checked against pass 3 and the "Lead rulings after slice 4 review pass 3, 2026-12-02" section of the plan. Scratch is in `.claude/scratch/glm/rev-253-s4-p4` (`battery.sh`, `mut.py`, the logs). Pass 3's `probe_plane.rs` was reused from `rev-253-s4-p3`.

## Checks run on the tree under review

`crates/ocelli-wasm/pkg` was deleted before the battery, so both wasm figures come from this tree.

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | exit 0, 222 passed, 21 ignored |
| the same `--lib -- --ignored --test-threads=1` (real adapter) | exit 0, 21 passed |
| host clippy `--all-targets -- -D warnings` | exit 0 |
| wasm32 clippy `--no-deps -- -D warnings` (volume-worker) | exit 0 |
| `bin/ocelli.sh gate gpu` | exit 0, the volume arm ran 21 rows |
| `bin/ocelli.sh fmt` | exit 0 |
| `bin/ocelli.sh gate docs` | exit 0 |
| `bin/ocelli.sh wasm` | exit 0, fresh `pkg/` |
| `bin/ocelli.sh wasm-volume` | exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 0. Main 2,229,038 (ceiling 2,317,649). Volume 4,399,394 (baseline 4,364,767, ceiling 4,583,005) |
| `.venv/bin/python -B -m unittest discover -s scripts/tests` | exit 0 |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | exit 0 |
| `node examples/folder-viewer/tests/browser/mpr.mjs` (bounded 600 s) | exit 0, and no viewer process was left running |
| `python3 scripts/prose_check.py` | exit 0 |

No `target/` appeared at the worktree root. No added line has an `as` cast or `unsafe`. The only wgpu calls the round adds are in the new GPU row. `Device::create_texture` is at `api/device.rs:294` and `Texture::create_view` at `api/texture.rs:107` in wgpu 30.0.1, and the `TextureDescriptor` carries the eight fields `wgpu-types-30.0.1/src/texture.rs:508-528` declares.

## Mutations and probes, each restored with `git checkout` of that file only

| # | Mutation or probe | Result |
|---|---|---|
| P1 | Pass 3's probe, real adapter: a held 4 by 2 white plane, a refused 2 by 4 request, one tick | Refusal `PlaneIncomplete`. The next tick is `Noop` and pixel (0,0) stays `[255,255,255,255]`. `held_plane` is still axial 2.0. Pass 3 read `[0,0,0,255]` here |
| MD1 | `draw_plane_order` runs `set_view` before `show_ortho` | red, `a_refused_plane_request_leaves_the_next_tick_s_pixels_the_held_ones` |
| MS1 | `draw_plane_order` skips `show_ortho` | red, six rows including the refused re-show row `a_refused_reshow_leaves_the_plane_drawn_on_the_plane_row` |
| MS2A | canvas.rs: the flag reset leaves the `Bind` arm and runs after the rebind loop, `rebind_flag_step(RebindStep::Bind, ..)` | **green** on host, and wasm32 clippy exit 0. See S1 |
| MS2B | `reshow_move_back` panics on a refused move back | red, `the_reshow_move_back_is_best_effort_over_the_machines_answer` |
| MS2C | `reshow_move_back` ignores `refusal_restores` | red, the same row |
| MS2D | the driver's arm returns `Err` when `reshow_move_back` answers false | **green** on host, and wasm32 clippy exit 0. See S1 |

## Defects

None.

## Smells

**S1. The rebind flag's placement is still decided in wasm32 code, so the row S2's ruling asks for cannot go red, and two doc sentences claim a red that MS2A shows does not happen.**

The ruling says "a row goes red when the flag reset moves after the rebind loop". `rebind_flag_step` (`volume.rs:1269`) is host-compiled, but canvas.rs calls it only inside the `Bind` arm (`canvas.rs:815-822`), passing the `step` that arm already matched. Its per-step dispatch is therefore dead in production, and it is `after_rebind` under another name. The placement, inside the arm rather than after the loop, is still a choice the wasm32 loop makes.

The new row `the_rebind_flag_resets_at_the_bind_step_inside_the_loop` (`volume.rs:11906`) writes its own loop over `rebind_steps` and calls the function at every step. That loop is a re-typed copy of the glue loop, and it is the copy the row pins. MS2A moves the reset after the loop in canvas.rs and every host row stays green.

Two sentences are wrong as a result:
- The row's doc: "Red when the reset moves after the rebind loop".
- The S2 row's doc in `surface_state.rs:502-509`: "that placement's red is that function's own row".

MS2D is the same shape on the driver side. `reshow_move_back` pins that the move back itself is best effort (MS2B and MS2C are red). The continuation is still wasm32 code. That is the refusal push and the plane fallback running after a refused move back, which the ruling names. An early return there stays green.

To close this, lift the loop rather than the single answer. For example, a host function runs `rebind_steps(held_slab)` over a step closure the wasm32 code supplies, and applies the flag after the `Bind` step's closure succeeds. Then a row whose closure fails at `RebindStored` reads the flag false. The driver's failure arm can take the same treatment: move back, push, fallback as closures in one host function. Alternatively, the lead accepts slice 5's `slab.mjs` as the placement's coverage, and the two sentences are corrected to say the rows pin the answers, not the placement.

## Nitpicks

None.

## Ruling items confirmed

- **D1.** `draw_plane_order` runs `show_ortho` before `set_view` (`volume.rs:6273-6278`), and `reshow_gpu` goes through it (`volume.rs:7196`). Probe P1 now reads the held white, and MD1 turns the new GPU row red.

  These are every camera write in the two files:
  - `draw_plane_order` and `draw_slab_order` (`volume.rs:6218`, after `show_slab`).
  - The resize arm (`volume.rs:6655`). It writes `held_surface_camera`, the worker's committed view, never a request.

  canvas.rs has no `set_view`, `show_ortho` or `show_slab` call. The window path writes no camera. The slab re-show goes through `glue::show_slab`, so it uses `draw_slab_order`.

  `show_ortho`'s refusal paths leave the camera lane alone. `upload_stored_present` writes the stored and data lanes only. I checked the precondition the implementer named.

  The re-show's nonce-0 record cannot collide with a live draw. Every live draw records and takes inside one synchronous call (`plane_draw` then `commit_plane_drawn`), and its nonce pre-increments from 0.
- **S1.** No copy of the plane order remains outside `draw_plane_order`, and no copy of the slab order outside `draw_slab_order`. The refused re-show row calls `draw_plane_order`, and MS1 turns it red.
- **S2.** `reshow_move_back` is host-compiled, and the driver calls it (`volume.rs:6817`). `rebind_flag_step` is host-compiled, and canvas.rs calls it. The fatal-move-back mutation inside the function is red. The placement half is S1 above.
- **Nitpicks of pass 3.** All four are done:
  - N1, `glue::show_slab`'s doc gives the current order.
  - N2, the D2 row cites LINEAR's upper threshold c - 0.5 + (w - 1)/2 = -0.5, the one the ymax conclusion needs. The ruling's text wrote the lower threshold. Both are -0.5 at c 0 and w 1.
  - N3, `bin/ocelli.sh` says 21, and the gate ran 21.
  - N4, `volume_move_surface` matches `Move { to }`, and has no `unreachable!`. `move_rows` is removed with its only consumer. The two `unreachable!` left in canvas.rs are the pre-existing bind-step ones.
- **No other decision found in canvas.rs wasm32 code.** The resize, window, move, release and re-attach sites ask the machine.
- **Left to the coordinator.** The ruling says the F-203 completion entry names the order fix. That is a ledger edit, and the implementer did not make it.
