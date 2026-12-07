# F-260, Browser-owned DICOM conformance checks in the showcase

**Status**: approved
**Epic ref**: E38.55
**Sprint**: S50
**Estimate**: 4w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate. The implementation
design below records the scope and acceptance conditions.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section7:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/23-performance-rules.md`, section26:

> No allocation in the render loop.
> One queue.submit() per frame.
> Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.
> Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

`docs/hld/B-parity-surface.md`, AppendixB, relevant capability families:

> | Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
> | Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
> | Segmentation representations | 3 | Labelmap, contour, surface |
> | Adapters | 4 | SR TID 1500, SEG, RTSTRUCT, parametric map |

D-11 pins actual parity to cornerstone3D 5.8.2 rather than the nonexistent
version in the imported appendix. D-07 and F-X005 permit honest CPU volume
unavailability. User-facing delivery is in the single showcase viewer.

`docs/hld/14-the-boundary-in-code.md`, section17, exact control, bulk
and 48-byte event layout. The current safe wrappers remain authoritative for
implementation, and quoted unsafe is not permission for another unsafe site.

```rust
// wire format, little-endian
// [u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
// ocelli-wasm/src/lib.rs
#[wasm_bindgen]
impl Session {
    /// Apply a packed command buffer. Returns the number of commands applied.
    #[wasm_bindgen(js_name = applyCommands)]
    pub fn apply_commands(&mut self, ptr: *const u8, len: usize) -> u32 {
        let buf = unsafe { core::slice::from_raw_parts(ptr, len) };
        self.inner.apply(buf)
    }
}
```

```rust
#[wasm_bindgen]
impl Session {
    /// Reserve `len` bytes and return a pointer into linear memory.
    pub fn alloc(&mut self, len: usize) -> *mut u8 { /* ... */ }
    /// Hand ownership back; `ptr` must be the value returned by `alloc`.
    pub fn commit_frame(&mut self, ptr: *mut u8, len: usize, meta: &FrameMeta) { /* ... */ }
}
// packages/core/src/bulk.ts -- the ONLY correct order
const ptr = session.alloc(bytes.byteLength);
// Build the view AFTER the allocation. Use it immediately. Let it go.
new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
session.commit_frame(ptr, bytes.byteLength, meta);
```

```rust
// ocelli-wasm/src/ring.rs -- single producer (Rust), single consumer (JS)
#[repr(C)]
pub struct RingHeader {
    pub head: u32, // producer writes
    pub tail: u32, // consumer writes
    pub cap: u32, // power of two
    pub dropped: u32, // overflow count; nonzero means JS is not draining
}
#[repr(C)]
pub struct Event {
    pub kind: u32,
    pub viewport: u32,
    pub seq: u64,
    pub payload: [u8; 32],
}
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

## What the specification does not cover

F-225 owns the rule inventory, ordering, reported fields and traversal depth.
F-260 defines browser transport and request lifetime. Existing local image
rendering may still use the folder process. Report generation uses its served
static decode wasm build and requires no report endpoint. There is no new
conformance guarantee and no client-built dictionary.

## Problem and reproducer

Open the synthetic F-225 CT fixture in the folder viewer and let the checks
timer expire. The client calls `POST /conformance`. A DICOMweb image shows
`CHECKS_REMOTE` even when its decode worker still has the parsed instance.
If the report endpoint is unavailable the browser's displayed image can
remain valid but the checker cannot run.

## Scope, API and compatibility

Keep `ocelli_dicom::check_conformance(&ParsedDicom).to_json()` available
with its existing native contract. Both browser entry points use the same
rule walk with an explicit report budget.
Keep `POST /conformance` for existing clients and native evidence. Remove it
from the folder viewer's report path. Keep the current lazy check scheduling,
report scope language, Type 1/1C/2 and scoped VR/VM checks, deterministic
finding ordering and structured `readConformanceReport` validation.

Add two closed worker message forms to `decode-worker.js`.

```typescript
type ChecksPart10 = {
  kind: "checks-part10";
  id: number;
  body: ArrayBuffer;
};
type ChecksStaged = {
  kind: "checks-staged";
  id: number;
  decodeGeneration: number;
  study: string;
  series: string;
  instance: string;
};
```

Both success replies carry the correlation id and bounded validated
`report` string. A staged success echoes the generation and identity.
Refusals use stable error codes and no parser text. A transient local checks
worker uses existing decode assets and an owned File-to-ArrayBuffer
transfer, so a local source check cannot cancel or consume current remote
display state. `ChecksStaged` goes to the already-bound decode worker for
the active remote image. Its generation and exact tuple are required
before any report call. A waveform whose staged parse has already been
released displays a specific unavailable reason. Subsequent report work
does not prevent display.

## Consumer and provider map

| Consumer and entry point | Concrete provider | Context and observable output |
|--------------------------|-------------------|-------------------------------|
| Local Headers badge and Checks sheet | `page.html` `pumpChecks`, `fetchChecks`, `paintChecks`, isolated local checks worker | One report per accepted File object/open generation, and no conformance API call to the folder server |
| DICOMweb Headers badge and Checks sheet | Existing decode worker owner plus `StagedDecode` kept parse in `ocelli-wasm/src/remote.rs` | In-scope report for the exact active instance, shared by its frames |
| Direct native endpoint | `conformance_route` and `preview::conformance_json` | Existing HTTP results remain available |
| Report shape and scope | `packages/core/src/conformance.ts` and generated types | Rust remains the rule source, the browser rejects malformed or oversized replies |

## State transitions, ownership and budget

