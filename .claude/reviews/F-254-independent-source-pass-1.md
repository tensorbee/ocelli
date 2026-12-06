# F-254 review, pass 1

**Reviewed**: `1ad892b833718e2efb0aa8d9d589e110f92e2bf7`
**Author / reviewer**: Codex implementation worker mac203 and independent reviewer mac259
**Result**: 2 defects, 0 smells, 0 nitpicks

Reviewed commit 1ad892b833718e2efb0aa8d9d589e110f92e2bf7, tree
4ffdf0a4403492432589e782cbdd053cf7a77580, with a clean index and worktree.
Scope covers source qualification, public refusal, pair lifetime, presentation,
and direct scoped evidence. The feature stays open.

## Defects

1. AC1, detached-source refusal order. In
   crates/ocelli-wasm/src/volume/fusion.rs:114-140, prepare constructs a
   missing resident before comparing Frame of Reference UIDs. The shared
   build at crates/ocelli-wasm/src/volume.rs:1984-2114 projects plane geometry,
   runs group_planes and Volume::assemble_planes, then begins decoding.
   The detached local and DICOMweb routes follow this branch. A foreign
   Frame of Reference with two valid but nonparallel slice orientations
   encounters NotOneVolume during grouping before the named fusion-frame
   refusal. A missing Frame of Reference also depends on ordinary plane
   construction before reaching the pair comparison. Paired held sources
   already carry the UID and avoid this ordering problem. The existing
   browser mismatch has geometrically ordinary slices and checks exact
   cancellation and held pixels, so it does not settle precedence.
   Reuse synthetic stage_v(11) for the live base. Stage series 12 with one
   foreign Frame of Reference on all slices and a change from the default
   SliceSpec.iop to an orthonormal sagittal pair on one slice. Require a
   fusion-frame refusal, no installed candidate, and retention of the
   original presentation and claim cleanup. The missing-UID control uses
   SliceSpec.drop_frame_of_reference. The ordinary same-FoR nonparallel
   control should retain its named geometry refusal.

2. AC11, a detected changed source can outlive its public forget. In
   examples/folder-viewer/src/page.html:8294-8324, markChanged records a
   file and forgets the native posted ID. The local MPR part of showIndex
   returns immediately while fusion owns the cell (page.html:7251-7253).
   volumeFusionCurrent (page.html:18649-18660) qualifies the same base
   residency and a detached record by its series map entry, with no
   invalidation from markChanged. The exact-source independent VM control
   F-254-1ad892b8-review-forgotten.cjs directly calls markChanged with an
   ordinary synthetic current base file, observes the forget, and confirms
   the same vp.mprFusion remains current. This is separate from the
   verified whole-folder reset and cell exit. An exact changed-file
   membership check should cover either local source and retire the
   candidate, probe, and lease, with an independently usable ordinary
   publication recovered through the standing source path when possible.
   Preserve unrelated viewports, records and file lifetimes. No physical
   browser was used for this control.

## Open acceptance at this checkpoint

AC15 remains open on this exact branch. Use documents folder and
   DICOMweb choices, independent settings, probe, common Frame of
   Reference, one-cell capacity and GPU requirement. More has the
   dedicated row and details. Product README has no fusion paragraph on
   the frozen branch and the progress record explicitly defers it. The
   eventual union must include it with the F-294 product-only constraint.

## Verified clean

The page captures both concrete source identities, maintains pending
and applied appearance separately, and checks worker, viewport, base
generation, serial, both series and both residency IDs before publishing.
It correlates probes with the held presentation and pointer generation.
The worker checks live generation, full pair and wire receipt. Native pair
preparation keeps holds on both residency IDs across pending and active
tickets, installs prospective candidates only after the checked allowance,
and retires candidates by exact serial. Ordinary eviction omits pinned
IDs. Completed publication replaces the previous active ticket only
after a real presentation. The graph qualifies its own row, extent,
source stamp and presentation before accepting facts. Scoped recovery
evidence distinguishes recoverable physical device recreation from
terminal WebGPU and WebGL context loss and checks the peer viewport.

The exact feature floor, corpus, feature ledger record and ledger assert
direct exit files read 0. All ten exact scoped physical/native control
exit files read 0. They include paired A/B rotated anisotropic sampling,
VOI and Stops, named refusals, owner replacement and an actual delayed
old-worker reply, all three absent-role render outcomes, and standing
slab max-quiet in the focused wrapper. They carry independent values
30/35/40/45, exact absent masks and physical RGBA. Prior exact input
correlation and recovery controls remain in progress evidence.

The full registered browser process had not emitted an exit at review
time. The previous broader standing slab failure and the now-green
focused replay do not settle the exact full gate. AC16 approved idle
release A/B medians remain pending. No tracked source, worktree branch,
browser or GPU state changed during this review.
