# F-282, Dirt on one layer of a shared render target reaches every layer

**Status**: approved
**Epic ref**: E19.10
**Sprint**: S48
**Estimate**: 1w

Story row, `docs/sprints/BACKLOG.md:405`: "Dirt on one layer of a shared
render target reaches every layer: when one viewport rendering into a texture
shared with other viewports is redrawn, every viewport on that texture is
redrawn in index order on the same frame, so a fresh slab is never wiped by a
base layer that clears beneath it, with a fixture for each pass kind pairing".
Layer Rust, depends on F-235, milestone M20.

`allocation.json` note (`docs/sprints/allocation.json:6255`): "Filed by the
F-235 implementation review pass 3 on 2026-11-12: after a stale state recovers
through a re-upload only the uploaded viewport is dirty, which predates F-235.
Estimate 1w is a provisional lead suggestion, not measured and not
capacity-approved."

This is design round 3, written in the shared S48 design worktree at
`work/s48-design` on `0f6e4558` ("S48, open the sprint and move the S47
carried stories into it"), `git branch --show-current` and `git log --oneline
-1` run first, `git status --short` clean of anything but the round's own
plan files. Every factual claim about the tree below carries the command that
measured it, run in this session. The round 1 review found 3 defects, 3
smells and 6 nitpicks, reproduced the defect on the Metal tier A adapter,
confirmed the fix turns AC1 green with only the two slab.rs counts of AC21
moving, confirmed 26 facts and recomputed every expected value. The
independent confirmation of round 2 found 4 defects, 2 smells and 4
nitpicks, confirmed the round 1 D1 verdict, D3's minimal call-site change,
facts 3 to 13, 17, 21, 23 and 24, AC1, AC21, AC22, AC26 and all 16 pairings,
the tier rows, the wgpu pin and the exact recovery readback 0.5244140625 at
`0x3F064000`. Its rulings are applied in the round 2 amendment section
below, and the round 1 amendment is applied throughout and summarised in its
own section.

**The verdict on the filed question, restated after the amendment.** The
defect reproduces on this tree. F-235's landed rule marks the co-viewports of
a shared target when the target holds a stale viewport. The recovery routes
mark only the viewport they upload, so the frame after a recovery encodes one
viewport on a shared target, and a clearing pass kind erases the layer a
co-viewport drew on the stale frame. The same erasure arises with no
staleness at all, through any dirt route that marks one viewport of a shared
target. The story designs the general rule the row states, which after the
amendment has two production changes: the co-marking verdict, and the
grouped-target load op.

## Lead amendment after design round 1

The independent review's rulings, applied in this revision. Each names the
rows and sections it moved.

**D1, the verdict.** A viewport that cannot encode, a slab registered but
never shown or an overlay after `set_representation(Contour)`, keeps its dirt
forever, so a raw `Dirty::any()` verdict re-marks its clean co-viewports on
every frame anything encodes. The verdict is "any grouped viewport is stale,
or is dirty and `viewport_encodable`" (`viewport_encodable`, graph.rs:5035,
allocates nothing). New AC22 pins it: a never-ready co-viewport plus an
unrelated target encoding three times reports 1 viewport each tick, rejecting
the raw verdict's 2.

**D2, the route matrix.** Every matrix row's dirt route sets `dirty.data`, so
a verdict on `dirty.data` alone passes the whole matrix. Three new rows over
a slab co-viewport: the stack dirtied by `set_view` (dirty.camera, the pan),
by a same-rescale `set_voi` (dirty.voi, the window drag), and the overlay
dirtied by `set_representation` back to drawable then `show_labelmap`
(dirty.segmentation). Each expects 2 viewports and the slab's 0.048339844.
New AC23, AC24, AC25. One correction the tree forced, recorded here for the
lead: `store_overlay` sets segmentation and data together (graph.rs:4549 to
4551) and no route restores a dropped overlay binding without it, so the
round-trip row's overlay carries `dirty.data` as well at its tick and a
dirty.data-only verdict passes that row. The dirty.data-only rejection is
carried by AC23, AC24, AC27 and AC28. The round-trip row rejects the
stale-only verdict on both observations and pins the restore path. The
round 2 amendment D4 retracts round 1's claim that no stronger segmentation
row exists: `mark_dirty` builds an encodable segmentation-only state, and
AC27 is that stronger row.

**D3, the grouped load op.** In `encode_frame`, a grouped target with more
than one viewport takes `frame_load_op`'s stale branch: the caller passes
`stale_target || grouped`, the function unchanged (graph.rs:5155). This
extends F-235's pass 2 amendment to every frame on a grouped target by the
round 2 lead ruling, not a match or a completion of it, see the round 2
amendment S2. New AC26 pins it: two slabs, slab0 restaged to withdraw a
pixel, that pixel reads the clear colour, rejecting the kind-table load's
0.036132813. **The landed behaviour this changes, restated by the round 2
amendment D1.** The change first declared here, a stack below a partly labelled
overlay showing through, was false and is retracted. The overlay pass
replaces rather than covers selectively: `labelmap.wgsl` discards only
outside the grid (lines 18 to 19) and returns the loaded texel at every
in-grid fragment, `present_labelmap` writes background texels as
`(0, 0, 0, 0)` (`crates/ocelli-seg/src/labelmap.rs:130 to 136`), and every
pipeline compiles with `blend: None` and `wgpu::ColorWrites::ALL`
(graph.rs:1494 to 1495), so an overlay draw replaces every texel of its
grid whether the pass loads or clears. The two real changes are: a slab
that is the first pass into a clean grouped target now clears instead of
loading, which is AC26's change, and an overlay later into a grouped target
loads, so only pixels outside its grid keep the earlier layer. Stack and
ray passes write their whole coverage, so nothing changes for them. The
plan's state-transition row and its rejected-alternative paragraph describe
F-235's actual rule in those words.

**S1, the oracle transcription.** cornerstone3D 5.8.2 is transcribed below,
from `TiledRenderingEngine.js` lines 188 to 209 and 269 and
`ContextPoolRenderingEngine.js` lines 259 to 269, read at
`tools/oracle/node_modules/@cornerstonejs/` in this session. The cost
statement: a drag on one layer re-encodes its whole group, a ray included,
with no upload and no allocation, which matches cornerstone redrawing every
actor in a renderer.

**S2, the overlay styles.** The overlay rows specify
`LabelStyle { fill: true, outline: false }`, as `tests/slab.rs:1443` does
inside the fixture at slab.rs:1388, for both overlay stagings.

**S3, the staging names.** Every staging's window and route is named in the
acceptance preamble: the second slab's `Present(50.0)` under the exact_chain
window, LINEAR_EXACT centre 127.5 width 255, the first slab's pair A over
2371.5 and 2372.5 under `Average`, the rays' `exact_chain(127.5, 255.0)` with
`StoredRoute::Tabled { first: 0, count: 256 }` and distinct `VolumeId`s.

**Nitpicks.** Fact 8 adds `set_voi`'s dirty.voi at graph.rs:2823 and the
device-loss `Dirty::full()` at graph.rs:4616. Fact 20 cites the refusals at
graph.rs:1783 to 1784 and 3867 to 3868. The tier B row cites
`crates/ocelli-render/src/tier_b.rs` lines 106, 401, 410 and 438. AC17's
wrong output is the index-0 overlay's changed fill. AC20 asserts both ticks.
Each ray uses one ready brick holding two samples.

**The three open questions are decided as round 1 recommended**, the review
having changed none: the full ordered matrix of 16 pairings plus the reverse
order and the recovery, no deviation against HLD 22 because the landed F-235
rule stands, and the recovery fixture in the new `tests/shared_target.rs`.

## Lead amendment after design round 3

The coordinator applied round 3's confirmation directly (0 defects, 1 smell,
5 nitpicks). AC24's wrong readback is stated within two ULP of `0x3F646464`,
measured `0x3F646466` on the M4 Max tier A adapter, following the slab
fixtures' `within_two_ulp` convention. The amendment names are unified as
"the round 2 amendment", the in-scope list names the no-encode fixture, the
width sentence names every 1-wide row, and mutation control 2 lists AC18.

## Lead amendment after design round 2

The independent confirmation found 4 defects, 2 smells and 4 nitpicks. Each
ruling names the rows and sections it moved, and every changed fact was
re-executed in this session.

**D1, the real behaviour change.** The round 1 D3 paragraph declared that a
stack below a partly labelled overlay now shows through. That is false.
`labelmap.wgsl` discards only outside the grid (lines 18 to 19) and returns
the overlay texel at every in-grid fragment (line 21), and
`present_labelmap` writes background texels as `(0, 0, 0, 0)`
(`crates/ocelli-seg/src/labelmap.rs:130 to 136`), so the overlay texture
holds an opaque zero at every background texel. Every pipeline compiles with
`blend: None` and `wgpu::ColorWrites::ALL` (graph.rs:1494 to 1495), so an
overlay draw replaces every texel of its grid whether the pass loads or
clears. The two real changes the grouped branch makes are named in the
round 1 D3 paragraph, the state-transition row and the LLD sentence: a slab
that is the first pass into a clean grouped target now clears instead of
loading, which is AC26's change, and an overlay later into a grouped target
loads, so only pixels outside its grid keep the earlier layer. Stack and
ray passes write their whole coverage, so nothing changes for them.

**The overlay-replaces divergence, stated plainly by the lead.** On a shared
target an overlay replaces rather than blends. cornerstone 5.8.2
alpha-composites the labelmap actor over the layers beneath it:
`labelmapActorStyle.js:182` sets the opacity of label 0 to 0
(`ofun.addPoint(0, 0)`), and filled segments draw at the segment alpha
times `fillAlpha` (labelmapActorStyle.js 68, 80 and 194 to 196). Ocelli's
overlay writes the presenter bytes, background included, with no blending.
The divergence is unreachable today because no production caller renders
two viewports into one texture (fact 19). This story does not change it.
The proposed follow-up backlog row for the coordinator to file, in the
backlog's row shape, with the next free F-ID and epic at filing time:

```text
| F-XXX | E19.11 | S49 | Overlay alpha compositing on shared targets: when a SegOverlay pass renders into a texture shared with other viewports it draws with cornerstone 5.8.2's alpha composite, label 0 at opacity 0 and filled segments at the segment alpha times fillAlpha as labelmapActorStyle.js sets them, instead of replacing every texel of its grid including the background texels present_labelmap writes as (0, 0, 0, 0), reachable only when a production caller registers two viewports into one texture | Rust | 1w | F-282 | pending |
```

**D2, AC20's wrong implementation cannot occur.** The early return at
graph.rs:4710 to 4717 precedes the marking call at 4718, so a tick that
cannot encode marks nothing under any verdict, and the raw-verdict
submission AC20 named is unreachable. AC20 is restated as a regression pin
of the landed early return with no rejection claim, and "AC20 submits
instead of returning Unavailable" is removed from mutation control 1, so
AC22 alone carries the raw-verdict rejection.

**D3, AC24 contradicted the AC23 shape.** The AC23 stack registers with the
`exact_chain` window, whose rescale is slope 1.0 and intercept 0.0, through
`StoredRoute::PreApplied` (graph.rs:1396). A `set_voi` carrying pair A's
rescale bits changes the rescale against that recorded pair, so
`content_stale` is set at graph.rs:2825 to 2834 and the row's claim that
only `dirty.voi` marks was false. AC24 now uses `set_voi` with
`exact_chain`'s own rescale, LINEAR_EXACT width 255.0 and the centre moved
to 100.0, and carries the hand-computed outputs: the display of the sourced
200.0 at the moved centre is `((200 - 100) / 255 + 0.5) * 255`, 227.5
exactly per PS3.3 C.11.2.1.3.2 as `voi.wgsl` lines 92 to 104 write it, so
the wrong readback is the red `0.89215684`, within two ULP of `0x3F646464`
(measured `0x3F646466` on the M4 Max tier A adapter, because WGSL f32
division is not correctly rounded). 227.5 is the correctly rounded f32
value, not the GPU's.

**D4, mark_dirty builds the stronger rows.** `mark_dirty` (graph.rs:2683 to
2696) refuses only `dirty.voi`, so a segmentation-only and a slice-only
encodable state exist. AC27 is the staged overlay at index 0 marked
segmentation-only through `mark_dirty` with the slab co-viewport, expecting
2 viewports and 0.048339844, the wrong data-only verdict giving 1 and the
overlay fill. AC28 is slice-only on the AC23 stack, expecting 2 viewports
and 0.048339844. `mark_dirty` is added to fact 8 and the consumer map, the
"no stronger row" sentences are retracted, and the fixture count is
corrected from 24 to 26.

**S1, AC23's dpr.** AC23 names dpr 1.0: the texel's CSS centre 0.5 maps
through the translated camera to image position 0.1, inside the image, so
texel 0 draws the grey and the wrong output is 0.78431373. Keeping dpr 2.0
would map the centre to image position -0.15, outside the image, and the
wrong output would be the clear colour 0.0, which cannot distinguish the
stack's draw from a bare clear. The row states the choice and the reason.

**S2, the F-235 quote.** F-235-design.md line 1452 states the rule on a
stale frame: "The first pass encoded into the target on that frame clears
it, every later pass into the same target loads". The grouped load op
extends that rule to every frame on a grouped target by the lead's ruling.
It does not match or complete it, and "What the specification does not
cover" item 6 now says so with the quote.

**Nitpicks.** N1 corrects the `ContextPoolRenderingEngine.js` range to 259
to 269. N2 states AC22's shape as stage once, then re-show the same image
twice. N3 says the AC2 to AC17 targets are 1 wide. N4 adds
`docs/lld/render-graph.md` to the write set.

## Normative source, transcribed

### HLD 22, dirty tracking, `docs/hld/19-render-graph.md` line 36

```text
- **Dirty tracking.** A viewport re-renders only when camera, VOI, slice,
  segmentation or data changed. Everything else is a no-op frame.
```

### HLD 22, the pipeline key and one submit, lines 34 and 38

```text
- **Pipelines compile at init**, keyed by (pass kind, blend mode, tier).
  Never compile a shader mid-frame.

- **One queue.submit() per frame** across all viewports, from the render
  worker's requestAnimationFrame.
```

Section 22 names no target sharing, no load op and no recomposite rule. The
Pass enum at lines 21 to 25 has no target field. The shared-target machinery
below is tree law, not HLD text.

### The landed shared-target rule, `docs/lld/render-graph.md` lines 93 to 114

This is the rule F-235 landed, quoted in full, because this story extends it.

```text
**A stale target recomposites while the staleness lasts.** When any viewport
rendering into a target is stale on a frame, every viewport rendering into
that target is marked dirty for that frame. The first pass encoded into the
target on that frame clears it, every later pass into the same target loads,
and a stale pass issues no draw whatever its kind or position. A stale stack
therefore shows the clear colour with any fresh slab drawn over it, a stale
slab shows the base layer beneath it, and a target holding only slabs never
keeps a stale composite. A stale viewport alone on its target clears. The
grouping compares registered views' textures, so it covers caller views. A
surface-bound viewport is excluded from the grouping, from every
first-into-target decision and from the co-target dirty marking, and the
graph enforces that rather than trusting the caller: the texture it
acquires is its own, so no viewport sharing its registered view is marked
or held back by it, and its staleness decides only whether it draws. The
first pass into an acquired surface texture clears it, because an
acquired texture's contents are undefined. The marking runs once per
tick, after the frame is known to encode and before the surface textures
are acquired. A tick that returns before the encode marks nothing, and
the target keeps the composite of the last encoded frame. A slab's
staleness is derived, its stamp's staged pair against the pass's recorded
pair, and a stack's or a caller view's is the content flag a rescale change
sets.
```

### The load-op state table, `crates/ocelli-render/src/graph.rs` lines 5155 to 5174

```rust
fn frame_load_op(
    bound: bool,
    stale_target: bool,
    first_into_target: bool,
    pass: PassKind,
) -> wgpu::LoadOp<wgpu::Color> {
    if bound {
        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
    } else if stale_target {
        if first_into_target {
            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
        } else {
            wgpu::LoadOp::Load
        }
    } else if pass == PassKind::Slab {
        wgpu::LoadOp::Load
    } else {
        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
    }
}
```

The function is unchanged by this story. What changes is the caller at
graph.rs:4872 to 4883, which passes `stale_target || grouped` as the second
argument, so the stale branch is taken for every grouped target. On a
single-viewport target with no stale viewport the kind table decides: a slab
loads, every other pass kind clears. The pipelines compile with `blend: None`
(graph.rs:1494), so a draw replaces every pixel it covers and a slab's absent
pixels are the only see-through pixels on its own layer.

### cornerstone3D 5.8.2, the shared offscreen canvas

Pinned `@cornerstonejs/core` 5.8.2 (`package.json` `version`), read at
`tools/oracle/node_modules/@cornerstonejs/core/dist/esm/RenderingEngine/`.
This design worktree has no `node_modules`, the directory being gitignored,
so the pinned files were read at the main checkout of this repository at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli` (`git worktree list`
names it), whose installed `@cornerstonejs/core` `package.json` prints
5.8.2. The `@cornerstonejs/tools` citation below is from the same install.

`TiledRenderingEngine.js` 188 to 209, `performVtkDrawCall`, transcribed:

```js
performVtkDrawCall() {
    const { offscreenMultiRenderWindow } = this;
    const renderWindow = offscreenMultiRenderWindow.getRenderWindow();
    const renderers = offscreenMultiRenderWindow.getRenderers();
    if (!renderers.length) {
        return;
    }
    for (let i = 0; i < renderers.length; i++) {
        const { renderer, id } = renderers[i];
        const viewportId = id.split('::')[0];
        if (this._needsRender.has(viewportId)) {
            renderer.setDraw(true);
        }
        else {
            renderer.setDraw(false);
        }
    }
    renderWindow.render();
    for (let i = 0; i < renderers.length; i++) {
        renderers[i].renderer.setDraw(false);
    }
}
```

`TiledRenderingEngine.js` 269, inside the loop that places each viewport's
renderer on the shared offscreen canvas:

```js
        renderer.setViewport(sxStartDisplayCoords, syStartDisplayCoords, sxEndDisplayCoords, syEndDisplayCoords);
```

`ContextPoolRenderingEngine.js` 259 to 269, the per-viewport render:

```js
        const allRenderers = offscreenMultiRenderWindow.getRenderers();
        allRenderers.forEach(({ renderer: r, id }) => {
            const baseId = id.split('::')[0];
            r.setDraw(baseId === viewport.id);
        });
        const widgetRenderers = this.getWidgetRenderers();
        widgetRenderers.forEach((viewportId, renderer) => {
            renderer.setDraw(viewportId === viewport.id);
        });
        renderWindow.render();
        allRenderers.forEach(({ renderer: r }) => r.setDraw(false));
```

Read together: one render window holds one VTK renderer per viewport, each
owning its rectangle of the shared canvas, and a frame flips draw flags and
renders the window once. A renderer that draws re-renders **every actor in
it**. There is no per-actor cached image to reuse, so a camera change on one
layer of a viewport redraws the whole renderer's scene, a volume actor
included, and nothing is uploaded. That is the cost this story accepts and
the cost the amendment names: a drag on one layer re-encodes its whole group,
a ray included, with no upload and no allocation, which matches cornerstone
redrawing every actor in a renderer.

`labelmapActorStyle.js` 182, in `@cornerstonejs/tools` 5.8.2
`dist/esm/tools/displayTools/Labelmap/`, transcribed:

```js
    ofun.addPoint(0, 0);
```

The opacity function starts at label 0, opacity 0, and filled segments draw
at the segment alpha times `fillAlpha` (labelmapActorStyle.js 68, 80 and
194 to 196). That is the alpha composite the overlay-replaces divergence
departs from, named under the round 2 amendment D1.

### The tier rule, `docs/hld/26-differentiating-capabilities.md` line 74

```text
A kernel with no fallback marks its feature unavailable; it never silently
produces a different answer.
```

## Facts measured for this plan

Every fact was executed in this session at `work/s48-design` `0f6e4558`.
Where a fact is a line number, the command is `sed -n` or `grep -n` on the
named file.

1. The story row is `docs/sprints/BACKLOG.md:405` and the sprint row is
   `docs/sprints/CURRENT_SPRINT.md:31`. Command:
   `sed -n '405p' docs/sprints/BACKLOG.md`.
2. The allocation note is `docs/sprints/allocation.json:6255`. Command:
   `sed -n '6255p' docs/sprints/allocation.json`.
3. The marking function is private:
   `fn mark_shared_targets_stale(&mut self)` at
   `crates/ocelli-render/src/graph.rs:4748`, called once, from `tick` at
   graph.rs:4718. It writes `state.dirty.data = true` at graph.rs:4766 for
   every index whose texture has a stale viewport. Command:
   `grep -n "mark_shared_targets_stale" crates/ocelli-render/src/graph.rs`.
4. The staleness verdict chain: `target_is_stale` graph.rs:5131,
   `slots_on_texture` graph.rs:5108, `viewport_is_stale` graph.rs:5079.
   `slots_on_texture` skips a surface-bound viewport at graph.rs:5113 to
   5124, so the grouping excludes a bound viewport in both directions.
5. `viewport_is_stale` returns the derived answer for a slab from its stamp's
   staged pair (graph.rs:5084 to 5095), `false` for a volume ray
   (graph.rs:5096), and `state.content_stale` for the rest (graph.rs:5097).
6. `set_voi` sets `content_stale = true` at graph.rs:2834, and only there,
   and only when the rescale changed: the comparison at graph.rs:2783 to
   2784 is bits of slope and intercept, so a same-rescale chain marks no
   staleness. It refuses a `SegOverlay` with `PassHasNoUniform` before that
   point (graph.rs:2752 to 2754). So the kinds that can hold a stale state
   are the stack and the slab. Command:
   `grep -n "content_stale = true" crates/ocelli-render/src/graph.rs`.
7. The recovery routes mark exactly one viewport. `upload_stored` writes
   `state.dirty.data = true` at graph.rs:3192 and clears the stale flag at
   graph.rs:3341 and 3348 through `apply_upload_decision`. `commit_slab`
   calls `mark_slab_blend`, which writes `state.dirty.data = true` at
   graph.rs:4288 for the slab alone. `rebind` and `rebind_stored` write
   `state.dirty = Dirty::full()` at graph.rs:2551 and 2652 for the rebound
   viewport alone. Command:
   `grep -n "state.dirty.data = true" crates/ocelli-render/src/graph.rs`,
   which lists 3116, 3192, 3487, 3834, 3910, 3988, 4071, 4288, 4550 and
   4766, every one a single viewport.
8. The other dirt routes are also single-viewport: `set_view` marks
   `dirty.camera` at graph.rs:2960 and refuses a non-stack pass
   (graph.rs:2928 to 2929), `set_stack_interpolation` marks it at 3019,
   `bind_surface` at 2439 and `reconfigure_surface` at 2494,
   `select_colour_lut` marks data at 3116,
   `set_opacity` at 3910, `set_shade` at 3988, `set_clip_planes` at 4071,
   `show_labelmap` marks segmentation and data at 4549 to 4551,
   `set_representation` marks segmentation at 4337, `bind_volume_ray` marks
   data at 3834, `drop_ray_bound_to` marks data at 3487, `set_voi` marks
   `dirty.voi` at graph.rs:2823, the device-loss recovery writes
   `Dirty::full()` for every viewport at graph.rs:4616, and `mark_dirty`
   ORs camera, slice, segmentation and data at graph.rs:2691 to 2694 and
   refuses only `dirty.voi` with `GraphError::VoiViaMarkDirty`
   (graph.rs:2684 to 2686), so a caller can build a segmentation-only or a
   slice-only encodable state, the route of the round 2 amendment's AC27 and AC28.
   Command:
   `sed -n '2683,2696p' crates/ocelli-render/src/graph.rs`.
9. Dirt clears only after a successful encode, graph.rs:4943. The
   marking runs after the frame is known to encode and before the surfaces
   are acquired: the early return at graph.rs:4710 to 4717 precedes the
   call at 4718. A tick with no encodable viewport and no fusion due marks
   nothing.
10. The load op for an unbound viewport is computed at graph.rs:4872 to
    4883 as `frame_load_op(false, stale_target, first_into_target, kind)`.
    With no stale viewport on the target, `first_into_target` is not
    consulted and the kind decides: a slab loads, every other kind clears
    (graph.rs:5169 to 5173). The amendment adds `grouped` to the second
    argument at that call site.
11. `viewport_encodable` is `fn viewport_encodable(...) -> bool` at
    graph.rs:5035. It requires `state.dirty.any()`, a compiled pipeline for
    the viewport's key, a GPU slot, and `gpu_binding_ready` (graph.rs:5035
    to 5061). `gpu_binding_ready` at graph.rs:5063 to 5071 returns true for
    a stack, and for the other kinds requires the matching staged binding,
    so a slab registered but never shown and an overlay after
    `set_representation(Contour)`, which drops `slot.labelmap`
    (graph.rs:4340 to 4342), are never encodable. Command:
    `sed -n '5035,5071p' crates/ocelli-render/src/graph.rs`.
