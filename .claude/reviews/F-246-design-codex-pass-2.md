# F-246 design review, Codex pass 2

**Reviewed**: coordinator repair after pass 1 in `/private/tmp/ocelli-s48-design`,
final plan SHA-256 `6343f7dcb675baa959a69ef76c845f4c973c4966891156673a2c0b9caa7ad274`.
An earlier snapshot reviewed during this pass was
`b01d1f2aabaa324da2cdf369964a12fd112f68fd8fb405b1a41b3b413e7d8de5`.
F-247 was changing concurrently outside this bounded paired check. The
reviewed AC21 line has SHA-256
`3343c220f02a8e52c4695e8efb92873fbf4d5ddd121b6c5ebd7ed53d2a145d05`.
No independent whole-plan approval of F-247 is supplied here.
Product source remains `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
**Author / reviewer**: parent Codex coordinator authored repairs. This separate
Codex review agent independently reviewed them. Earlier provider research
was advisory and is not counted as independent implementation evidence.
**Result on final snapshot**: 0 defects, 0 smells, 0 nitpicks.
The earlier snapshot had 2 defects and 2 smells, retained below as history.
All four were independently checked after the coordinator repaired them.

## Acceptance challenged

A transient failed blit followed by a successful retry was followed through
both owners, the page selector and the render worker. Restoring the page
selector and retaining a new worker trial for retry are incompatible unless
the failure statuses distinguish cancellation from retry.

The row capacity calculation was checked against ownership of the existing
memory terms. A numerical amount smaller than a named allowance does not
establish that the allowance is available to this allocation.

The old numeric mask failure was replayed using the new exact identity
fixture, the half-tie and the inverted-mask mutation. Geometry and the empty
command-buffer route were checked against current source providers.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `shasum -a 256` of F-246 and F-247 plans | Hashes above | Executed now | 0, identities recorded |
| Python exact fractions for amended AC12 | Synthetic values only | Executed now | 0, 63.5 before invert, 191.5 after invert, masked blend 159.75 and wrong-mask blend 159.25 |
| Read packCommands and Rust parse_all | HEAD above, empty list/buffer | Executed now | 0, packer emits empty buffer and parser accepts zero commands |
| Read canvas publish_after, stage_drawn, accept_staged, session presentation deferral | HEAD above | Executed now | 0, failed blit can leave draw unsettled for retry, no mode rollback is provided by settlement acceptance |
| Read held.rs 48 to 49 and cache.md 196 to 207 | Existing bound owners | Executed now | 0, P times 4 MiB belongs to F-227 series-window pools |
| Read cpu reserve_source and session draw_cpu_rgb | HEAD above | Executed now | 0, existing RGB call still reserves a full display plane in Linear mode |
| Read oneToOneExtents, oneToOneBuffer and related placement | HEAD above | Executed now | 0, new whole-image mapping can replace gather with an integer permutation |

No browser, wasm build, benchmark or product mutation ran. Prior pass receipts
are not relabelled as checks executed now.

## Prior finding dispositions

- Pass 1 D1 is closed by the explicitly different LINEAR_EXACT128/256 fixture,
  the corresponding F-247 AC21 amendment and the separately retained
  unrounded LINEAR40/400 order discriminator.
- Pass 1 D2 is closed by the explicit final-display-float policy for Linear,
  legacy local Nearest ordering and discriminating half-tie/mask arithmetic.
- Pass 1 D3's choice of protocol is closed. The optional worker-envelope
  field avoids changing the eleven packed discriminants. Its generation
  identity still needs the S2 detail below.
- Pass 1 S1 is closed as a design choice. The request is now an unrotated
  full-image raster with an explicit target-centre formula. CSS owns
  pan/crop/rotation/flips, rounded axis scales own annotation mapping, and
  one-to-one uses integer copying after native anisotropic resampling.
- Pass 1 S2 is partly repaired by distinguishing page dispatch intent from
  worker publication. The failed-blit/error/retry combination still conflicts
  as D2 below.

## Historical defects on the earlier snapshot, now closed

### D1, the cited 4 MiB term already belongs to a different allocation

**Where**: F-246 Ownership paragraph saying native rows fit the existing
4 MiB per-permit term.

The 48 times 65535 calculation is correct as a raw row-storage estimate.
Its attribution to the existing 4 MiB term is not. `held.rs:48` to 49 and
`docs/lld/cache.md:196` onward explicitly assign that term to each F-227
series-window AutoWindowPool. The pool is held until the round ends,
outside cache accounting. It is not a free workspace allowance.

Native colour scratch, the extra previous RGB row, retained native/mono
scratch and an outstanding series round can coexist. Adding actual capacities
to workspace_bytes reports them, but does not make their sum fit an allowance
already assigned elsewhere. F-277 also changes this same bound, so the
integrated formula needs one owner and one accounting proof.

Reconcile the full live and retained allocation union against the actual
formula. Identify any old scratch capacities freed or reused, retain the
series-pool term, and show where the new row storage is charged. If it fits
an existing different term, name that term and its capacity policy. If it
does not, record the actual budget decision needed rather than borrowing the
same 4 MiB twice. Test the simultaneous series-pool and colour-row case and
its post-request retained capacities.

The reviewer's earlier 48W research established raw storage size only. It
did not establish ownership of this existing memory allowance.

### D2, selector rollback can race the worker's retained retry

**Where**: remote selection/error paragraph and Ownership recovery paragraph.

The plan retains a failed-blit trial unsettled and retries the new mode with
the same generation. It also says a failed current trial emits an error with
the previous mode, which the page uses to restore its selector. If a Linear
trial fails a transient blit, the page restores Nearest, then the retained
Linear retry succeeds. Pixels become Linear while the selector remains
Nearest. There is no successful-command receipt to restore the selector.

The later terminal-failure sentence does not explicitly limit which errors
perform the earlier page rollback. Define separate retryable and terminal
outcomes. A retryable blit failure must retain the pending page intent, or
page rollback must cancel that trial and restore the worker mode. A terminal
failure must cancel its pending retry before page rollback. Include the full
sequence, failed blit, status delivery, successful retry or cancellation,
then selector, mode and pixels assertions. Also run the newer-intent race.

Existing canvas settlement deferral supports retrying the raster, but does
not resolve this page/worker ownership conflict by itself.

## Historical smells on the earlier snapshot, now closed

### S1, RGB still enters the old full-plane reservation unless rerouted

The plan removes fill_rgb_planes consumption, but the real session RGB path
still calls `CpuRaster::reserve_source` at `session.rs:927`. That provider
allocates display_scratch of three floats per source pixel whenever Linear
is selected. Therefore changing write_color_linear alone does not remove
the allocation the plan promises to avoid.

Name an RGB-only reservation entry or another concrete admission path and
route this call through it. Preserve the existing public reserve_source
contract for its other callers as planned. Add a source larger than target
control proving repeated RGB mode changes never allocate the obsolete 3N
plane. Both cpu.rs and session.rs are already in the write set, so no extra
crate or generic is required.

### S2, error-generation identity is still unspecified on the envelope

The proposed commands envelope adds only interpolation. The rollback status
uses a batch generation, and the page compares that with its current intent,
but the plan does not name which generation is carried to the worker or how
it maps to the page counter. Existing CpuRaster::set_interpolation only sets
needs_draw. It does not advance raster generation. Two mode-only attempts
can therefore share a raster generation unless the new session path does
more work.

Specify a page-owned intent identity in the envelope or an explicit mapping
that is established before dispatch. Distinguish it from CPU source/frame
and settled-render generations. The error echoes that identity, and stale
errors are ignored against it. State exact envelope fields and the setter
result signature, including no-bound-canvas refusal. Pin two consecutive
mode-only intents and an older delayed error. This closes the remaining
protocol ambiguity without adding a packed discriminant or success receipt.

## Write-set and provider audit

No unavoidable new source file beyond display.rs was discovered. Existing
`colour::map_band` and `value::stored_at` are pub(crate), so their reuse does
not inherently require colour.rs or value.rs edits. The extra RGB row belongs
in the already-owned held Workspace. The new sibling display module needs
access to preview's private select_window, ChosenWindow fields, finish
metadata and display_byte. Make their intended visibility or shared builder
explicit inside the already-owned preview.rs, retaining one selection path.

The new RGB-only reservation helper belongs in the already-owned cpu.rs and
its real session call site. If F-247 lands first, the per-corner path must
reuse its mask substitution instead of retaining hooks only in fill_display
or fill_rgb_planes, which this design removes from active use. AC12 is the
correct composition control. F-247 owns its new mask fixture paths, and its
paired plan amendment is included in the reviewed identity above.

## Verified clean

The amended identity and half-tie arithmetic is correct. Inverting the mask
changes the mixed result from 159.75 to 159.25 and flips the final byte from
160 to 159, so that row is discriminating. The new geometric mapping matches
AC1 and AC2 and keeps source facts separate. The integer one-to-one copy can
preserve aligned placement without another interpolation step. Both axes
use actual rounded backing scales rather than assuming a scalar scale.

Empty command packing is supported. The worker-envelope choice leaves the
shared Rust command parser intact and keeps one transfer per frame. The
per-corner mono provider borrows LutChain and has no per-corner allocation.
The plan preserves old receipt limitations and requires explicit built wasm,
canvas and browser observations rather than treating a field setter as a
rendered result.

## Final repair confirmation

Final D1 disposition: the previous RGB row now borrows Workspace.scratch as
three Stored slots per column. No additional retained vector is introduced.
The maximum 196605 slots is below the existing N_MAX_PIXELS scratch capacity,
and a one-row colour band fits the existing BAND_PIXELS provider. The plan
now explicitly preserves the separate series and auto pool terms, requires
actual capacity union tests across mono, wide colour and mono again, and
permits no larger total. This closes the false attribution to the pool term.
It does not claim a measured allocator or RSS result before implementation.

Final D2 disposition: retryable blit failure retains the pending intent and
does not roll back the page selector. A terminal failure cancels the trial
before restoring worker and page mode. Retry success therefore cannot switch
pixels behind an already restored selector. Both retry-success and old-error/
new-intent controls are explicit. Current canvas defer_presentation resets
settlement and needs_draw, so a same-generation retry really draws again.

Final S1 disposition: the plan now names a concrete RGB-only reservation
method and reroutes Session::draw_cpu_rgb through it. Public reserve_source
compatibility remains separate. The owned cpu.rs and session.rs write set
covers the actual producer and caller, closing the unused-plane leak.

Final S2 disposition: the envelope now carries interpolationGeneration beside
interpolation, present or absent together, paired with remote source identity.
The page owns and advances that intent counter. Terminal errors echo both
identities, and page rollback compares the current intent rather than assuming
the CPU raster generation identifies a mode attempt. This supplies the missing
identity without changing packed discriminants or adding a success receipt.

The final source hash was read again after these checks. No further material
finding remained in the repaired design. Return signatures can use the named
existing Result<(), String> canvas convention, whose generated JS surface
returns normally or throws, rather than inventing a numeric status result.
The implementation must compare its built declarations with the actual caller,
as the plan already requires.

## Limitations and handoff

This pass approves no implementation acceptance. No patient data or F-273
plan was opened or searched. The reviewer changed only this canonical review
file and performed no staging or commits. The coordinator owns design approval and integration of the paired F-247
fixture amendment. The implementation and its independent acceptance review
remain open. This bounded clean design pass does not pass those later gates.
