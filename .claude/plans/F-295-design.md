# F-295, Comparative viewer memory investigation and retired worktree cleanup

**Status**: approved
**Epic ref**: E38.78
**Sprint**: S50
**Estimate**: 2w

## Normative source, transcribed

`docs/hld/17-cache-and-allocation.md`, section 20:

> **No allocation in the render loop.** Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter.

> **Reuse staging buffers by size class.** Texture uploads should draw from a small pool, not allocate.

`docs/hld/26-differentiating-capabilities.md`, section 30:

> **Level selection** compares projected voxel size against screen pixel size.

Repository performance rules require measurement with the existing benchmark
before optimising. The operator asked for investigation and directory cleanup.


The private physical-frame witness follows
[PS3.3 C.11.2.1.2.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.2.html),
Default LINEAR Function, read in edition 2026e. For width400 and output0 to255,
clamp `((stored - (center - 0.5)) / 399 + 0.5) * 255` to the output range.
Slope1 and intercept0 preserve stored0 and240. At center40 the rounded
outputs are102 and255. At center48 they are97 and251. The existing
monochrome1-LSB raster allowance in HLD25.1 is unchanged.

## What the specification does not cover

Process footprint and cache-owned bytes answer different questions. Use both
as available and label the observed scope. Compare like-for-like supported
workflows using permitted deterministic synthetic inputs. The equipped-study
hold still applies. Report justified changes and their measured opportunity.
An observed baseline is required before proposing a numerical target.

## Problem and reproducer

`tools/bench/comparison.json` currently defines peak memory over an equipped
session. `tools/bench/src/comparison_run.mjs` already collects process
footprint, including the Ocelli native server. The user needs attribution
about the working set and duplication opportunities. The registered worktree
inventory lists only the canonical checkout, while a separate S49 archive
holds detached checkout copies.

## Scope, API and compatibility

Reuse the existing process inventory, sampler and release viewer paths.
Where the equipped route requires held inputs, add a named synthetic-only
measurement selection using the existing harness and synthetic generator.
Use a fresh product process set per side and pair the same visible actions
and presentation. Independent review found that the standing generated CT
stack has the same pixels in every slice. Keep that standing workload
unchanged and use a private memory selection with eleven binary frame-identity
cells and high/low guard cells. The cells contain stored0 or240 in16 by16
source-pixel rectangles. Verify their hand-derived display values at settled
first paint and after the final scroll and window steps, alongside presented
index, requested index, filename and dimensions. Record observed scroll
transitions and reject ignored keys or a different settled frame. Preserve the equipped route, claim and inputs. The proposed invocation is `bin/ocelli.sh bench --compare-cornerstone
--synthetic-memory --out <ignored-output>`, mutually exclusive with equipped
inputs and publish. Reuse the generated CT stack, open and settle its first
frame, scroll using the current protocol, execute nine window changes, then
release that study in the still-live browser. Wait for the Ocelli cache-release
confirmation and the reference's dataset and image-cache purge before the
post-release sample. Release builds only. No public API change or optimisation threshold.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller policy | Observable output |
|---|---|---|---|
| Memory investigation | `tools/bench/run.mjs`, comparison runner and process sampler | Match browser build, adapter, display extent, inputs and sequence on both sides | Comparable baseline, peak, steady-state and post-release figures with coverage |
| Attribution | Existing cache counters, allocation ledger and browser process inventory | Compare attribution with product footprint separately | Duplicate ownership and lifetime observations with file or function provenance |
| Filesystem cleanup | `git worktree list --porcelain` and archived S49 metadata | Require HEAD reachable from integrated history and a clean checkout, including ignored files | Retired checkout removed, evidence and live state preserved |

## State transitions and invariants

Start a new process cohort, confirm the expected frame and presentation,
capture phase boundaries on the same monotonic host clock as sampler
observations, requiring the complete product collection start and end inside
the phase, with at least one complete product-PID sample before open,
after settled first paint, during the window sequence, and after release.
The Ocelli collector includes the native server and Chromium's renderer and
GPU PIDs, while the collection and fixture infrastructure remain separate.
Keep cache/store counts as separate attribution evidence, with identity and
units on each observation. Then stop the cohort. Record sampler interval and valid cohort membership.
Reject partial cohorts, mismatched product workloads and collection failures.