12. The two pinned viewport counts the new rule changes are
    `crates/ocelli-render/tests/slab.rs:548`, the second tick of
    `an_absent_slab_pixel_is_not_painted_zero` (the fixture starts at 476),
    and `crates/ocelli-render/tests/slab.rs:1098`, the recovery tick of
    `a_stale_slab_leaves_the_base_layer_in_the_shared_target_intact` (the
    fixture starts at 996). Both assert `viewports: 1` on a frame where one
    viewport of a shared target is dirty and the other is clean.
    Command: `grep -n "viewports: 1" crates/ocelli-render/tests/slab.rs`.
13. The surface-grouping fixtures are
    `a_surface_bound_viewport_groups_with_nothing_on_its_registered_target`
    (graph.rs:6611) and
    `a_surface_bound_slab_groups_with_nothing_and_clears_when_stale`
    (graph.rs:6845). Their `viewports: 1` assertions sit at graph.rs:6743,
    6761, 6784, 6801 and 6982, 7019, 7046. They stay at 1 under the new
    rule, because the bound viewport is outside every grouping, so the
    stored viewport's texture groups with nothing and the bound viewport's
    dirt marks no co-target. Command:
    `grep -n "viewports: 1" crates/ocelli-render/src/graph.rs`.
14. The shared-target fixtures live in `tests/slab.rs`, whose
    `colour_target` helper (slab.rs:258) creates two views of one texture.
    The fixtures are at slab.rs 476, 996, 1130, 1252 and 1388. No other
    test file creates two views of one texture. Command:
    `grep -rn "colour_target(" crates/ocelli-render/tests/`.
