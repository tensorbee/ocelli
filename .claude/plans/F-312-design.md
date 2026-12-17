# F-312, Windows native video and equipped verification

**Status**: draft
**Epic ref**: E4.17
**Sprint**: S54.1
**Estimate**: 3w

## Normative source, transcribed

[HLD §11, decisions D3 and D14](../../docs/hld/11-decision-log.md)

> Pixels never cross the boundary

> Attestation claims measured divergence

[HLD §27.2, R6](../../docs/hld/24-agent-code-standards.md)

> Provenance trailer on every commit

[Deviation D-38](../../docs/hld/DEVIATIONS.md)

> Native video is a per-host capability observed from the built folder viewer

D-32 describes the existing private macOS producer and the boundary between
the native process, the browser worker and the main thread.

## What the specification does not cover

The choice of Media Foundation transform, Windows SDK, COM lifetime,
packet framing and Windows execution of the equipped suite belongs here.
Microsoft documents hardware-only transform enumeration, asynchronous
event-driven transforms and Annex B input and NV12/P010 output for its
HEVC decoder. Prove those behaviors with the driver selected on the
actual host before approving a backend profile.
[Hardware enumeration](https://learn.microsoft.com/en-us/windows/win32/api/mfapi/nf-mfapi-mftenum2)
[Asynchronous transforms](https://learn.microsoft.com/en-us/windows/win32/medfound/asynchronous-mfts)
[HEVC formats](https://learn.microsoft.com/en-us/windows/win32/medfound/h-265---hevc-video-decoder)

## Problem and reproducer

On S54 base `2f9a4f17`, inspect `examples/folder-viewer/build.rs`,
`native_video_capability.rs` and `native-video-hosts.json`. Windows has no
compiled adapter and reports `none`. The equipped path refuses Windows
before the first gate. The refusal names the bash chain, development
launcher and listener/process checks. The product must report an actually
registered and primed `media-foundation` backend before Windows counts
as equipped-native. A fake executable or cross-build supplies negative
controls or compile evidence only.

## Scope, API and compatibility

Use the folder viewer's private `NativeVideoAdapter` ABI and existing
held-frame interface. No public npm option, bundled licensed codec,
browser WebCodecs change, software downgrade or new render route.
First qualification is a physical x64 Windows desktop with MSVC, matching
SDK, driver-backed H.264 and HEVC Main support, and an approved Chrome
build. Main 10 receipt coverage remains a separate observation from Main
8, and the backend must refuse unsupported depth or format by name.
Do not certify Windows arm64 from x64 results.

Start with hardware-only Media Foundation transform enumeration on an
identified D3D11 adapter, with device and transform initialization and
failure cleanup in the private platform shim. Put any required C/C++
SDK integration behind the existing target-gated build and generated
header. Add no Rust unsafe. Keep caller-side limits and error semantics.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Folder viewer native decode | Rust timeline/session with platform Media Foundation adapter | Private native producer, codec admission and bounded seek shared with macOS | Correct presentation-index surface, or named refusal |
| Native render copy | Existing crop/colour boundary and native surface owner | Validate plane format, extent, stride, sample depth and range before publishing | Matching held-frame bytes and metadata |
| Capability command | Compiled backend registration plus actual priming | Run without binding a listener | `media-foundation` with truthful registration and priming |
| Browser and development launchers | Built viewer executable, process and listen identity | Windows-native child ownership and cleanup | Real server, matching executable and no orphan processes |
| Sprint ledger | Existing workflow sealing and candidate comparison | Use Windows host, exact tree, binary and served-asset digests | Qualifying evidence or precise refusal |

## State transitions and invariants

| Starting state | Input or event | Resulting state | Refusal and preserved state |
|----------------|----------------|-----------------|-----------------------------|
| Unregistered | Binary initialization | Registers the Windows adapter once | Missing or failed registration refuses equipped capture |
| Registered | Open qualified source | Admit a bounded hardware session | Missing codec, adapter or incompatible configuration preserves the previous presentation |
| Active session | Seek, replay, flush or supersede | Publish only the surface for the matching source and presentation identity | Late output cannot publish or replace the held frame |
| Active session | Device lost, invalid crop or transform failure | Close invalidated session and unwind platform references | No partially copied frame or stale retry cursor |
| Closed session | Repeated cleanup or fresh retry | Release each owned object once, then recreate on request | Handles from the closed session remain invalid |

## Ownership, commit and recovery

| Resource | Owner | Lifetime identity | Commit point | Failure and recovery |
|----------|-------|-------------------|--------------|----------------------|
| Transform, device and worker | Windows platform session | Session and adapter identity | Successful hardware setup and negotiated types | Release in reverse order and refuse a software transform |
| Encoded sample and event state | Platform session | Access-unit sequence and existing rational PTS | Match asynchronous output to the exact input timeline | Bound queued samples, invalidate pending work on reset |
| Output surface | Platform handle and Rust budget charge | Session plus format, extent and timestamp | Validated crop copy before held-frame publication | Release on error, rejection and supersession |
| Process and listener | Launcher | Cargo-reported executable, PID and announced port | Verify that the child owns the listener before capture | Stop only the verified owned process tree |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|--------------------------------|------------------------|
| AC1 | Build the native x64 Windows viewer and register its adapter | Cargo build from Windows with the pinned toolchain, then inspect `--native-video-capability` | Build success treated as backend availability | Integrated Windows host |
| AC2 | Play H.264 and HEVC Main from the existing MP4 and TS synthetic cases | Windows run of the four native Scrubber cases and existing hardware capability check, including transform identifier and D3D adapter identity | Browser fallback, software transform, or a codec flag offered as hardware evidence | Equipped Windows host |
| AC3 | Decode the same frame following forward, repeated, reverse and open-GOP seeks | Existing frame-code and HEVC open-GOP fixtures, assert rational timestamp and reference payload | Correct picture from the wrong sample or wrong timestamp | Native Windows test and independent review |
| AC4 | Refuse incompatible media type, stale callback, absent hardware and failed crop | Fake-transform controls plus Windows positive and capability negative controls | An apparently rendered frame after failed preflight or stale output | Implementation and Windows validation |
| AC5 | Run the normal Windows browser launcher with paths containing spaces, then stop it during startup and after bind | Development launcher and standing launcher receipts | Killing an unrelated listener, leaking a child, or incorrectly accepting the port | Equipped Windows host |
| AC6 | Run the full sprint profile on an equipped Windows desktop using approved Chrome and corpus | All declared gates plus fresh candidate comparison, seal native browser/asset/binary receipts and ledger for the exact tree | Hosted CPU, mocked CLI, alternate binary or cross-build described as equipped | Sprint owner and independent review |
| AC7 | Load the same sprint tree on macOS and Linux through their existing host paths | Full host capability and launch tests and appropriate native coverage for changed shared paths | Windows port silently changes the other hosts or only verifies one platform | Integration and existing equipped hosts |

## Approach

First run a bounded Windows feasibility probe with the native fixtures.
The current Rust caller requires every successful submit to return a
nonzero surface, immediately matches its rational timestamp to that
access unit, and rejects a mismatched output. Windows hardware transforms
are asynchronous. In particular, a later input can be needed before an
earlier reordered output will appear. Exercise the actual transform,
including the already-checked open-GOP fixture, before choosing a
conforming adapter. Event polling with an arbitrary delay or relabeling
an output is invalid. If the probe cannot satisfy the contract, stop
for the shared ABI decision rather than weakening the acceptance set.

Use the existing Rust parser and access-unit metadata. Resolve platform
packet framing in one bounded path with the established packet limits,
and keep rational presentation identity in Rust. Media Foundation time
values require checked conversion and an unambiguous match back to the
original input. Detect ambiguous timestamp conversion and refuse it
before submission. Native surface format admission must confirm the
actual negotiated type and all byte bounds before the first copy.

Port the Windows execution chain with native Git, SDK, Node, Python and
Chrome. Qualify Git Bash/MSYS2 with native child executables for the
existing bash entry points, or use an equivalent maintained launcher
where a Unix primitive cannot be preserved. Use a Windows process and
listener ownership check instead of `lsof`, `ps` or Unix negative-PID
signals. Use the Cargo-reported executable path, including `.exe`, and
retain process-tree identity through cancellation. Keep native Windows
artifact execution distinct from WSL and cross-compilation. Remove the
host refusal only when the full equipped chain works there.

## Dependencies, write ownership and resources

F-310 supplies the capability schema and receipt checks. F-311 may touch
the same `build.rs`, Rust capability/session/packet files, host table,
registration contracts and verification rules. Coordinate any shared
ABI decision with F-311 before either implementation. Serialize their
integration, equipped GPU capture, and edits to common plans, docs and
ledgers. The Windows-specific platform files are otherwise independent.
Confirm availability of the Windows host, drivers, SDK, codec components,
reference corpus and approved Chrome before committing this design.

## Verification and evidence reuse

Record the Git tree, exact command and exit, Windows and SDK versions,
GPU and driver, transform/adapter identities, Chrome version and asset
and binary digests. Reuse synthetic inputs and expected values. Re-run
Windows native receipts if the shim, ABI, process ownership, browser
artifact or verification chain changes. Linux and macOS runs give
regression coverage for their paths, while the Windows observation is
required to complete this story.

## Boundary and tier

The Media Foundation decoder stays in the native folder viewer process and
feeds the existing frame transport. The browser continues to negotiate its
render tier independently. An unavailable native decoder or unsupported
hardware profile uses the existing capability/refusal contract. Native
decoder availability does not promote a browser render tier.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Fixture | PTS and frame identity, padded planes and bounded crop | Existing F-241 synthetic fixtures, DICOM PS3.3 C.7.6.3.1 and PS3.5 §8.2.7 |
| Native | Bitstream admission, decode reorder, surface ownership and error recovery | Windows unit/integration selections and the existing shared native session tests |
| Browser | Actual Windows native H.264/HEVC presentation and launcher ownership | Native Scrubber receipts and standing launcher workflow |
| Gate | Exact Windows tree passes the existing requirements | `bin/ocelli.sh gate --sprint` with declared Chrome and comparison receipts |

## Parity surface covered

No new independent browser parity row. This qualifies the private folder
viewer's native producer against the existing video receipt assertions.

## Deviations

D-32 and D-38 name present platform scope. Update them through the normal
approval path to include the verified Media Foundation and Windows host
path. Any new shared ABI deviation needs an explicit decision.

## LLD and user-facing documentation impact

Update `docs/lld/codecs.md`, `docs/lld/build-targets.md`,
`docs/DEVELOPER_SETUP.md` and the workflow verification host section.
Update the README and viewer Use and More pages where they describe
native video availability. Document any unsupported hardware or profile
observations separately from verified results.

## Open questions

1. AC1 through AC7 need an equipped Windows workstation with H.264 and HEVC
   hardware decoding, a native toolchain, approved Chrome and the verified
   corpus. Identify the workstation and operator in the S54.1 preflight.
2. Rebase this draft on the native ABI that lands in S54. The operator
   permits an internal change only when a hardware probe demonstrates the
   need. A change requires review of all affected native backends.
