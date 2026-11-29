# F-246, Nearest and linear display interpolation controls in the showcase

**Status**: approved
**Epic ref**: E38.41
**Sprint**: S48
**Estimate**: 3w, provisional scheduling estimate, re-estimate if the bounded display path exceeds it.

## Operator ruling on measurement order, 2026-11-23

In the S49 design round the operator ruled that every release measurement
runs in one batch on an idle F-216-class host near the end of the sprint.
This supersedes the ordering in Approach step 1 and in the S48 carry, which
had the six-measurement baseline taken first. The baseline is now taken in
that batch from a worktree at the S49 base commit `410a747f`, which holds no
F-246 code, with the same six subjects, the same harness and the same release
build as the after measurement on the tip. Implementation may proceed before
the batch. The baseline stays an open acceptance input until the batch runs,
and nothing else in this plan changes: no subject, workload, tolerance or
threshold.

## Lead amendment after the design re-review, 2026-11-20

The independent re-review of both staged plans returned verdict F-246 D1 S2
N1 in its first pass and F-246 D1 S2 N4 in its second, which confirms the
replacement fixture's arithmetic as settled. This amendment applies the
findings of both passes as a lead amendment the process allows. It changes no approved decision and no tolerance. Completion,
implementation and merging stay blocked. Where an earlier sentence is
superseded, this amendment names it and the earlier text stays.

### D1, the noninteger LUT-order fixture, replaced

Superseded: the paragraph after the acceptance inventory that begins "The
additional fixture uses stored values [[0,1],[2,5]]", through its sentence
"Use this row through the actual native and remote display consumers."

The rule the review states: for each named consumer, the quantizer that
consumer applies, and inputs whose correct-order and wrong-order values land
on distinct bytes under that quantizer. The two consumers on composition
82d5cfa7 quantize Grey differently. The native preview rounds once through
`display_index(display, 255)` (`display_byte`, `preview.rs:1709`, rule at
`colour.rs:519`), half up. The remote `CpuRaster` with the Grey preset and a
LINEAR window over output 0..255 takes `linear_byte_ramp` (`colour.rs:433`,
selected at `cpu.rs:763` and `cpu.rs:796`) through `preset_index`
(`colour.rs:425`) to `reference_ramp_index` (`colour.rs:449`), the pinned
1024-bin ramp: coordinate `display / 255` clamped to half a bin, bin
`floor(coordinate * 1024)`, byte `round_half_even(bin / 1023 * 255)`.

The old inputs fail the rule on the ramp consumer. Their correct blend
4335/32 = 135.46875 and their corners-rounded-first blend 1085/8 = 135.625
both fall in ramp bin 544 (coordinates 0.53125 and 0.53186), byte 136 under
both, so the row could not reject blending pre-rounded bytes on exactly the
consumer where the ramp applies, and a test asserting 135 there would fail a
correct implementation.

The replacement keeps every structural choice and changes only the stored
values and the window centre: stored [[0,3],[2,4]], rescale 1/0, LINEAR
centre 2.75 width 4, output 0..255, Grey, no invert and no mask. The weights
at index (.25, .75), target 4x4 pixel (1, 2), stay the AC2 weights
(.1875,.0625,.5625,.1875).

PS3.3 C.11.2.1.2 gives c' = 2.25, w' = 3, lower 0.75 and upper 3.75. The
corner display values are f(0) = 0 by the ymin branch, f(3) = 191.25,
f(2) = 106.25 and f(4) = 255 by the ymax branch, saturating both ends as
before. Exact rational arithmetic per order:

- Correct, window each corner then blend once:
  0.0625 * 191.25 + 0.5625 * 106.25 + 0.1875 * 255 = 3825/32 = 119.53125.
- Corners rounded to bytes first, then blended:
  0.0625 * 191 + 0.5625 * 106 + 0.1875 * 255 = 955/8 = 119.375.
- Stored values blended first, then windowed: the stored blend is
  33/16 = 2.0625, and ((2.0625 - 2.25) / 3 + 0.5) * 255 = 1785/16 = 111.5625.
- Nearest at that point selects stored 2, display value 106.25.

Every value is dyadic and every per-operation binary32 evaluation in the
tree's own operation order (`apply_window`, `lut.rs:798`, `blend_points`,
`interpolation.rs:214`) returns the identical value, checked this session
with exact f32 emulation, without a new tolerance.

Both consumers' bytes, recomputed by exact arithmetic:

| Order | Value | Native rounding | Native byte | Ramp coordinate | Ramp bin | Ramp byte |
|-------|-------|------------|-------------|-----------------|---------|-----------|
| Correct | 119.53125 | floor(120.03125) | 120 | 0.46875 exactly | 480 | 120 |
| Corners-first | 119.375 | floor(119.875) | 119 | 0.468137 | 479 | 119 |
| Stored-first | 111.5625 | floor(112.0625) | 112 | 0.4375 exactly | 448 | 112 |
| Nearest | 106.25 | floor(106.75) | 106 | 0.416667 | 426 | 106 |

