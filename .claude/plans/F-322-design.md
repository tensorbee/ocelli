# F-322, Dual-view stack cine at DPR 2

**Status**: approved
**Epic ref**: E17.16
**Sprint**: S53.1
**Estimate**: 3w

## Normative source, transcribed

[Performance rules §26](../../docs/hld/23-performance-rules.md)

> No allocation in the render loop.
>
> One queue.submit() per frame.
>
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

[Migration §12](../../docs/hld/09-migration.md)

> **Both libraries coexist** in the application, with a feature flag per viewport.

[Decision D3](../../docs/hld/11-decision-log.md)

> Pixels never cross the boundary

## What the specification does not cover

The S53.1 allocation supplies the paired workload and thresholds. Use the
original trial/ocelli-s53 at 966ff9d808a030806c803f9397e9619b0977bb18
in ../dicom-tools-s53-trial. Serve the checked-in src/dicom_tools/viewer/app_dist
tree 8f913a07abf229e4375c7d8e5fb7da3b26e0e90c unchanged for the baseline.
The app lockfile requires older local packs. Keep any candidate overlay
separate and identify its assets by digest.

## Problem and reproducer

S53 observed 150 presentations per view in ten seconds under background
load. From 82081338 run the equipped command below before changing rendering.
The existing packaged runner lacks a paired app collector and separate
raster and copy timings. Do not infer the limiting step from the earlier rate.

## Scope, API and compatibility

Preserve show(index), prefetch, display, worker messages, pixel formulas,
sampling, cache budgets and defaults. Keep timing records private to the
benchmark. Use the same trial sources for both runs with matched release
packages. No app release, renderer cutover or change to the oracle.

## Consumer and provider map

| Consumer | Provider | Policy | Output |
|---|---|---|---|
| Packaged browser and React | packages/core/src/stack-view.ts | One pending timed show per view | Matching shown index and residency |
| App StackViewport with stackRenderer=ocelli | openTrialStack and the packaged worker | React owns URL and index | Successful shownRef after presentation |
| App with stackRenderer=legacy | cornerstone.ts | Same URLs, size and due times | Matching image rendered event after displayImage |
| CPU canvas users including non-cine draws | ocelli-wasm canvas.rs | Validate extent before copy and retain generation | Successful blit before publication |

## State transitions and invariants

| Start | Event | Expected | Refusal |
|---|---|---|---|
| Settled view | Next index | Decode or resident hit then draw | Failed fetch earns no count |
| Pending show | Clear, replace series or destroy | Invalidate old generation | Late reply cannot publish |
| Settled frame | Change VOI, pan or resize | Redraw with current display and device extent | Reject incompatible extent and allow valid retry |
| Warm cache | Prefetch or duplicate reply | Preserve displayed index | No presentation credit |

## Ownership, commit and recovery

The pool owns decode jobs. Each view owns a worker and transferred canvas.
Match view, generation, URL and index through completion. Test refusal after
staging and before blit, then retry the same request. Keep the last valid
frame on failure. Preserve existing source layout and display invalidation.
Size output storage at bind or resize from device extent, independent of
source rows and columns. Check allocation growth through the worker lifetime.

## Numbered acceptance inventory

| ID | Expected | Observation | Rejects | Stage and owner |
|---|---|---|---|---|
| AC1 | Separate raster, retained copy and blit before changes | Profile release draw, copy_presented and blit_retained separately in both pairings | Charging copy time to raster | Equipped author |
| AC2 | Packaged views meet both limits in all four cases | stack_view.cine_rate with raw rows below | Averaging away a slow view | Equipped author |
| AC3 | Trial Ocelli meets both limits and incumbent rows retained | Production React StackViewport for each selector, check runtime engine and completed index | Both selectors exercising Ocelli or counting a timer | Equipped author |
| AC4 | Valid samples only | Replay hidden, stale, duplicate, missing fetch and warm cold-start controls alongside valid rows | Warm run credited as cold | Unit and browser author |
| AC5 | Preserve output and recovery | Nonconstant CT and PT, compare before and after at identical indices, change window and resize, refuse then retry, run oracle | Stale image or changed interpolation | Integrated independent reviewer |
| AC6 | Cache at most 131072 bytes and worker growth at most 16384 bytes | stack_view.worker_memory pressure events and linear memory at shows 100 and 200 | Bounded cache masking scratch growth | Equipped author |

