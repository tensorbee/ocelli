# F-246 design review, Codex pass 1

**Reviewed**: coordinator-authored draft in `/private/tmp/ocelli-s48-design`,
SHA-256 `9c7c36f6598ef391406ab0ddc2462d277809d2b42da636e84ece6858d296b690`.
Product source HEAD is `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
**Author / reviewer**: parent Codex coordinator authored this plan. A separate
Codex review agent independently reviewed it. The reviewer supplied earlier
read-only provider research but authored none of this plan's chosen contracts.
**Result**: 3 defects, 2 smells, 0 nitpicks. Keep draft pending repair.

## Acceptance challenged

The mask edge was recomputed from the actual unrounded LutChain value,
rather than the inherited rounded byte. User invert was then composed with
one masked and one visible source sample. These cases expose conflicts that
AC1's integer display values and ordinary unmasked interpolation cannot.

Remote dispatch was traced through the unchanged shared command parser.
Publication failure was traced past the draw into the actual retained canvas
blit. Source/target geometry was challenged through a panned anisotropic
one-to-one viewport, where the existing page manually gathers source pixels.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `shasum -a 256` before and after read | Plan hash above | Executed now | 0, unchanged identity |
| Python independent arithmetic for AC1/AC2 and mask edge | Synthetic scalar values only | Executed now | 0, AC1 138.75 and AC2 166.5625 correct, mask blend 191.40977443609023 |
| `sed` over cpu.rs display_linear, write_mono_linear, display_of and colour.rs ramp | HEAD above | Executed now | 0, borrowed chain and prequantization sampling confirmed |
| `sed` over native preview render and byte inversion, colour map_band, held workspace accounting | HEAD above | Executed now | 0, local invert follows byte rounding and row provider uses bounded buffers |
| `rg` and `sed` over commands.ts, viewport commands.rs and session apply_commands | HEAD above | Executed now | 0, existing packed union/parser has no interpolation command, unknown kind refuses |
| `sed` over canvas.rs publish_after, stage_drawn, blit_retained and accept_staged | HEAD above | Executed now | 0, staging/accept controls publication, not rollback of interpolation mode |
| Read F-247 mask decision and AC21 | Current sibling draft | Executed now | Conflicting inherited gold and preblend mask policy confirmed |
| `rg` of requested benchmark subject IDs | tools/bench/subjects.json | Executed now | 0, all six named subjects exist |

No product test, browser, benchmark, wasm build or implementation mutation was
run in this design review. Arithmetic probes are independent calculations,
not test receipts for unimplemented code.

## Defects

### D1, inherited mask gold uses a rounded input despite prequantization sampling

**Where**: AC12, line 224, referring to F-247's fixtures.

F-247 AC21 uses source values -160 and 40 under LINEAR centre 40, width 400.
The visible sample's unrounded display is 127.81954887218045, not 128.
Replacing the hidden neighbour with 255 then sampling halfway gives
191.40977443609023. The native byte rule gives 191. The remote 1024-entry
Grey ramp gives approximately 191.43695 before its final rounding, also 191.
The plan instead promises 191.5 and 192, which requires rounding the visible
sample before interpolation. That contradicts this plan's central contract.

Repair the concrete fixture or its expected result in both affected plans.
An explicitly different fixture whose unrounded visible value is exactly
128 can legitimately expect 191.5, but cannot be presented as F-247's
existing LINEAR40/400 fixture. Retain the wrong pre-rounded implementation
as a semantic mutation control.

### D2, mask substitution and native invert ordering are contradictory

**Where**: consumer map lines 148 to 153, bounded-row description 180 to 184,
AC12, and Approach item 3.

The design requires masks substituted before blending, no inversion of the
mask, unrounded display interpolation, and preservation of native invert
ordering. Native preview currently rounds the chain output to a byte and
then executes `255 - byte` in `preview.rs:1557` to 1561. Applying that
operation after blending a footprint containing mask value 255 inverts the
mask's contribution too. Applying user invert to unmasked floating-point
samples before inserting the mask avoids that failure, but changes the
specified half-tie result compared with the existing byte-first rule.
For example, round-half-up of 127.5 then byte inversion is 127, while
round-half-up of the floating inverse 127.5 is 128.

Define the final display domain and operation order for Linear, including
whether its half-tie behavior intentionally differs from legacy Nearest.
Specify mask substitution relative to user invert, palette/ICC, colormap and
byte rounding for each consumer. Add a noninteger mixed masked/unmasked
footprint with user invert on and a half-tie control. The existing instruction
to add a half-tie fixture before implementation does not settle which result
the contract requires.

### D3, the new packed remote control has no concrete executable protocol

**Where**: Scope lines 129 to 136 and the write set.

The plan adds a packed control but defers its wire code until F-202 lands.
`packages/core/src/commands.ts` has a closed eleven-kind PackedCommand union.
`ocelli-viewport/src/commands.rs` validates payload lengths and rejects an
unknown kind. `Session::apply_commands` delegates that buffer directly to
StackViewport and returns zero on rejection. F-202's declared transport uses
that existing packed command buffer. Calling a separate new canvas export
is not enough to make the new packed record traverse those providers.

Choose the actual contract now: extend the authoritative shared command
schema/parser/session route and all generated participants, or specify an
explicit worker control envelope carried with the existing once-per-frame
flush and handled before the packed viewport commands. State exact fields,
validation, ordering, refusal and stale-generation behavior. Complete the
write set accordingly. Also state the native setter and generated JS return
signatures rather than only saying they must agree. The choice is routine
engineering, but leaving it to implementation makes the design unreviewable
at the boundary it changes.

## Smells

### S1, target extent has no settled target-point to source-point mapping

DisplayRequest carries only mode and target dimensions, while the text
promises aligned one-to-one anisotropic resampling, pan, rotation, flip,
tiles and independent source geometry. It does not state whether target is
the entire picture or the clipped viewport, the target-centre coordinate
formula, which transforms remain CSS operations, or how the one-to-one
backing copies native output without another nearest gather.

These alternatives imply different request inputs and cache keys. A whole
picture raster can leave crop/pan in CSS, while a viewport raster needs the
source transform or bounds in its request. Define one concrete mapping and
its owner, including DPR and the existing one-to-one integer placement.
Then AC8 needs explicit source/target dimensions, anisotropic spacing,
placement and expected pixels. Otherwise an implementer can satisfy the
extent split yet preserve the silently nearest one-to-one path.

### S2, publication accepts settlement but does not roll back mode

Lines 204 to 207 promise previous mode and pixels on canvas publication
failure using existing staging/accept logic. `CpuRaster::set_interpolation`
changes the raster's mode immediately. `canvas.rs::publish_after` draws and
copies the retained pixels before the fallible blit. `accept_staged` only
accepts settlement and emits presentation. It has no committed/pending
interpolation ownership or rollback operation.

Name the owner of the committed mode and the candidate mode, the point where
the candidate enters the raster, and the state after failed blit or stale
accept. Include a real built-wasm failed-blit control followed by valid retry,
asserting the selected mode, old canvas pixels, pending generation and next
draw's sampling mode. AC9's ordinary changed-pixel/idle test does not establish
this recovery contract.

## Verified clean

AC1 and AC2 arithmetic is correct, including the asymmetric weights and
source coordinate implied by pixel (1,2) of a 4 by 4 target. The plan admits
that integer AC1 alone cannot establish rounding order. F-194's origin and
zero-weight edge rules are identified. The proposed per-corner monochrome
path borrows the existing chain and calls allocation-free LutChain::apply.
The RGB proposal avoids the extra full display plane. Existing public reserve
compatibility remains explicit rather than silently changing its contract.

The native row estimate is arithmetically correct: one stored RGB row,
optional packed planar row and two RGB rows total 48 times 65535 bytes,
3,145,680. The plan correctly requires real capacity accounting and refusal,
so this calculation alone is not treated as a proof of the allocator bound.
GreyGate owns the target output and a second full preview is prohibited.

The display route is backward-compatible when headers are absent. It
separates source facts from target dimensions, requires all display headers,
and names refusal and stale-response behavior. The domains, lifecycle,
first-paint hold, per-viewport mode, no link propagation and F-280's last
landing are covered at a useful level. All three tiers and unsupported
sources have explicit dispositions. The benchmark-before-change instruction
has actual named subjects and does not invent a speed threshold.

## Limitations and handoff

This is a bounded design review. No acceptance or performance row is passed.
No patient data or F-273 plan was opened or searched. The unresolved native
and remote mapping and publication details require another independent pass
after repair. The reviewer changed only this canonical review file and did
not stage or commit anything. No new operator product decision is required
by these findings unless the coordinator chooses to change an established
mask or rounding policy rather than reconcile the contracts.
