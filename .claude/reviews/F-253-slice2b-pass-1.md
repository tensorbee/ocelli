F-253 slice 2b pass 1: 3 defects, 3 smells, 4 nitpicks.

Reviewed `git diff HEAD^ HEAD` at c9ea6452 against `.claude/plans/F-253-design.md`
decision 5, the ocelli-render Scope bullets (lines 310 to 350), AC15, AC16, AC17,
Slice 2b, the Tests table (lines 922 and 923) and the lead rulings, including the
redesign ruling on `GraphError::SurfaceNotAttached`.

## What holds

- `set_slab_blend`, `held_slab`, `slab_stagings` and `move_surface` have the plan's
  exact signatures. `SlabTag` is re-exported from `lib.rs` with private fields and
  holds the `PlaneStamp`, the `f32` thickness, the blend, width, height and sample
  count the plan names.
- `slab_stagings` is incremented once, at `graph.rs:4744`, after `stage_slab`
  returned and after the binding is installed. The equal branch (`graph.rs:4689`)
  and the same-pixels branch (`graph.rs:4695`) both return before it.
- `move_surface` checks unknown, then not-attached, then already-bound, and every
  refusal returns before the first write. `from == to` refuses
  `SurfaceAlreadyBound` or `SurfaceNotAttached` and changes nothing.
  `GraphError` still derives `Copy` and the two new variants are units.
- The transition helper `surface_handover_state` is driven through
  `place_surface_bound_for_fixture`, the seam the plan names at AC15 and in the
  Scope bullet.
- `show_slab` gained `stamp: Option<PlaneStamp>`. All 23 call sites (2 in
  `graph.rs`, 4 in `tests/shared_target.rs`, 17 in `tests/slab.rs`) add `None` and
  nothing else: the only removed lines in the test diff are the old call lines and
  the `use` list. The store follows `apply_upload_decision`'s `held_plane` rule,
  written after the texture write, with a refusal leaving the identity standing.
- `more.html:406` compiles against the new signature.
- Mutations that went red: a restage count in `set_slab_blend` (AC16), a count on
  the equal branch (AC17), `sample_count * step_mm` for the thickness, dropping the
  held blend update in `set_slab_blend`, leaving `from`'s flag set, dropping `to`'s
  camera mark, and dropping the already-bound check.
