# F-282 implementation review, Codex pass 1

**Reviewed**: frozen three-path staged tree `c2313a5bbd81b6f720888a8ec65a7c6a82572f48` in `/private/tmp/ocelli-s48-f282`, HEAD/base `bcb40b67de72f7682c7499105e0a81e369389726`, no unstaged tracked changes.

**Author / reviewer**: GLM authored the implementation, fixtures and semantic controls. The coordinator coordinated execution and prepared an unpublished LLD draft. This separate Codex reviewer examined the complete implementation union and ran independent public-consumer challenges. I authored no product repairs.

**Result**: **0 defects, 0 smells, 2 nitpicks**. Clean bounded implementation review. Completion LLD, follow-up allocation and final exact integration verification remain coordinator obligations.

## Identity

Read-only index-to-tree comparisons and absence-of-unstaged-diff checks succeed before and after review. Exact files reviewed:

| File | SHA-256 |
|---|---|
| `.claude/plans/F-282-design.md`, full approved design and amendments | `7af62e3ae4661e5c62e05f82983111e845f1964caf106176c0e016eaf6f23e90` |
| `crates/ocelli-render/src/graph.rs` | `4b6a372d6f602ab8275ac10c77b7321291e12b9f6bad3626b52d80557db26ac4` |
| `crates/ocelli-render/tests/shared_target.rs` | `f7a9554da3e6b6c86ccc005b4dc9555e8eca063f60242030a3a7474724c8d466` |
| `crates/ocelli-render/tests/slab.rs` | `aba9b5cd3dcd2936ddc420ddd8da8304572d79ec8c73dd35b566f2b87cf9554a` |

The source union changes only the private shared-target marking rule and grouped load-op argument, its comments, the new test file, and the two approved slab outcome counts/comments. No shader, public API, format, tolerance, dependency, budget or submission machinery changes.

## Independent consumer and lifecycle challenges

I prepared an isolated test crate at `/private/tmp/F282-codex-public`, copying the final test helper source and adding two independent tests against the actual public `RenderGraph` API. It depends on the frozen author's render crate and uses strict adapter/graph assertions, so inability to acquire a device cannot silently satisfy a test.

**Three layers with an unavailable middle overlay.** A stack at index 0, overlay at index 1 and slab at index 2 share one texture. An unrelated stack has its own texture. After the initial draw, switch the overlay to Contour and observe an unavailable tick preserving the existing composite. Restaging the later-index slab draws exactly the two encodable group members, including the earlier-index stack. An identical subsequent tick still reports the unavailable overlay, proving its dirt survived. Dirt on the unrelated target then draws exactly one viewport and leaves the shared target unchanged. Restoring and restaging the middle overlay recomposites all three in index order, preserves the slab on top, and settles to Noop. A later base restage again draws all three and settles to Noop. The actual native hardware run passes every observation.

**A partial overlay on fresh grouped frames.** A two-wide base stack stores `[200,100]`, with a one-wide overlay above it. On initial draw, base restage and changed-overlay restage, the overlay replaces pixel 0, while pixel 1 outside its grid retains `100/255` grey with alpha 1. Each frame encodes two passes and increments the graph submission counter exactly once. Stored, LUT, modality and brick upload counters do not change during the tick. Identical repeated ticks return Noop. This directly exercises the later-overlay load behavior that the approved one-wide pairing matrix deliberately did not distinguish.

For a meaningful negative control, I copied the final render source into an isolated crate at `/private/tmp/F282-codex-render`. The only semantic mutation removes `grouped` from `frame_load_op(false, stale_target || grouped, ...)`. The partial-overlay fixture fails at the intended pixel: outside-grid RGBA becomes `[0,0,0,1]` instead of the base's `100/255` grey. The mutated crate compiles and executes. Restoring `graph.rs` byte-identically to the reviewed source makes both independent tests pass. No author source file or index was mutated.

## Own evidence and execution boundaries

