# F-241 library consumer checkpoint review, pass 11

**Author**: GLM implementation, with the converted-RGB plan amendment by
the Codex coordinator. **Reviewer**: a separate Codex agent, independent of
both authors and with no edits to their product or plan files.
**Result**: 10 defects, 0 smells, 1 nitpick. Nine findings concern this
checkpoint. D10 is a present-on-base bridge defect exposed through its new
consumer. This report does not approve the checkpoint or complete F-241.

## Reviewed identity and scope

HEAD `091c85ad86d4faa1a208f84feda3651bb804b278`, frozen 22-path staged tree
`1f6a2ca8d33268a93b18ba94f3e77758533fecac`, in
`/private/tmp/ocelli-s48-f241`. Independently compared the read-only index
entries with that tree's complete recursive listing. They match. All 22
working files match their staged blobs. Final `git diff --quiet` exits 0.
A direct git write-tree attempt could not create the shared index lock, so
no write-tree or staging operation was used to certify this review.

Selected SHA-256 identities:

| Source | SHA-256 |
|--------|---------|
| `.claude/plans/F-241-design.md` | `4d2a80545796b93928f3b15b1924bcfb269ecd01b93355f4ea6b7b88738dee44` |
| `packages/core/src/video.ts` | `66dbff7ba8419b5a45789d9cf79fd08952af33b79f95191ca2e635dc15820403` |
| `packages/core/src/video.worker.ts` | `d47d8d5a3323473ca8a9e8b8a9b26cc8f0f7321301f85fe48e364b38d1940596` |
| `packages/core/src/video-protocol.ts` | `72ab5ac160fc243e1104b3e8fd1877c7fc5ea38f68098a547a2c44bb474abc3c` |
| `packages/core/browser/video.mjs` | `931509a58a7b7e3fdbab7de0c77cba9a10a5b5adfebe5d0d300b6b75c1378205` |
| `crates/ocelli-render/src/cpu.rs` | `4b004e2b9293bd4efaa7250caa44b794305671916d2a55ced5b700d75a8583fb` |
| `crates/ocelli-wasm/src/session.rs` | `4804bfd7751e11aa4f1ddc088c2aaa60e3cf97ec086cc91aaa10c8f046489670` |
| `crates/ocelli-wasm/src/canvas.rs` | `3cd4182afdc15420abc13dfa81f5d65ce641a86979000c1b23288315ddc3443b` |
| unchanged `video/video_glue.rs` | `b7745c549a5744145c8cb66b1a76797078a90b509d2be6d680c2e9415e7cdea4` |

Read canonical instructions, the full worker plan and its amendment, the
current worker HANDOVER, and the coordinator's recent handover sections.
This review covers the raw-stream API, actual worker/canvas integration,
finite-converted-RGB seam, fixtures, test instrument and touched contracts.
Unstaged or untracked author product drafts were not reviewed.

## Checks executed now

Node was pinned to 24.13.0 for the qualified TypeScript and browser evidence.
Chrome was 157.0.8103.52 with the suite's software GPU configuration. No
performance or quiet-host acquisition ran.

| Check | Own exit | Observation |
|-------|----------|-------------|
| `npm run build -w @ocelli/core` with pinned Node | 0 | Fresh library and worker dist |
| `npx vitest run packages/core/src/video.test.ts` | 0 | 19 tests |
| `bin/ocelli.sh test ocelli-render --test cpu` | 0 | 23 tests |
| `bin/ocelli.sh test ocelli-wasm --features video-worker --lib -- --test-threads=1` | 0 | 107 tests |
| `python3 .../identity/generate_identity.py` | 0 | Four clips and decoded-plane gold reproduce |
| `node packages/core/browser/video.mjs` | 0 | H.264 MP4 60/60 canvas identities, 60 exact decoded-plane comparisons, rejected-copy closure and next show, no main-thread VideoFrame/ImageBitmap |
| Independent Node protocol/lifecycle probes | 0 | Reproduced D1 to D6 as structured observations, not passing regressions |
| Independent Chrome resize/reopen/synchronous-throw probes | 0 | Reproduced D2, D7 and D10 through the actual new caller/worker |
| `bin/ocelli.sh wasm-video` | 0 | Fresh release video module 2,339,009 bytes, identical SHA to the browser-tested artifact |

