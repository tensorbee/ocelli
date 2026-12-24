# F-150, Pin the stack rendering pipeline

**Status**: approved
**Story**: E36.1, S69, Rust, 10w, depends on F-037.

## Normative source, transcribed

[HLD §36, Attestable rendering](../../docs/hld/26-differentiating-capabilities.md#36-attestable-rendering)
sets the audit rules:

```text
Pin the pipeline; precompile and hash the pipeline descriptor
```

> Explicit rounding at every LUT-chain stage (§18)

> Nearest sampling wherever exactness matters over smoothness

```text
Measure it; publish the bound rather than assuming it away
```

> Hash the pre-display buffer, never the composited canvas

[HLD §18.1 and §18.2](../../docs/hld/15-lut-chain.md#182-voi-lut--the-three-functions)
give the modality expression `Modality(sv.0 * slope + intercept)` when
there is no Modality LUT Sequence and give these VOI functions:

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x >  c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x >  c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
// PS3.3 C.11.2.1.3.1 -- SIGMOID. Requires w > 0.
// y = (ymax - ymin) / (1 + exp(-4 * (x - c) / w)) + ymin
```

The §18.3 window is centre 40, width 400, range 0 to 255. The existing
hand-derived rows apply with D-13's correction.

| Input (HU) | LINEAR | LINEAR_EXACT |
|------------|--------|--------------|
| -160 | 0.000 | 0.000 |
| 40 | 127.819 | 127.500 |
| 240 | 255.000 | 255.000 |
| -60 | 63.910 | 63.750 |

## What the specification does not cover

It leaves versioning, descriptor framing, evidence location and the
boundary between this audit and the later reproducibility harness open.
Use the monochrome stack that F-151 can attest and the stack pass that
the candidate oracle already exercises. F-152 owns the cross-target
harness and F-153 the published measured bound.

## Problem and reproducer

On S69's base the native Tier A stack candidate reports its resolution
and wgpu version but cannot identify the shader and pipeline descriptor
that produced the bytes. Changing the attachment format or an input to
the compiled descriptor is invisible to that evidence. The existing CPU
attestation has a separate established descriptor and output contract.

## Scope, API and compatibility

Add `RenderGraph::stack_pipeline_sha256(&self) -> &str` on native builds for the graph's
precompiled Stack fragment pipeline. Frame the exact assembled WGSL and
a versioned description of the compilation inputs: the pinned wgpu
version, stack binding layouts and entry points, primitive, depth and
multisample state, output format, blend and write mask, and compilation
options. Derive the descriptor from the same inputs used by the
production stack compiler and keep the ID with the compiled graph
through initialization and recovery. Keep adapter evidence and the selected
nearest presentation policy beside the pipeline ID in the native
candidate record. A descriptor identifies the requested compile, whose
driver translation and numerical output still need measurement.

Keep the F-151 CPU descriptor, snapshot, F-015 output framing and API
compatible. Audit the existing CPU and GPU rounding points, explicit
stored texel reads, presentation inversion, output conversion, and the
pre-display output boundary. Leave arithmetic, render pass behavior
and comparison thresholds unchanged. Record other rendering paths and
capture points as outside the attested stack audit.

## Consumer and provider map

| Consumer | Provider | Observable output |
|----------|----------|-------------------|
| Graph initialization | Stack WGSL assembler and shared fragment descriptor inputs | The existing precompiled stack pass |
| Native Tier A candidate | Live RenderGraph, native offscreen readback and existing adapter resolution | The stack compile ID, explicit nearest sampling, executed adapter and shaped RGBA8 bytes |
| Existing Rust CPU attestation | CpuRaster, viewport snapshot and F-015 hash | The unchanged CPU descriptor and paired pre-display buffer |
| Browser stack workers | The same graph compiler and separate existing presentation policy | Existing pixels and controls |

## State transitions and invariants

The graph compiles its stack pass at initialization and recreates it
through its existing recovery path. The audit describes the requested
pipeline for that graph's immutable format. A change to presentation or
texture contents is a draw input, separate from the pipeline descriptor.
The native candidate explicitly chooses nearest before submitting and
reads only the successfully submitted offscreen texture.

## Ownership, commit and recovery

The graph owns the compiled pipeline. Descriptor hashing happens once per graph compilation and introduces
no render-loop allocation. Evidence reads the stored ID. The native oracle owns readback. Existing source, output
and refusal ownership remains in the callers.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Evidence stage |
|----|-------------------------------|---------------------|-------------------------------|----------------|
| AC1 | Create the same stack descriptor twice and change its attachment format or WGSL | Focused deterministic fingerprint and deliberate descriptor mutation | A constant label or format-only digest | Rust unit |
| AC2 | Produce the native Tier A stack candidate with the compiled graph | Existing real adapter fixture observes the producing graph's ID and explicit nearest policy alongside the offscreen output | Missing evidence or an ID from another target format | Equipped GPU |
| AC3 | Draw the existing hand-derived LUT fixture and compare real pre-display output | Existing §18.3 and byte-tie suites and native Tier A oracle fixture | Different rounding, filtering or colour target behavior | Rust and equipped GPU |
| AC4 | Render the existing F-151 CPU attestation and run the F-015 hash fixture | Existing pinned descriptor and output digest checks | Changing the CPU or oracle output identity contract | Rust |
| AC5 | Build the unchanged browser routes and run the standing tier coverage | Native and Wasm gates, actual Chrome and Chromium viewer gates | A native-only dependency or change to browser stack pixels | Feature and sprint gates |

## Approach

Share stack binding definitions and fragment options between
`RenderGraph::compile` and descriptor acquisition. Describe the fixed
compile inputs and WGSL in an explicitly versioned hash. Extend
`GpuStack::execution` and use the normal nearest setter in its draw
route. Document every §36 variance source with its concrete owner and
remaining evidence boundary.

## Dependencies, write ownership and resources

F-037 and F-151 are complete. One serial wave in the canonical worktree.
Own ocelli-render, the native oracle candidate, its focused checks, and the
render-graph LLD and sprint ledgers. The equipped GPU and browser jobs
share this Mac.

## Verification and evidence reuse

Run the focused renderer and attestation suites and the existing real
Tier A candidate, with the already equipped macOS adapter. Run the
feature and sprint profiles, pinned Chromium and installed Chrome, and
the existing candidate comparison with the conformance corpus and
Cornerstone3D 5.8.2 reference. Compare pre-display RGBA8 bytes and
reported adapter facts. Existing thresholds and unsupported outcomes
are unchanged. Gate and record the final staged tree.

## Boundary and tier

Audit acquisition is native. The browser shares the compile inputs and
keeps its existing worker interface and size budget.

- wasm-bindgen: unchanged.
- Pixels across the boundary: no.
- Render-loop allocation: none.
- unsafe: none.
- Tier A (WebGPU): identity of the compiled stack pass and native readback evidence.
- Tier B (WebGL2): same descriptor inputs and existing downlevel coverage.
- Tier C (CPU): existing attested settled monochrome path and digest.

## Tests

| Category | Coverage | Location |
|----------|----------|----------|
| Unit | Compile ID responds to descriptor and shader changes | ocelli-render graph tests |
| Fixture | Existing PS3.3 C.11 rows, D-13 and RGBA byte ties | ocelli-render and native oracle |
| Integration | Existing F-151 and F-015 output contracts | ocelli-render and ocelli-oracle |
| Browser and build | Existing supported stack paths and size budgets | sprint gates |

## Parity surface covered

Appendix B has no pipeline-audit comparator. Existing stack LUT
function parity and comparison bounds remain independently qualified.

## Deviations

None new. D-13, D-14, D-27, D-33 and D-43 apply.

## LLD impact

Document the audit and its evidence in `docs/lld/render-graph.md`.

## User-facing documentation impact

Document the Rust and native oracle evidence in README. The viewer
workflow is unchanged because this audit does not add an end-user
control.

## Open questions

None. The contract identifies compile inputs. Cross-target evidence
and publishing measured divergence remain allocated to F-152 and F-153.