15. The four pass kinds' pinned outputs, used by the new fixtures:
    a stack sourced 200.0 under `exact_chain` draws the grey 200/255
    (slab.rs:1458 to 1463 pins it as `stack_grey`), a slab staging pair A's
    mean draws red 0.048339844 (slab.rs:1058), a volume ray over
    bricks 100 and 200 with both steps resident draws
    `two_brick_colour()` 0.39215686 with alpha 0.75
    (raycast.rs:48 to 52, and `assert_ray` at 441 checks red, green, blue
    and alpha), and a segmentation overlay draws its one-entry fill
    `(10, 20, 30, 128)` (labelmap.rs:5 and 292 to 293). The pair constants
    are slab.rs:675 to 678 and the AC8 window is slab.rs:672, with the
    hand computation in the comment at slab.rs:712 to 724.
16. The volume-ray fixture pattern is `open_ray`, `place_pair` and
    `draw_ray_table` (raycast.rs:459, 474 and 485, the body running to
    568): a 1 by 1 by 2 volume, `sync_volume`, `upload_brick`,
    `bind_volume_ray`, one tick, readback. Each ray uses one ready brick
    holding two samples, `place_pair` (raycast.rs:474 to 479) and
    `ready_bricks().len() == 1` (raycast.rs:519 to 520). The overlay
    pattern is the device fixture `shown_labelmap_matches_the_presenter`
    (labelmap.rs:253) with its `show_labelmap` call at 282, the style
    helper `style_on` at 89, and the readback helper `readback_plane` at
    labelmap.rs:184. The same fixture pins that an unstaged overlay's tick
    returns `Unavailable` (labelmap.rs:274 to 278).