Video wasm SHA-256 before and after the independent rebuild is
`44077b1e76243dc6b5522a1b1804311ebaf08f4b8994ecbd2e7e0f2c68af073a`.
No numerical tolerance or budget changed. The browser baseline's one-second
cine count is functional observation only, not AC13 timing acceptance.

An initial sandboxed Chrome launch exited 1 before tests and the authorized
unsandboxed retry passed. A first independent synchronous-throw bootstrap
lost its startup message during dynamic import and was interrupted, exit
130. Its partial DPR2 identity/plane results do not establish that invalid
probe's closure row. The corrected bootstrap queues startup messages and
completed. An additional failed-blit probe observed a named refusal, a
successful retry, opaque pixels and exactly one frame.presented event. Its
final assertion exited 1 because this reviewer's diagnostic expected the
planted Error message rather than the existing canvas blit failed fallback.
That is a harness expectation error, not a product-failure finding or a
passing full probe. Author full-workspace results remain historical receipts.

## Defects in the checkpoint

### D1, returning to the shown frame does not supersede an outstanding seek

**Where**: `video.ts:334`, with the same fast path in unchanged
`video_glue.rs:452` onward. **Trigger**: show frame 0, hold setFrame(3),
then setFrame(0). The second call resolves locally without a worker request.
When the held seek finishes, frame 3 wins. The Node probe reports
`shown:3, shows:[0,3]`. This violates the latest-intent and supersession
contract, even though the ordinary duplicate and distinct-target tests pass.

**Repair/control**: qualify duplicates by both current source identity and
absence of a conflicting pending choice. Retire the older generation even
when the new target is already visible. The unchanged Rust bridge's held
frame fast path must obey the same rule, otherwise merely removing the
shell shortcut is insufficient. Permanently hold a different target, return
to the displayed target, release and assert no late frame/event commits.

### D2, successful replacement and concurrent opens have no source epoch

**Where**: `video.ts:286` and `:658` onward. A successful open updates
metadata but leaves shownIndex and old control/schedule state live. Reopening
then requesting the same numeric index as the preceding source is treated
as a duplicate. The Node probe made zero new requests. Real Chrome reopened
after frame 5 and reported `ok:true, shown:5`, even though the new Rust stack
has no decoded frame yet. With different stream content this can leave the
previous source's pixels standing as the requested new sample.

Concurrent opens also accept whichever response arrives last. An independent
protocol probe answered the newer seven-sample open first and the older
three-sample open second. Final samples was 3. Async configuration checks
make out-of-order completion a real provider possibility.

**Repair/control**: scope duplicate, metadata, playback and pending-show
state to the accepted stream epoch. Guard older open outcomes and their
worker installation against a newer intent. Preserve the last actual image
on refusal without treating it as a cached sample of the replacement. Test
different same-index images, reverse open completion and an old show across
replacement. No bulk-ticket refusal was reproduced in real reopening, so
that earlier suspicion is not a finding.

### D3, a failed initial open leaks the owned worker

**Where**: `video.ts:800` to `:860`. The settled flag becomes true when
ready arrives. If the subsequent source.open rejects, the catch condition
`!settled && options.worker === undefined` is false, so the owned worker is
never terminated even though loadVideo returns no source to close.
An independent owned-worker startup/open-refusal probe counted zero
terminations. This contradicts the cleanup comment and ownership contract.

**Repair/control**: distinguish ready-handshake settlement from successful
source handoff. Clean up every owned worker that fails before returning its
source. Test ready then invalid stream, ready then worker death, and a valid
following load. Keep externally supplied worker ownership explicit.

### D4, calls after worker death can remain pending forever

**Where**: `video.ts:225` and `:314` onward. workerDied marks failed and
settles existing requests, but setFrame only checks closed. A later setFrame
posts to the dead worker and creates a new unresolved request. The independent
probe's show-after-death promise remained unsettled. A displayed-index call
can instead resolve as a false duplicate on the failed source.

**Repair/control**: make terminal worker failure a consistent public state,
stop its schedule, and refuse later operations without posting or creating
unreachable waits. Add death/messageerror before a show, between shows,
during cine wait, and with a show already pending. The existing close test
covers a different state.

### D5, caller listeners can strand a completed operation

