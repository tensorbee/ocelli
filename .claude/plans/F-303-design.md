# F-303, PET percentile window computed in the worker

**Status**: approved
**Epic ref**: E17.10
**Sprint**: S52
**Estimate**: 1w in the backlog. Re-sized at design to 3 to 4 days, provisional
**Implementer**: a Claude agent, pixel arithmetic with a hand fixture. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).
**Earlier draft**: `.claude/scratch/s50-designs/R5.md`, read on `sprint/s49` at `c0f27333`. Every Ocelli reference below was re-read on `sprint/s52` at `7b70c908`, and the target on `feature/operator-workspace`, read-only.

## Normative source, transcribed

### The incumbent rule, `dicom-tools/frontend/src/viewer/cornerstone.ts:34-55`, verbatim

```ts
export function petWindow(img: CsImage): { windowWidth: number; windowCenter: number } | null {
  try {
    if ((img.data?.string?.('x00080060') ?? '').trim().toUpperCase() !== 'PT') return null
    const px = img.getPixelData?.()
    if (!px || px.length === 0) return null
    const slope = img.slope ?? 1
    const intercept = img.intercept ?? 0
    const step = Math.max(1, Math.floor(px.length / 200_000))
    const values: number[] = []
    for (let i = 0; i < px.length; i += step) {
      const v = px[i] * slope + intercept
      if (v > 0 && Number.isFinite(v)) values.push(v)
    }
    if (values.length < 10) return null
    values.sort((a, b) => a - b)
    const upper = values[Math.min(values.length - 1, Math.floor(values.length * 0.995))]
    if (!(upper > 0)) return null
    return { windowWidth: upper, windowCenter: upper / 2 }
  } catch {
    return null
  }
}
```

Its caller, `frontend/src/viewer/StackViewport.tsx:583-588`, verbatim:

```ts
// The image's default viewport, with the PET window for a PT slice.
function withPetWindow(vp: CsViewport | undefined, img: CsImage): CsViewport | undefined {
  if (!vp) return vp
  const w = petWindow(img)
  return w ? { ...vp, voi: w } : vp
}
```

It runs on a new series (`StackViewport.tsx:234`) and on Reset (`:281`). A non-null window replaces the image's default `voi`, so for a PT image it wins over the file's own pair.

The incumbent's own tests, `frontend/src/viewer/cornerstone.test.tsx:154-174`: 999 values `(i % 100) + 1` then `100000` gives a width under 200 and a centre of half the width. Values `1 .. 1000` with Modality `CT` gives null, and slope 2 doubles slope 1's width.

### What `getPixelData` returns in the incumbent

The target calls `loadAndCacheImage(imageId)` with no options (`cornerstone.ts`, `loadImage`). The vendored `cornerstoneWADOImageLoader-4.1.5/cornerstoneWADOImageLoader.min.js` mentions `preScale` only as a pass-through, `preScale:s.preScale`, and builds no scaling parameters, so the worker's pre-scale branch never runs and `getPixelData()` returns stored values. The same record sets `slope:y.rescaleSlope?y.rescaleSlope:1` and `intercept:y.rescaleIntercept?y.rescaleIntercept:0`. So `petWindow`'s `v` is PS3.3 C.11.1's rescale of the stored value, computed in `f64`.

### How the incumbent draws the window, `cornerstone-2.6.1.min.js`, quoted as data

```text
function(e){return 255*((e-m)/d+.5)}
```

with `m` the centre and `d` the width, stored into a `Uint8ClampedArray`, which clamps to 0 to 255 and rounds half to even. That is the LINEAR_EXACT body with clamping in place of the two comparisons. The operator chose LINEAR_EXACT for this window on 2026-12-03, decision 2, "the incumbent's arithmetic, so PET looks the same after the port".

### HLD section 18, `docs/hld/15-lut-chain.md`

Section 18.1:

```rust
pub fn modality(sv: Stored, slope: f32, intercept: f32) -> Modality {
    Modality(sv.0 * slope + intercept)
}
```

> *If a Modality LUT Sequence is present it wins over slope and intercept. PET SUV is a separate path and needs the radiopharmaceutical sequence, do not fold it in here.*

Section 18.2, LINEAR_EXACT, character for character:

```text
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x > c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
```