17. wgpu is pinned at 30.0.1 and `TextureView::texture()` exists there.
    Command: `grep -n "pub fn texture"
    ~/.cargo/registry/src/*/wgpu-30.0.1/src/api/texture_view.rs`, line 30.
    The grouping compares through it, so a fixture needs no new wgpu API.
18. The gpu gate is `cargo test -p ocelli-render -- --ignored
    --test-threads=1` (bin/ocelli.sh:506) and needs a real adapter. This
    host is an Apple M4 Max (`sysctl -n machdep.cpu.brand_string`), the
    host F-235's fixtures ran on.
19. No production caller renders two viewports into one texture today. The
    wasm canvas registers one viewport per row and binds a surface to it
    (canvas.rs:277 register, 291 bind_surface), so every wasm viewport is
    surface-bound and outside every grouping. The oracle candidate
    registers one viewport (gpu_candidate.rs:88). Commands:
    `grep -rn "\.register(\|\.register_stored(" crates/ocelli-wasm/src/
    tools/oracle/src/` and the reads above.
20. The parity surface has no row for dirt, shared targets, recompositing
    or load ops. Command:
    `grep -n "dirt\|shared target\|recomposit\|load op"
    docs/hld/B-parity-surface.md`, which prints nothing.
21. Tier C is refused at graph creation with `GraphError::TierCUnavailable`
    at graph.rs:1783 to 1784, and `set_opacity` refuses it again at
    graph.rs:3867 to 3868. graph.rs:325 to 327 is the error variant's
    declaration. The graph holds no device on tier C. Command:
    `sed -n '1780,1786p' crates/ocelli-render/src/graph.rs`.
22. F-202's exact write set (F-202-design.md:1927 to 1960) names no
    `crates/ocelli-render` path. F-246's draft names
    "ocelli-render/src/interpolation.rs and existing raster/stack graph
    setters" as its providers (F-246-design.md:85), and the stack graph
    setters live in graph.rs, so graph.rs may have a concurrent writer
    during S48.
23. `Dirty` has the five flags camera, voi, slice, segmentation and data
    (graph.rs:252 to 263), `any()` is the disjunction (278), and
    registration starts a viewport `Dirty::full()` (267, used at 1401).
24. `store_overlay` sets segmentation and data together (graph.rs:4549 to
    4551) after staging, and an equal-content slab restage still marks data
    through `mark_slab_blend` (the comment at graph.rs:4238 to 4240).
    Commands: `sed -n '4545,4552p' crates/ocelli-render/src/graph.rs` and
    `sed -n '4236,4244p' crates/ocelli-render/src/graph.rs`.
25. `set_view` writes the camera through `device_camera` and marks
    dirty.camera (graph.rs:2955 to 2961), refusing a dpr that fails
    `usable_ratio` (`crates/ocelli-render/src/extent.rs:25` to 27). The
    pan is the x translation lane, `translated[12] = -0.4` in
    `tests/view.rs:545` to 546, whose comment at 560 records that CSS 0.25
    plus a translate of -0.4 is outside the image. Command:
    `grep -n "translated\[12\]" crates/ocelli-render/tests/view.rs`.
26. The tier B vehicles are `read_section_18_3`, whose graph is created
    with capacity 1 at `crates/ocelli-render/src/tier_b.rs:106`, and
    `read_stage_one_pairs`, whose graph is created with capacity 2 at
    tier_b.rs:401 and whose two viewports bind two separate textures at
    tier_b.rs:410 and 438, so no tier B frame ever groups two viewports.
    Command: `sed -n '104,108p' crates/ocelli-render/src/tier_b.rs` and
    `sed -n '399,412p'` and `sed -n '436,440p'`.
27. The overlay pass writes every texel of its grid. `labelmap.wgsl`
    discards only outside the grid (lines 18 to 19) and returns the loaded
    texel at every in-grid fragment (line 21), and `present_labelmap`
    writes segment 0 as `Rgba8 { 0, 0, 0, 0 }`
    (`crates/ocelli-seg/src/labelmap.rs:130 to 136`), so background texels
    carry an opaque zero. Every pipeline compiles with `blend: None` and
    `wgpu::ColorWrites::ALL` (graph.rs:1494 to 1495). Commands:
    `sed -n '13,22p' crates/ocelli-render/shaders/labelmap.wgsl`,
    `sed -n '130,136p' crates/ocelli-seg/src/labelmap.rs` and
    `sed -n '1492,1496p' crates/ocelli-render/src/graph.rs`.
28. cornerstone 5.8.2 alpha-composites the labelmap actor:
    `labelmapActorStyle.js:182` is `ofun.addPoint(0, 0)`, the background
    label's opacity, and filled segments draw at the segment alpha times
    `fillAlpha` (labelmapActorStyle.js 68, 80 and 194 to 196). The file is
    `tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/
    displayTools/Labelmap/labelmapActorStyle.js` at the installed 5.8.2
    pin, read from the main checkout per the normative source note.
    Command: `awk 'NR==182' ...labelmapActorStyle.js`.
29. The AC24 window arithmetic. `voi.wgsl` lines 92 to 104 write
    LINEAR_EXACT as `x <= c - w/2 -> ymin`, `x > c + w/2 -> ymax`, else
    `((x - c) / w + 0.5) * (ymax - ymin) + ymin`, transcribed from
    PS3.3 C.11.2.1.3.2. At centre 100.0 width 255.0 the sourced 200.0 is in
    range and the display is `((200 - 100) / 255 + 0.5) * 255`, 227.5
    exactly (`0x43638000`), so the readback red is 227.5 over 255,
    `0x3F646464`, 0.89215684, as the correctly rounded f32 result. The GPU
    reads within two ULP of it, `0x3F646466` measured on the M4 Max tier A
    adapter. Command: `sed -n '92,104p'
    crates/ocelli-render/shaders/voi.wgsl` and the recomputation in this
    session's notes.

## What the specification does not cover

1. Shared render targets. HLD 22's Pass enum has no target field and its
   dirty list names no target. Two viewports rendering into one texture
   through two registered views, the grouping that collects them, the
   load-op state table and the stale recomposite are tree law from F-038,
   F-039 and F-235, transcribed above. This story extends that tree law and
   adds nothing the HLD would contradict.
2. Whether the co-marking needs a deviation from HLD 22's "only when"
   sentence. The co-marked viewport's own camera, VOI, slice, segmentation
   and data did not change. The landed stale rule already marks co-viewports
   dirty and landed without a deviation, and the co-mark is data-level dirt
   the graph itself owns. Open question 2 is decided: no deviation, the
   landed F-235 rule stands.
3. How many fixtures "each pass kind pairing" asks for. Decided: the full
   ordered matrix, 16 pairing fixtures, plus the reverse-order fixture AC18
   and the recovery regression AC1.
4. What `FrameOutcome::Submitted::viewports` counts for a co-marked
   viewport. The plan decides: it counts, because the viewport encoded.
   This is what changes the two pinned counts in fact 12.
5. A fusion-only frame. Under the amended verdict the marking marks nothing
   on a frame whose only encode is the fusion view, for the routes these
   fixtures reach: the dirty route requires an encodable viewport by
   definition, and the stale route implies one for every pass kind whose
   blend compiles, because a slab's staleness requires its staged binding
   and a stack's binding readiness is unconditional. The one exception is a
   Mip stack, whose blend compiles no pipeline, named under Verification.
   The landed position of the call, after the availability check and
   before the surfaces are acquired, is kept.
6. The grouped load op. The HLD says nothing about load ops. F-235's pass 2
   amendment states the rule on a stale frame, F-235-design.md line 1452:
   "The first pass encoded into the target on that frame clears it, every
   later pass into the same target loads". Round 2's lead ruling extends
   that rule to every frame on a grouped target. The landed code expressed
   it through the stale branch alone, so on a clean grouped target the kind
   table decided and a later pass could clear earlier same-frame layers.
   The two observable changes of the extension are named under the round 2
   amendment D1: a first-pass slab clears instead of loading, AC26's
   change, and a later overlay loads, keeping the earlier layer at the
   pixels outside its grid. Stack and ray passes write their whole
   coverage, so their kind-table answers and their grouped answers draw the
   same pixels.

## Problem and reproducer

**The filed defect, traced on this tree.** A stack at index 0 and a slab at
index 1 render into one texture through two registered views, the shape
`colour_target` (slab.rs:258) builds. No surface is bound, so both group.

1. The stack's content is pre-applied. `set_voi` on the stack with a changed
   rescale sets `content_stale = true` for the stack alone (fact 6).
2. The next tick: the target holds a stale viewport, so
   `mark_shared_targets_stale` marks both viewports `dirty.data` (fact 3).
   Both encode. The stack's pass is first into the target, so on a stale
   target it clears, and being stale it draws nothing. The slab loads and
   draws its layer. The target now holds the slab's layer over the clear.
   Dirt clears on both (fact 9).
3. The caller recovers the stack through `upload_stored` with the same
   samples. The upload clears `content_stale` and marks only the stack
   `dirty.data` (fact 7). The slab is clean.
4. The next tick: nobody is stale, so the marking marks nothing. Only the
   stack is dirty and it encodes alone. Its pass is a stack, so under the
   landed code the kind table clears. The clear erases the slab's layer,
   which step 2 drew and nothing redraws. The composite is the stack's
   layer alone. The slab's layer is wiped.

