# F-241 library window CPU component, pass 1

Changes required. Four defects, zero smells, one nitpick.

Reviewed GLM full tree `fed099b08debaf291401d1d0e86a6b40899be8e9` over
approved component `16573833996413659b7d4bb0e66786f07effb913`. The approved
plan SHA256 remains
`88ac1e04b9203b4bcf935d9a847e03f44fc12aae68e9dfe0658c2be21b65a412`.
Root independently passed all 15 scoped checks with source and index stable,
including 774 core tests, 61 default and 127 video native tests, typecheck,
lint, wasm32 compile/lint and the four named guards. Evidence is
`/private/tmp/S48-F241-root-library-window-CPU-fed099b0/results.json`.
Independent reports are
`/private/tmp/S48-F241-library-window-CPU-policy-review.md` and
`/private/tmp/S48-F241-library-window-CPU-consumer-review.md`.

## D1, a flush exception strands the batch

The flush detaches its collecting batch, prepares bytes, inserts its pending
entry and posts outside a Promise executor or exception boundary. A supplied
Worker throwing synchronously from postMessage leaves every joined caller
pending and escapes the RAF callback. Preparation failure can abandon the
batch even before pending insertion.

Catch preparation and post failures, remove only that operation's pending
entry and settle every joined caller with VideoError0 once. Keep unrelated
operations and the last observed native state intact. Transport failure
cancels observation, it does not prove rollback of already-issued native
work. Test two joined callers, no uncaught RAF exception or stranded pending
entry, and a later valid batch recovering.

## D2, ready bypasses lifetime and acceptance ordering

The ready branch writes state and the new presentation observation before
terminal checks and without respecting actual presentation acceptance.
Delivering an original ready after close/error changes the historical getter.
Delivering it after a newer actual presentation resets the getter to startup
values. The unconditional state assignment predates this slice, while the
new observation and explicit lifetime contract make the snapshot overwrite
part of this component.

Preserve legitimate first ready/native nondefault data, but ignore ready
after a terminal boundary and prevent an old or repeated ready from replacing
a newer accepted choice. Test actual reply ordering through close, error and
a newer accepted presentation. No native counter or worker reuse API is needed.

## D3, malformed accepted readback loses known fences

The main handler rejects an accepted null readback before consuming the
known accepted id and canvas effect. Seed show3 at revision2, then accept a
choice that invalidates at revision3 but fails publication. With null copied
readback, main rejects0 yet retains its old presentedIndex3/revision2. The
next setFrame3 fast-paths locally instead of retrying. A held older accepted
reply can also pass the unchanged acceptance fence and replace the getter.

Consume known acceptance and source-qualified not-older invalidation before
rejecting malformed readback. Keep the previous getter and never adopt an
index or value from malformed data. Preserve newer known canvas effects.
Add the occupied-association retry and delayed older-readback controls.

## D4, producer revision tests can pass without the effect fence

The actual worker repaint and no-frame tests do not assert their required
revision increments. The count0 test compares two refused replies, rather
than preserving an occupied association. Removing both new producer
increments would leave those assertions satisfied. Manually scripted main
revisions cannot detect the broken producer.

Assert actual-handler relative effects: accepted/unpainted advances once and
clears association, confirmed paint advances twice with the actual index,
and count0 preserves revision and an existing association. Keep true, false
and throw publisher cases distinct. Prove the intended assertion fails when
the producer increment is temporarily removed, restore exact authored bytes,
then rerun green. This is a focused CPU control, not browser pixel proof.

## N1, receipt test hashes are stale

The author record lists intermediate hashes for both test files. Exact
fed099 hashes are `703f8eab98bb3cec73a1e329983f03794aa15ef814e9bca5408eb7708f6b8edc`
for video.test.ts and
`4d7fe9312dfb420ea93bdafdd64ad9f3c073936dddd385d1f136bdd685a2c4ff`
for video.worker.test.ts. Root's stable results contain the actual source
identities. Refresh every receipt hash after the final repair edits and
explicitly qualify the old receipt.

## Sound implementation and completion boundary

The source-level native boolean publisher, no-frame check and other unit
ABIs are coherent. Existing packed ownership, strict f32 normalization,
partial-field native ownership, frozen observations and ordinary accepted
command fencing are meaningful controls. The changes introduce no new pixel
formula or native window owner. Passing checks do not close D1 to D4.

This is a source/CPU component over its declared base. Complete provider
reconciliation over shared7de8 must preserve the primary branch's later
accepted lifecycle changes before matched artifacts and Chrome verification.
No actual matched native publisher, pixel, release-size, whole-feature,
integration, ledger, runtime measurement, commit or push is accepted here.
