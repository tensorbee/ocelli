# F-125 independent review, pass 1

**Reviewed**: staged tree `45d28a32955458ecaa4b3d670af98e2f7427a149` against `67e4496e`.
**Reviewer**: Independent Codex reviewer.
**Result**: 4 defects, 0 smells, 0 nitpicks.

The equipped test needed to challenge both enabled workgroup limits through
the dispatch entry point, verify bank occupancy after submit and before poll,
and execute a kernel on the replacement device. The source and LLD also
needed to describe the current error vocabulary and distinguish a scoped
borrow of the device owner from policy on clonable wgpu handles. The pinned
deferred callback implementation supports the retirement design.