**Where**: `video.ts:643` to `:724`. receive deletes the pending entry,
then calls onEvents/onFrame listeners before resolving it. A listener that
throws prevents resolve and leaves no map entry for later cleanup. The
independent probe observed a thrown callback and an unsettled show promise.
Error listeners similarly run before request rejection and before the
worker-death pending loop completes.

**Repair/control**: preserve operation settlement and cleanup independently
of user callback exceptions. Test throwing frame, ring and error listeners
with subsequent listeners, close, next show and death cleanup. This is the
callback/Promise ownership boundary, not decoder correctness.

### D6, changing a running range does not adopt its new endpoint

**Where**: `video.ts:446`, `:520`. setFrameRange changes the stored pair,
but run captures to once at play. Shrinking to [0,1] from the frame-0 callback
still produced show requests [0,1,2,3] in the independent probe. This
contradicts the method's running-schedule-adopts-it promise.

**Repair/control**: retire/re-anchor the running schedule on range changes,
including null, or revalidate each next index against the current range.
Cover shrinking, moving the lower bound, widening and clearing the range
while a timer or show is pending. Keep pause/rate run identity intact.

### D7, resize clears the bitmap and duplicate requests cannot restore it

**Where**: `video.worker.ts:302` onward and `video.ts:334`. A changed
resizeCpuCanvas changes the bitmap and retained image, but the worker never
republishes the committed converted frame. setFrame of that same sample is
then swallowed by the shell duplicate path. In real Chrome at DPR2, frame 5
followed by resize(128,128,2) and setFrame(5) gave shownIndex 5, canvas width
256 and sampled alpha 0. The canvas is blank while the API still says shown.

**Repair/control**: redraw and publish the remembered converted route after
an accepted changed extent. Preserve stale-generation and failed-blit retry
semantics and arrange for shell/ring state to reflect actual publication.
Add changed and unchanged resize controls at DPR1 and DPR2 with the same
sample, overshoot, named refusal, a failed blit and retry. Remembering the
shade in Session alone does not supply the missing worker call.

### D8, the export comment claims zero cost in modules that share the seam

**Where**: `canvas.rs:898` to `:899`. The new export is correctly cfg-gated,
but the statement that render and decode compile neither it nor any cost
of it overclaims. CpuShade::Converted, the shared draw dispatch and the
new raster/session code are not gated by that export's cfg. The coordinator
and author also disclose a fresh render delta of 7,857 bytes.

**Repair/control**: state the export's actual feature restriction and report
measured module deltas separately. Do not infer zero shared cost or isolated
attribution from an export gate. No size re-baseline is needed for this prose
repair. The ignored handover additionally says 2,214,057 is above 2,258,755,
which is arithmetically false. Correct that receipt without changing a budget.

### D9, the protocol claims transferred bytes but the caller clones them

**Where**: `video-protocol.ts:37` and `video.worker.ts:16` onward, versus
`video.ts:639` and the open comment at 300. The first two say the stream
bytes transfer, never copy, or cross in one transferred ArrayBuffer. The
actual postMessage passes an empty transfer list and deliberately clones
so an open refusal leaves the caller's stream intact.

**Repair/control**: reconcile the comments to the selected clone behavior,
or independently review an actual ownership change if desired. The current
copy is not a decoded-pixel boundary violation. A test should assert the
caller's original bytes remain readable after refusal and describe the
actual transfer list rather than claiming a transfer that never occurs.

## Present-on-base defect exposed by the new consumer

### D10, a synchronous copyTo throw leaves its VideoFrame open

**Where**: unchanged `video_glue.rs:322` to `:340`, invoked through the new
actual loadVideo and video.worker caller. The close follows the awaited
copy_frame_inner result. The web-sys copy_to_with_buffer_source call has no
caught synchronous-JavaScript exception boundary.

An isolated worker bootstrap replaced the first VideoFrame.copyTo with a
synchronous throw and retained that actual frame. After the new source's
setFrame(0) refused through worker.onerror, an independent worker observation
reported `closed:false, format:NV12, width:64`. The async-rejection baseline
passes and therefore does not cover this case. The corrected probe queues
the startup message before importing the unmodified production worker,
uses the actual built video module and closes its worker/browser afterward.

