# F-295 independent Mac review, pass 4

**Author / reviewer**: Root integrator / independent `/root/mac259`.
**Review scope**: The exact staged precheck identity repair plus the
scroll witness, receipt admission and phase barriers carried from pass 3.
The reviewer authored none of the F-295 source.
**Reviewed source**: Coordinator's staged tree
`d8458f45f58ecedc119a5b2f177530d99550d87f`, frozen from HEAD
`304901e99fc55b551a8099cdde7cf4b5a8aef764` and exact staged diff, patch
SHA-256 `e9bb06c88227211f3bf093f70026193988225567c4261a54fe83e8886b81205d`.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded pass.

## Acceptance challenged

The measured controller now gets both version and renderer from the successful
same-input pixel precheck. Every receipt must match both, starting with the
first cohort. `launchSide` still creates a new Ocelli server when needed and a
new browser per measured session, and the actual controller closes its actor
in finally. A browser process inventory remains anchored to the observed root
and a native Ocelli server PID is required for that side. A complete cohort's
inventory and footprint data must agree at every sample.

The sampler inserts its start timestamp before inventory and records the end
only after a complete product footprint is parsed. The phase barrier waits for
a collection that began within the phase, and the final receipt independently
requires both endpoints inside. Release sampling starts after the live
release confirmation. The window loop places a sample barrier before its
remaining window actions. Attribution counters stay separate from process
bytes.

The post-scroll witness verifies physical markers at center40 before the
window action begins. It checks reported and requested frame, file identity,
dimensions and marker values. The final window witness checks center48
independently and therefore cannot hide a bad scroll-phase bitmap.

## Executed checks

| Check | Own exit and observation |
|-------|--------------------------|
| `node tools/bench/tests/comparison_memory_test.mjs` | 0, eight standing cases. A changed measured environment refuses at the public controller boundary and leaves no synthetic receipt. |
| Independent environment and workload probes using the same frozen modules | 0, both identity fields individually refuse at each of ordinals 1 and 6. An individually valid comparison-side receipt for frame149 also refuses after five frame150 sessions. |
| Independent stale-bitmap controller and controlled witness omission | 0, both controls. The original controller refused before window step 1, while the mutated copy reached a valid final frame150 redraw. |
| `node tools/bench/tests/comparison_sampler_context_test.mjs` | 0, all 20 named cases passed, including deferred pre-phase sample refused, unchanged colour consumer and cleanup. |

## Limitations

The independent tests substitute OS and browser transport where noted. This
pass supplies no fresh browser canvas or release proof, process-footprint
acquisition, host pressure, attribution figures, feature profile or closure
evidence. It does not review the earlier physical worktree deletion. The actual
browser controls and three qualified paired acquisitions remain separate.