| Command or observation | Actual own status | Result and scope |
|---|---|---|
| `bin/ocelli.sh check ocelli-render` | 0 | Final native source and all targets check |
| `bin/ocelli.sh test ocelli-render` | 0 | CPU/default suites pass, including 136 library tests with 6 ignored. The new 26 tests are discovered and ignored in this command, not exercised GPU evidence |
| Exact body comparison against base for `frame_load_op`, `slots_on_texture`, `viewport_encodable`, `viewport_is_stale`, `gpu_binding_ready` | 0 after correcting an initial helper's lifetime-signature lookup | All five function bodies byte-identical to base |
| Independent matrix and test census | 0 | Exactly all 16 ordered combinations of stack, slab, ray and overlay, and 26 ignored GPU fixtures total |
| Isolated public-consumer crate compile | 0 | Both added fixtures compile before GPU access |
| Initial sandboxed `cargo test ... codex_` | 101 | Both strict adapter assertions fail before graph execution because no adapter is exposed. Environment/setup failure, not semantic RED or passing GPU evidence |
| Same two public-consumer tests with native hardware access after explicit coordinator grant | 0 | 2 passed, 0 failed, 0 ignored, 26 filtered. Both complete actual graph and RGBA assertions |
| Isolated grouped-load mutation, partial-overlay test with hardware access | 101 | 0 passed, 1 failed, 27 filtered. Expected outside-grid pixel failure, not compiler or unrelated fixture failure |
| Exact clone restore and both native hardware tests | 0 | 2 passed, 0 failed, 0 ignored, 26 filtered. Restored source compares equal to author source |
| Final author index-to-`c2313a5b` and unstaged comparisons | 0 | Frozen author tree preserved |

Own logs: `/private/tmp/F282-codex-check.log`, `/private/tmp/F282-codex-cpu-tests.log`, `/private/tmp/F282-codex-public/gpu-baseline-native.log`, `/private/tmp/F282-codex-mutant-probe/grouped-load-red.log` and `restored-green.log`. The native hardware executions required the sandbox override after the sandbox-only no-adapter result. These runs establish execution on a native hardware adapter. The independent fixture logs do not separately print its backend, so the author's Metal/tier-A identification is attributed to their record rather than claimed as a fresh backend inventory here.

The coordinator explicitly granted the functional GPU slot after its F-271 equipped work completed. All bounded commands then completed synchronously. The slot was explicitly released before this report, with inventory `/private/tmp/S48-F282-CODEX-GPU-RELEASED`. No owned GPU/browser/server process remains, and no further GPU use occurred after release. No timing or separate security probe was run.

## Independent arithmetic and ordered matrix

I recomputed fixed expectations from the pinned input bits and PS3.3 C.11.1 modality plus C.11.2.1.3.2 LINEAR_EXACT, rounding each f32 stage independently with Python struct conversions rather than reading renderer replies. Pair A on 2371.5 and 2372.5 produces staged `0x44E7C30D` and `0x44E7C30E`. Shader-order sum/divide yields mean `0x44E7C30E`. Under the specified window, lower and upper displays are exactly 9.2138671875 and 12.32666015625, normalized to `0.0361328125` and `0.04833984375`. Pair B maps the same samples to `0xC5265588` and `0xC52654C0`. Its normalized outputs are 0.5 and `0.5244140625` (`0x3F064000`), and its two-sample mean gives `0.51220703125`. The recovery pin therefore has an independent arithmetic derivation, even though its comment also records a prior GPU measurement.

The ordinary stacks give `200/255` and `100/255`. The moved-centre exact window gives 227.5 before normalization, as the plan specifies, with the existing two-ULP GPU allowance. The camera's source position is `0.5 - 0.4 = 0.1` at dpr 1, inside the one-pixel source. The flat-opacity two-step rays give `(100*0.5 + 200*0.25)/255 = 100/255` and `(200*0.5 + 200*0.25)/255 = 150/255`, each alpha 0.75. Overlay expectations are the stated byte components divided by 255. In-grid overlay replacement, including background alpha, remains the approved existing gap rather than a newly claimed blend.

The full ordered matrix uses these distinct index-1 final layers:

| Dirtied index-0 kind | Stack co-layer | Slab co-layer | Ray co-layer | Overlay co-layer |
|---|---|---|---|---|
| Stack | 100/255 | pair-A mean | 100/255, alpha .75 | fill A |
| Slab | 200/255 | 50/255 | 100/255, alpha .75 | fill A |
| Ray | 200/255 | pair-A mean | 150/255, alpha .75 | fill A |
| Overlay | 200/255 | pair-A mean | 100/255, alpha .75 | distinct fill B |

Each matrix fixture stages both layers, draws, dirties only index 0 through the real route, then checks two encoded viewports and the correct index-1 composite. The reverse-order row separately checks propagation toward earlier indices. AC27 and AC28 actually supply segmentation-only and slice-only `Dirty` values after the initial tick clears registration dirt. They therefore distinguish data-only marking, unlike the representation round trip that stages both data and segmentation. AC24 uses identity rescale in both registration and changed VOI, so it does not accidentally acquire staleness.

