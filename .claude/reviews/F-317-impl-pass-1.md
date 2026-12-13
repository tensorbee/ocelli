# F-317 implementation, review pass 1

Reviewer: independent agent, not the author, fresh to the story.

Tree reviewed: the staged change to `examples/folder-viewer/src/page.html`
and `examples/folder-viewer/tests/browser/histogram.mjs` on HEAD `5c7e96cd`.
The other staged files (compare.mjs and the three header-compare files) are a
different story and were not reviewed. F-317 has no plan file yet, so the
review is against the defect as the lead described it and F-248's panel
contract as page.html states it. Mutations ran in a private detached worktree
under the scratchpad with its own `CARGO_TARGET_DIR`, since removed. The
canonical index and worktree were not touched.

**Count: 0 defects, 0 smells, 3 nitpicks.**

## The change

`histogramCommitTarget` (`page.html:18139`) now returns null for
`target.mpr`, beside `remote` and `waveform`, so a reply that lands after the
cell entered an MPR mode drops before `histogramToken(target.image, ...)` reads
`undefined.file`. The drop path then clears `histogram.issued` when it still
names the reply's token. The histogram test gains an `mpr` case that holds the
slice 2 ask at the route, enters axial, then releases.

## What was executed

| Run | Build | Result |
|---|---|---|
| Full `histogram.mjs`, no receipts | fix applied | exit 0, `mpr:` line carries the MPR sentence |
| Reviewer driver: author's `observeMpr` plus held reply across acquired, sagittal, coronal, oblique, ray, and enter-then-leave | fix applied | all clean, no page error, `issued` null, MPR sentence, no counts |
| Same driver | one-line fix reverted | `observeMpr` red with the gate's exact message, and every mode case records `Cannot read properties of undefined (reading 'file')` |
| Implementer evidence `seg-diag/hist-red.1.log`, `hist-green.{1,2,3}.log`, `hist-stack.1.log`, `hist-s51.{1,2}.log` | read | red names the same stack, `histogramToken` from `histogramCommitTarget` from `askHistogram`, s51 reproduces |

The first worktree runs failed for environment reasons only: the viewer serves
the wasm `pkg-*` directories and `examples/folder-viewer/dist` from disk, and
a fresh worktree has neither. Copying them in made the runs green. The
worktree-setup memory does not list these two, which may be worth adding.

## The judge's questions

1. **Other consumers of `histogramTarget()` and `histogramToken`.** There are
   three callers of `histogramTarget`.
   - `scheduleHistogram` (`page.html:18205`) routes `mpr` to
     `histogramRefuseMpr` before any `.image` read. Safe.
   - `histogramCommitTarget` is the fix.
   - `askHistogram` (`page.html:18260`) filters `remote` and `waveform` only,
     then reads `target.image.info`. It is reached only from the settle timer,
     and every MPR entry clears that timer: `volumeEnterCell` calls
     `scheduleHistogram` synchronously after setting `mprMode`
     (`page.html:21936`, `21975`), which reaches `histogramRefuseMpr`'s
     `clearTimeout`. The other `mprMode` writes (`7789`, `20892`, `20906`,
     `20919`, `21842`) all run on a cell already in an MPR mode. The active
     cell changes only through `setActive` (`19000`) and the series reset
     (`11613`), and both schedule. So the gap is unreachable today. Recorded as
     N1 below rather than a smell.
   - `histogramToken`'s other callers (`18226`, `18269`, `18306`) take the
     image from a target already past the filters.
2. **Volume modes beyond axial.** Exercised with a held reply for acquired,
   sagittal, coronal and oblique: clean. `ray` on this host is refused
   (`tier-c-unavailable`) and returns to the stack, which re-asks, and the
   held reply still dropped without an error. A trace of `scheduleHistogram`
   showed the re-ask comes from `volumeLeaveCell`, the correct trigger.
3. **Leaving MPR with a reply in flight.** Held slice 2's ask, entered axial,
   returned to stack, let the fresh ask commit, then released the stale reply
   with every count rewritten to 7. The panel kept the fresh graph, caption
   `Image, 2 / 5, ...`, no extra ask, no page error. The generation bump in
   `histogramRefuseMpr` makes the stale token mismatch, and the drop leaves the
   fresh ask's `issued` alone.
4. **The MPR panel state.** Entering shows the exact sentence and no counts in
   every mode, before and after the release.
5. **Order is forced, not timed.** The `/histogram` route is held until
   `releaseHeld`, the mode is awaited on `activeViewport().mprMode`, and the
   post-release wait is `panelSettled`, a page-state predicate. No sleep
   decides the order.
6. **The test bites.** Reverting the one line turns the author's case red with
   "the released reply left an ask marked in flight over the plane, page
   errors [Cannot read properties of undefined (reading 'file')]".
7. **User docs.** No word needed for this fix, which removes an error and
   changes nothing a reader sees. N3 notes a pre-existing omission.

## Nitpicks

- **N1** `page.html:18263`. `askHistogram`'s entry filter omits `target.mpr`
  and then reads `target.image.info`. Unreachable today, since every MPR entry
  clears the settle timer first, but it is the same filter shape this story
  repaired one function down. Adding `|| target.mpr` would make the three
  consumers agree. Also the `histogramTarget` header comment
  (`page.html:17957`) and `scheduleHistogram`'s comment still list only the
  remote and waveform shapes.
- **N2** `histogram.mjs:598-607`. `writeMpr` was inserted between
  `remoteInstance`'s JSDoc and `remoteInstance` itself, so two JSDoc blocks
  now sit above `writeMpr` and `remoteInstance` (`:643`) has none. Move
  `writeMpr` with its block above the remote block. Also the closing summary
  sentence (`:2353`) lists the remote frame and local waveform refusals but
  not the MPR one.
- **N3** `more.html:1488`. The Histogram section's refusal list names colour,
  padding-only, too large, local waveform and remote, but not an MPR mode.
  Pre-existing since F-203, not caused by F-317.

## Not exercised

- The receipts-bound path (`OCELLI_WORKFLOW_RECEIPTS_RUN`) in my worktree,
  since the asset hashes are bound to the canonical binary. The implementer's
  three green runs used it.
- The full browser gate and remote segmentation, which the lead's evidence
  covers.
- A non-active cell entering MPR with the active cell's reply in flight. Not
  exposed, since the target is always the active cell.