| Input and starting state | Commit | Refusal and recovery |
|--------------------------|--------|----------------------|
| Quiet selected local file | Lazily load assets, capture open generation and File object, then transfer compressed bytes | Refuse absent worker or input beyond existing decode admission byte limit before reading it |
| Quiet selected remote image | Ask its pair to inspect the stage's existing parse, with current handle generation plus triple | Stale, released, non-image or poisoned worker replies cannot change current status, pixels or staged state |
| Report completes with the original request in flight | Validate then store under stable source identity. Badge and sheet update only when their current identity matches | Keep previous independent checks. Clear stale UI for the current source when it has no report |
| File, source, viewport or page switches | Cancel File reads where possible and invalidate request identity immediately | A late completion may populate the same still-open file cache only when its open generation remains valid. It cannot publish another target's count |
| Worker fails or source closes | Drop pending report and dispose the owner once. Valid retry resolves a fresh owner | Existing image and headers stay usable and no stale badge remains |

Give the transient local job one outstanding input slot with the existing
decode byte ceiling. Use the same ticketed allocate/copy/consume pattern
as remote stage in the independent worker instance. Parsing delegates to
`parse_part10`, and successful output copy uses the existing bulk helper
before release in a finally block. Bound staged findings to at most
4,096 entries and report JSON to 2 MiB. Stop rule collection at the first
excess entry and apply the byte cap while serializing through the same
formatter used by `to_json`. The resulting named refusal carries no
truncated report. A valid report at or below the budgets retains native
ordering and content. Preserve separate input and accepted result lifetimes.
Remote reuses the kept parse and never reparses multipart. Tests check
parse counts and that a stale request leaves the current image stage and
metadata result intact. Neither path calls a pixel decoder to check a file.

The local report deliberately uses the pre-display parser rather than the
remote stage admission. The exact F-225 reproducer has a missing/empty SOP
Instance UID and could not pass authenticated WADO identity binding. That
failure cannot stand in for metadata validation of the selected file.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test and wrong implementation rejected | Stage |
|----|--------------------------------|----------------------------------------|-------|
| AC1 | Browser computes the four F-225 findings for its exact local CT reproducer with the report endpoint disabled | Extend `tests/browser/conformance.mjs` with `f-260-primary`. Block and count requests to `/conformance`, observe real worker bootstrap and generated report, exact named rows and unchanged selected canvas | integrated browser |
| AC2 | Report is value-free and depth-limited with an out-of-scope IOD | Use the existing F-225 rule suite and synthetic nested findings with a sentinel outside the traversal cap. Check report against the existing native checker and scope sentence. A parser response or unbounded walk would disclose sentinel text or emit a deeper row | implementation and integrated browser |
| AC3 | An older report completing after a new file, source or viewport does not update current state | `f-260-refusal-retry` delays a real report, verifies no stale badge after replacement, then observes a subsequent valid report | integrated browser |
| AC4 | Exact valid staged request returns a report over the kept parse and repeats without affecting display | Extend F-249's remote Headers browser case `metadata.mjs` with `f-260-staged` for a WADO-identity-valid synthetic image carrying two VR violations. Wrong tuple/generation and released stage refuse. A spy on normal worker messages establishes parse count and no extra image fetch | built wasm and integrated browser |
| AC5 | Native report clients and existing local/remote metadata display retain behavior | `bin/ocelli.sh test ocelli-dicom --test conformance`, decode-worker protocol tests, `conformance.mjs`, `metadata.mjs`, `remote-display.mjs` | integrated |
| AC6 | A, B and C use the same checker and support named unavailable states | No adapter is required for the checker. Browser control refuses the static wasm asset, asserts visible Checks failure and independent Headers/canvas state | integrated browser |
| AC7 | More and Use describe locally generated checked findings and exact exceptions | Link to the genuine Checks action, source mode and governing module list | integration |
| AC8 | Checking remains quiet during opening/scrolling and never enters frame decode | Browser scheduling case tests one quiet request after the existing delay, while opening, during burst scroll and after return to a cached image. Run affected F-202/F-225 release hot-path subjects if their timed path changes | integrated browser and equipped evidence if timed path changes |

## Dependencies, write ownership and verification

Prerequisites are F-202, F-225 and F-234. Edits are in `decode-worker.js`,
`crates/ocelli-wasm/src/remote.rs` and the page's long-lived report
controller, their tests, and user-facing copy. The decode worker and
`page.html` overlap F-203 and other showcase stories. Perform the build
and browser runs serially. During implementation, run
`bin/ocelli.sh check ocelli-wasm`, the focused Rust and TypeScript protocol
suites, `bin/ocelli.sh wasm-decode` and the named browser cases against
the current release viewer. The integrated feature profile includes the
full gate and exact built-artifact evidence. Asset or report-helper changes
invalidate earlier report observations.

## Boundary and tier

- wasm-bindgen: new report exports live in `ocelli-wasm` only.
- Pixels across the boundary: none. Report JSON contains findings and declared scope.
- Render-loop allocation: none. Report buffers belong to quiet diagnostics work.
- unsafe: none.
- Tier A (WebGPU): checker runs independently of graphics adapter.
- Tier B (WebGL2): same checker and report format.
- Tier C (CPU): same checker and report format.

## Tests and parity surface

Use the existing F-225 fixture, with expected VR and Type findings specified
independently of the checker, and a WADO-valid derivative for staged
identity and release controls. The reports are Ocelli diagnostics beyond
the named Appendix B renderer/tool rows. Retain the inspected source or
measured comparison needed to make a claim about the selected reference.

## Deviations and documentation

No new deviation. Update `docs/lld/dicom-ingest.md`,
`docs/lld/feature-availability.md`, More and Use. Feed verified claims to F-294's README pass.

## Open questions

No material operator decision remains for the scheduled browser checker.
