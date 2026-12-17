# F-311, Linux hardware video for the folder viewer

**Status**: approved
**Epic ref**: E4.16
**Sprint**: S54
**Estimate**: 3w

## Normative source, transcribed

[HLD §26](../../docs/hld/23-performance-rules.md):

> No allocation in the render loop.

> One queue.submit() per frame.

[HLD §27.2 R6](../../docs/hld/24-agent-code-standards.md):

> Provenance trailer on every commit

[D-07, §31](../../docs/hld/DEVIATIONS.md):

> a feature that cannot run on the resolved tier reports unavailable, and never
> silently produces a different answer.

[Source policy, Patents and the video decoders a shipped artefact may contain](../../docs/SOURCE-POLICY.md):

> **No shipped artefact contains a software H.264 or HEVC decoder.**

> H.264 and HEVC streams are decoded
> through the browser's decoder, WebCodecs `VideoDecoder`, or the platform's,
> and a build where neither can decode a stream refuses it by name.

## What the specification does not cover

The HLD names no Linux SDK, render node selection, SDK packaging boundary, or
Linux native capability proof. The existing F-241 private viewer design owns
the opaque decoder ABI, resource accounting and publication rules. F-310
owns the equipped harness and F-321 protects its changed-native-path rule.

## Problem and reproducer

At `2f9a4f17`, a Linux release build of `ocelli-folder-viewer` reports the
`none` backend via `--native-video-capability`. The Linux host-table row
skips exactly the four native Scrubber receipts. Eligible local H.264 and
HEVC open via the portable browser route. Native decode requires a verified
Linux implementation, an updated host contract and fresh hardware receipts.

## Scope, API and compatibility

