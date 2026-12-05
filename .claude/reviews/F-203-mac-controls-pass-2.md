# F-203 Mac review, pass 2

**Author / reviewer**: `/root/mac203` / independent root integrator.
**Reviewed tree**: `e89e73f5c7c3b90a78738aad77f117757a9ff771`, with
`page.html` blob `35a1c27ad6f88b507b94b3e643451dacd1978bbb` and
`mpr.mjs` blob `2ae91b02a07d5aecef963ce2e59d2e4f838a5528`.
**Result**: 1 defect, 0 smells and 0 nitpicks in this bounded control review.

## D2, the visible Invert control targets the hidden acquired frame

After the first remote MPR plane is presented, the actual `#invert` click
handler still dispatches `remoteViewAction(vp, "invert")` whenever
`remoteOwns(vp)` is true. The action toggles the acquired-frame owner's
invert flag, sends a replay to the acquired-frame worker and returns. The
visible MPR plane gets no window or invert message. On return to the stack,
its previously retained invert setting has changed.

The S50 continuation design keeps the previous remote controls when the
reader returns to stack mode. The established MPR invert path sends the
new flag through the volume worker window message. A Node probe executed
both actual functions from the reviewed page with opening and settled
states. It substituted the rendering transports with counters. Both states
requested one acquired-frame replay, zero volume window updates and flipped
only the acquired-frame flag. The settled state must update the visible plane
and preserve the acquired-frame flag. That assertion failed with exit 1.

The repair needs a real Invert click against the visible canvas, a matching
volume-worker message and a stack return that retains its prior flag. Reset,
fit, transform and related displayed controls also need owner checks.

## Evidence and limits

The preceding named local-series refusal reached the real series row in the
Mac production MPR test and retained the residency and physical probe before
a real window drag. The author reports the full MPR execution passed with
physical Metal bytes on this source. The standing slab suite timed out at
its late max-quiet event-order assertion. It remains a failing observation
under investigation, separate from the reproduced control defect.

The README previously named a blanket DICOMweb MPR refusal. The reviewed
tree removes it and states the actual volume module prerequisite and named
refusals. F-294 will reconcile that capability text when the two worktrees
integrate. A full feature profile and clearing whole-feature review remain
due.