## Ownership, commit and recovery

Benchmark artifacts live under the existing output path. Eligible archived
checkout removal is verified immediately against its captured index and the
canonical object database. Use normal `git worktree remove` for registered
entries. For detached archived copies require a direct, non-symlink child
enumerated in the archive inventory and a linked-worktree marker whose
common object directory is the canonical checkout's. Retain the metadata,
including its refs and logs, and preserve patches. A dirty checkout, standalone
clone or ambiguous topology has an explicit keep disposition. Separate sibling compiler target
directories are outside the requested checkout cleanup.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Stage |
|----|--------------------------------|--------------------|-------------------------------|-------|
| AC1 | Both viewers execute the same permitted synthetic stack actions and settle the same frames | Pixel and geometry precheck, matched inputs and release/browser/reference identity | Timing unequal content, mismatched frame or a blank viewport | Integration |
| AC2 | At least three valid paired runs capture product process footprint and report host, sampler interval and cohort | Existing process sampler, session phase markers and repeatable command | Browser-only accounting for Ocelli, dropping a GPU process or treating unmeasured storage as zero | Controlled host |
| AC3 | Report ranks observed opportunities and traces live bytes through the actual owners | Inspect encoded bytes, decoded store, workers and staging on the exercised path, tie each finding to a signal or explicit source evidence | Claiming the sum of internal counters is process footprint or turning a source hypothesis into a measured saving | Independent review |
| AC4 | Every removed directory has a merged HEAD and clean status at deletion | Snapshot explicit inventory, verify ancestry and exact current status, then check canonical worktree and archive evidence remain | Deleting an unmerged, dirty or ignored-file-bearing copy, or treating build output as a checkout | Operational evidence |

## Approach

Use the existing comparison instrument and report format, keeping the
investigation in the benchmark documentation. Explain any significant
memory owner that cannot be isolated from the available observations.
Prefer release of redundant ownership before changing cache policy, and
leave any proposed product fix as a separate identified change.

## Dependencies, write ownership and resources

F-216 supplies the harness, host class and recorded resident memory subject.
F-262 owns new-reference qualification. Use the current qualified pin for
the comparative memory result and record it in the report. Coordinate the
exclusive browser/GPU and host quiet window with all performance runs.
Filesystem cleanup can run independently.

## Verification and evidence reuse

Run existing comparison unit tests and bench gates for modified instrumentation.
Record exact input, binaries, pin, display extent, pressure, sample validity
and source identity. Use a fresh run after any measurement-relevant change.
The cleanup record retains the HEAD, outcome and remaining dirty count.

## Boundary and tier

- wasm-bindgen: unchanged
- Pixels across the boundary: no change
- Render-loop allocation: unchanged
- unsafe: none
- Tier A (WebGPU): measured only when both product routes support it on the host
- Tier B (WebGL2): may supply a matched session, labeled as observed
- Tier C (CPU): separate observation if explicitly supported by both routes

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Unit | A missing product process or different phase cannot qualify a paired sample | Existing comparison tests |
| Browser and benchmark | Both production routes settle the same frames before collection | Existing comparison instrument and report |
| Operational | Only eligible retired checkout directories removed | Git ancestry and checkout inventory |

## Parity surface covered

Matched stack memory observation only, with the exact observed conditions.

## Deviations

D-11 supplies the qualified reference. No deviation change.

## LLD impact

Update the benchmark documentation and its reproduction instructions for a
newly instrumented selection.

## User-facing documentation impact

Findings live in benchmark documentation. Product README stays usage-focused.

## Open questions

None. The equipped-study and numerical acceptance holds continue.

## S50 cleanup observation

The canonical Git worktree inventory contained only the active S50
checkout. Each of the 17 archived checkout heads was reachable from S50's
starting commit. Sixteen had local changes in the archive inventory.
The detached `s49-measure-f277-before` checkout was rechecked through its
archived index and canonical object database, with no tracked, untracked or
ignored files reported by status. Its checkout directory was removed, and
its archive metadata and patches were retained. Separate compiler target
directories were excluded from this cleanup.