The correct order and the corners-first wrong order straddle the half-integer
119.5 and the ramp bin boundary 480 * 255 / 1024 = 119.53125, which the
correct value sits on exactly, so both consumers separate them: native 120
against 119, ramp 120 against 119. The stored-first wrong order draws 112 on
both consumers and Nearest draws 106 on both. The corner bytes agree between
the two quantizers, 0, 191, 106 and 255, so the corners-first blend is one
number and the row needs no per-consumer split: 191.25 rounds to 191 under
`display_index` through floor(191.75) and under the ramp through coordinate
0.75 exactly, bin 768, byte round of 191.427, and 106.25 rounds to 106 under
both through bin 426 and byte round of 106.203. The ramp's round-half-even
byte rule meets no exact tie at any value in the table, so the half-even and
half-up readings agree everywhere here. One sensitivity to name when the
test is written: the correct value's ramp coordinate times 1024 is exactly
480.0, the lower edge of bin 480, so an implementation that accumulates the
blend in a different order and loses one ulp reads bin 479 and byte 119,
the same byte as the corners-first wrong order. The assertion pins the
tree's own operation order, which the amendment paragraph above already
fixes. Mutation of a weight, origin, row
stride, mode invalidation and late-response guard keeps failing the
intended semantic assertion, unchanged from the superseded paragraph.

### S, the browser suites that exist