**Repair/control**: catch invocation failure as well as promise rejection
so the frame closes and the show's wait/slot is settled by the bridge's own
named refusal path. Add synchronous throw plus valid next show, with closed
state observed after settlement, beside the existing rejection case. This
is an inherited bridge defect and remaining AC26 obligation, not an
introduced change to this checkpoint's Rust bridge source. The earlier
bounded pass 10 did not execute this browser combination.

## Nitpick

N1. session.rs adds an allow(clippy::too_many_arguments) on draw_cpu_converted,
which has five arguments including self and needs no such suppression. Remove
the unused allowance as the coordinator's earlier instruction requested.

## Bounded clean coverage and amendment assessment

The selected distinct finite-converted-RGB seam is sound in scope. The
rounded PS3.3 partial luma sum is 0.8588, so neutral Y235 maps to
255.0069864927806 before final output. The new raster validates exact shape
and finite channels, preserves cached float values, and reaches the existing
final-byte clamp. Native RGB overshoot remains refused. No second conversion,
arbitrary profile-as-converted escape or tolerance change was found.
Own CPU tests prove positive/negative saturation and refusal. The native
session controls retain the shade through interaction and settle. Real
failed-blit retry observations are consistent with its transaction, subject
to the diagnostic exit qualification above. Library resize remains D7.

The baseline real H.264 MP4 consumer now selects nonzero session indices
before commit and shows every embedded identity. Its plane gold is produced
by independent ffmpeg decode, not the Ocelli converter. The generator and
test reader agree on the explicit eight-block pattern. All four synthetic
clips reproduce, but this browser suite selects only identity.mp4. All
chroma in these clips is neutral and the clips are 8-bit. This bounded pass
therefore does not claim colored-chroma discrimination, other-container
browser coverage, Main10 or all AC18 mutants. The wrong-expectation identity
wait is a useful instrument-negative control, not a full decoder mutation.

## Required continuation after these repairs

GLM remains the implementation owner. First repair the reproduced shell,
worker and bridge lifecycle issues and add their permanent controls. Review
the exact repair and rerun the actual worker/canvas cases before integrating
this checkpoint. The coordinator owns shared-file integration and the
reserved export/guard/public-API reconciliation once F-270/F-271 release
those paths. Neither deferred registration nor a passing local script is a
completed standing gate.

Then finish the already selected Part10 Rust ingest/attribute-policy seam
for the approved instance-based loadVideo API and DICOMweb bulk source.
Raw extracted stream options do not complete that API. Finish library
window/invert/readout/region controls and their unclipped-value window
regression. AC14 remains missing code, including the amendment's
300-versus-preclipped-255 discriminator, not a passed seam property.

Implement the folder worker-plane-to-/video-frame adapter, held converted
frame and preview/value/measure consumers, PTS cine, inspector and named
refusal/retained-image behavior. Add its registered browser suite for AC10,
AC13 to AC15 and AC26. Broaden actual library/browser fixtures and controls
to the approved container/depth families and full chroma and ordering
mutants. Complete the remaining AC20 transcription/fixture review with its
editions and actual observations.

Add the synthetic corpus generator/manifest and oracle unsupported records,
viewer.video_playback subject with its actual runner, ffmpeg and browser-color
acquisitions, seek-bound instrument and comparison video mode/candidate.
Those are implementation deliverables still absent, not unavailable-host
observations. Once built, acquire AC13's ten-second playback and AC16/AC22
to AC25 on the required host/browser under their qualified conditions.
No such timing ran here. Final AC21 size/graph/symbol records, AC27 shipped
dependency listings, current docs and feature-profile verification remain
required on the integrated story tree. No whole-story or sprint completion
is inferred from this bounded checkpoint.

The coordinator must also reconcile canonical D-32's older core-allocated
buffer and callback-same-task wording to the reviewed asynchronous route:
copyTo into a transient worker-local ArrayBuffer, await its settlement,
close in finally on success, rejection or invocation throw, then copy
synchronously into wasm without a retained wasm-memory view across await.
That record correction is separate from fixing the reproduced D10 leak.
It changes no numerical tolerance and does not supply missing acceptance.

No patient data, corpus/data or F-273 plan was opened. No author source,
index, commit or publication changed. Only this canonical review was written.
Functional browser resources were closed after the probes.
