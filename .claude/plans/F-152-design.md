# F-152, Cross-target reproducibility harness

**Status**: draft
**Epic ref**: E36.3
**Sprint**: S70
**Estimate**: 10w

## Normative source, transcribed

[HLD §36](../../docs/hld/26-differentiating-capabilities.md#36-attestable-rendering):

```text
Given series instance UIDs, a presentation state, an engine version and a pipeline hash, emit the output and a hash of it — reproducible across the browser, desktop and server targets.
Pin the pipeline; precompile and hash the pipeline descriptor
Explicit rounding at every LUT-chain stage (§18)
Nearest sampling wherever exactness matters over smoothness
Measure it; publish the bound rather than assuming it away
Hash the pre-display buffer, never the composited canvas
```

[HLD §13](../../docs/hld/10-extension-points.md) specifies the server extension point:

> **A render-target trait** separating surface from offscreen texture, so server-side rendering reuses ocelli-render unchanged.

[HLD §1](../../docs/hld/01-purpose-and-scope.md) places the production targets:

> DIMSE networking, the study database, de-identification and server-side rendering are Phase 2. Curved MPR, surface rendering, registration, the study library UI and the native desktop shell are Phase 3.

## What the specification does not cover

The HLD leaves the harness interface, acquisition record schema, host
matrix and failure handling open. The proposal is to start with the
monochrome stack already covered by F-150 and F-151. F-153 owns the
published divergence measurement and report.

## Problem and reproducer

Inspect `crates/ocelli-native/src/bin/ocelli-desktop.rs` and
`crates/ocelli-native/src/bin/ocelli-server.rs`. Both entry points print
a banner and a tier report. Neither accepts a source and presentation or
returns a rendered frame. The native oracle exercises the graph through
its diagnostic provider. The browser stack worker renders the product
stack, with no established attestation acquisition on that route.

## Scope, API and compatibility

Propose a harness request containing series and frame identity, an
explicit stack presentation, requested extent and engine build. Each
acquisition records the source and presentation actually applied, engine
build, target and resolved tier, compiled pipeline identity, shaped
pre-display RGBA8 output and the existing F-015 output digest. Use
one input for all acquisitions. Preserve per-target pipeline identities
so differences in compiled descriptors are visible. The collector can
recompute each digest from its acquired bytes. Exact invocations and
layouts remain open until the target entry points are agreed.

## Consumer and provider map

| Consumer / entry point | Provider | Caller context / policy | Observable output |
|------------------------|----------|-------------------------|-------------------|
| Browser showcase stack | `packages/core/src/stack-view.ts` and the stack Wasm worker | Production stack route with a proposed pre-display acquisition | Applied presentation, browser tier, pipeline and independently checked frame bytes |
| Native desktop | Phase 3 F-186 shell using the shared renderer | Pending production entry point | Applied presentation, desktop tier, pipeline and frame bytes before display presentation |
| Server | Phase 2 F-169 headless wgpu render target | Pending production entry point | Applied presentation, server tier, pipeline and offscreen frame bytes |
| Harness controls | F-151 `render_attested_stack` and F-150 `tools/oracle` native candidate | Existing Rust CPU and native GPU diagnostics with their own identities | Independently checked control outputs |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Collector begins a run | One explicit frame and presentation | Each requested target receives the same workload | Unsupported requests identify the affected target |
| Collector awaits a frame | Target settles the matching request | Collector validates the applied state, byte shape and digest before accepting | Stale generation, wrong source, mismatched applied state or invalid digest leaves the lane incomplete |
| Collector retries a failed lane | New request generation | Only the new response can complete that lane | A duplicate or late completion leaves the accepted record intact |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Run and lane record | Collector | Run, target and request generation | Validated matching frame attached to the lane | Missing lane is explicit and a retry gets a new generation |
| Pre-display bytes | Actual renderer using its existing frame or a target-owned readback | Source, presentation and frame generation | Output and identity are acquired from the same completed frame | Refused or stale readback has no accepted result |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Browser renders the selected nonconstant stack before compositing | Actual hardware browser using the built showcase and a named capture test once the route exists | Screenshot, CPU diagnostic mislabelled as GPU, or requested state copied into the observation | Integrated browser |
| AC2 | Desktop shell renders the same stack with the same applied presentation | Physical desktop host running the F-186 artifact and a production acquisition invocation | Links-only binary or reuse of the oracle as desktop evidence | External desktop, awaiting F-186 or an approved production entry point |
| AC3 | Server renders the corresponding offscreen stack | F-169 release artifact on a configured server adapter, with positive frame and adapter evidence | Browser or desktop capture relabelled as server | External server, awaiting F-169 and a configured host |
| AC4 | Collector verifies the same workload and each target result | Known nonconstant synthetic stack, one changed presentation that produces a changed frame, and independent digest recomputation | Stale readback, forged source or applied state, incorrect buffer shape, or composited capture | Implementation controls and integrated targets |
| AC5 | Missing, failed or late lane keeps the comparison incomplete until valid recovery | Remove a production provider, submit an invalid acquisition, and deliver the previous generation after retry | Silently complete report, lane substitution, or overwrite by a stale result | Collector controls and integration |

## Approach

Reuse F-151's pre-display output framing and F-150's compiled stack
pipeline identity. Start with the existing nonconstant monochrome stack
controls and preserve applied nearest sampling and current LUT rounding.
Define acquisition at each production target's render boundary. Compose
the collector around observed target results once those entry points and
their release commands are known.

## Dependencies, write ownership and resources

The allocation declares F-169. The production desktop requirement also
needs a real native desktop route. F-186 is the scheduled shell and is
still pending in Phase 3. Both existing native binaries are link proofs.
F-153 in S71 depends on F-152. S70 has one allocated feature and no
parallel implementation write set. The local Apple M4 Max Mac provides
a browser test host. Desktop and server release artifacts, the server
adapter, and the end-to-end acquisition selectors remain unresolved.

## Verification and evidence reuse

Run the existing attestation controls with `bin/ocelli.sh test ocelli-render
--test attestation` when evaluating a change to their consumers. Require
release acquisitions from the three real targets using the same fixture
revision, source identity, presentation and output framing. Record the
build, resolved adapter and tier beside each result. A changed build,
fixture, renderer, driver or applied state requires fresh target evidence.
Use the sprint verification profile after approved implementation and
integration. Existing native link and oracle receipts establish only
their original claims.

## Boundary and tier

- wasm-bindgen: any browser metadata export stays in `ocelli-wasm`.
- Pixels across the boundary: no new Wasm pixel export. Browser byte validation must run at the renderer or in a target-local harness, with digest and observation returned as metadata.
- Render-loop allocation: none. Acquisition is explicit and any readback storage belongs to the target outside the normal render loop.
- unsafe: none proposed.
- Tier A (WebGPU): proposed primary production acquisition where the target implements it.
- Tier B (WebGL2): requires its own observed capture and pipeline. Until that route exists, record acquisition unavailable.
- Tier C (CPU): F-151 provides a named control. A production Tier C capture requires its own target-local evidence and retains its CPU identity.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Existing fixture | Attested pre-display framing and nearest stack raster response | `crates/ocelli-render/tests/attestation.rs` |
| Harness control | Missing lanes, stale captures and independently verified digest and state | Collector tests after the acquisition contract is approved |
| Production acceptance | Each built target really applied and rendered the workload | AC1 through AC3, selectors pending target availability |

## Parity surface covered

[Appendix B](../../docs/hld/B-parity-surface.md) has no dedicated
three-target attestation row. Retain existing stack presentation behavior
and use HLD §36 for the cross-target acceptance criteria.

## S70 decision

The operator approved carrying F-152 until both native targets are
available and scheduling F-153 after F-152 is delivered. The design remains
a draft pending concrete production acquisition routes and hosts.

## Open questions

- The full design needs approved production entry points and actual
  acquisition commands and hosts for AC1 through AC3.
