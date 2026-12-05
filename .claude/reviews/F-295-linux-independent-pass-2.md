# F-295 independent Linux review, pass 2

**Reviewed**: frozen staged tree
`588b20f13455e43838e913eb50a6cec1ace8ca01`, limited to the sampler phase
repair, synthetic memory controller, physical marker and receipt admission.
Source was archived into `/tmp/ocelli-s50-f295-review` before inspection.
The active canonical source was not edited by this reviewer.
**Author / reviewer**: Root integrator / independent
`/root/f242_mpeg2`. The reviewer authored none of these repairs.
**Result**: 1 defect, an implementation and acceptance gap, 0 smells and
0 nitpicks in this bounded review. This is not a clean whole-feature verdict.

## Acceptance challenged

AC1 requires matched permitted actions and settled physical frames.
AC2 requires complete product samples inside their attributed phases.
The preceding pass found pre-phase samples accepted after completion and
scroll key dispatch accepted without physical frame movement.

This pass traced the actual sampler start/end timestamps, phase barrier,
receipt validator, private marker generator, selected-frame marker reader,
scroll transition trace and paired-session workload comparison. It also
checked unchanged colour-memory consumers of the sampler.

## Evidence

Commands used Node 24.13.0 against the frozen tree. The dependency links
provided the canonical locked install, with local source imports resolving
inside the frozen copy. Browser and OS transport tests use their explicit
deterministic substitutions. No process-footprint acquisition ran.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `node tools/bench/tests/comparison_memory_test.mjs` | Frozen reviewed tree | Now | 0, all 7 cases passed, including early-phase receipt, no-transition and wrong-marker refusals and byte-level frame513 marker checks |
| `node tools/bench/tests/comparison_sampler_context_test.mjs` | Frozen reviewed tree, OS/browser transports explicitly substituted by the standing controls | Now | 0, all 20 cases passed, including deferred pre-phase sample, safe failures, unchanged colour consumer and cleanup |
| Source trace from phase controller to marker validator | `comparison_run.mjs` SHA-256 `f55e63548ef58ef364661f19bfd11810c0150d2480eae8f985c73a3278b669de`, `comparison_memory.mjs` SHA-256 `3a35396df4496b44b62fede530d4234657aef960c24ada2631ea5e08e0e5e320` | Now | First-paint and final-window witnesses exist. The declared post-scroll witness is absent |
| DICOM default LINEAR formula | [PS3.3 C.11.2.1.2.1, edition 2026e](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.2.html) | Read now | The marker checker retains the half-offset and width-minus-one denominator |

## Defects and implementation gaps

### D2, post-scroll physical marker evidence is still omitted

**Where**: `tools/bench/src/comparison_run.mjs`,
`measureSyntheticMemorySession`'s scroll phase, and
`tools/bench/src/comparison_memory.mjs`, `qualifyMemorySession`.

**What**: the scroll phase records and validates reported transition indices
but never calls `syntheticMemoryWitness` after scrolling. The physical
marker is read at first paint and after the nine window changes only.
The session validator likewise admits those two witnesses without a
post-scroll witness.

**Why it is wrong**: the approved plan's private memory selection explicitly
requires physical marker verification after final scroll and window steps.
A correct final window redraw can establish the requested last frame at
that later point without proving which bitmap the scroll phase ended on.
Transition metadata is a separate observation from the marker pixels that
were added to reject a mislabeled or stale physical frame.

**Evidence**: the actual controller has witness calls only in the
`first-paint` and `windows` actions. Its `scroll` action assigns the result
of `scroll(actor)` after `qualifyMemoryScroll`. The actual receipt validator
calls `qualifyMemoryWitness` only for `first_paint` and `windows`.
This is a source-proven omission against the plan, not an observed wrong
browser frame or a newly executed faulty-renderer reproduction.

**Scope and regression**: add the settled physical witness at the scroll
boundary before window changes, retain it in the receipt and require it in
session and cross-session workload qualification. A discriminating control
should report increasing requested/presented indices while keeping the last
scroll bitmap stale, then allow a correct window redraw. It must refuse
before the window phase can hide the stale scroll result. The coordinator
has preserved this gap for Mac continuation and requested no repair now.

## Smells

None established in this bounded pass.

## Nitpicks

None.

## Verified clean

Prior D1's collection timestamp repair records start before inventory and
end after the complete product footprint. The barrier selects by start,
and receipt phase admission requires both endpoints inside the phase.
The executed deferred control retained the older bytes separately and
waited for the new phase's collection. The standing colour consumer still
propagates failure and closes its actor.

The private generator leaves the standing constant-pixel workload on its
default path. Its eleven binary cells cover the declared 1693 frame indices,
with separate high/low guards. Marker qualification checks opacity,
requested and reported identity, filename, dimensions and display values
under the existing one-code raster allowance. No tolerance change was
introduced. Transition validation now rejects the prior no-movement case,
and paired sessions compare settled workload metadata in addition to the
browser and renderer identities.

## Limitations and handoff

No new independent mutation or composed faulty-renderer control was run
before the operator requested the Mac handoff. Only the 27 named standing
CPU cases above were executed in this pass. Actual marker-bearing browser
controls, repeated release, the approved Mac footprint collector, three
measured pairs, attribution conclusions and the full feature profile remain
unperformed here. The broader canonical diff and cleanup operation were
not rereviewed.

This pass narrows prior D1 to the tested repair and records D2's remaining
physical evidence gap. Root owns the exact WIP checkpoint. The Mac
continuation adds the post-scroll witness and discriminating control,
obtains real browser observations, then requests fresh independent review.
Neither this report nor passing CPU controls completes AC1, AC2 or F-295.