The review reproduced exactly this on the Metal tier A adapter: the recovery
tick returned `Submitted { viewports: 1, passes: 1 }` and the slab's pixel
read the stack's pair-B display where the slab's layer should stand.

The slab's recovery does not wipe, because a slab loads on a clean target,
so the base layer survives beneath it, which is what
`a_stale_slab_leaves_the_base_layer_in_the_shared_target_intact` already
pins through its recovery step. The wipe needs the recovering viewport to be
a clearing kind, and the only clearing kind that can hold a stale state is
the stack. A caller-view stack recovers through `rebind` the same way, and
`rebind` marks `Dirty::full()` for the rebound viewport alone (fact 7).

**The general defect the story row states.** The staleness is incidental.
Any route of fact 8 that marks one viewport of a shared target leaves the
co-viewport undrawn on that frame, and the dirty viewport's pass then either
clears the target or draws over every pixel of the old composite. A camera
move on one stack of a shared pair erases the slab drawn over it. A restage
of one slab of a slab pair erases the other slab's layer, because the
restaged slab's present pixels cover it. The rule the story row states
repairs every one of these: when one viewport on a shared target is redrawn,
every viewport on that texture is redrawn in index order on the same frame.

**Why no existing test is red.** The five shared-target fixtures of fact 14
pin frames where every co-viewport is marked, by registration's
`Dirty::full`, by the stale rule, or by both viewports being dirtied, and
the two frames they pin that have only one viewport marked are exactly the
defect's signature: `an_absent_slab_pixel_is_not_painted_zero`'s second
tick and `a_stale_slab_leaves_the_base_layer_in_the_shared_target_intact`'s
recovery tick assert `viewports: 1` on them. The first survives only
because an all-absent slab draws nothing, the second because the
recovering viewport is a slab whose load keeps the base beneath it. No
fixture drives the frame after a single-viewport recovery of a clearing
kind, which is the wipe.

## Scope, API and compatibility

In scope: the private marking function in `crates/ocelli-render/src/graph.rs`
and its doc comment, the load-op call site in `encode_frame` at
graph.rs:4872 to 4883, the two pinned counts and their comments in
`crates/ocelli-render/tests/slab.rs`, and a new
`crates/ocelli-render/tests/shared_target.rs` holding the pairing matrix,
the five route rows, the reverse-order fixture, the recovery regression,
the never-ready fixture, the no-encode fixture and the two-slab withdrawal
fixture.

Non-goals: `frame_load_op` itself, which stays exactly as F-235 landed it,
the function's body and its unit rows untouched. The surface-bound
exclusion, which stays. The fusion view, which encodes outside the viewport
loop and owns no shared target. Tier C, which holds no device. Any public
signature: the marking function is private and the call-site change is one
argument, so no public API changes and no caller changes. The two
production callers of fact 19 register no shared target, so no production
behaviour changes.

The rules, stated once.

**The marking rule.** On a frame that encodes, for every texture that more
than one grouped viewport renders into, if any grouped viewport rendering
into that texture is stale, or is dirty and `viewport_encodable`, every
grouped viewport rendering into that texture is marked `dirty.data`.
Grouped means returned by `slots_on_texture`, which already excludes
surface-bound viewports in both directions. A single-viewport target groups
with itself and the rule is a no-op there, which keeps the landed sentence
that a viewport alone on its target keeps the state table.

**The composite rule.** A grouped target with more than one viewport takes
`frame_load_op`'s stale branch: the first pass encoded into it clears and
every later pass loads. A single-viewport target keeps the kind table. A
stale pass draws nothing whatever the grouping. On a clean grouped target
the two observable changes are the round 2 amendment D1's: a slab first
into it clears instead of loading, AC26's change, and an overlay later
into it loads, keeping the earlier layer at the pixels outside its grid.
A stack or a ray writes its whole coverage either way. On a shared target
an overlay replaces rather than blends, the round 2 amendment's stated
divergence, which this story does not change.

Compatibility: `FrameOutcome::Submitted::viewports` counts the co-marked
viewports, because they encoded. That and the grouped load op are the only
observables a caller sees on a shared target, and no production caller has
one. The two test fixtures of fact 12 are updated to the new counts with
their readbacks unchanged.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `RenderGraph::tick` (graph.rs:4663) | the renamed marking function, called at graph.rs:4718 after the availability check and before `acquire_dirty_surfaces` | once per encoding frame | every grouped viewport on a dirtied shared target encodes in index order |
| `upload_stored` graph.rs:3148, `show_slab` graph.rs:4177, `bind_volume_ray` graph.rs:3508, `show_labelmap` graph.rs:4363, `set_view` graph.rs:2912, `set_voi` graph.rs:2734, `set_opacity` graph.rs:3861, `select_colour_lut` graph.rs:3052, `rebind` graph.rs:2515, `mark_dirty` graph.rs:2683 | one viewport's dirt each, `mark_dirty` ORing the four flags it accepts | the dirt sources the rules propagate | the co-viewports encode on the same frame |
| `encode_frame` graph.rs:4806 | `frame_load_op` at graph.rs:4872 to 4883, second argument `stale_target \|\| grouped` | the state table on a single-viewport target, the stale branch on a grouped one | the recomposite per pass kind and index order |
| `bind_surface` graph.rs:2411 | `SlotState::surface_bound` | the exclusion in both directions, enforced by the debug assert at graph.rs:4676 | the surface fixtures' counts stay at 1 |
| `FrameOutcome::Submitted::viewports` | the encode counter | counts every viewport that encoded, co-marked ones included | the two updated fixtures assert 2 |

The graph owns both rules. No caller policy, unit or rounding changes. The
dirt routes keep their own semantics, and the rules only add marks and
widen one load-op branch.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| `tick`, shared target, one grouped viewport dirty through any route of fact 8 | the frame encodes | every grouped viewport on that texture is marked `dirty.data`, all encodable ones encode in index order, the outcome counts them | a viewport that cannot encode keeps its dirt and is named by `Unavailable` |
| `tick`, the frame after a recovery upload or rebind on a shared target | the recovering viewport dirty, the co-viewports clean, nobody stale | the co-viewports are marked, all encode, the composite is the index-order recomposite and the layer drawn on the stale frame survives | a refused upload writes nothing and marks nothing, the last composite stands |
| `tick`, a grouped target, more than one viewport, no staleness | any pass encoded into it | the stale branch of the load op: the first encoded pass clears, every later pass loads, so a first-pass slab clears instead of loading, the AC26 change, and a later overlay keeps the earlier layer only at the pixels outside its grid, stack and ray draws unchanged | a kind-table load at a later pass into a grouped target is the rejected behaviour, AC26 |
| `tick`, a surface-bound viewport dirty | `set_voi` or `set_view` on a bound viewport | no co-target is marked, the bound viewport draws into its acquired texture | the stored viewport does not encode, its count stays 1 |
| `tick`, no encodable viewport, no fusion due | the only dirty viewport cannot encode | the tick returns before the marking, the target keeps the last composite | `Unavailable` names the viewport, twice in a row for the same input |
| `tick`, single-viewport target | any dirt | the state table's rule, no co-marking, the grouping holds one viewport | unchanged from F-235 |
| `tick`, stale target | the landed F-235 rule | the stale branch: the first pass clears, later passes load, the stale pass draws nothing, and the co-mark now follows the amended verdict | the stale route of the verdict is F-235's own |

Invariants that span consumers: the dirt flags are graph state, one owner.
The marking is idempotent and monotone, so the single pass over indices that
the function already uses stays correct, because a mark written for one
index only ever lands on the same texture's slots and a texture with no
initial dirt or staleness never gains a mark.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| `Dirty` flags per viewport | the graph's own setters and the public routes | viewport id, not address | the successful encode at graph.rs:4943 clears them | a tick that returns earlier keeps every mark, a repeated equal dirt route re-marks harmlessly |
| the shared target's composite | the frame's passes, in index order | the texture behind the registered views | the single `queue.submit` | a refused request before the submit leaves the last composite standing, the recovery row above names the retry |

The rules add no resource, no allocation and no commit point. The cached
composite's validity inputs are every grouped viewport's pass state, dirt
and staged bytes, and the marking rule makes the frame revalidate all of
them whenever one changes. A refused request, for example an `upload_stored`
that fails its length check, marks nothing and the last usable composite
stands, which is the landed refusal behaviour of the upload routes
themselves.

## Numbered acceptance inventory

All fixtures are `#[ignore]`d GPU fixtures in the new
`crates/ocelli-render/tests/shared_target.rs` unless the row names
`tests/slab.rs`, and all run under `bin/ocelli.sh gate gpu` on the M4 Max
host. The shared target is the `colour_target` shape, two views of one
`Rgba32Float` texture, no surface bound. The AC2 to AC17 targets are 1
wide, `colour_target(device, 1)`, as are AC18, AC20 and AC22 to AC25, AC27
and AC28, and the AC1 and AC26 targets are 2 wide (round 2 nitpick N3). The dirtied viewport is at
index 0 and the co-viewport at index 1 unless the row says otherwise, so
frame 1's composite is the index-order recomposite and the index-1
viewport's output.

Every staging's window and route, named once here and cited by the rows.

- The stack stagings draw the display input named, under the `exact_chain`
  window, `tests/slab.rs:223` to 249, LINEAR_EXACT centre 127.5 width 255
  output 0 to 255: the first sources 200.0 and draws 0.78431373, the second
  sources 100.0 and draws 0.39215686. A stack whose dirt route is
  `upload_stored` is owned through `register_stored` and staged through
  `upload_stored` with that input as its samples, because `upload_stored`
  refuses a viewport with no stored texture (`UploadError::NotStored`,
  graph.rs:3358 to 3368), and the exact_chain modality is identity, so the
  staged value is the input. The rest register through `register` with a
  source texture.
