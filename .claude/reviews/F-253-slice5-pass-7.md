# F-253 slice 5 review, pass 7

**Reviewed** 7fbb192ff0face2190460c92a80eb4e2d861de92, fix round 6.

**Author and reviewer** Prior S49 implementer and independent Codex review.

**Result** 0 defects, 0 smells, 0 nitpicks within this repair.

## Acceptance challenged

The pass 6 ruling and its correction make the turn part of the drawn snapshot. The axial to sagittal to axial coalesced sequence restores 90 degrees on refusal. When sagittal presents before a queued coronal refusal, the restored turn belongs to sagittal. A drag on the held sagittal picture during that switch updates its turn and the wrap retains it on refusal.

An additional review probe drove Reset after a switch's reset to zero while an axial slab remained the last accepted draw. Reset had to replace the slab snapshot's 90 degrees with zero even though the live rotation was already zero. A refused plane then restored axial at zero. Removing the Reset call to update the snapshot left 90 degrees in the snapshot.

## Evidence

| Check | Observation |
|---|---|
| `env -u NODE_OPTIONS npm run test -- examples/folder-viewer/src/page-volume.test.ts` | Exit 0, 37 tests on the pinned worktree |
| Isolated copy of the same test | Removing the restore, gating reader turns on matching modes, recording a mode switch's reset, and omitting the accepted plane's turn each gave exit 1 on assertions. Restored copy gave exit 0 |
| Isolated Reset probe | Exit 1 on the mutation with a retained 90 degrees. Exit 0 after restoring the production source |
| `env -u NODE_OPTIONS node examples/folder-viewer/tests/browser/slab.mjs` | Exit 0, including both Chromium turn rows, on the pinned story branch with `target-f253s5` |

## Verified clean

Accepted plane and slab replies save the displayed turn. Generation and residency checks precede snapshot use, and a refusal restores only for the newest request. Planar wheel and drag mutations, plus Reset, call the same update. The quadrant button keeps its existing MPR refusal and its stack path has no snapshot. Mode switches leave the snapshot's turn alone. Stack exit and worker trap retire the snapshot. The README and More page describe the snapshot rule and the pending reader turn.

## Limitations and handoff

This review covers the rotation and refusal repair. The Reset probe drove the real page functions with unrelated page services stubbed. It supplies no new pixel arithmetic, GPU throughput, or benchmark acceptance evidence. The merge with the sprint branch requires its own review and verification.