Superseded: the `worker.mjs` names in the write set ("browser/
interpolation.mjs, worker.mjs, readout.mjs, preferences.mjs, aspect.mjs"),
in AC9's observation cell and in the Tests table's browser row. F-202's
composed landing built no `worker.mjs` suite. The suites that exist are
`tests/browser/remote-display.mjs`, `src/render-worker.test.ts`,
`src/decode-worker.test.ts` and `src/page-remote.test.ts`, and each
control's row belongs in the one that already owns its layer:

- AC9's remote selection lifecycle, choose Linear after a settled Nearest,
  next frame publishes changed pixels, identical repeat does not republish,
  observed through generations, events and the canvas, extends
  `tests/browser/remote-display.mjs`, which already drives the real decode
  worker, render worker and canvas in the pinned browser. That is the
  observation AC9 names.
- The `commands` envelope's `interpolation` and `interpolationGeneration`
  fields, their validation and the mode-only empty batch are pinned in
  `src/render-worker.test.ts`, where F-202's `commands` envelope and worker
  field rules are unit tested.
- The page's interpolation generation paired with F-202's remote source
  generation, and the generation-tagged error restore, are pinned in
  `src/page-remote.test.ts`, which holds the page's remote-section tests.
- The write set entry for `src/decode-worker.test.ts` is dropped. It
  carries no F-246 control, because this story changes no decode-side
  message or field, and a write set names files the story writes.

The Tests table's browser row reads "interpolation.mjs and
remote-display.mjs" on the same reasoning: the new local suite covers the
selector and per-viewport rows, and F-202's existing remote suite covers
AC9.

### S, the correction section's evidence path

Superseded: the sentence in "Coordinator fixture arithmetic correction,
2026-11-18" that cites `/private/tmp/F246-F247-independent-mask-fixture`,
and this amendment's earlier citation of
`.claude/reviews/F-246-design-codex-pass-3.md` for the same evidence, which
re-review pass 2 found misattributed: that review examined the
pre-correction plan and recomputed the superseded `[[0,1],[2,5]]` fixture,
the very paragraph this amendment supersedes as non-discriminating, so it
holds no arithmetic for the 2026-11-18 LINEAR_EXACT correction. The
correction's evidence is the staged reviews
`.claude/reviews/F-246-F-247-mask-fixture-arithmetic-codex-pass-1.md` and
`.claude/reviews/F-246-F-247-mask-fixture-arithmetic-codex-pass-2.md`,
whose reviewers recomputed the corrected fixture's exact fractions and
elementary binary32 operations. Both are staged in the canonical sprint
index, pass-1 listed in its tree 5d0480c2 and pass-2 present as blob
de718ee3 in the repository's objects, and they are carried into the
composition by the coordinator.

### N, the packed discriminants verified

The sentence "Keep the eleven packed discriminants and Rust parser
unchanged" holds on this tree. `PackedCommand` declares eleven kinds, Fit
through Scroll (`packages/core/src/commands.ts:23`), and the parser matches
`KIND_FIT` 1 through `KIND_SCROLL` 11
(`crates/ocelli-viewport/src/boundary.rs:25` to `:45`, decoded at
`crates/ocelli-viewport/src/commands.rs:718`). Nothing is struck.

## Coordinator fixture arithmetic correction, 2026-11-18

The shared mask fixture uses LINEAR_EXACT centre 127.5 width 255 over output
0 to 255. PS3.3 C.11.2.1.3.2 then maps stored 0 to 0 and stored 128 to 128 before
quantization. The previous centre 128 width 256 mapped 128 to 127.5, so the
masked half blend was 191.25 and the Grey result 191, not 192. Rounding that
visible texel early would instead produce 192, rewarding the wrong order.
The corrected identity gives 191.5 and Grey 192, preserving the intended
fixture. The separate LINEAR 40/400 and user-invert controls stay unchanged.
Exact rational and independently stepped IEEE32 checks are at
`/private/tmp/F246-F247-independent-mask-fixture`. This factual correction
changes no tolerance or feature policy. Independent arithmetic review is
required before implementing either affected fixture. No native sampling,
browser acceptance or deferred performance observation is claimed here.

## Coordinator fixture correction, 2026-11-24, slice A review pass 1

AC12's invert control does not discriminate. LINEAR_EXACT centre 64 width
255 maps stored 0 to 63.5 in exact arithmetic, but `LutChain::apply`'s
binary32 operation order, (0 - 64) / 255 + 0.5 then times 255, gives
63.499996. Legacy Nearest then draws floor(63.999996) = 63 and inverts to
192, which is also what Linear draws, so the row cannot tell the two orders
apart. The control is replaced by stored 100 at LINEAR_EXACT centre 100
width 255 (PS3.3 C.11.2.1.3.2): (100 - 100) / 255 + 0.5 = 0.5 and 0.5 * 255
= 127.5, both exact in binary32. Legacy Nearest rounds 127.5 to the byte 128
and inverts to 127. Linear inverts the float to 127.5 and rounds once to
128. The mask sub-row of AC12, 160 against 159, is unchanged, and so is the
identity fixture and F-247's AC21, which uses only the identity case. This
correction changes no tolerance or feature policy.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section 7:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/23-performance-rules.md`, section 26:

> No allocation in the render loop.
> One queue.submit() per frame.
> Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.
> Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

`docs/hld/B-parity-surface.md`, AppendixB, relevant capability families:

> | Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
> | Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
> | Segmentation representations | 3 | Labelmap, contour, surface |
> | Adapters | 4 | SR TID 1500, SEG, RTSTRUCT, parametric map |

D-11 pins actual parity to cornerstone3D 5.8.2 rather than the nonexistent
version in the imported appendix. D-07 and F-X005 permit honest CPU volume
unavailability. User-facing delivery is in the single showcase viewer.

`docs/hld/15-lut-chain.md`, section 18.2, exact existing VOI formulas,
and section 18.3, its four required reference rows. Consumers reuse the one
LutChain and never recompute these in JavaScript.

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x > c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x > c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.1 -- SIGMOID. Requires w > 0.
// y = (ymax - ymin) / (1 + exp(-4 * (x - c) / w)) + ymin
```

| **Input (HU)** | **LINEAR** | **LINEAR_EXACT** | **Why this row** |
|----|----|----|----|
| −160 | 0.000 | 1.594 | LINEAR boundary is c'−w'/2 = −160 exactly; the comparison is \<=, so this clamps |
| 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
| 240 | 255.000 | 255.000 | LINEAR upper bound is c'+w'/2 = 239, so 240 clamps |
| −60 | 63.910 | 63.750 | Mid-lower quarter; catches sign and slope errors |

The transcribed table contains the known erroneous 1.594 lower-bound value.
D-13 corrects LINEAR_EXACT(-160) to 0.000. Tests use the formula, not that
printed value. LINEAR(40) is 127.819548..., rounded to 127.820 at three places.

`docs/hld/19-render-graph.md`, section 22:

> **Dirty tracking.** A viewport re-renders only when camera, VOI, slice, segmentation or data changed. Everything else is a no-op frame.

The HLD gives no in-plane interpolation formula. F-194's approved policy and
landed `crates/ocelli-render/src/interpolation.rs` provide it. Centre-origin
linear uses `(1-tx)*(1-ty)*p00 + tx*(1-ty)*p10 + (1-tx)*ty*p01 + tx*ty*p11`.
Missing nonzero-weight neighbours produce Outside, rendered opaque black.
Zero-weight neighbours are not read. Nearest uses `texel_of` with the
corner-origin coordinate. Never feed identical coordinate numbers to both
helpers and claim they describe the same geometric point.

## What the specification does not cover

The coordinator selects one per-viewport selector, Nearest and Linear,
default Nearest. No preference persistence or linked-mode propagation is
added. Reset restores geometry/window as before and retains this display
choice. A new series starts Nearest. This is in-plane display interpolation,
not F-261 between-slice sampling.

The local route rasterizes directly from its held samples into device-size
output. It does not resample already rounded preview bytes. The remote
route sets the existing CPU raster through a new session export. Both call
F-194's kernel, with the original LUT, colour and mask owners retained.
The native viewer remains independent of GPU availability. Remote F-202
continues its forced CPU route without requesting an adapter.

## Problem and reproducer

At sprint/s48 0f6e4558 the viewer has no selector. `paintGrey` uploads
source-sized bytes, `layoutViewport` resizes them through CSS and the
one-to-one path resamples anisotropic columns with JavaScript nearest.
The More interpolation row calls the selector absent. F-194's CPU setter
exists, but no session export exposes it. Merely toggling CSS smoothing
would leave the library sampling rule disconnected from the displayed image.

## Scope, API and compatibility

Keep existing `/preview` behavior when no display headers are supplied.
Add an optional display request on that route, resolved after the same
held-file, frame, window and changed-file validation:

```text
X-Ocelli-Interpolation: 0 | 1
X-Ocelli-Display-Width: positive u32 device columns
X-Ocelli-Display-Height: positive u32 device rows
```

All three headers must occur together, once each. Unknown modes, partial
sets, non-integers and checked product overflow refuse 400 with
`X-Ocelli-Error: interpolation`. A target with more than MAX_PIXELS
(8192*8192) refuses `too-large` before allocation. Apply the existing
GreyGate to target bytes and count every capacity. A refusal preserves the
last usable image and selected mode. Existing callers without the headers
retain source-size replies and their existing tests.

The display response carries target width/height separately from source
width/height. Add `X-Ocelli-Source-Width` and `X-Ocelli-Source-Height` for
this response only. Never overwrite the source dimensions in `FrameFacts`.
Use a concrete `DisplayRequest { mode: Interpolation, target: [u32; 2] }`
and `DisplayPreview { source: [u32; 2], preview: Preview }` inside the viewer.
Add `render_display_held(held, frame_request, display_request, workspace)`
with the concrete existing Workspace type. No new trait or generic wrapper.

For remote frames add `Session::set_interpolation(mode: u32)` and a wasm
`setCpuInterpolation(mode: u32)` result using the existing canvas-export
error convention. The real generated declaration and caller must agree.
The render worker consumes the choice in F-202's one-command-batch-per-frame
path, calls the setter, redraws and publishes through its owned canvas.
Use the existing worker `commands` envelope with an optional
`interpolation: 0 | 1` and `interpolationGeneration: u32` fields beside its transferred buffer. This is one
frame-batched worker control, not a new PackedCommand kind. Keep the eleven
packed discriminants and Rust parser unchanged. A mode-only batch carries
an empty command buffer, which the existing packer accepts. The page increments a per-viewport interpolation generation and pairs it
with F-202's existing remote source generation. Both new fields are present
or absent together. The worker
validates the fields, applies the packed buffer, calls setCpuInterpolation,
then publishes once. Pin the envelope and numeric export in worker and
actual wasm tests. No pixels reach the page.

Remote selection is an intent committed at successful batch dispatch, like
F-202's window controls. It is not a per-command redraw receipt. The worker
retains its last successfully published mode and retries a new mode with
the same generation after a failed blit. A terminal worker error envelope
carries that interpolation generation, remote source generation and previous
mode for a failed current trial,
so the page restores the selector only if that failed generation is still
current. A newer intent is never rolled back by an old failure. This
extends the existing error status, not a successful-command acknowledgement.
A retryable blit failure does not restore the page selector: keep the
pending intent, trial generation and prior pixels, then retry that same
trial. On success the canvas and selected intent agree. A terminal failure
cancels that trial before restoring worker/page mode, and never retries it.
Tests cover retryable blit failure -> status -> successful retry with both
selector and pixels checked, and an old failure racing a newer intent.
On trap, use F-202's named refetch/re-display path.

A waveform or video source refuses with a named sentence. No orthographic
or volume interpolation is introduced. Existing second-interpolant refusal
in RenderGraph remains intact. Nearest/Linear are offered only on drawable
image frames. Remote colour windowing remains subject to F-202's existing
availability, independently from interpolation of its RGB image.

## Display geometry contract

The native request rasterizes the whole unrotated image, never a cropped
viewport. For target integer device coordinate (dx,dy), the source
corner-origin coordinate is ((dx+0.5)*sourceWidth/targetWidth,
(dy+0.5)*sourceHeight/targetHeight). Nearest passes that to texel_of.
Linear subtracts 0.5 on both axes before the existing kernel. Pan/crop,
rotation and flips are shell placement of that whole output, not additional
native sampling inputs. Source dimensions remain unchanged.

For fit/zoom, compute unrotated targetWidth/Height by rounding the desired
picture extent times DPR, at least 1, checked against the target cap. Lay
out the canvas at exactly targetWidth/DPR by targetHeight/DPR. Use those
actual two axis scales in canvasPoint, annotation and reference-line
placement rather than assuming the old scalar scale still describes the
rounded canvas. Source-coordinate SVG viewBox remains original width/height.
Add independently derived anisotropic source-to-canvas and inverse cases.

One-to-one requests the unrotated alongColumns/alongRows extent from the
existing oneToOneExtents. The page copies that returned raster at integer
indices with only 90-degree permutations/flips into the aligned backing,
and places it at existing integer device ox/oy. Remove the legacy
oneToOneSource nearest lookup for these replies. Pan changes placement,
not sampling, and reuses the same target raster when its extent is stable.
An overlarge target refuses before changing view geometry or mode. Cache
identity includes source/file/frame, window/preset/invert/mask, mode and
unrotated target extent. DPR/geometry changes recompute that extent and
invalidate the layout even when extent happens to match. Do not claim a
native camera transform that this endpoint never consumes.

## Consumer and provider map

| Consumer | Provider | Policy and observable result |
|----------|----------|------------------------------|
| Local monochrome display | Existing selected LutChain, `value::stored_at`, F-194 kernel, existing display ramp | Apply LUT before blending, ramp/round once after blending |
| Local RGB, palette and ICC display | `colour::map_band`, `ColourWindow`, F-194 kernel | Stage 4 once, channel window once, then blend display channels |
| Remote render worker | Session setter and existing CpuRaster publication | Invalidate settled raster, redraw, publish, never transfer pixels to shell |
| Local source facts/readout/SVG | Original held/source dimensions and existing geometry | Target backing dimensions never become stored image dimensions |
| Tiles, one-to-one and magnifier | Same committed interpolation choice | Tiles use their own target extent. One-to-one anisotropic columns use the chosen native mode. Magnifier enlarges the currently presented result |
| F-247 mask | Its display substitution before F-194 blend | Hidden texels contribute the mask value, with no colormap applied to the mask |

## State transitions and invariants

| Start / event | Commit and output | Refusal / recovery |
|---------------|-------------------|--------------------|
| Nearest, choose Linear | Trial captures source/load/frame/window/mode/target geometry. Successful current draw commits mode and pixels together | Failed request keeps Nearest and old pixels, named sentence |
| Settled Linear, choose Nearest | Invalidate once, draw once, visible selector follows committed state | Invalid integer keeps Linear and old settlement |
| Same mode repeated | Validate request first, then idle if source and geometry are unchanged | An invalid target cannot bypass validation through same-mode idle |
| Resize, DPR, zoom, frame or window changes | New target key and generation, one request per RAF | Stale reply cannot resize or paint over the newer result |
| New series or source replacement | Invalidate pending display request, start Nearest | Late old response cannot replace dimensions, labels, pixels or control state |
| One-to-one and anisotropic data | Preserve existing aligned device placement, native chosen sampler supplies its column resampling | No silent nearest substitution while Linear remains selected |
| Unsupported source/mode or overlarge target | No configuration or canvas mutation | Valid retry succeeds without reopening source |

Interpolation is per viewport and never copied by window/scroll/zoom links.
Source geometry, source sample identity and target raster extent are separate.
F-205's first-paint hold applies to the new local draws. F-280's last landing
must preserve this display key when routing window changes.

## Ownership, commit and recovery

The viewport owns committed mode, trial token and target extent. The local
held frame and recipe keep their existing lifetimes. One target output is
admitted through GreyGate. Do not first allocate a source-size preview and
then a second target buffer. The display variant is charged to the existing
cache by actual target byte length and its full key, not source byte length.

Allocate row storage at request preparation outside pixel loops, with checked
lengths and fallible reserve. Native colour uses the existing ColourScratch and borrows
Workspace.scratch for the previous RGB row as three Stored slots per pixel.
This reuses the existing scratch capacity instead of adding a retained Vec.
Only one-row colour bands are needed. Do not borrow that scratch for a
second independent purpose while rendering this request. Map the two needed source rows, window each
channel with the existing ColourWindow, then blend. Source-row cache validity
includes held frame identity, frame index, selected window/invert/ICC and mask.
All capacities remain charged by the existing workspace_bytes fields.
With one-row bands the raw sum is at most 48*65535=3,145,680 bytes. The
previous-row portion is 3*65535 Stored values, below the existing
N_MAX_PIXELS scratch allowance. ColourScratch's one-row capacities are
no larger than its existing whole-row BAND_PIXELS reservation. Therefore
this adds no separate retained allocation beyond the already simultaneously
possible Workspace.scratch and ColourScratch capacities. Test a largest
mono scratch -> widest colour -> mono sequence and actual capacities.
The P*4MiB series pool and F-277 auto pool are separate concurrent owners,
not spare allowance for these rows. Reconcile the union with F-277's full
bound and refuse or trim retained growth beyond existing terms. No larger
total is authorized.

For remote monochrome, do not call today's full-frame reserve_source merely
to turn on Linear. It reserves RGB and display planes, 24 bytes per source
pixel. Reuse `display_linear`'s existing per-corner `display_of` path for
write_mono_linear instead of materializing a full display plane. For remote
RGB blend channels directly from its already prepared rgb_scratch through
the existing kernel, avoiding a second full three-plane display buffer.
Keep public reserve_source compatibility for existing callers. Add a
concrete RGB-only reservation method and route Session::draw_cpu_rgb's
existing reserve_source call through it, so selecting Linear does not
allocate the now-unused full display plane. Monochrome per-corner sampling
needs no new full-source reservation. Fallible reserve precedes mode
publication and draw. This session path must not allocate unused RGB
scratch on monochrome. No
allocation occurs inside the draw. Measure with the harness before changing
this path, then record the before/after observation without claiming a new
speed acceptance threshold.

Refuse before changing the mode if validation or reservation fails. On a
canvas publication failure keep previous usable pixels and mode and leave
the new generation unsettled for retry, using existing staging/accept logic.
Local mode commits only after current response publication succeeds.
For remote mode, the page commits dispatch intent and the worker commits
its drawable mode only after successful publication. The worker owns
rollback to its last published mode on terminal draw/validation failure.
On a failed blit it keeps previous visible pixels and the new trial
unsettled for retry. A mode-only invalid request does not advance generation.
The page uses the generation-tagged error status above to restore its UI,
with explicit tests for a newer intent racing an older failure.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Observation | Wrong implementation rejected | Stage / owner |
|----|-------------------------------|-------------|-------------------------------|---------------|
| AC1 | 2x2 display values [[0,100],[200,255]], target 1x1. Linear blend 138.75, final grey 139, Nearest 255 at the same geometric centre | Native fixture and real local browser canvas. Choose LINEAR_EXACT centre 127.5 width 255 with rescale 1/0 for this display identity | CSS-only selector, blending pre-rounded bytes, wrong coordinate origin | implementation then integrated / GLM |
| AC2 | At source index(.25,.75), weights(.1875,.0625,.5625,.1875), linear 166.5625 before final quantization. Swapping axes gives 116.5625 | Fixture and target 4x4 pixel(1,2) on AC1 source | Centre-only test hides swapped axes | implementation / GLM |
| AC3 | Unknown mode 2, partial headers, duplicate mode and target overflow refuse before output/configuration changes, including after settlement | Route tests plus native and actual wasm valid/refused/valid retry | Same-mode idle bypasses validation or refusal remembers bad mode | implementation and integrated / GLM |
| AC4 | Source larger than target, last centre with zero neighbour weight, fractional footprint outside image, negative/nonfinite mapped point | Shared kernel and both real consumers, opaque black for Outside, no clamping | Browser smoothing clamps an edge, downsampling is a stub | implementation / GLM |
| AC5 | Switch modes on local RGB, palette and ICC data at a fractional scale, then window/invert | Independent hand-derived channel fixtures through map_band and final canvas, compare native and remote where F-202 supports that state | ICC or window twice, palette index interpolated before palette lookup | implementation and integrated / GLM |
| AC6 | Two viewports use different modes through window, scroll, tile, fit, rotation, flip and linked zoom | Browser interpolation.mjs per-viewport pixels and selected values | Global mode or a link overwrites the target choice | integrated / GLM |
| AC7 | Held Linear reply, then Nearest/frame/source/resize change, then release old reply | Match file id, frame and all display headers, count held request. Assert pixels, labels, source dimensions and selector follow newest result | Prefetch held instead of display, stale resize mutates the sink | integrated / GLM |
| AC8 | One-to-one non-square pixels on DPR 1 and 2, Linear and Nearest produce their declared anisotropic column samples, marks/readout retain source coordinates | Real browser aligned output, independently calculated source point | Legacy JS nearest gather silently ignores Linear, target dimensions replace source | integrated / GLM |
| AC9 | F-202 remote monochrome and RGB: choose Linear after settled Nearest, next frame publishes changed pixels, identical repeat does not republish | Actual built wasm boundary/canvas and worker.mjs, inspect generation/events plus canvas | Export changes a field without invalidation or missing mono reservation causes Extent | integrated / GLM |
| AC10 | Largest admitted source width and target product limit, over-limit refusal, failure during reservation, valid retry | Native capacity counters and peak memory through viewer.resident_memory, actual wasm allocation refusal | Full-frame display scratch growth or uncharged second preview | implementation and measured / GLM |
| AC11 | Waveform/video/orthographic refusal, then supported image retry | Named UI refusal plus existing SecondInterpolant tests unchanged | Forced nearest presented as successful Linear | integrated / GLM |
| AC12 | Explicit identity display fixture: LINEAR_EXACT centre 127.5 width 255, source 0 and 128, first hidden with mask 255. At index 0.5 blend 191.5, grey 192. This fixture does not use LINEAR 40/400, whose unrounded centre is 127.819548 and would blend 191.409774, grey 191. Stops mask retains own color. Invert control: LINEAR_EXACT centre 64 width 255, stored 0 gives 63.5, user invert gives 191.5. At zero fraction Linear rounds 192 while legacy native Nearest rounds 64 then inverts to 191. With mask 128 beside that visible texel, final blend 159.75 rounds 160. Inverting the mask gives 159.25, rounds 159 | Hand-derived fixtures through native and remote consumers, update F-247's AC21 fixture definition to this identity case and retain the unrounded legacy-window case as a separate order discriminator | Blending rounded display bytes, inverting mask, colormapping mask or claiming the two legacy rounding orders commute | integrated / second lander |
| AC13 | Gate, docs and built caller describe actual availability | New suite registered in viewer-browser and description, preview pins, README/Use/More updates | Library numbers presented as usable selector without canvas | integrated / coordinator |

AC1's expected Linear 139 differs from a corner value and rejects a label-only
control. Its integer values alone do not establish quantization order.
The additional fixture uses stored values [[0,1],[2,5]], rescale 1/0,
LINEAR centre 2.25 width 4, output 0..255, Grey, no invert and no mask.
PS3.3 C.11.2.1.2 gives lower 0.25 and upper 3.25. The four unrounded display
values are [0,63.75,148.75,255]. At index(.25,.75), target 4x4 pixel(1,2),
the AC2 weights give 4335/32 =135.46875, final grey 135. Rounding the
corners first gives [0,64,149,255], blend 1085/8 =135.625, final 136.
Blending stored values first gives 17/8, then window 1275/8 =159.375,
final 159. Nearest at that point selects stored 2 and gives 149.
All four display corners and the correct weighted result are exactly
representable in binary32. Independent per-operation binary32 evaluation
of the specified formula gives the same values, without a new tolerance.
Use this row through the actual native and remote display consumers.
Mutation of a weight, origin, row stride, mode invalidation and late-response
guard must each fail the intended semantic assertion.

## Approach

1. Run the existing harness before changing CPU sampling. Record release
   viewer.first_image, viewer.window_step, viewer.scroll_rate,
   viewer.resident_memory and viewer.colour_frame on the allowed synthetic
   workloads, and render.first_frame on the existing runner. An unavailable
   representative observation remains unmet evidence, not a substitute time.
2. Expose the existing callback-based blend_points kernel as a documented
   function in ocelli-render, retaining its signature and all existing edge
   tests. It already has multiple callers, so no new trait or generic is
   invented. Local and remote sample providers share its arithmetic.
3. Add display.rs in the viewer. Resolve the monochrome window through the
   existing preview selection once, reuse stored_at for corners, use bounded
   colour rows for palette/ICC, and quantize through existing render/pixel
   providers. Nearest retains local preview's existing byte-then-user-invert rule.
   Linear uses final display floats: apply user invert to each unmasked
   float before mask substitution, then interpolate, then quantize once.
   Mask values are never inverted. This is a stated half-tie difference
   from legacy Nearest, not an assertion that those orders commute. No JavaScript LUT math.
4. Extend preview route parsing and reply metadata, full display cache keys,
   GreyGate admission and counted Workspace capacities. Legacy route tests
   remain unchanged. Add privacy-safe errors with no data values.
5. Add session/canvas export and remote worker control with generation,
   reservation, redraw and publication ownership as above. Use the real
   generated wasm result shape and built target test.
6. Add selector and trial/committed states to blankViewport. Wire every
   drawing path, including live drag, tiles, one-to-one, resize and release.
   Source width/height stay in imageWidth/imageHeight and SVG viewBox.
   Target canvas extent is separate and displayed at its exact device-size
   CSS extent. Preserve aligned placement to avoid a second browser filter.
7. Register interpolation.mjs and complete user docs before independent review.

## Dependencies, write ownership and resources

F-202, F-245 and F-194 are prerequisites. F-245's pending external acceptance
is not completed by its integrated source. Build only after the design batch
is approved and dependencies satisfy the workflow. F-246 and F-247 serialize
cpu.rs, session.rs, preview.rs, page.html and worker scripts. F-277 serializes
held.rs/cache.md accounting. F-279 precedes shared colour-region consumers.
F-280 lands last and re-reads display request keys. No browser/GPU runner
shares the resource with another story's acceptance run.

Write set: crates/ocelli-render/src/interpolation.rs, lib.rs, cpu.rs and
existing interpolation/cpu fixture files. crates/ocelli-wasm/src/session.rs,
canvas.rs and the exports' module declaration if required. packages/core
canvas/boundary adapters and actual wasm tests. examples/folder-viewer/src/
display.rs, lib.rs, preview.rs, serve.rs, held.rs, page.html and the F-202
worker scripts. examples/folder-viewer/tests/preview.rs and browser/
interpolation.mjs, worker.mjs, readout.mjs, preferences.mjs, aspect.mjs as
required by their pinned behavior. bin/ocelli.sh suite registration and its
viewer-browser description. README.md, use.html, more.html, docs/lld/
viewport.md, render-graph.md, series-open.md and cache.md. Shared delivery
ledgers are coordinator-owned at completion, never worker-owned.

## Verification and evidence reuse

Focused checks: ocelli-render interpolation/cpu fixtures, folder-viewer
preview/display route tests, actual wasm boundary/canvas selectors and new
browser interpolation suite. Required checks also include fmt, clippy on all
affected crates and wasm32 cfg, npm lint/typecheck/test/build, wasm release
size and viewer-browser. Use the feature profile per /verify after review,
with real staging and the explicit rebuilt boundary/canvas suites. No size
budget re-baseline is assumed. Source/metadata/key or final ledger changes
invalidate corresponding evidence. GPU adapter observations are separate
from CPU and browser canvas observations.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only, new canvas setter export.
- Pixels across wasm boundary: no. Remote worker retains the surface.
- Render-loop allocation: none. Native per-request output and row reservation
  precede the pixel loop. Remote draw uses existing source and pre-sized target.
- unsafe: none added.
- Tier A: local native and F-202 CPU paths work without new adapter calls.
- Tier B: same viewer paths, existing graph Linear capability unchanged.
- Tier C: same actual CPU display, no fallback substitution.

## Tests

| Category | Evidence | Location |
|----------|----------|----------|
| fixture | Prequantization arithmetic and PS3.3 C.11 LUT order, colour/ICC and mask composition | render and viewer display fixtures |
| unit | Header validation, cache keys, capacity accounting and source/target split | serve.rs, held.rs and display.rs tests |
| browser | Selector, real pixels, per-viewport lifecycle, DPR and one-to-one | interpolation.mjs and worker.mjs |
| boundary | Generated setter caller, allocation refusal, settled redraw/retry | built wasm boundary and cpu-canvas suites |

## Parity surface covered

No separate interpolation row exists in B-parity-surface. This delivers the
stack manipulation workflow. Cornerstone3D 5.8.2 StackViewport.js
setInterpolationTypeGPU sets actor interpolation and setInterpolationTypeCPU
sets pixelReplication. Its default/reset is Linear, while Ocelli keeps the
existing Nearest default. F-194's unclamped linear footprint remains a named
edge difference, not a new tolerance or a claim of universal pixel parity.

## Deviations

D-07 and D-13 remain applicable. No new deviation is proposed. The HLD does
not prescribe an in-plane sampler or selector placement.

## LLD impact

Update viewport/render-graph for mode, generation and sampling consumers,
series-open for optional display headers and source/target facts, cache for
all counted capacities. Reuse existing files, no parallel design record.

## User-facing documentation impact

README and Use explain the per-cell selector, Nearest default, Reset retaining
the mode, supported images and named size/source refusals. More's row and
interpolation section replace the absent-selector claim with actual usable
local/remote behavior and the edge/default differences. No canvas element
is introduced into Use or More. Search all three for stale mode claims.

## Open questions

No operator choice remains open. The design review and repairs are recorded
in F-246-design-codex-pass-2.md. Performance and memory evidence still
require implementation-stage execution, including the unchanged observation
prerequisite before CPU sampling changes.

## Lead rulings after slice C review pass 1, 2026-11-27

- **D3, the lens under Linear.** F-283's lens samples the page's grey at
  source coordinates, and under Linear the page holds the target raster,
  not the source, so the lens would draw wrong pixels. Until a Rust
  provider serves the lens region in the cell's mode, which is not this
  story, the lens refuses in a Linear cell with F-283's named
  linear-unavailable sentence, and a placed lens hides with that sentence
  when its cell switches to Linear and shows again when the cell returns to
  Nearest. It never draws from the target raster. F-283's browser trip
  wire, which waits for an interpolation control to exist, becomes the
  assertion of that sentence.
- **D2, a new series.** A new series in a cell starts Nearest with no
  trial, as the state transitions section states.
- **D4, the size cap.** A Linear request over the capacity limit refuses
  before any geometry changes: the zoom that would exceed it is not
  applied, the cell keeps its last usable frame, and the named refusal is
  shown. README, Use and More describe that behaviour.

## Lead ruling after slice C review pass 4, 2026-11-28

- **One chokepoint for the cap.** Every Linear display request reaches the
  server through `requestGrey`, the prefetch included, so the capacity
  check runs there, once, and refuses before any request is built. The
  path guards stay only where a path must show the named sentence before
  it changes any geometry, and they call the same check. A scroll made
  while a refusal holds is owed a draw: when the refusal clears, the cell
  draws the image it now names.

## Lead rulings after slice C review pass 5

- **D1.** A draw is owed for any change to the painted key made while a refusal holds, not only a change of image. An invert, an overlay toggle, a window change and a scroll each mark it, and `honourOwedDraw` compares the painted key, never the extent alone, so a cleared refusal draws what the controls now name even when the extent matches. Rows: invert on the drawn image while the refusal holds, then clear it, and assert the drawn bytes are inverted. The same row for the overlay toggle.
- **D2.** The corner always names the window of the drawn grey, numbers and name together. A window commit the cap refuses repaints the corner to the window still drawn, with that window's own name, and a cleared refusal that draws a new window repaints the corner with it. Rows compare the corner with the window the draw reports it used, never with an earlier corner reading, in both the refused state and the cleared state.
- **N1.** README, Use and More say that while a refusal holds each target pixel shows as a square of device pixels whose side is the new ratio over the ratio the kept frame was drawn at.

## Lead rulings after slice C review pass 6

- **D1.** The painted key is the key the request was built under, stored with the request at the send: the draft window as the override when a drag drew it, and the extent and ratio at the send. `adoptGrey` records that stored key, never one rebuilt from the viewport when the reply lands. A drag that ends while a refusal holds therefore leaves a draw owed, and the cleared refusal draws the committed window. The cleared-state row asserts the drawn grey's window and the corner's numbers and name against the committed window, 256 and 128 under Window 1, read from the draw's report and not from the functions `paintOverlays` reads.
- **S1.** Each owed and overlay assertion is made against a state where it can fail on its own: the owed flag is read false before the press where the refusal does not already owe a draw, or the assertion names the drawn bytes instead, and the overlay row runs on its own without the invert before it, so removing the toggle's re-ask goes red at a named overlay assertion. The refused `chooseWindow` mark is either proven needed by a row that goes red without it, or removed.
- **N1.** The layout derives the display request once.

## Lead rulings after slice C review pass 7

- **D1.** The visible draw is sent before any prefetch. `showIndex` schedules the neighbour prefetch only after the visible request has been sent, so a server that answers in order serves the image the reader is looking at first. A browser row at a Linear zoom records the order the server receives requests after a change and asserts that the visible draw is first and is answered before any neighbour.
- **S1.** With D1 in place, the new waits are re-measured on this host and bounded with the margin the suite already uses for its other display waits, and their comments drop the flood as expected behaviour.
- **N1.** The video commit key's comment says it is re-derived at the reply and reads the page-wide overlay flag. **N2.** The wait comment at interpolation.mjs around 1517 names what that draw does wait behind.

## Lead rulings after slice C review pass 8

- **D1.** Pass 7's ruling asked only for the visible draw to go first. The other two changes are undone. `schedulePrefetch` aborts the previous schedule again. Prefetch jobs stay out of `inflight`, so a draw never waits on a neighbour and the viewport's `superseded` guard never throws away a reply the reader asked for. A neighbour whose grey cannot fit in the cache budget is not prefetched, and a reply under a stale key is not remembered. A row makes two changes with no drain between them, invert twice and invert then scroll, and asserts each paints within the time of one render after it is asked, measured against the tree before this round.
- **S1.** The comment that justified removing the abort goes with it. No comment claims a hold or an ordering the code does not show.
- **N1.** The cleared drag wait uses the suite's display-wait margin, as its siblings do.

## Lead rulings after slice C review pass 9

- **D1.** The prefetch's budget check sizes the drawn side from the visible draw's own display request, the extent and ratio it was built under, never from whether the drawn grey is in the cache. A neighbour whose grey would not fit beside the visible one is not prefetched, so a neighbour reply never evicts the image the reader is looking at. A row zooms in from fit to the large Linear extent and asserts that no neighbour at that extent is sent, the visible draw is served first, and after an invert then a scroll the drawn grey is still cached.
- **S1.** The abort, the exclusion from `inflight` and the stale-reply guard are each pinned by a vitest unit row over the scheduling functions, red when that one behaviour is removed. The browser row's comments say only what that row proves.
- **N1.** `waitBacking` logs the canvas size, the wanted size, `mainBusy` and `owedDraw` when it times out.

## Lead rulings after slice C review pass 10

- **D1.** The prefetch's budget check keeps a running total that starts at the visible draw's size and adds each neighbour sent, so no set of neighbours together with the visible grey exceeds the cache budget, at any extent. A unit row with a budget that holds two greys but not four asserts that exactly one neighbour is sent, and a browser row at an extent near 4800 square asserts that the drawn grey is still cached after invert then scroll.
- **S1.** The inflight exclusion row is built from the non-video images with a request that never settles, so restoring the old `inflight.set` turns that row red on its own.

## Lead ruling after slice C review pass 11

- **D1.** The neighbour prefetch is scheduled only once the visible draw's reply has arrived with a status other than 410, never in the same task as the visible `fetch` (page.html around 5103), so the server admits the visible draw before any neighbour. A browser row with no route interception, observing requests through `page.on("request")` and `requestfinished`, near 4800 square, makes at least six changes and asserts that the visible request finishes before any neighbour on every one. The existing dispatch-order assertions stay, and their comments say they read the page's dispatch order, not the server's admission order.

## Lead rulings after slice C review pass 12

- **D1.** The prefetch scheduled from the visible reply runs only if the viewport has not moved since that request was sent: `sent: () => { if (!moved()) schedulePrefetch(vp); }` in pumpMain, so a stale reply after a second zoom schedules nothing. A row zooms twice inside one render near 4400 then 4800 square and asserts the new visible draw finishes before any neighbour.
- **S1.** The ordering is pinned deterministically. A page-video.test.ts unit row stubs `sendPreview` with a promise the test resolves, and asserts `sent` is not called before the resolve, is called once after a 200, and is not called after a repeated 410, a rejection, or a reply for a moved viewport. Each case is red under the old ordering on every run. The probabilistic browser row stays as corroboration, with a comment saying the unit row carries the weight.
- **N1.** The comments at page.html around 6727, 6848 to 6851 and 7953 describe the reply-time schedule.
