# F-334, Diagnose CPU and GPU stack differences by image region

**Status**: approved
**Epic ref**: E2.10
**Sprint**: S82.1
**Estimate**: 1w

## Normative source, transcribed

From HLD section 11 in `08-validation-architecture.md`:

> Cornerstone3D is a correct reference implementation that can render any series you own. The harness pushes the same study through both stacks and compares frames within a written per-modality tolerance, with metadata diffed alongside pixels because a wrong rescale slope can still produce a plausible image.

From HLD section 25.1 in `22-testing-and-tolerance.md`:

> Write it down once and hold it. Tuning tolerance per failure is how a suite stops meaning anything.

## Problem and reproducer

On the S82 merge, run the `produce_stack` example for native CPU and native
tier A against the full local reference. The pair gate reports 26 failures
and two missing counterparts. Existing output can report a letterbox rung
without separating the drawn boundary from the deep interior.

## Scope, API and compatibility

Add an offline Rust example `diagnose_stack REFERENCE CPU_OUTPUT GPU_OUTPUT`
invoked through `bin/ocelli.sh cargo run --release -p ocelli-oracle --example
diagnose_stack -- ...`. Use `Run` to load the original full reference and
both candidate directories inside the producer roots. Check the run digests,
the execution tiers, and that the disposition inventories account for the same
views in both roots against the source. Fail on broken coverage or frames.
Output aggregate JSON on stdout. A successfully generated diagnostic may
contain differences and is never a comparison gate.

Use the reference's existing stack rectangle from `image_rect_for`. Count
per-pixel RGBA disagreements in the interior, the one-pixel inside rim and
the letterbox. An image rectangle with width or height below three has an
empty interior. Report aggregate sample counts and absolute maxima per region,
per-view difference-pattern totals, and production outcomes. Candidates do not
supply the region or pixel selection. No view identifiers, pixel values or
paths in the JSON. No change to acceptance tolerances, renderer, gates, wire
format or production code. F-X003 still owns tier agreement and timing.

## Consumer and provider map

The example consumes the complete reference, `produce_stack` candidate
runs, and their disposition lists. `Run` owns frame decoding and digest
checks. The oracle attribution code owns the reference rectangle. The
diagnostic owns the inside rim and aggregate counts. Existing gate reports
and their consumers retain their comparison policy.

## State transitions and invariants

Each input row is accounted for once on each side. Comparable rows have two
verified frames. Region denominators partition every pixel of those pairs.
Missing input, duplicate row, scope disagreement or a frame digest failure
refuses the report. The diagnostic reads completed outputs and writes only
to stdout. No mutable production state, retries or resources to commit.

## Acceptance and tests

| AC | Observation | Evidence |
|----|-------------|----------|
| AC1 | Small independent RGBA fixture distinguishes full match, inside rim, letterbox and a deep interior disagreement including alpha-only change | Rust synthetic examples and mutation |
| AC2 | Wrong tier, missing or duplicate disposition, or missing declared frame fails before a usable report | Rust integration contract |
| AC3 | Generate both bounded native runs against the same local reference and capture aggregate counts from the new command | Mac with physical GPU and approved corpus |
| AC4 | Existing gate still reports the original verdict for the bounded pair | Run gate separately and record actual status |

## Boundary, tiers, parity and deviations

Native host tooling only. Tier C and an equipped tier A supply data. Tier B
is outside this diagnostic. No new Wasm exports, render-loop allocation,
unsafe code, parity claims or deviations.

## LLD impact and write set

Document usage and meanings in `docs/lld/comparator.md`. Change the
`tools/oracle/examples/diagnose_stack.rs` example and the shared sprint
records. No tracked evidence contains source frames or run identifiers.

## User-facing documentation impact

No change. This diagnostic is an internal oracle command documented in the
comparator LLD and has no viewer or package surface.

## Open questions

None. The Mac can supply the two native runs. A locally measured difference
does not satisfy the separately planned tier agreement.