## Approach

Extend the existing stack driver and add a trial runner under tools/bench.
Serve synthetic F-301 responses on loopback. Use a production frontend
build with the app's real StackViewport and cine clock. Observe both
successful completion and the requested slice identity. Compare reported
CSS size, backing extent, display, zoom and image landmarks independently.
Record actual backing dimensions per engine. The legacy adapter assumes
CSS pixels, so equal DPR alone does not establish equal raster work.
Keep profiling separate from scored runs. Select the measured bottleneck
only after AC1. If already within limits, repeat unchanged for confirmation.
Revisit the design before any new arithmetic or boundary change.

## Dependencies, write ownership and resources

F-301 and F-307 are complete. One serial writer owns packages/core/browser/stack.mjs,
tools/bench, measured CPU path changes, LLD and delivery records. Isolate app
builds in ignored scratch. Serialize headed tests and GPU work.

## Verification and evidence reuse

On idle Pop!_OS 24.04, i7-4770, Quadro P400, enable OCELLI_F262_EQUIPPED=1
and OCELLI_F262_CHROME_VERSION=159.0.8154.58. Use Node 24 and release WASM.

```bash
bin/ocelli.sh bench --compare stack_view.cine_rate stack_view.worker_memory stack_view.overlay_skew
node tools/bench/src/stack_trial.mjs --app <checkout> --out <ignored-run-directory>
```

The second command is planned. Retain raw results by source, package digest,
browser, engine, view, pairing, cache mode and repetition. Use two 512 CSS
pixel square views at DPR 2, two decode workers for Ocelli, 100 synthetic
512 square CT and 128 square PT frames, CT/CT and CT/PT. Preload resident
runs without timed prefetch. Start cold runs empty and prefetch four ahead.
Require the cold fetch census once per index per view and resident hits
throughout resident timing. Refuse focus loss, hidden pages or wrong engine.

Pace at 30 Hz with one second warmup and ten seconds scored. Use performance.now()
from each show request through matching presentation, in milliseconds.
Retain counts, rates, p50 and p95 per view before and after. For each
Ocelli view and case require median rate across three runs at least 29.5 fps
and median of three p95 values at most 33.4 ms. Keep incumbent rows separate.
Retain incomparable Linux observations without rebasing. Rerun affected
checks on changed artifacts and verify the final staged tree per workflow.

## Boundary and tier

- wasm-bindgen stays in ocelli-wasm.
- No pixels cross the public boundary.
- No render-loop allocation. Reuse canvas storage sized at bind or resize.
- No new unsafe.
- Tier A uses the existing CPU stack path.
- Tier B uses the existing CPU stack path.
- Tier C runs the same path directly. Report unavailable on bind failure.

## Tests

| Category | Evidence | Location |
|---|---|---|
| Unit | Sample rejection and aggregation | tools/bench |
| Browser | Built workers, timing, completion, refusal and recovery | packages/core/browser/stack.mjs and trial runner |
| Fixture and golden | Existing hand-derived display fixtures and corpus comparison | stack.mjs and tools/oracle |

## Parity surface covered

Appendix B, Viewport types, STACK only. No other viewport or GPU throughput claim.

## Deviations

D-07, D-11 and D-36 apply. No new deviation.

## LLD impact

Update docs/lld/benchmarks.md and docs/lld/migration.md with the procedure,
measured limitations and app revision.

## User-facing documentation impact

Update README.md and docs/guides/legacy-cornerstone.md for qualified rates.
Folder viewer help is unchanged because its controls are unaffected.

## Open questions

None. Use the operator-supplied original trial and its synthetic workload
with the equipped Chrome version above. Verify idle conditions at run time.
