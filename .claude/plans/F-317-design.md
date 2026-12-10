# F-317, A histogram reply in flight when a cell enters an MPR plane is dropped, not committed

**Status**: approved
**Epic ref**: E38.85, filed by the lead with the backlog row
**Sprint**: S52
**Estimate**: 1w (provisional, about half a day of work)

## Normative source, transcribed

### The operator's rule while away

Relayed on 2026-12-09: take the recommended path that keeps every planned
feature, and log the decision. The decision is logged in
`.claude/scratch/S52-morning-questions.md` under "Decided while away".

### CLAUDE.md, the thing to hold in mind

> The dangerous defect here is not the crash, it is the pixel that is quietly wrong.

### The histogram panel's contract

The folder viewer's histogram panel (F-248) refuses an MPR cell with a named
sentence and shows no counts. F-203 (`b3707a09`) added the MPR shape to
`histogramTarget()`, which returns `{ mpr: true }` for a cell in a volume plane,
and taught `scheduleHistogram` to refuse it. It did not teach
`histogramCommitTarget`, which filtered only the remote and waveform shapes.

## Problem and reproducer

A `/histogram` reply that is still in flight when the cell enters an MPR plane
reaches `histogramCommitTarget`, which passes the `{ mpr: true }` target to
`histogramToken`, which reads `image.file` of undefined and throws
`TypeError: Cannot read properties of undefined (reading 'file')`. The full
portable viewer-browser gate caught it once, as a page error in remote
segmentation, which enters axial right after the first draw. It fails on s51
`f8524c79` too, so it predates S52.

## What the specification does not cover

Nothing DICOM. This is page state handling, with no pixel arithmetic.

## Scope, API and compatibility

`histogramCommitTarget` returns null for `target.mpr`, so the stale reply is
dropped. No API, wire or user-visible text changes.

## Numbered acceptance inventory

1. A held `/histogram` reply released after the cell enters axial commits no
   counts, leaves the MPR sentence standing, leaves no ask marked in flight,
   raises no page error and causes no re-ask.
2. The same holds for every volume mode the page can enter with a reply in
   flight, and leaving MPR re-asks for the current slice.
3. The test forces the order by holding the route, and goes red with the gate's
   exact message when the fix is reverted.

## Boundary and tier

Page only. Tier independent: the panel reads native counts.

## Tests

The `mpr` case in `examples/folder-viewer/tests/browser/histogram.mjs`, which
writes five ordered CT slices that form a volume, holds a slice's `/histogram`
reply, enters axial, then releases it. Remote segmentation in gate mode,
five runs.

## Deviations

None.

## LLD impact

None. The panel's MPR refusal is already documented.

## User-facing documentation impact

None from this story. The More page's histogram refusal list not naming MPR
predates it and is carried to the whole-sprint review as a nitpick.

## Open questions

None.