Add an eligible Linux hardware decoder to the private folder viewer. Reuse
the checked-in `platform/native_video_abi.h` callbacks `open`, `submit`,
`copy_crop`, `release_surface` and `close`, preserving structure layout and ownership when the hardware probe fits
the existing callbacks. Use host libraries under the source and licence rules. No new
Rust unsafe, crate trait, wasm-bindgen, npm surface or main-thread pixel path.
The proposed host ABI is VA-API VLD over DRM on a device that reports and
exercises each required profile. Upstream libva documents the platform API
and lists H.264 and HEVC decode. [VA-API documentation](https://intel.github.io/libva/index.html)

Use positively identified hardware only. At admission an otherwise valid
stream with unsupported hardware, profile or layout follows the existing
portable eligibility decision. Invalid and busy retain existing named
refusals. A failed submission after hardware admission cannot switch
producers, change the visible frame or use stale decoder state. Windows
implementation and equipped enablement belong to F-312.

## Consumer and provider map

| Consumer | Provider | Caller policy | Observable output |
|----------|----------|---------------|-------------------|
| Local folder viewer open and frame routes | `VideoSource`, `NativeVideo`, C ABI | Existing demux and source policy select an eligible producer before publication | Native stream proves admitted hardware and paints requested frame |
| Scrubber seek, reorder and retirement | Rust presentation timeline, charged native lease and adapter | Use actual compressed packet identity and media timestamp, retain only bounded surfaces | Exact requested picture, controlled refusal, recovery |
| Native capability CLI and standing viewer capture | Registered adapter, priming, host declarations and receipt validator | Hash the actual viewer executable and require successful hardware decoding | Linux capability and four named receipts tied to that build |
| Portable folder and library routes | Current WebCodecs path and shared pixel converter | Existing admission and rendering rules | Browser decoding and metadata behavior remain available |

## State transitions and invariants

| Starting state | Event | Commit | Refusal and preserved state |
|----------------|-------|--------|-----------------------------|
| Source preparing | Valid supported configuration | Reserve and charge decoder and surfaces, retain the selected producer | Unsupported can use portable path before publication, malformed and busy remain distinct |
| Admitted source | Submit in decode order and request presentation identity | Only publish validated surface timestamp and matching source/epoch/index | Dispose partial handle, invalidate the decode cursor on submit failure and retain last accepted draw |
| Admitted source after seek or device failure | Valid recovery | Start from validated random access and fresh decoder ownership | Preserve budget and prevent late frames from prior source or epoch |
| Source retires | Close, duplicate close or stale callback | Release decoder and any owned surface exactly once | Gate stale events before touching current source ownership |

## Ownership, commit and recovery

| Resource or visible state | Acquired by | Lifetime identity | Observable commit | Failure and duplicate behavior |
|---------------------------|-------------|-------------------|-------------------|--------------------------------|
| Device and codec context | Linux shim during admission | Source and decoder generation | Admission records the producer and budget | Close partial resources and return the named refusal before publication |
| Reference and output surfaces | Linux shim and Rust native lease | Decoder generation, surface lease and presentation identity | Validated output surface retained for a requested frame | Drop only the failed or retired reference and prevent a stale release from affecting a reused surface |
| Held viewer frame | Rust frame route after a valid crop copy and conversion | Source, epoch and frame index | Current-request publication through the existing frame path | Preserve the prior visible frame, discard stale work and validate a retry before reuse |

Rust retains source, lease, permit and presentation identity. The Linux shim
owns VLD context, reference surfaces and borrowed packet lifetime handling.
The ABI reports a conservative per-surface allocation bound before admission.
Every returned allocation must fit it. Reference surfaces, pending output and
staging are charged once under the budget, with checked counts. Crop copies
only validated strides, layout, bounds and exact output length into the
existing buffer. By-construction same-frame reuse validates source, profile,
range, dimensions, crop, epoch and sample identity before a cached return.
The design must demonstrate that codec reference ownership can coexist with
Rust's surface release and replay semantics before committing to a provider.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong behavior rejected | Evidence owner |
|----|-------------------------------|---------------------|-------------------------|----------------|
| AC1 | Build Linux release with qualified SDK and ordinary build without it | Build and inspect linked closure and binary report, then run licence and native gates | Bundles software H.264 or HEVC, assumes build target proves hardware exists | Implementation |
| AC2 | Open H.264 and HEVC 4:2:0 MP4 and TS using qualified hardware | Linux `video/native-scrubber` four cases for `video_h264_mp4`, `video_h264_ts`, `video_hevc_main_mp4`, `video_hevc_main_ts` and pinned executable | Counts WebCodecs, codec name or startup alone as native decoding | Equipped Linux |
| AC3 | Decode reordered pictures and seek backward on each admitted codec | Reuse independent F-241 FFmpeg-generated native plane gold and frame identities, with new cases for unsupported negotiated format and exact output identity | Returns decode-order frame, guessed timestamp, output from another source, or different bytes accepted as tolerance | Implementation and equipped Linux |
| AC4 | Driver missing, unsupported profile or malformed input, then retry valid | Adapter and route controls covering startup, admission, failed submission, retirement and retry | Converts all failures to one reason, changes producers after publication, leaks resources or reuses invalid cursor | Implementation and integrated |
| AC5 | Odd visible extent, padded stride and negotiated NV12 or P010 if admitted | Checked-copy tests using hand-authored plane fixtures and existing F-241 PS3.3 4:2:0 expectations | Reads outside bounds or truncates depth, extent or range silently | Implementation and equipped Linux |
| AC6 | Compare capability report and registration against hardware corpus gates | Linux build reports registered and primed actual adapter, absence is non-green for required equipped mode, Mac smoke stays green, Windows semantics held for F-312 | Linux backend claim based only on OS, accepts wrong backend or counts four skipped cases as a pass | Integrated and equipped hosts |

## Approach

Start with a focused qualification of the host's DRM render node, installed
driver and actual hardware decode. Direct libva is the baseline proposal,
subject to a short proof on the previous S53.1 Linux workstation covering
both codecs and the existing callback semantics. If actual hardware proves
that delayed or reordered output cannot fit, the operator permits a
bounded internal submit/receive change. Preserve presentation identity,
budget and ownership. Update all affected consumers and qualify the
VideoToolbox regression on an equipped Mac when the shared path changes. The VLD interface requires parameter and reference-picture
state beyond merely handing it compressed packets. Check existing
`crates/ocelli-codec/src/video/` parsers against driver descriptors before
estimating completion. If the compliant path cannot meet the ABI without
substantial new codec plumbing, bring the provider choice back for approval.
A convenient FFmpeg/GStreamer dependency is not an implicit licence decision.
An NVIDIA-only route would add a vendor requirement and depends on a separate
provider qualification. A software decode fallback inside the native route
would violate the story's hardware requirement and source policy. Declaring an
unavailable backend as acceptance would omit the new Linux behavior.

Implement the platform shim in a Linux-specific file under
`examples/folder-viewer/platform/`, register through the existing constructor
and extend `build.rs`. Generalize existing product admission cfgs in
`lib.rs`, `serve.rs`, `video_source.rs`, `video_upload.rs` and the
`native_video_*.rs` modules. The current Rust adapter classifies
VideoToolbox numeric status codes. Translate Linux errors at the private
boundary, with shared status normalization coordinated with F-312.
Keep Rust the owner of source, time and public refusal policy.

Add Linux to the closed reported-backend vocabulary in
`native_video_capability.rs`, `native-video-capability.mjs` and fixtures.
Update the Linux row of `native-video-hosts.json` only when capture and the
receipt validator can require the four per-platform cases. The mandatory
capability check must refuse missing hardware evidence while ordinary
headless builds can retain portable behavior. Review close-preflight and
the verify ledger's host capability checks for preservation of F-321.

## Dependencies, write ownership and resources

F-310 is complete. F-241 product demux and private ABI are prerequisites.
F-311 and F-312 overlap in `build.rs`, the ABI, native cfgs, upload and
source modules, host table, browser capability and receipt validation,
and viewer docs. F-311 integrates the shared wiring in S54. F-312 consumes
that result in the Windows-only S54.1 and exercises its own backend. Serialize GPU/browser
verification per host. F-329 may touch build or licence metadata and needs
the selected SDK decision before accepting a new dependency.

## Verification and evidence reuse

Run `bin/ocelli.sh check ocelli-folder-viewer`, targeted native unit tests,
`bin/ocelli.sh gate licences` and focused browser harness tests. Use
`OCELLI_F262_EQUIPPED=1 OCELLI_F262_CHROME_VERSION=<approved-build> bin/ocelli.sh gate viewer-browser`
on the identified Linux workstation with approved corpus, desktop session,
physical GPU and codec device permissions. Record host OS, render device,
driver, media profiles, browser version, staged tree, binary digest,
reported backend and the four actual receipts. F-310's Linux GPU or portable
results do not qualify the new decoder. Keep a Mac regression result for
shared adapter changes. Changes to build files, native registration, the
adapter, admission, or the receipt contract invalidate affected receipts
under F-321. Review the actual candidate against the approved design, ABI
ownership, source/licence closure, refusal and retry behavior, and the
four hardware receipts. The final sprint gates follow the canonical workflow.

## Boundary and tier

- wasm-bindgen remains outside this change.
- Native decoded planes stay within the local process. The existing held-frame
  presentation path delivers the rendered output. No new JS/Wasm pixel path.
- No render-loop allocation or additional submission. Decoder surface staging
  is independently charged on source admission.
- No new Rust `unsafe`. Native calls use the existing private C ABI boundary.
- Tier A (WebGPU) retains the existing held-frame presentation. Native decode
  depends on qualified hardware and the admitted media profile.
- Tier B (WebGL2) retains the existing held-frame presentation with the same
  native admission checks.
- Tier C (CPU) retains the existing held-frame presentation with the same
  native admission checks. CPU rendering is independent of device decode.

Linux missing the backend keeps the established pre-admission portable
behavior. Linux equipped mode requires actual native decode evidence.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Native ABI and lifecycle | Correct commit, bounds, busy and unsupported classification, cleanup and retry | Folder viewer native session and capability tests |
| Fixture and independent plane oracle | H.264 and HEVC decode and crop preserve exact bytes and frame identity | F-241 identity gold and native Scrubber fixture cases |
| Equipped and negative control | Actual backend runs four named workflows, spoofed claims fail | Tier-aware viewer browser capture and capability tests |

## Parity surface covered

Appendix B's VIDEO viewport and transfer-syntax surface gain eligible
local H.264 and HEVC decoding evidence on Linux. Browser parity, additional
codec syntax support, new chroma types and OS-independent performance
claims remain outside this evidence.

## Deviations

D-07, D-32 and D-38 apply. D-32 currently names the macOS native producer.
Record the Linux extension to D-32 at design approval alongside the existing
native ownership and main-thread boundary. F-311 narrows D-38 once the Linux
host contract gains its backend. Any expansion of dependency licence policy
requires an explicit design decision and corresponding review.

## LLD impact

Update `build-targets.md`, `codecs.md`, `frame-open.md` and
`feature-availability.md` with the Linux backend, admission/refusal and
host receipt conditions.

## User-facing documentation impact

Update the folder viewer Use and More pages and Developer setup to describe
the hardware route, missing-driver behavior and system prerequisites.

## Open questions

The operator chose the Linux workstation used for S53.1 and approved an
internal ABI change only if a hardware probe requires it. Qualify direct
VA-API first. The workstation's previous GPU rendering receipt does not
prove decoder profiles or usable media support. Before implementation,
record the render node, hardware decoder driver and real H.264 and HEVC
decode results. If that path fails, record the exact host or provider
constraint and the smallest next qualification step. Do not claim native
support without both hardware observations.