And the LINEAR form the fixture rejects:

```text
// PS3.3 C.11.2.1.2 -- LINEAR. Requires w >= 1.
// c' = c - 0.5 ; w' = w - 1
// x <= c' - w'/2 -> ymin
// x > c' + w'/2 -> ymax
// else y = ((x - c') / w' + 0.5) * (ymax - ymin) + ymin
```

### The dicom-expert guidance applied, `.claude/skills/dicom-expert/SKILL.md`

Section 5.1, "PET is a separate path. Do not fold SUV into this stage." Section 9, SUV "is **not** part of the LUT chain". Section 12's checklist row: "A hand-computed fixture exists citing the PS3.3 section, and it goes red when one constant in the implementation is mutated." Section 5.2's trap on the asymmetric comparisons, lower `<=`, upper `>`.

### Decision D3

"Pixels never cross the boundary", HLD `docs/hld/11-decision-log.md`. The incumbent computes this window on the main thread from the decoded pixels, which Ocelli's samples never reach.

## What the specification does not cover

1. **DICOM does not define this window.** It is the target's rule, and this story ports its choices exactly: the Modality test, the stride and its start at index 0, the `> 0 && finite` filter, the count floor, the index `min(n - 1, floor(n * upper))` with the product in `f64`, `width = upper value`, `center = upper value / 2`.
2. **Arithmetic width of the rescale.** The incumbent rescales in `f64`. Ocelli's samples are already rescaled in `f32` by stage 1 (`ModalityTransform::apply`, `crates/ocelli-pixel/src/lut.rs:251`). For a positive slope both are monotone in the stored value, so the same stored value holds the selected rank and the window differs only by the rescale's rounding, at most `2^-22` relative (two `f32` half-ULP steps, one for the slope's narrowing and one for the product). The PET Image Module, PS3.3 C.8.9.4, constrains Rescale Intercept to zero, which the implementer confirms against the standard text before citing. With a zero intercept the kept set is identical. A nonzero intercept could move a value within an `f32` ULP of zero across the filter, and that is named, not chased.
3. **The index.** `floor(f64::from(n) * upper)` exactly as JavaScript computes it, then `min(n - 1, ..)`, converted with a checked helper and no `as` cast. For `n` below 400,000, which the stride bounds, the `f64` product's floor equals the exact rational `floor(n * 995 / 1000)` at the incumbent's 0.995, measured over every `n` from 10 to 400,000. An `f32` product first differs at `n = 131,801`.
4. **Selection.** `select_nth_unstable_by(index, f32::total_cmp)` over the kept values gives the element a full sort then index gives, because every kept value is finite and positive.
5. **Precedence.** When the rule is on, the frame is PT and the function answers a window, the record carries `window_source` 4 over the file's pair, as `withPetWindow` replaces the default `voi`. Otherwise the frame falls through to F-300's order: the file's pair, the automatic window, the range.
6. **The Modality test.** The incumbent trims both ends and upper-cases. Ocelli trims ASCII space and compares ASCII case-insensitively to `PT`, read from the top-level Modality `(0008,0060)` at stage time, beside `is_ct` (`crates/ocelli-wasm/src/remote.rs:777-780`).
7. **Byte quantisation.** The tier C raster quantises a LINEAR or LINEAR_EXACT 0 to 255 window through the cornerstone3D 1024-wide ramp (`crates/ocelli-render/src/colour.rs:461-512`), the oracle-matched rule, not through `Uint8ClampedArray` directly. The two agree within one byte, because the ramp moves a display value by at most `255 / 1023`. The operator kept the one quantiser (Open question 1): the one-byte difference from the incumbent is documented as a measured divergence under decision D14, and no second quantiser is written.
8. **Three incumbent quirks not reproduced.** The loader turns a Rescale Slope of 0 into 1, Ocelli keeps the file's slope. A PT frame with a Modality LUT Sequence is ranked over the LUT's output after F-300, the incumbent over slope and intercept. Frames per URL are the server's, so the per-frame rule matches the incumbent's per-image rule.

## Problem and reproducer

A PT series opens in the incumbent at `0 .. p99.5` of its positive rescaled values. In Ocelli it opens at the file's pair or the automatic 1st to 99th percentile window (`docs/lld/pixel-pipeline.md` "automatic window"). The app cannot compute the incumbent's window after the port, because the decoded samples stay in the workers (D3). Inventory need 11, mapping row 11.

### Re-measured, what changed since R5

- The target's rule is unchanged at `cornerstone.ts:34-55`. Its caller moved from `StackViewport.tsx:577-581` to `:583-588`, called at `:234` and `:281`. R5 did not cite the incumbent's two tests at `cornerstone.test.tsx:154-174`, which AC9 now reproduces.
- Nothing of this story exists in Ocelli. `ocelli-pixel` has no percentile window. `remote.rs` computes `is_ct` at `:777-780` and no PT test.
- F-300 now ships `set_window_rules` with its five-parameter shape and answers 0 for `pt_enabled` 1, so this story changes no export shape, routine decision 25.
- New: the raster's byte step is the cornerstone3D ramp, item 7, which R5 did not examine. R5's AC6 stopped at display values.
- New: AC5's index fixture, found by measuring the `f32` product against the `f64` one. R5's AC5 used `n = 200`, where both agree, so it rejected nothing.
- Size: R5 said 2 to 3 days. With F-300 owning the export shape and the workers, and the added byte rows, 3 to 4 days, under the backlog's 5.

## Scope, API and compatibility

In scope: one `ocelli-pixel` function, the PT rule in the decode route through F-300's `set_window_rules`, the record's `window_source` 4, and one option on F-300's `StackWorkerOptions`. Non-goals: SUV (HLD 18.1, skill section 9), any non-PT modality, a series-wide window, a main-thread pixel or histogram read.

```rust
// crates/ocelli-pixel/src/percentile_window.rs, new
pub struct PercentileRule { upper: f64, sample_target: u32, min_count: u32 }
impl PercentileRule {
    pub fn new(upper: f64, sample_target: u32, min_count: u32) -> Result<Self, PercentileRuleError>;
}
pub const INCUMBENT_PET_RULE: PercentileRule; // 0.995, 200000, 10
pub struct PercentileWindow { pub center: f32, pub width: f32, pub kept: usize }
pub enum PercentileWindowError { Empty, TooFew { kept: usize }, Scratch }
pub fn positive_percentile_window(
    stored: &[Stored],
    modality: &ModalityTransform,
    rule: &PercentileRule,
    scratch: &mut Vec<f32>,
) -> Result<PercentileWindow, PercentileWindowError>;
pub fn percentile_scratch_len(len: usize, rule: &PercentileRule) -> usize; // ceil(len / step)
```

`PercentileRule::new` refuses an `upper` that is not finite or not in `(0, 1]`, a `sample_target` of 0 and a `min_count` of 0. Steps, in the incumbent's order: `Empty` for no samples, `step = max(1, len / sample_target)` in integer arithmetic, read indices `0, step, 2 * step, ..`, `v = modality.apply(stored[i]).0`, keep `v > 0.0 && v.is_finite()`, refuse `Scratch` rather than grow when the reserved capacity is short, refuse `TooFew` when fewer than `min_count` are kept, select item 3's index by item 4, `width = value`, `center = value / 2.0`, exact in binary. Taking `stored` and the stage 1 transform, as `auto_window` does (`crates/ocelli-pixel/src/auto_window.rs:718`), ranks exactly the values written to the samples.

Decode route, `remote.rs`, after F-300: stage records `is_pt` beside `is_ct` and, when the rules enable PT and the instance is PT monochrome, reserves `scratch` once to `percentile_scratch_len(pixels, rule)`. `decode_staged`'s monochrome arm calls the function before F-300's window choice. `Ok` records `window_source` 4, LINEAR_EXACT (`WINDOW_FN_LINEAR_EXACT`, `remote.rs:328`), index `AUTO_WINDOW_INDEX`. `Err` falls through. `set_window_rules(default, 1, upper, target, min)` now answers 1 when `PercentileRule::new` accepts, and 0 with the previous rules kept otherwise.

```ts
// packages/core/src/stack-workers.ts, F-300's options grow
export interface PercentileWindowRule {
  readonly upper: number         // (0, 1], the incumbent's 0.995
  readonly sampleTarget: number  // integer >= 1, the incumbent's 200000
  readonly minCount: number      // integer >= 1, the incumbent's 10
}
export const INCUMBENT_PET_WINDOW: PercentileWindowRule  // { upper: 0.995, sampleTarget: 200000, minCount: 10 }
// StackWorkerOptions gains: readonly ptWindow?: PercentileWindowRule | null   default null, off
```

`PercentileWindowRule` joins `OPTION_KEY_LISTS`. An out-of-range value throws `InvalidValue` before any worker starts. `readFrameFacts` admits code 4 as `"percentile"`. Parameterised rather than fixed, routine decision 24.

Compatibility: the default is off, so no existing caller changes. The port sets `ptWindow: INCUMBENT_PET_WINDOW`.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `decode_staged` monochrome arm | `positive_percentile_window` | PT only, rule on, before the file pair | record code 4, or F-300's fallthrough |
| packaged decode worker | `set_window_rules` at instance start | rule from `ptWindow` | rules held per decode instance |
| F-301 stack view, the port's Reset and new-series paths | `FrameFacts.window` with source `"percentile"` | the view's default window | the drawn window |
| tier C raster | `LutChain` LINEAR_EXACT 0 to 255, the ramp | unchanged | display bytes |

The decode module owns the choice. The port owns turning the rule on. Units are modality values, rounding of the index is `floor` of an `f64` product, rounding of bytes is the raster's.

## State transitions and invariants

Stateless per frame. The rule is set once per decode instance at worker start and applies to every later decode. A rule change opens a new pool, so a series never mixes rules. A refused `set_window_rules` keeps the previous rules, which AC12 tests.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| percentile `scratch` | stage of a PT instance with the rule on | the staged instance | the instance is staged | released with the instance, a repeated decode reuses it and never grows it |

Nothing else is owned. The window is two numbers in the record F-300 already commits.

## Numbered acceptance inventory

Every expected value is hand-computed here from the incumbent's code above and PS3.3, never from Ocelli output. The `ocelli-pixel` rows feed `Stored` values through `ModalityTransform` built from the stated slope and intercept, PS3.3 C.11.1.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | 16 samples, stored `0 .. 15`, slope 0.5, intercept -1: values `-1, -0.5, 0, 0.5, .., 6.5`. Step `max(1, 16 / 200000) = 1`. Kept `> 0`: stored 3 to 15, `n = 13`. Index `min(12, floor(12.935)) = 12`, value 6.5. Width 6.5, centre 3.25 | `crates/ocelli-pixel/tests/percentile_window.rs`, new, citing C.11.1 and `cornerstone.ts:34-55` | Nearest-rank `ceil(0.995 n)`, which reads past the end. A rescale skipped, width 15 | implementation, Claude |
| AC2 | The filter: 300 zeros, values `1 .. 300`, one `-5`, one NaN and one `+inf`, identity rescale, 603 samples, step 1. Kept `n = 300`, index `floor(298.5) = 298`, value 299, width 299, centre 149.5 | same | `v >= 0` keeps 600, index 597, value 298. Dropping the finite test keeps `+inf`, `n = 301`, index 299, value 300 | implementation, Claude |
| AC3 | The count floor: 9 positives `1 .. 9` among zeros refuse `TooFew { kept: 9 }`. 10 positives `1 .. 10`: index `min(9, floor(9.95)) = 9`, value 10, width 10, centre 5 | same | `kept <= min_count` refusing at exactly 10 | implementation, Claude |
| AC4 | The stride and its start: 999 by 1200 samples, `len = 1,198,800`, stored 100 at every index divisible by 5 and 50000 elsewhere, identity rescale. Step `floor(5.994) = 5`, every sampled index holds 100, `n = 239,760`, value 100, width 100, centre 50 | same | A full scan, a step of 6 from `ceil` or `round`, or a start at `step / 2`, each give 50000 | implementation, Claude |
| AC5 | The index product: 132,000 samples, 199 zeros and values `1 .. 131,801`, identity rescale, step 1. `n = 131,801`, `floor(131,801 * 0.995)` in `f64` is 131,141, value 131,142, width 131,142, centre 65,571 | same | An `f32` product, which rounds `131,141.9956` to `131,142` and selects 131,143. An index from `round` | implementation, Claude |
| AC6 | No allocation: with `scratch` reserved by `percentile_scratch_len(1_198_800, &INCUMBENT_PET_RULE) = 239,760`, AC4 leaves its capacity and address unchanged. Capacity 239,759 refuses `Scratch` and pushes nothing past it | same | A `Vec` per call, or growth on demand | implementation, Claude |
| AC7 | `f64` against `f32` rescale: stored `1 .. 2000`, slope `0.1234567`, intercept 0. The test computes the incumbent's window from the transcribed formula in `f64` and asserts the Ocelli width selects the same stored value, 1991, and differs from `1991 * 0.1234567` by at most `2^-22` of it | same | A filter or sort on stored values that ignores the rescale. A drift past item 2's bound | implementation, Claude |
| AC8 | Drawn on the tier C raster at AC1's window, LINEAR_EXACT (C.11.2.1.3.2), output 0 to 255: modality `0, 0.5, 1, 3, 3.25, 6, 6.5, 7` give display `0, 19.6154, 39.2308, 117.6923, 127.5, 235.3846, 255, 255` and bytes, through the ramp, `0, 19, 39, 118, 128, 236, 255, 255`. The incumbent's `Uint8ClampedArray` bytes for the same rows are `0, 20, 39, 118, 128, 235, 255, 255`. The test asserts the ramp row and records the incumbent's row beside it, and the two rows' difference, at most one byte, is the measured divergence under D14 that `docs/lld/pixel-pipeline.md` and F-306's guide state | `crates/ocelli-wasm/tests/remote_display.rs`, render-worker feature | LINEAR at the same pair (C.11.2.1.2, `c' = 2.75`, `w' = 5.5`) gives `3` display `139.0909` and `6` display 255. A second quantiser for `"percentile"` frames, which gives the incumbent's row | implementation, Claude |
| AC9 | The incumbent's own tests, in Rust: 999 values `(i % 100) + 1` then `100000`, `n = 1000`, index 995, value 100, width 100, centre 50. Values `1 .. 1000`: index 995, width 996, centre 498. Slope 2: width 1992, centre 996 | same file as AC1 | Any rule that passes AC1 by accident and not the target's own cases | implementation, Claude |
| AC10 | Decode route: a synthetic PT frame with a file pair and AC1's samples records code 4, width 6.5, centre 3.25, function LINEAR_EXACT with the rule on, and code 0 with the file pair when off. The same frame with Modality `CT` records 0 with the rule on | `crates/ocelli-wasm/tests/remote_independent.rs` | The file pair winning, or the rule applying to CT | implementation, Claude |
| AC11 | Modality `PT`, `pt ` and ` Pt` are PT, `PTX` and absent are not | same | An exact-match test, or a substring test | implementation, Claude |
| AC12 | A PT frame whose rule answers `TooFew` falls through to its file pair (0), with no pair to the automatic window (1), and with that refused to F-300's range (3). `set_window_rules(0, 1, 1.5, 200000, 10)` and `(0, 1, 0.995, 0, 10)` answer 0 and the next decode uses the previous rules | same | A refusal recorded as code 2. A refused rule half-applied | implementation, Claude |
| AC13 | `ptWindow` with `upper` 0, 1.5 or NaN, `sampleTarget` 0 or 2.5, `minCount` 0, or an unknown key, throws before any worker starts. `INCUMBENT_PET_WINDOW` equals `{ upper: 0.995, sampleTarget: 200000, minCount: 10 }` | `packages/core/src/stack-workers.test.ts` | A rule passed through unchecked | implementation, Claude |
| AC14 | Real Chromium on this Linux host, development evidence only: a synthetic PT frame with the rule on reads `facts.windowSource === "percentile"` and draws AC8's ramp bytes | `packages/core/browser/stack.mjs`, F-300's harness | A rule that works natively and not in the built module | integrated browser, Linux development. The equipped Mac run is the sprint's |
| AC15 | The decode module stays inside `ci/wasm-decode-size.json`, measured by a release `bin/ocelli.sh wasm`, and no export name is added. If the module grows past its budget the implementer stops and reports to the lead, under the operator's rule that features do not grow the wasm past budget, and neither `ci/wasm-decode-size.json` nor any other size budget is re-baselined | `scripts/pin_and_size_check.py` | An unmeasured size claim. A budget raised to fit | integration, Claude |

## Approach

Write `percentile_window.rs`'s fixtures first from this plan's values, AC1 to AC7 and AC9, then the function. Then the decode route, AC10 to AC12, after F-300's slice C. Then AC8's raster row, the option and validation, AC13, and the browser row, AC14. Mutations, each red then restored: `0.995` to `0.99` (AC9's second row selects 991 at index 990, and AC5 moves too), `> 0` to `>= 0` (AC2), the `f32` product (AC5), `step` from `ceil` (AC4), `<` to `<=` on the count (AC3), LINEAR in the record (AC8).

Rejected: computing in the render worker, which also holds the samples but not the facts, so two places would choose windows. A main-thread request returning sample statistics, which sends a pixel-derived histogram across for no gain. Reading the `f32` sample bytes back from `staged.samples`, which would rank a second representation of the same values.

## Dependencies, write ownership and resources

Declared: F-300. Source-level: the `ocelli-pixel` function and its fixtures depend on nothing and start on day one. The decode route edit follows F-300's slice C in `remote.rs`, which itself follows F-299's Rust half. The option and the record admission follow F-300's slice E.

Shared files and the safe order across F-299, F-300 and F-303:

| File | Writers, in order |
|------|------------------|
| `crates/ocelli-wasm/src/remote.rs` | F-299, then F-300 slice C, then this story |
| `crates/ocelli-pixel/src/lib.rs` | F-300 slice A, then this story |
| `packages/core/src/stack-decode.worker.ts` | F-300 slice E, then F-300 slice F, then this story |
| `packages/core/src/stack-workers.ts`, `options.ts`, `index.ts`, `frame-facts.ts` | F-300, then this story |
| `crates/ocelli-wasm/tests/remote_independent.rs` | F-299, then F-300, then this story |
| `crates/ocelli-wasm/tests/remote_display.rs` | F-300, then this story |
| `packages/core/browser/stack.mjs` | F-300 creates and owns it, then F-301, F-302 slice B and F-305, and this story's one row after F-300's harness exists, serially |
| `scripts/pin_and_size_check.py` | F-299, then F-300, then the others. This story adds no export, so it edits the file only if a measured number there must move, which AC15 forbids |
| `ci/wasm-decode-size.json` and every size budget | not written. A module past its budget stops the implementer, who reports |

Written by this story alone: `crates/ocelli-pixel/src/percentile_window.rs`, `crates/ocelli-pixel/tests/percentile_window.rs`.

## Verification and evidence reuse

Focused, on this Linux host: `bin/ocelli.sh check ocelli-pixel`, `bin/ocelli.sh test ocelli-pixel --test percentile_window`, `check ocelli-wasm`, `bin/ocelli.sh test ocelli-wasm --features render-worker --test remote_display`, `npx vitest run packages/core/src/stack-workers.test.ts packages/core/src/frame-facts.test.ts`, a release `bin/ocelli.sh wasm`, `node packages/core/browser/stack.mjs`, `bin/ocelli.sh gate --floor`. Equipped sprint verification is on the operator's Mac later and is not claimed here. A rebuilt decode module invalidates AC15. No performance claim is made: the stride bounds the work to at most 400,000 samples per frame, and F-301's cine measurement covers the route.

Development verification runs on Linux. In `gate corpus` the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only, and no new export
- Pixels across the boundary: no. The window is two numbers in the facts record.
- Render-loop allocation: none. `scratch` is reserved at stage. The computation runs in the decode worker, outside any render loop.
- unsafe: none
- Tier A (WebGPU): degraded as F-300, the CPU raster draws the window. The computation is decode-side and tier independent.
- Tier B (WebGL2): degraded, the same.
- Tier C (CPU): full.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1 to AC7 and AC9, the incumbent's rule over PS3.3 C.11.1 rescale | `crates/ocelli-pixel/tests/percentile_window.rs` |
| fixture | AC8, PS3.3 C.11.2.1.3.2 display values and the raster's bytes, C.11.2.1.2 for the rejected row | `crates/ocelli-wasm/tests/remote_display.rs` |
| unit | AC10 to AC12 | `crates/ocelli-wasm/tests/remote_independent.rs` |
| unit | AC13 | `packages/core/src/stack-workers.test.ts` |
| browser | AC14 | `packages/core/browser/stack.mjs` |
| size | AC15 | `bin/ocelli.sh wasm` |

## Parity surface covered

None in Appendix B. This is the migration target's own rule, measured against its code and tests, not against cornerstone3D.

## Deviations

None. LINEAR_EXACT applies to a window the file did not supply, so no file function is overridden. The one-byte quantisation difference from cornerstone-core 2.6.1 is a measured divergence under decision D14, not a departure from the HLD, because the ramp is the oracle-matched rule the HLD's parity target uses.

## LLD impact

`docs/lld/pixel-pipeline.md` (the percentile window beside the automatic window, and why they differ, and the one-byte ramp difference from the incumbent as a measured divergence under D14), `docs/lld/public-api.md` (`ptWindow`, `INCUMBENT_PET_WINDOW`, record code 4).

## User-facing documentation impact

`README.md`: one line under the stack worker options. `use.html` and `more.html`: no change, the folder viewer does not enable the rule.

## Open questions

Answered and reused, not re-asked: the window is drawn LINEAR_EXACT (operator, 2026-12-03, decision 2). The rule is parameterised with `INCUMBENT_PET_WINDOW` (routine decision 24) and `set_window_rules` ships its five-parameter shape once, in F-300 (routine decision 25), both by operator decision 5 of 2026-12-03.

1. **Byte quantisation against the incumbent.** Answered by the operator, 2026-12-08, S52 design round, "Accept all recommendations": option (a). The tier C raster keeps its one quantiser, the cornerstone3D 1024-wide ramp, and the one-byte difference from cornerstone-core 2.6.1 is documented as a measured divergence under decision D14. No second quantiser. What it changed: item 7 records the decision, AC8 asserts the ramp row and records the incumbent's beside it, AC14 draws the ramp bytes, the LLD impact and the Deviations section state the divergence, and F-306's guide carries the number with AC8 as its source. The port's PET pixel comparison in S53 therefore has a stated tolerance of one byte.

Also applied from the same round: the decode module is never re-baselined. If it grows past its budget the implementer stops and reports (AC15). Every change is implemented by a Claude agent and reviewed by a separate Claude agent who is not its author, no GLM.

## Implementation notes

Recorded at implementation, 2026-12-09, after review passes 3 and 4. The status stays approved. Notes 1 and 2 change no decision. Note 3 records the coordinator's decision on review pass 4's S1.

1. **A VOI LUT Sequence item governs stage 2 over the percentile window.** The decode route computes the percentile window only for a frame without a VOI LUT item, and such a frame still records `window_source` 5. This is the incumbent's behaviour. In the vendored `cornerstone-2.6.1.min.js` the VOI function returns the VOI LUT's function whenever `voiLUT` is set and the window function otherwise. `getDefaultViewport` copies the image's `voiLUT`, and `withPetWindow` replaces only `voi`. It matches item 5 ("over the file's pair") and the consumer map ("before the file pair"). The Scope section's "before F-300's window choice" therefore means before the frame's pair and the default rule, not before the VOI LUT item. Test: `f303_a_voi_lut_item_still_governs_a_pt_frame` in `crates/ocelli-wasm/tests/remote_independent.rs`.
2. **The percentile scratch is also reserved in `set_window_rules`.** The plan's ownership row reserves it at stage time. The rule can also be set while a PT instance is already staged, so `set_window_rules` reserves it over the staged instance too, and no decode allocates it. Without that, the next decode would refuse `Scratch` and fall through to F-300's order. Test: `f303_the_rule_set_after_staging_applies_to_the_next_decode`.
3. **A malformed window attribute is refused whatever the rule and the pixels.** With the rule on, a PT frame whose pair names a VOI LUT Function that is not LINEAR, LINEAR_EXACT or SIGMOID, PS3.3 C.11.2.1.3, was refused or drawn depending on whether its pixels formed a percentile window. The decode route now resolves the pair's function before the percentile branch, so such a frame is refused `attribute` with the rule on or off, as a pair whose centre and width counts disagree already was. A malformed attribute is refused by name and never bypassed by a computed window. Coordinator's decision on review pass 4, S1. Test: `f303_an_unrecognised_voi_lut_function_is_refused_with_the_rule_on`.