- The slab stagings stage through `show_slab`. The first carries pair A,
  `SLOPE_A` and `INTERCEPT_A` (slab.rs:675 to 676) with the AC8 window
  (slab.rs:672), over the samples 2371.5 and 2372.5 under `Average`, whose
  staged pair is `0x44E7C30D` and `0x44E7C30E`, whose shader-order mean is
  `0x44E7C30E`, and whose display is 12.32666015625, the red 0.048339844
  (slab.rs:712 to 724 hand-computes this). The second carries the
  exact_chain window, LINEAR_EXACT centre 127.5 width 255, and stages a
  single `Present(50.0)` under `Average`, whose mean is the sample and whose
  display is 50.0, the red 0.19607843.
- The ray stagings carry `Pass::VolumeRaycast` with `blend: Composite`,
  `voi: params(&exact_chain(127.5, 255.0))`, `axis: RayAxis::Slice`,
  `from_far: false`, and `StoredRoute::Tabled { first: 0, count: 256 }`
  (raycast.rs:505 to 515). The first ray's volume is `place_pair(100, 200)`
  synced as `VolumeId(1)`, one ready brick holding both samples, and draws
  `two_brick_colour()` 0.39215686 with alpha 0.75. The second ray's volume
  is `place_pair(200, 200)` synced as `VolumeId(2)`, a distinct id, and
  draws 0.58823529 with the same alpha 0.75.
- The overlay stagings register `Pass::SegOverlay` with
  `BlendMode::Composite` and stage through `show_labelmap` with
  `LabelStyle { fill: true, outline: false }`, as `tests/slab.rs:1443` to
  1446 does. Each overlay's grid is 1 by 1 with the one segment index, on
  the 1-wide targets of the overlay rows, so the grid covers the target.
  The first is a one-entry table `(10, 20, 30, 128)` and draws
  the fill 0.03921569, 0.07843137, 0.11764706, 0.50196078. The second is a
  one-entry table `(40, 50, 60, 200)` and draws 0.15686275, 0.19607843,
  0.23529412, 0.78431373. The changed table the overlay dirt route stages is
  a one-entry `(60, 70, 80, 200)`, the changed fill.

The dirt routes are the production routes, one per row: `upload_stored` with
the same samples for a stack, `show_slab` with the same image for a slab,
`bind_volume_ray` with the same source for a ray, `show_labelmap` with a
changed colour table for an overlay, for AC23 to AC25 the `set_view`,
same-rescale `set_voi` and representation round-trip routes named there, and
for AC27 and AC28 the `mark_dirty` segmentation-only and slice-only routes
named there. `show_slab` with the same image marks data even on equal content
(graph.rs:4238 to 4240), and `bind_volume_ray` marks data at graph.rs:3834,
so each route dirties exactly its viewport, facts 7 and 8.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | The filed defect, end to end. Stack at index 0 owned via `register_stored` with pair A and staged with `upload_stored(&[2371.5, 2372.5])`, slab at index 1 staging pair A over a present 2371.5 at pixel 0 and absent at pixel 1 under `Average`, one 2x1 target. Frame 1 reads 0.036132813 at pixel 0 and 0.048339844 at pixel 1. `set_voi` stack pair B, tick: both encode, the stale stack clears and draws nothing, the slab redraws pixel 0, pixel 1 is the clear colour. `upload_stored` stack with the same samples, tick: the outcome is `Submitted { viewports: 2, passes: 2 }`, pixel 0 is 0.036132813, the slab's pair-A layer drawn on the stale frame, and pixel 1 is 0.5244140625, the stack's pair-B display | the recovery regression fixture, `gate gpu` | the recovery marks only the uploaded viewport, so the frame after it reports 1 viewport and reads 0.5 at pixel 0, the stack's pair-B display, with the slab's layer erased | implementation, on the M4 Max host |
| AC2 | Stack dirties, stack co-viewport. Frame 1 both staged and drawn, the composite the index-1 stack's 0.39215686. `upload_stored` the index-0 stack with the same samples, tick: 2 viewports, the composite still 0.39215686 | pairing fixture, `gate gpu` | no co-marking: 1 viewport and the composite 0.78431373, the index-0 stack's clear | implementation, on the M4 Max host |
| AC3 | Stack dirties, slab co-viewport. Frame 1 composite the slab's 0.048339844. Dirt the stack, tick: 2 viewports, composite 0.048339844 | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite 0.78431373 | implementation, on the M4 Max host |
| AC4 | Stack dirties, volume-ray co-viewport. Frame 1 composite the ray's 0.39215686 and alpha 0.75. Dirt the stack, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the stack's grey | implementation, on the M4 Max host |
| AC5 | Stack dirties, overlay co-viewport. Frame 1 composite the overlay fill. Dirt the stack, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the stack's grey | implementation, on the M4 Max host |
| AC6 | Slab dirties, stack co-viewport. Frame 1 composite the stack's grey. `show_slab` the index-0 slab with the same image, tick: 2 viewports, composite the stack's grey | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the slab's 0.048339844, the slab's present pixels covering the co-viewport | implementation, on the M4 Max host |
| AC7 | Slab dirties, slab co-viewport, distinct stagings. Frame 1 composite the index-1 slab's 0.19607843. Dirt the index-0 slab, tick: 2 viewports, composite 0.19607843 | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite 0.048339844 | implementation, on the M4 Max host |
| AC8 | Slab dirties, volume-ray co-viewport. Frame 1 composite the ray's 0.39215686. Dirt the slab, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the slab's mean | implementation, on the M4 Max host |
| AC9 | Slab dirties, overlay co-viewport. Frame 1 composite the overlay fill. Dirt the slab, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the slab's mean | implementation, on the M4 Max host |
| AC10 | Volume ray dirties, stack co-viewport. Frame 1 composite the stack's grey. `bind_volume_ray` the index-0 ray with the same source, tick: 2 viewports, composite the stack's grey | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the ray's 0.39215686 | implementation, on the M4 Max host |
| AC11 | Volume ray dirties, slab co-viewport. Frame 1 composite the slab's mean. Dirt the ray, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the ray's colour | implementation, on the M4 Max host |
| AC12 | Volume ray dirties, volume-ray co-viewport, distinct stagings. Frame 1 composite the index-1 ray's 0.58823529. Dirt the index-0 ray, tick: 2 viewports, composite 0.58823529 | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite 0.39215686 | implementation, on the M4 Max host |
| AC13 | Volume ray dirties, overlay co-viewport. Frame 1 composite the overlay fill. Dirt the ray, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the ray's colour | implementation, on the M4 Max host |
| AC14 | Overlay dirties, stack co-viewport. Frame 1 composite the stack's grey. `show_labelmap` the index-0 overlay with the changed colour table, tick: 2 viewports, composite the stack's grey | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the overlay's changed fill, the one-entry `(60, 70, 80, 200)` | implementation, on the M4 Max host |
| AC15 | Overlay dirties, slab co-viewport. Frame 1 composite the slab's mean. Dirt the overlay, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the overlay's changed fill | implementation, on the M4 Max host |
| AC16 | Overlay dirties, volume-ray co-viewport. Frame 1 composite the ray's colour. Dirt the overlay, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the overlay's changed fill | implementation, on the M4 Max host |
| AC17 | Overlay dirties, overlay co-viewport, distinct stagings. Frame 1 composite the index-1 overlay's (40, 50, 60, 200) fill. Dirt the index-0 overlay with the changed table, tick: 2 viewports, same composite | pairing fixture, `gate gpu` | no co-marking: 1 viewport, composite the index-0 overlay's changed fill, the one-entry `(60, 70, 80, 200)` | implementation, on the M4 Max host |
| AC18 | The reverse index order. Stack at index 1 owned through `register_stored` and staged with `upload_stored(&[200.0])` under the exact_chain window, slab at index 0 staging the first pair-A staging, frame 1 composite the stack's grey. `upload_stored` the stack with the same samples, tick: 2 viewports and the composite the stack's grey, because the stack's draw is the last pass into the grouped target and replaces every pixel. The count is the discriminating observation, since the composite is the same with and without the co-marking | the reverse-order fixture, `gate gpu` | a marking that reaches only later indices: the slab at index 0 stays clean and the frame reports 1 viewport | implementation, on the M4 Max host |
| AC19 | The bound exclusion is unchanged. Both surface-grouping fixtures of fact 13 keep every assertion, including the four and three `viewports: 1` steps, because a bound viewport is in no grouping either way | the existing fixtures run unchanged, `gate gpu` | a grouping that includes a bound viewport, which would mark the stored viewport when the bound one is dirtied and flip those counts to 2 | implementation, on the M4 Max host, reusing F-235's fixtures |
| AC20 | The landed early return, pinned. Overlay at index 0, stack at index 1, frame 1 drawn. `set_representation(Contour)` drops the overlay's binding and marks it dirty, the stack clean. Tick: `Unavailable { viewport: overlay }`, the composite stands. A second identical tick: `Unavailable` again and the composite still stands, because the tick returns at graph.rs:4710 to 4717, before the marking call at 4718, so the clean stack is never marked under any verdict. Both ticks are asserted | the no-encode fixture, `gate gpu` | no rejection claimed, the row pins the landed early return, which the round 2 amendment D2 records no verdict can bypass, so there is no wrong implementation to reject | implementation, on the M4 Max host |
| AC21 | The two updated counts. `an_absent_slab_pixel_is_not_painted_zero`'s second tick asserts 2 viewports with the readback still the stack's grey, and `a_stale_slab_leaves_the_base_layer_in_the_shared_target_intact`'s recovery tick asserts 2 viewports with the readback still 0.51220703 | the two updated fixtures in `tests/slab.rs`, `gate gpu` | the old counts, which are the defect's own signature on those frames | implementation, on the M4 Max host |
| AC22 | The amended verdict's encodable route. Capacity 3. A slab at index 0 on the shared target registered and never shown, so it keeps its registration dirt and is never encodable, a stack at index 1 on the same target staged and drawn, and a slab at index 2 on its own single-view target. Tick 1, the stack's staging tick: 1 viewport. The unrelated slab is then staged once with `show_slab` of the same image and ticked, and the same image is re-shown and ticked twice more, three unrelated-target ticks in all, each a fresh data mark on the unrelated viewport: each of the three ticks reports 1 viewport, and the shared target's stack pixel stands at 0.78431373 throughout | the never-ready fixture, `gate gpu` | the raw `Dirty::any()` verdict, which sees the never-ready slab's eternal dirt and marks the now-clean stack, reporting 2 viewports on each of the three unrelated-target ticks | implementation, on the M4 Max host |
| AC23 | The camera route. Stack at index 0 sourced 200.0, slab at index 1 staging pair A over 2371.5 and 2372.5 under `Average`, one 1-wide target. `set_view` the stack with the translated camera of `tests/view.rs:545 to 546`, `translated[12] = -0.4`, at dpr 1.0, so the texel's CSS centre 0.5 maps through the camera to image position 0.1, inside the image, and texel 0 draws the grey. Frame 1: 2 viewports, composite the slab's 0.048339844. After the `set_view`, tick: 2 viewports, composite 0.048339844 | the camera-route fixture, `gate gpu` | a verdict on `dirty.data` alone: 1 viewport, the stack's own clear and draw leaving 0.78431373 at texel 0, the slab's layer erased. dpr 2.0 would map the centre to image position -0.15, outside the image, and the wrong output would be the clear colour 0.0, which cannot distinguish the stack's draw from a bare clear, so the row names dpr 1.0 | implementation, on the M4 Max host |
| AC24 | The VOI route without staleness. The AC23 shape, the stack registered with `exact_chain`'s own rescale, slope 1.0 and intercept 0.0, through `StoredRoute::PreApplied` (graph.rs:1396). `set_voi` the stack with that same rescale, LINEAR_EXACT width 255.0 and the centre moved to 100.0, so the bits comparison at graph.rs:2783 to 2784 is false, no `content_stale` is set at graph.rs:2825 to 2834, and only `dirty.voi` marks at graph.rs:2823. Per PS3.3 C.11.2.1.3.2 as `voi.wgsl` lines 92 to 104 write it, the sourced 200.0 is in range and its display is `((200 - 100) / 255 + 0.5) * 255`, 227.5 as the correctly rounded f32 value, the red within two ULP of `0x3F646464` (measured `0x3F646466` on the M4 Max tier A adapter), 0.89215684 (fact 29). Tick: 2 viewports, composite the slab's 0.048339844 | the voi-route fixture, `gate gpu` | a verdict on `dirty.data` alone: 1 viewport, the stack's clear and draw at the moved centre leaving 0.89215684 within two ULP, the slab's layer erased | implementation, on the M4 Max host |
| AC25 | The segmentation route's restore path. Overlay at index 0 staged with the one-entry `(10, 20, 30, 128)` table, slab at index 1 staging pair A under `Average`, one 1-wide target. Frame 1: 2 viewports, composite the slab's 0.048339844. `set_representation(Contour)`, `set_representation(Labelmap)`, then `show_labelmap` with the same grid, lut and style, which restores the binding the round trip dropped and marks the overlay. Tick: 2 viewports, composite the slab's 0.048339844 | the round-trip fixture, `gate gpu` | the stale-only verdict, F-235 unchanged: the round trip sets no staleness, nothing is marked, the overlay alone encodes, 1 viewport and the composite the overlay's fill | implementation, on the M4 Max host |
| AC26 | The grouped load op. Two slabs on one 2-wide target, both pair A under `Average`. Slab0 at index 0 stages present at pixel 0 and absent at pixel 1, slab1 at index 1 stages absent at pixel 0 and present at pixel 1. Frame 1: 2 viewports, pixel 0 is 0.036132813 and pixel 1 is 0.048339844. `show_slab` slab0 restaged to withdraw pixel 0, presenting 2372.5 at pixel 1. Tick: 2 viewports, pixel 0 is the clear colour 0.0 and pixel 1 is 0.048339844 | the two-slab withdrawal fixture, `gate gpu` | the kind-table load: slab0's pass loads, the withdrawn pixel keeps slab0's old draw and reads 0.036132813 | implementation, on the M4 Max host |
| AC27 | The segmentation-only route. The AC25 shape, the staged overlay at index 0 with the one-entry `(10, 20, 30, 128)` table, the slab co-viewport at index 1, one 1-wide target. `mark_dirty` the overlay with segmentation alone, which graph.rs:2684 to 2686 permits because only `dirty.voi` is refused. Tick: 2 viewports, composite the slab's 0.048339844 | the segmentation-route fixture, `gate gpu` | a verdict on `dirty.data` alone: 1 viewport, the overlay's own clear and fill draw leaving the fill 0.03921569, 0.07843137, 0.11764706, 0.50196078, the slab's layer erased | implementation, on the M4 Max host |
| AC28 | The slice-only route. The AC23 shape, no `set_view`, so the stack keeps the registration camera at dpr 1.0. `mark_dirty` the stack with slice alone. Tick: 2 viewports, composite the slab's 0.048339844 | the slice-route fixture, `gate gpu` | a verdict on `dirty.data` alone: 1 viewport, the stack's clear and draw leaving 0.78431373, the slab's layer erased | implementation, on the M4 Max host |

