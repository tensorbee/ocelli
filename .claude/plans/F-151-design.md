# F-151, Render attestation from presentation state and output

**Status**: approved
**Story**: E36.2, S67, Rust, 8w, depends on F-015.
**Normative source**: [HLD section 36](../../docs/hld/26-differentiating-capabilities.md#36-attestable-rendering).

## Normative source, transcribed

Section 36 requires an output and its hash given series instance UIDs, a
presentation state, engine version and pipeline hash. It specifies that
shader compilation differences are addressed by pinning, precompiling and
hashing the pipeline descriptor. It specifies explicit LUT-chain rounding
under section 18, nearest sampling where exactness matters, and measuring
and publishing the driver and vendor bound. On compositing and colour
profile it directs the implementation to:

> Hash the pre-display buffer, never the composited canvas

The section directs the project to claim measured divergence, not
bit-exactness. F-015 defines the versioned shape-aware RGBA8 hash.
F-150 owns the pipeline reproducibility audit, F-152 the cross-target
harness and F-153 the measured bound.

## What the specification does not cover

It does not assign a wire format, provide a signature protocol or say
how a readback is paired with its producing state.

## Problem and reproducer

Render a monochrome stack frame, change its presentation and ask a
caller to record those two states. The render digest alone carries no
presentation, identity or pipeline metadata. Collecting current state
and a prior buffer independently can record a pair that never existed.

## Scope, API and compatibility

Provide a public Rust CPU entry point for a single monochrome stack
frame. Accept its decoded samples and caller-identified series and
instance UIDs and frame number as one source, the applied StackViewport
and device ratio. Generate the existing viewport snapshot, draw and
hash the resulting tightly packed RGBA8 bytes in one synchronous call.
Return the bytes and a serde-serializable, versioned record with the
same source identity, exact UTF-8 presentation snapshot, device pixel
ratio, output extent and digest, compiled engine version and CPU pipeline
descriptor digest. Source UIDs
must describe the decoded samples supplied by the trusted Rust caller.
No signature or identity verification is in scope.

Use a fresh CpuRaster with its settled nearest monochrome pipeline.
Record the explicit CPU pipeline identity including output format,
sampling and mask/filter policy. Include any applied colormap in the
existing snapshot and output digest. Share F-015's exact framed view
hash primitive with the comparator. Use the stack kind and a canonical
series/instance/frame identifier for attestation. The comparator keeps
its existing identifiers and digests.

## Consumer and provider map

The public Rust function is the attested renderer for a stack consumer
including the future F-152 harness. StackViewport supplies the camera,
display area and presentation. CpuRaster supplies the settled pre-display
buffer. The oracle consumes the same frame hash primitive. The ordinary
interactive browser and native render call sites keep their existing API.

## State transitions and invariants

Read the snapshot and draw from the same immutable viewport reference.
Raster source dimensions are the viewport source dimensions. CSS and
device target extents remain distinct. Check that the snapshot's
presentation evidence resolves to the same polarity as the active chain.
Snapshot, inconsistent presentation and raster refusals return typed
errors. An idle result cannot attest old bytes. The buffer and attestation are returned together only
after the draw actually wrote at the requested extent.

## Ownership, commit and recovery

The call owns the fresh buffer and packages it with the attestation.
No pixel readback from a UI surface, state polling, render-loop work or
persistence is added. The metadata remains with the caller. The record
is ordinary reproducibility evidence under its versioned contract.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Observation | Wrong implementation rejected | Stage |
|----|-------------------------------|-------------|-------------------------------|-------|
| AC1 | Render a nonconstant frame with camera and window state | Check native pre-display bytes, extent and independently computed F-015 digest | Hashing canvas or wrong framing | Rust integration |
| AC2 | Render two successive frame/presentation inputs | Restore each recorded snapshot, compare independent expected bytes and digest, check source identities | Previous pixels paired with current presentation | Rust integration |
| AC3 | Change source identity while drawing identical pixels | Record identifies the new frame and exact output bytes | Using a default source ID or stale metadata | Rust integration |
| AC4 | Refuse invalid extent, sample count or contradictory presentation evidence | API produces typed error and no success package | Empty frame or contradictory replay state emitted as success | Rust integration |
| AC5 | Existing F-015 fixtures keep the expected view and run hashes | Existing oracle integration fixture and comparator | Breaking the stable framing or oracle IDs | Rust integration |
| AC6 | Build the render provider for native and wasm32 | Check both targets and release Wasm size | Native-only dependency introduced into shared renderer | Gate |

## Approach

Take compiled engine version from the package and hash a versioned
literal descriptor tied to the configured CPU path. Assert the actual
rendered extent and completion. Preserve the full existing versioned
presentation state. No GPU pipeline is attested by this entry point.

## Dependencies, write ownership and resources

F-015 is complete. Own ocelli-render, its focused tests, oracle hash
reuse, LLD and the shared delivery records. Serial wave after F-136.

## Verification and evidence reuse

Reuse exact legacy digest fixtures. Independent expected bytes and
digest use synthetic nonconstant samples and fixed precomputed framing.
Run feature, native/wasm compile and sprint profiles. This is a native
proof of an attested render and a wasm32 provider build. Browser and
server divergence measurements are owned by later stories.

## Boundary and tier

Tier C is the explicitly requested attestation path. This API claims
no outcome for a tier A or B draw. It creates one buffer per explicit
request outside the interactive render loop. No Wasm ABI, unsafe or
pixel transfer.

## Tests

| Kind | Coverage |
|------|----------|
| Rust integration | AC1 through AC4 against the public render entry point |
| Existing oracle integration | AC5 with the committed digest fixtures |
| Build | AC6 and size gates |

## Parity surface covered

Appendix B has no attestation route to qualify. This foundation supports
later measured output across targets.

## Deviations

D-43 records the renderer use of the existing SHA-256 provider for the
legacy digest. D-26 covers the JSON dependency. Uses the existing CPU
tier under D-07 and decision D14 on measured divergence.

## LLD impact

Document the record, output identity and attestation API in
docs/lld/render-graph.md.

## User-facing documentation impact

Document the public Rust entry point in README. The Use and More
viewer workflows require no edits because this foundation exposes a
Rust API.

## Open questions

None.
