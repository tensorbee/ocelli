# F-241 browser adoption controls, pass 1

Changes required. One defect, zero smells, two nonblocking nitpicks.

Reviewed GLM full tree `5f1011fe7dd83297963756d5515d9d2a9cbba090` over
accepted component `d5953242559f53b4329a6258eb93348779c63e51`, browser SHA256
`065b25f1495aebc6d335e57c6eea5184f879e1388bb834516f953ebcc7495392`.
Root independently passed syntax and all 49 browser checks with stable
source, index and pinned compiled bridge. The previous 46 names and order
are preserved. Evidence is
`/private/tmp/S48-F241-root-browser-adoption-B3a-5f1011fe/results.json`.
Independent source reports are
`/private/tmp/S48-F241-B3a-final-lifecycle-review.md`, including its complete
D1 addendum, and `/private/tmp/S48-F241-B3a-final-physical-review.md`.

## D1, new protocol waits can prevent row cleanup

Cases 1 and 2 await B's settlement without the row-owned correctness race
at lines 7102 and 7241. The same gap affects new seed show3 at 6846,
first-A show2 at 6903, case2 show50 at 7277 and recovery51 at 7388.
The seed loader at 6733 also awaits protocol completion after capturing
its owned Worker without a deadline. Neither the public source, native
decoder backstop nor outer harness bounds delivery of those replies.
A missing reply can therefore strand the row before its finally, leaving
the held candidate and Worker alive.

Use the existing row-owned 90-second race for all seven new protocol wait
sites. Initialize its per-row deadline ownership before the seed load,
retaining immediate rejection observers and resource capture. Keep the
loader's upstream import and fetch policy unchanged. Do not broaden this
repair into the older accepted helpers or production timeout behavior.
Prove a lost actual B reply reaches the named deadline and row cleanup,
then restore exact authored bytes and rerun the final 49 green.

## N1, the chosen nonvideo UID is mislabeled

The new comment at 3679 calls `1.2.840.10008.1.2` MPEG-2. It is the
recognised nonvideo UID chosen for native NotVideo1. Correct the comment,
preserving the input and expected refusal.

## N2, save the physical extent explicitly

Case2's held witness at 7374 compares saved index, revision and worker/DOM
hashes but omits saved width and height. The helper compares current worker
and DOM dimensions, not the saved B extent. Add the two saved-extent
equalities before recovery. This is evidence precision, not an observed
bitmap defect.

## Sound evidence and completion boundary

The actual native opened replies establish each operation's own outcome.
A's original success survives newer B refusal, while a newer actual B
acceptance preserves its nondefault range, full metadata, selection,
histories and physical bitmap before recovery. The FIFO case forwards
the original A reply immediately after its narrow notice in the same
synchronous call, and B is posted synchronously inside the page listener.
Its repaired observation snapshots records only after actual settlements.
The native show probe delegates through the real ESM namespace once,
separately from decoder submission counts. Epochs remain opaque equality
identities. The previously identified FIFO snapshot and counts-wait
ownership defects are closed.

The author's wrapper was stopped with exit130 after its frozen handoff.
Its actual 49-case child exited0, and root's separate replay also exited0.
This distinction is preserved in the handoff. Green replay does not close
D1. The compiled bridge is still the older accepted artifact. B3b,
matched window API artifacts and browser proof, native semantic mutations,
readout, DICOMweb, folder and whole-feature acceptance remain open.
No integration, ledger, runtime measurement, commit or push is claimed.
