# F-241 folder converted-frame foundation independent review, pass1

Reviewed immutable product tree `af9378cfb3cf9c11c078754eafc341613bdc2c9a`
against accepted base `327f2d925979ba8f5b2c841bc6c39dc8c495bf7c`.
Final candidate `22aa0a7dac4c182713f7f2bf72737c2b37cd3566` changes only
the cache test's module placement/imports. I inspected that exact bridge.
Product bodies and test assertions are unchanged by it.

Reviewer: Codex implement_plane_provider, independent of foundation author
review_folder_route. Inspection used Git objects copied to private scratch,
not the author's moving worktree or controlled mutation.

Disposition: **0 defects, 0 smells, 0 nitpicks** within the approved FH1-FH11
native held-frame foundation. This is not source/upload authorization,
actual HTTP/browser playback, memory acceptance or whole-feature approval.

## Owner representation and refusal policy

HeldPixels has exactly one Packed owner containing bytes/description/order,
or one ConvertedRgb vector. Converted construction checks table count/index,
nonzero dimensions, checked pixel count, existing MAX_PIXELS, the actual
BAND_PIXELS width bound and exact vector length before returning an owner.
store_converted_frame inserts under the same validated input index. Source
qualification remains the explicit precondition of the later transport.

ColourRecipe is concretely Packed with one boxed transform/ICC recipe or
ConvertedVideo with only source ICC presence. Recipe::Colour directly holds
the enum. Converted construction stores no transform, profile or integer
descriptor, and raw vectors move rather than being copied. The new owner
validation preserves existing recipe errors and rejects successful mismatched
owner/recipe pairs before actual rendering, value or region consumers read
pixels. Mono unpack/table/value paths use the packed accessor. Series folding
remains monochrome/packed-only. serve.rs's decode/recycle continuations now
extract only packed byte buffers, while workspace and grey sizing use the
owner-aware channels method.

Folder draw validation still rejects preset/index/series/non-LINEAR before
numeric validation, keeps defaults128/256 and uses existing ColourWindow.
Converted ICC remains presence, not application, and palette fallback is
false. Facts/calibration results stay independent. Value readout still works
when spacing metadata/calibration refuses, while calibrated measurements and
preview retain their consumer-specific errors.

## Raw observations, rendering and geometry

Converted map_band borrows the checked source row span and copies only a
bounded raw band into existing scratch. No integer unpack, scale, window,
clamp or ICC is applied. Existing value and colour-statistics consumers
select from those raw triples, use one shared channel membership, include
numerical zero and refuse selected nonfinite samples. Unrelated nonfinite
samples can remain in scratch without poisoning a finite selection.

The new renderer validates output length, whole-row extent, scratch admission
and every displayed channel before writing output. It windows an immutable
input copy with the existing ColourWindow and uses the existing rgb_bytes
sink. Finite negative/above255 values are admitted before the window.
Unavailable/Extent/layout map to Attribute/TooLarge/Decode only on the new
converted branch, preserving packed mappings. A later failed band returns
no Preview for publication even if previous output scratch was filled.

FH1/FH2 fixtures exercise actual value_json, measure_json and render_held,
with the approved raw3x2 values, exact per-channel population statistics and
folder page-edge-to-index conversion once. Maximum-width and later-band
controls cover the row bound. Renderer sentinel tests target output-preserving
refusal and a raw300 window whose result distinguishes premature clipping.
The 8/10-bit studio/full fixtures call the actual pixel converter, check its
neutral endpoint and prove the produced vector's address survives moving
into the held owner and subsequent raw readout.

## Independent adjacent band/selection challenge

I traced an admitted width32768,height4 converted frame and a last-column
region spanning source rows1..3. This starts away from row0 and traverses a
full two-row band followed by one row, unlike the maximum-width fixture's
one-row bands. converted_band first1/rows2 borrows global pixels32768..98304.
The existing statistics offset for last-column row2 is65535 within scratch,
which maps to global98303. The next band starts at source row3 and its
last-column scratch offset32767 maps to global131071. rows_per_band limits
both bands to at most65536 pixels. Existing point readout's row-aligned band
start independently maps those same global pixels.

This checks the changed raw owner against an unchanged actual region/value
consumer and a partial final band. The arithmetic was source reasoning, not
an executed runtime claim or a new numerical tolerance. The implementation's
source and band-relative strides are consistent across both consumers.

## Cache, capacity and reader lifetime

Charge uses actual active vector capacity and element size plus actual
HeldFrame size. Packed recipe charging retains one box and existing heaps.
Converted recipe is inline, and converted FrameFacts charging covers both
spacing strings, four edge strings, the CornerTokens box and its five owned
optional strings. Static source labels and inline calibration add no heap.
The pre-existing packed facts omission remains named and unchanged apart
from the unavoidable actual struct-size change.

Converted frames have no byte length candidate, never enter byte free lists,
and CachedFrame drop leaves their RGB vector to ordinary ownership drop.
Reclaim and discard paths cannot relabel float storage as bytes. Converted
insertion explicitly skips encoded completeness retirement, including a
single-frame source. Packed retirement keeps its old condition. Ordinary
pressure and forget can still evict either owner. A surviving reader Arc
correctly retains an evicted/refused frame until its final drop.

The cache tests combine excess RGB capacity, same-length integer reclamation,
all converted indices, forget and actual weak-reader lifetime. The insertion
API deliberately can return a response-local Arc after refused admission.
It is not HTTP success authority. The approved later route must require live
source/wanted qualification and actual source-plus-frame cache admission,
with producer and off-cache reader charging. This review does not claim those
not-yet-implemented obligations are already met by the foundation.

## Evidence limits

I ran no builds, suites, mutation, browser/GPU, timing, RSS/HWM, benchmark or
security checks for this review. Existing unchanged image fixtures and the
author's focused/full checks and clipping mutation are separate execution
evidence, not supplied merely by this inspection. The module-serving closure,
HTTP/source lifetime and shared WebCodecs destination/page composition remain
later route work. No native wasm dependency, new budget, arithmetic formula,
tolerance, gate weakening or canonical integration is introduced here.

## Coordinator final-tree acceptance

Accepted bounded foundation tree `671a32fe8e7ec8f475899720f9dc98dfd1d42f1b`.
Root independently audited the22aa-to671a bridge: only test accessors and
exact raw-bit assertions changed for strict clippy, with product bodies
unchanged. Root also inspected raw band dispatch, bounded spans, unchanged
packed mapping and actual recipe/cache/recycle ownership changes.

All15 final scoped checks returned0 with stable hashes. The selected suites
executed300 native tests:14 new foundation/cache/renderer controls and286
unchanged image/cache/series/renderer controls. Both affected crates passed
strict clippy and formatting. Four scoped normal guards passed. The final
raw-clipping mutation reached actual value JSON, observed255 against expected300
and returned101. Exact colour source and staged tree were restored, then all11
foundation tests returned0. Raw receipts and source hashes are retained in
`/private/tmp/F241-foundation-Codex-regressions-671a-results.json` and
`/private/tmp/F241-foundation-Codex-raw-clipping-671a-results.json`.

No CSP/security suite, broad gate, GPU/browser or performance acquisition was
run. Source/upload reservations, producer/inflight charging and actual native
HTTP/page composition remain separate obligations. No feature completion or
canonical product integration is claimed.