Every row's red state is today's tree: the fixtures are written first, the
recovery regression, the pairings, the route rows and the withdrawal are run
before the fix, and each is observed failing on its named wrong output.
After the fix the same fixtures are green, and the mutation controls in
Verification are run once.

One scope note the round 1 D2 ruling carries with it, restated after round
3's D4: AC25's overlay re-stage sets the data flag together with
segmentation (fact 24), so a dirty.data-only verdict passes AC25, and the
dirty.data-only rejection rests on AC23, AC24, AC27 and AC28, the last two
through `mark_dirty`'s segmentation-only and slice-only states. AC25
rejects the stale-only verdict on both observations and pins the restore
path.

## Approach

The smallest implementation in the transcribed source.

1. Rename the private `mark_shared_targets_stale` (graph.rs:4748) to
   `mark_shared_targets` and extend its verdict. The loop shape stays. For
   each index with a slot and no bound flag, the condition becomes: the
   texture has any grouped viewport that is stale, which is the existing
   `target_is_stale`, or any grouped viewport that is dirty and
   `viewport_encodable` (graph.rs:5035), which the function now reaches
   through the tick's pipelines, keys and tier. The mark stays
   `state.dirty.data = true`. The single pass stays correct because a mark
   written during the pass only lands on slots of the same texture and a
   texture with no initial dirt or staleness never gains one. The verdict
   allocates nothing: it iterates existing state and the grouping iterator.
2. In `encode_frame`, compute `grouped` for the unbound branch as
   `slots_on_texture(registry, gpu, texture).count() > 1` and pass
   `stale_target || grouped` as `frame_load_op`'s second argument
   (graph.rs:4875 to 4882). The function at graph.rs:5155 is unchanged, and
   `count()` on the grouping iterator allocates nothing. The bound branch
   keeps its placeholders, because a bound viewport is in no grouping.
3. Rewrite the two doc comments to state the rules in the story row's and
   the amendment's words, keeping the bound-viewport paragraph and the
   runs-once position, and naming the grouped branch and the encodable
   route.
4. Update the two counts and the two comments in `tests/slab.rs` named in
   fact 12. The comments that say only one viewport encodes are rewritten
   to say the co-viewport redraws beneath or over.
5. Write `tests/shared_target.rs`: one self-contained helper module with
   the shared target, the four kind stagings in two variants each with the
   windows and routes named in the acceptance preamble, the dirt routes
   including the three amendment routes and the two `mark_dirty` routes,
   and the readback helpers copied in shape from slab.rs, raycast.rs and
   labelmap.rs, which are separate test crates so nothing can be imported.
   Then one function per AC row: the recovery regression, the 16 pairings,
   the reverse order, the no-encode fixture, the never-ready fixture, the
   five route rows and the withdrawal fixture, 26 functions.

Rejected alternatives: marking inside each dirt route, which spreads one
rule over a dozen setters and misses the next route someone adds. A
per-texture recomposite flag held beside the slots, which adds state for the
same effect. Clearing every pass into a dirty grouped target, which erases
the layers the later passes must load, where the rule clears once at the
first encoded pass and every later pass loads, F-235's pass 2 rule
completed for grouped targets. Clearing a single-viewport target against
the kind table, which would wipe a lone slab's absent-pixel compositing.
Extending the mark to `Dirty::full()`, which fabricates camera and VOI dirt
the co-viewport's own state does not justify and which `mark_dirty` refuses
to take from a caller. A raw `Dirty::any()` verdict without the encodable
route, which AC22 kills.

## Dependencies, write ownership and resources

Depends on F-235, which is landed on this tree, and on nothing else. The
backlog row's dependency cell names F-235 and the allocation's
`depends_eids` names E6.9, the same story.