Pinned wgpu 30.0.1 source confirms `TextureView::texture()` returns the owning texture, resource equality compares its proxy identity, Load loads attachment contents, and Clear establishes its clear value at pass start. The implementation uses those existing semantics, clears only the first actually encoded pass, records earlier encoded slots in the pre-sized `frame_passes`, and keeps Store. Surface-bound views remain excluded in both the outer marking and grouping iterator. An unavailable binding is skipped without clearing its dirt or contributing a frame-pass mark. The independent three-layer test exercises that lifecycle through the public consumer.

## Prior author receipts, not my executions

I read the worker progress, full handback, release inventory and concrete logs. On actual old source, the author's 26 new tests report 24 behavioral failures and exactly the two intended pins green. Two slab count assertions separately fail with one versus two viewports. These are semantic outcome failures, not missing-API compiler failures. Most stop at the count assertion, so their old-source wrong pixels were not independently observed and must not be claimed as such.

The author's repaired GPU gate and final restored gate pass, including all 26 new fixtures, the two slab count changes and unchanged surface-grouping controls. Its three semantic mutations are concretely discriminating: raw dirty sees the never-ready layer and makes AC22 count two, stale-only kills 24 rows, and removing the grouped flag leaves AC26's withdrawn pixel at `0.036132816`. The discarded first form of mutation 2 failed compilation and supplies no semantic evidence. The actual later form runs and fails. The saved `/tmp/f282_graph_green.rs` compares byte-identically to the current reviewed product source.

I did not rerun the author's entire GPU gate, original 24-case old-source failure sequence or all three author mutations. My explicit GPU grant was for the bounded independent public-consumer challenges above. The existing AC19 surface fixtures and tier-B vehicles retain their author receipts, while this review inspects their unchanged grouping and load branches. Final integration verification remains separate.

## Defects and smells

None established in the reviewed implementation union.

The new marking verdict checks stale state independently and otherwise requires dirty plus the existing encodable predicate. It runs once after the availability verdict and before surface acquisition. A mark only changes members of its own texture, so the single pass is monotone and cannot spread dirt to another texture. The new helper and grouped count only walk existing slices and iterators. There is no added allocation, texture upload, encoder creation or queue submission in the changed path. This is a call-path source assessment, not a new global allocation benchmark. The one-submit and upload-counter observations above are complementary bounded runtime evidence.

## Nitpicks

**N1, moved-chain comment names the wrong rescale.** `tests/shared_target.rs:179` says pair A's rescale. Its body correctly uses slope 1 and intercept 0, matching the source stack and approved AC24. The fixture and expected result are correct. Say the exact chain's identity rescale to prevent a future maintainer from following the obsolete label. This is a localized comment precision nit, not a missing behavior repair.

**N2, unavailable-dirt shorthand should keep staleness separate.** The new marking comment at `graph.rs:4740` and test module introduction say a viewport that cannot encode triggers no mark. Their adjacent actual rule correctly says stale OR dirty-and-encodable. The approved design explicitly preserves the unavailable Mip-stack stale case. Qualify the shorthand as dirt alone on an unencodable viewport, while staleness remains a separate trigger. The code and authoritative rule already implement that distinction, so no algorithm or capability change is requested. The coordinator's unpublished LLD draft now uses the precise form.

## Completion and limitations

The provisional `/private/tmp/S48-F282-LLD-draft.md`, revised SHA-256 `fd66b8724640a0e025f7ba27be4be1e16c910262931f9dc298f8dd941055de0d`, accurately narrows the unencodable-dirt statement and retains the existing overlay-replacement gap. It is not tracked implementation evidence. Before completion, the coordinator must publish the approved LLD update and allocate the separate overlay alpha-compositing follow-up with a concrete F-ID, as the approved plan requires. No follow-up is inferred to be implemented here.

Tier B grouped behavior was not newly exercised in a browser, and CPU/GPU/oracle parity is not established by these synthetic fixtures alone. Tier C remains unavailable at graph creation and has no shared-target graph. No production caller currently shares a registered texture, so the user-facing documents and public APIs remain unaffected. I inspected the relevant existing caller boundaries and found no new boundary or pixel-export path.

No patient data, corpus/data, restricted F-273 plan or prohibited source was opened. No product, index, staged content, commit or publication was changed by this reviewer. The review is written unstaged in the existing canonical review namespace. If comments or completion material change the final union, refresh the exact review/verification identity as appropriate. This report is not a whole-feature verification receipt or sprint approval.
