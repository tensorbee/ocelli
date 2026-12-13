# F-300 slices E and F, review pass 3

Reviewer: independent agent, not the author.

Tree reviewed: staged `9a46c0de2b18415113d719b8034afa49554cfa0a` against HEAD
a27a0849. Probes and the implementer's 31-row mutation script ran in a
private worktree under the scratchpad, since removed. The canonical index was
not touched.

**Count: 0 defects, 1 smell, 0 nitpicks.**

## Pass 2 findings

- **S1 is resolved.** The rows "P2 S1 overtaking frame refused" and "P2 S1 late request re-lives" each go red.
- **S2 is resolved for close and keyed refusals.** The id fallback is the smell below.
- **S3 is resolved**, since "N1 port dropped only in the queue" now goes red.
- **N1 is resolved**, since "P2 N1 slot appends" and "P2 N1 render keeps dead port" go red.
- **N2's note** is present.
- **All 31 mutation rows go red.** The core suite passes 1,416 tests with exit 0.

## Smell

### S1, the id fallback settles a fetch with another message's refusal

**Where**: `packages/core/src/stack-workers.ts:411-418` (`refusedPending`), reached from `:393`.
**Trigger**: a fetch with id 7 is pending. The decode worker answers `refused { id: 7, code }` with no port or generation. That is what `refuseMessage` sends for a malformed `release` or `stage`, because neither message carries a generation.
**Actual**: probe Q1 settles the fetch `{ code: "refused", reason: "UnknownOption" }`. The fetch's own `fetched ok: true` then arrives and is dropped, because its entry is gone. The frame draws while the caller is told the fetch was refused.
**Expected**: a reply settles only the request it answers.

The fallback is never needed for a pool-posted fetch. Every fetch the pool posts carries a numeric `portId` and `generation`, and `refuseMessage` echoes both whenever they are numbers. So the fallback can only ever match some other message. Nothing at this tree sends `release` or `stage` through a live pool, so it is latent. F-302's `releaseBodies()` will send `release` with an id and make it reachable.

**Smallest regression**: Q1 as a test. Drop the id fallback, or give `release` and `stage` refusals a reply kind the fetch listener does not read.

## Asked and verified clean

1. **Can a newer frame be a wrong one?** No case found.
   - **R1, a superseding show:** request, then resident show, then the request's frame gives `stale`. The show reaches the worker after the request because both travel on the worker's global queue, and the pool posts the request first.
   - **R2, a late request:** a frame overtakes its request, a show follows, then the late request arrives. The late request does not re-live, and a duplicate frame is `stale` with no publish.
   - **R3, an older frame after a newer request:** `stale`.
   - **Generations never restart or wrap per view.** Q2 shows the same port id continuing 1, 2 across a respawn, and the generation lives on the link, not the slot. A reconnect takes a new port id that is never reused, and the render worker deletes the old id's entry on disconnect. `postStackFetch` throws at U32_MAX rather than wrapping.
2. **When is the id ambiguous?** Only when an unkeyed refusal answers a message that is not a fetch, as in S1. Two pending fetches with the same id leave the fallback unmatched.
3. **Does the teardown fix hide a production leak?** No. It awaits the test realms' shared `import` chain, which outlives the stubbed `self`, so it is a test artefact.
   - In production, `close()` terminates each slot's current worker through a handle that follows the slot, including a respawned worker still loading.
   - The listener ignores every message once the pool is closed, so a late trap starts nothing.
   - `close()` settles every pending fetch `aborted`.

Not exercised: real browser message ordering, browser rows, wasm builds, gates.