The write set, in order:

1. `crates/ocelli-render/src/graph.rs`, the marking function, its rename
   and its doc comment, and the load-op call site.
2. `crates/ocelli-render/tests/slab.rs`, the two counts and two comments.
3. `crates/ocelli-render/tests/shared_target.rs`, new.
4. `docs/lld/render-graph.md`, the paragraph at lines 93 to 114, written by
   `/complete-feature` step 9 per the round 2 nitpick N4, not by this
   story's implementation diff.

No manifest, no shader, no other crate, and no other tracked prose. Concurrent writers: F-246's draft
names the stack graph setters as its providers (fact 22), and those live in
graph.rs, so graph.rs may have a concurrent writer in S48. This story's
graph.rs change is confined to one private function, its comment and one
call-site argument, and the safe order is to land this diff first or rebase
the later story over it. F-202's write set names no ocelli-render path. The
gpu gate is an exclusive resource: it runs serially with
`--test-threads=1` and two workers running device tests on one machine
contend for the adapter, the contention `docs/sprints/CURRENT_SPRINT.md`
warns about, so the fixtures run when no other worker holds the adapter.

## Verification and evidence reuse

Focused checks, in order, reading each exit code from the command itself:

```text
bin/ocelli.sh check ocelli-render
bin/ocelli.sh test  ocelli-render
bin/ocelli.sh clippy ocelli-render
bin/ocelli.sh gate gpu
bin/ocelli.sh gate prose
```

`gate gpu` is the story's evidence gate: it runs every ignored test in
ocelli-render serially, which covers the new file, the two updated
fixtures and every F-235 shared-target fixture that must stay green. The
final profile is the sprint profile over the integrated tree, per the
normal workflow.

Evidence reuse: F-235's five shared-target fixtures and two surface
fixtures are the regression set for the load-op table and the bound
exclusion, and AC19 reuses them without edits. The frame_load_op unit rows
in `the_load_op_clears_the_first_pass_into_an_acquired_texture`
(graph.rs:6043 to 6075, floor-runnable) are reused unchanged, because the
story does not touch that function.

Mutation controls, per HLD 27.3, each run once with the fixtures green and
reverted:

1. Force the verdict's encodable route off, leaving raw `Dirty::any()`:
   AC22 reports 2 on each of the three unrelated-target ticks. Revert.
2. Force the verdict stale-only, F-235 unchanged: AC1, the pairings, AC18,
   AC23 to AC25 and AC27 to AC28 go red on their named wrong outputs. Revert.
3. Drop the grouped flag from the load-op call: AC26's withdrawn pixel
   reads 0.036132813. Revert.

What no fixture kills, stated plainly, two statements. Moving the marking
call before the availability check is observationally equivalent under the
amended verdict in every state these fixtures build, because each route
that can fire implies an encodable viewport on the texture, which is
exactly what the availability check tests. The call keeps its landed
position because that is the landed rule and this story does not move
landed behaviour without a story asking for it. A state that would
distinguish the positions needs a grouped viewport that is stale yet not
encodable, which needs a stack blend with no compiled pipeline, the Mip
stack, on a shared target, and no row here builds one. And the grouped
branch's second observable change, a later overlay loading outside its
grid, is not discriminated by these fixtures, because every overlay grid
in the plan is 1 by 1 on a 1-wide target, so the overlay's draw covers the
whole target and its load and its clear produce the same pixels. A grid
narrower than its target is the state that would distinguish them, and no
row builds one. The slab change is pinned, AC26, and the count rows are
pinned, so the rule itself is evidenced either way.

What invalidates the evidence: any change to `frame_load_op`, to
`slots_on_texture`, to `viewport_encodable`, to the bound flag's invariant,
to the dirty flags' meaning, or to any dirt route's marking. A tolerance is
not touched, so no tolerance record applies.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none, the extended verdict and the grouped count
  iterate existing state and allocate nothing, and the tick's one encoder
  is unchanged
- unsafe: none
- Tier A (WebGPU): full. The rules are kind-agnostic and tier-agnostic, and
  the fixtures run under Metal on the M4 Max host through `gate gpu`
- Tier B (WebGL2): full, no new vehicle. The changed code reads no format,
  no limit and no backend. The tier B vehicles are `read_section_18_3`, a
  capacity-1 graph over one caller view (tier_b.rs:106), and
  `read_stage_one_pairs`, whose two viewports bind two separate textures
  (tier_b.rs:401, 410 and 438), so no tier B frame ever groups two
  viewports and both rules are inert there whichever way they bind. The
  existing tier B probe stays green unchanged
- Tier C (CPU): not applicable. The graph refuses tier C at creation with
  `TierCUnavailable` (fact 21) and holds no device, so there is no shared
  target and no frame to mark. The CPU raster in `src/cpu.rs` has one
  plane and one target and no grouping to extend

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture, GPU, ignored | the recovery regression AC1, the 16 pairings AC2 to AC17, the reverse order AC18, the no-encode regression AC20, the never-ready verdict AC22, the route rows AC23 to AC25 and AC27 to AC28, the grouped load op AC26 | `crates/ocelli-render/tests/shared_target.rs`, new, 26 functions, under `bin/ocelli.sh gate gpu` |
| fixture, GPU, ignored, updated | the two count updates AC21 with readbacks unchanged | `crates/ocelli-render/tests/slab.rs` |
| fixture, GPU, ignored, reused | the bound exclusion AC19 and the load-op table | the existing F-235 fixtures, run unchanged |
| unit, floor | `frame_load_op`'s branch rows stay pinned, unchanged by this story | `src/graph.rs`, `the_load_op_clears_the_first_pass_into_an_acquired_texture`, existing |
| golden | none. No production caller renders a shared target, so no oracle frame changes | not applicable |

There is no new floor-runnable unit test, and the plan says so plainly
rather than leaving the gap quiet. The verdict reads the grouping and
`viewport_encodable`, and the grouping compares wgpu texture identity,
which no device-free test can construct. The pure decision that could be
extracted would restate the rules and assert nothing the fixtures do not.
The GPU fixtures are the evidence, as they are for F-235's shared-target
rows.

## Parity surface covered

None. `docs/hld/B-parity-surface.md` has no row for dirt tracking, shared
targets, recompositing or load ops, measured by the command in fact 20.
The story is hardening of tree law that the parity surface does not model.

## Deviations

None. The co-marking extends the landed F-235 rule, which itself marked
co-viewports dirty beyond HLD 22's own-input list and landed without a
deviation, and the grouped load op extends that rule's own pass 2 amendment
to every frame on a grouped target by the round 2 lead ruling. Open
question 2 is decided on that basis. The overlay-replaces divergence on a
shared target is a known behaviour gap against cornerstone 5.8.2, recorded
with a proposed follow-up row under the round 2 amendment D1, not a
deviation against an HLD section.

## LLD impact

`docs/lld/render-graph.md`, the paragraph at lines 93 to 114, gains the
dirt sentence beside the staleness sentence and the grouped sentence beside
the load-op sentence: dirt on one layer of a shared target reaches every
layer, every viewport on the texture redraws in index order on the same
frame, a grouped target's first pass clears and later passes load, a
viewport that cannot encode triggers no mark, the bound exclusion and the
runs-once position are unchanged, and the two count changes are named with
the grouped branch's two observable changes, a first-pass slab clearing and
a later overlay loading outside its grid, with the overlay-replaces
divergence and the proposed follow-up row beside them, and with the
cornerstone cost sentence that a drag on one layer re-encodes the group
with no upload and no allocation. `/complete-feature` step 9 writes it.

## User-facing documentation impact

No change. The rules change no public name, no public signature and no
example behaviour. No production caller registers two viewports into one
texture today, measured by fact 19, so the folder viewer, the showcase and
the wasm canvas cannot observe the new counts or the grouped load op. The
three documents name no symbol this story adds, renames or changes,
checked with `grep -n "mark_shared\|shared target" README.md
examples/folder-viewer/src/use.html examples/folder-viewer/src/more.html`,
which finds nothing. Should the implementer find a sentence that describes
the old one-viewport recovery, it is fixed in the same diff per
`/implement-feature` section 7.

## Open questions

All three of round 1 are decided, by the lead's review of that round, in
the sense the plan recommended, and none is reopened by the amendment.

1. **How many fixtures does "each pass kind pairing" ask for?** Decided:
   option (a), the full ordered matrix. 16 pairing fixtures with the
   dirtied viewport at index 0, plus the reverse-order fixture AC18 and
   the recovery regression AC1. The two roles have different observables
   and the story's title is the general rule. Preserved from the lead's
   round 1 review.
2. **Does the co-marking need a deviation row against HLD 22's dirty
   list?** Decided: option (a), no deviation. The landed stale rule
   already marks co-viewports dirty beyond the own-input list and landed
   without one, and the mark is data-level dirt the graph owns. The
   grouped load op extends F-235's own pass 2 amendment to every frame on
   a grouped target. Preserved from the lead's round 1 review.
3. **Where the recovery regression lives.** Decided: option (a), the new
   `tests/shared_target.rs`, beside the matrix it shares the helper with.
   Preserved from the lead's round 1 review.

The open item the round 1 review left, whether a stronger
segmentation-only rejection row could exist, is closed by the round 2 amendment D4:
`mark_dirty` refuses only `dirty.voi`, so AC27 builds the
segmentation-only encodable state and AC28 the slice-only one, and both
reject the dirty.data-only verdict. No open question remains. **Status**
stays draft for the round 3 review.