- Runs, all green: `bin/ocelli.sh test ocelli-render`, `bin/ocelli.sh gate gpu`,
  `bin/ocelli.sh clippy ocelli-render`, `bin/ocelli.sh fmt`, `bin/ocelli.sh gate
  native` (under `env -u NODE_OPTIONS`, it fails on the host's preload otherwise),
  `cargo test -p ocelli-wasm --no-default-features --features volume-worker`,
  `cargo test -p ocelli-folder-viewer`, `python3 scripts/prose_check.py`.

## Defects

### D1. No row reads the blend `set_slab_blend` draws

`crates/ocelli-render/tests/slab.rs:2009`, against `graph.rs:4817`.

The AC16 row asserts only `slab_stagings` and `FrameOutcome::Submitted` after
`set_slab_blend(slab, BlendMode::Mip)`. Mutation applied: replace
`self.mark_slab_blend(id, blend)` in `set_slab_blend` with a bare
`dirty.data = true`, so the pass keeps `BlendMode::Average`. The whole
`ocelli-render` suite, floor and `--ignored`, stays green. The same holds for every
other new row, since none reads a pixel.

Failure scenario: the volume worker's blend control (slice 3a) calls
`set_slab_blend` and ticks. A regression that marks dirt but leaves the pass blend
draws the old reduction while the facts and `held_slab` report the new one. That is
the quietly wrong pixel this repository is built to catch, and the user sees an
average labelled MIP.

Fix: in the AC16 row, read the target after the tick that follows
`set_slab_blend(slab, BlendMode::Mip)` and assert the MIP value of the two samples
under pair A's window, hand-computed per PS3.3 C.11.2.1.2.1 the way
`slab_blend_readback_follows_one_voi_after_the_stored_reduction` already does, and
distinct from the Average value drawn before it. While there, tick after `set_voi`
and assert one frame, because the row's doc says "Each change still draws one frame"
and AC16 says "one redraw", and no tick follows the window change today.

### D2. The `set_slab_blend` refusals have no rows

`crates/ocelli-render/src/graph.rs:4784` to `4802`, against the plan's Tests table
line 922, "`set_slab_blend` refusals and `slab_stagings` unchanged".

No test calls `set_slab_blend` with an uncompiled blend, on a row with no slab
binding, or on an unknown id. Mutations applied, each green across the whole suite:
`if false && slab::slab_blend_code(blend).is_none()` (an uncompiled blend accepted),
`if false && !holds_slab` (a row with no binding accepted, which then marks dirt and
returns `Ok`), and `if false && self.tier == Tier::Cpu`.

Failure scenario: a later edit drops the binding check, and the worker's blend
control on a cell whose slab binding a device loss dropped returns `Ok`, marks the
row dirty and draws nothing new, so the cell keeps a slab the graph no longer holds
and the refusal the plan requires is never named. `LabelmapEdgeProjection` reaching
the pass blend is the "binds composite" case the `show_slab` doc refuses.

Fix: one row each, in `tests/slab.rs`, asserting the refusal and that it changes
nothing (`slab_stagings`, `held_slab`, a tick after it returning `Noop`): a staged
slab row offered `BlendMode::LabelmapEdgeProjection`, a slab row before any
`show_slab`, and a `Pass::Stack` row. If no tier C graph can be built, say so in the
row's doc and keep the tier C refusal covered by `present_slab`'s existing row.

### D3. `held_slab` after a rebind or a recovery has no row

`crates/ocelli-render/src/graph.rs:2837`, `2947` and `5188`, against the plan's
Tests table line 922, "`held_slab` after upload and after recovery".

The only `held_slab` row (`tests/slab.rs:2168`) covers registration, a stage, a
blend change, an equal request and a `None` restage. Mutations applied, each green
across the whole suite: removing `state.held_slab = None` from `install_recovered`
(`graph.rs:5188`) and from `rebind` (`graph.rs:2837`).

Failure scenario: slice 3b reads the presented payload's thickness from `held_slab`
after the tick. After a device loss the slab bindings are gone, and a regression
that keeps the tag would report a thickness for a slab the rebuilt device never
staged, while the cell shows the plane fallback the plan prescribes for a refused
re-show.

Fix: extend the row, or add one, that stages with `Some(stamp)`, then runs
`install_recovered` through the seam `tests/graph.rs:431` already uses and asserts
`held_slab(slab) == None`, and the same after `rebind`.

## Smells

### S1. `set_slab_blend` folds an unknown id into `BlendUnavailable`

`crates/ocelli-render/src/graph.rs:4798` to `4802`, and the doc at `4776` to `4779`.

The plan's refusal list (line 310 to 313) names three cases, tier C, an uncompiled
blend and "a row with no slab binding", each "by the existing `SlabError`
variants". It does not name the unknown id, so it neither allows nor forbids sharing.
The existing precedent does distinguish it: `show_slab` on an id the graph never
issued returns `SlabError::Upload(UploadError::UnknownViewport)` (`graph.rs`, the
`Err(_)` arm of `show_slab`, which `present_slab` maps through `SlabError::Upload`).
`BlendUnavailable`'s own doc in `slab.rs:21` reads "The blend has no slab pipeline,
or the viewport is not a slab pass", which an unknown id is not.

Failure scenario: the worker's glue releases a slab row and a stale blend change
arrives. `show_slab` would say "unknown viewport" and `set_slab_blend` says "the
blend has no compiled pipeline", so the refusal code the worker records names the
wrong cause.

Fix: return `SlabError::Upload(UploadError::UnknownViewport)` when
`self.registry` holds no state for `id`, before the binding check, matching
`show_slab`, keep `BlendUnavailable` for a known row with no binding, and pin both
in D2's rows.

### S2. The thickness fixture uses a sample count the window never returns, and its citation is false

`crates/ocelli-render/tests/slab.rs:2161` to `2166`, `2198` and `2220`.

Recomputed: PS3.3 C.7.6.2 gives the step along the normal, and
`included_count` (`ocelli-volume/src/slab.rs:513`) returns `2S + 1` samples centred
at `t * step_mm` for `t` in `-S..=S`, so the first and last centres are
`2S * step_mm` apart. The row stages `sample_count: 2` at `step_mm: 2.5`. The value
`(2 - 1) * 2.5 = 2.5` mm is correct arithmetic for `(n - 1) * step`, but no integer
`S` gives a count of 2, and `Volume::slab_thickness_for(plane, 1)` returns
`2 * 1 * 2.5 = 5.0` mm, so the doc's claim that 2.5 mm is "the span ...
`Volume::slab_thickness_for` returns for one step" is false. The row therefore never
proves the identity `slab_thickness_mm` documents with `slab_thickness_for` for a
count the volume path can produce.

Failure scenario: a later change rewrites `slab_thickness_mm` as
`2 * (sample_count / 2) * step_mm`, equal to the correct value on every odd count.
It goes red only because of the even count, so the fixture now rejects a correct
refactor for a shape that cannot occur and says nothing about the real shapes.

Fix: stage a reachable count, 3 samples at 2.5 mm, expect `5.0_f32` bits, and
state the hand value as `2 * 1 * 2.5 = 5.0` mm with `S = 1` from `included_count`'s
`2S + 1`. Keep one even-count row only if the graph should accept it, and say why.

### S3. The held blend's agreement with the stamp is unpinned on two paths

`crates/ocelli-render/src/graph.rs:4708` to `4712` and `4810`.

Mutations applied, each green across the whole suite: dropping `tag.blend = blend`
on the same-pixels branch of `commit_slab` (`4711`), and dropping
`binding.stamp.blend = blend` in `set_slab_blend` (`4810`). The second matters
because the equal branch (`4689`) updates the pass blend but not the tag, relying on
the stamp and the tag agreeing. With it dropped, `set_slab_blend(Mip)` then
`show_slab(image, Average)` takes the equal branch against the stale Average stamp,
the pass draws Average and `held_slab().blend()` still says Mip.

Fix: in the `held_slab` row, call `show_slab` with the same image and a different
blend and assert `held_slab().blend()` follows it, then `set_slab_blend(Mip)`,
`show_slab(image, Average)` and assert the tag says Average with `slab_stagings`
unchanged.

## Nitpicks

### N1. The frame-texture drop is unobservable and the row does not say so

`crates/ocelli-render/src/graph.rs:2769`, and the module note at `7944` to `7955`.

AC15 lists "clears `from`'s `surface_bound` and frame texture". `frame_textures` is
`Option<wgpu::SurfaceTexture>`, which a native test cannot make, and every tick
presents or drops each one before returning (`graph.rs` around `5547` to `5560`), so
between public calls it is always `None` and the drop is a guard, the same one
`remove` and `bind_surface` carry. The row asserts flags, dirt and counters, which
are the observable effects, and that is right, but its doc should say the frame
texture half is unobservable natively and why, so a later reader does not count it
as covered.

### N2. The fixture exemption does not follow the move, and the grouping assert's note is now incomplete

`crates/ocelli-render/src/graph.rs:5240` to `5257`, and the transition row at
`8093`.

`place_surface_bound_for_fixture` exempts the plane row's index. After the move the
slab row is bound with no object and is not exempt, so a tick in that row would trip
the `debug_assert` at `5247`. No row ticks after the move today, so nothing fails,
but the next row that wants to observe the camera mark through a frame will panic
for a fixture reason. Either record `to_index` in `test_surface_exemptions` from the
helper under `#[cfg(test)]`, or say in the module note that no row may tick after a
seam-driven move. The assert's comment names `bind_surface` and the dead-device
rebuild as the only writers that keep flag and object together, and `move_surface`
is now a third.

### N3. The equal branches keep an old caller identity for a new request

`crates/ocelli-render/src/graph.rs:4689` to `4714`.

An equal or same-pixels `show_slab` returns `Ok` and stores no stamp, so a request
for a different plane whose samples happen to be bit-equal (a phantom, or a uniform
region of a synthetic volume) leaves `held_slab().plane()` naming the earlier plane.
The doc states this, and it matches the "stores nothing" wording, but these branches
are a success rather than a refusal, and the pixels drawn are exactly what the new
request asks for. If slice 3a's facts read the drawn still index from the tag, they
would name the old index. Worth a lead decision before slice 3a: write
`Some(stamp)` on the equal branches, or keep it and say in the doc that the drawn
index comes from the request on an equal reply.

### N4. The More page's slab sample shows a bare `None` and no blend change

`examples/folder-viewer/src/more.html:406` to `407`.

The sample is true against the new signature, but a reader cannot tell what the
sixth argument is, and the comment on the next line suggests reaching MinIP or
Average by another `show_slab` when the new path is
`graph.set_slab_blend(viewport, BlendMode::MinIp)?`, which restages nothing. Slice 6
owns the documents, so this can wait for it: name the argument
(`None, // no caller identity, held_slab answers None`) and show `set_slab_blend`.
