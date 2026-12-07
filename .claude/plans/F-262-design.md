# F-262, One-viewer feature inventory, parity matrix and standing workflow gate

**Status**: approved
**Epic ref**: E38.57
**Sprint**: S50
**Estimate**: 3w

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

## Normative validation source, transcribed

`docs/hld/08-validation-architecture.md`, section 11:

> Cornerstone3D is a correct reference implementation that can render any series you own. The harness pushes the same study through both stacks and compares frames within a written per-modality tolerance, with metadata diffed alongside pixels because a wrong rescale slope can still produce a plausible image.

D-04 records the local corpus/GPU verification rule. D-11 defines today's
official oracle pin. Appendix B is the HLD capability list. It gives family
counts and names in its Notes cell. It has no per-item Covered by field.

## What the specification does not cover

The showcase workflow inventory, its evidence links and the standing test
registration are repo mechanisms. Product availability and reference
comparison are independent facts. A deployed tier can also refuse a
capability with a known reason.

## Problem and reproducer

At the S50 opening tree, open `/more`. It still contains an S47 integration
preview and a 5.8.2 source-inspection label. The page has `data-features` on
some comparison rows and the schedule header has an editable prose copy.
`bin/ocelli.sh gate viewer-browser` runs many direct synthetic cases, but
there is no completeness check connecting a user-facing story, rendered More
row, reachable control, tier and permanent test. A stale Implemented row can
survive removal of its user action.

## Scope, format and compatibility

Keep the canonical Images, More and Use routes. Add unique stable
`data-workflow` values to More product rows as the lookup keys for one private,
reviewed workflow fixture catalogue under
`examples/folder-viewer/tests/browser/workflows.json`. Do not introduce
runtime feature IDs. One product row can describe multiple workflows and one
story can have multiple product rows. The fixture catalogue maps each
leaf workflow to its feature IDs and declares its delivery state, source
modes, A/B/C dispositions, reachable control and permanent evidence cases.
Use these explicit fields:

```text
workflow: stable descriptive string, unique
moreRow: stable descriptive string
features: nonempty set of allocated F-IDs
delivery: available | partial | planned | deferred
sources: local | dicomweb | generated, admitted per case
tiers: A/B/C each with available | degraded | unavailable | not-applicable,
       evidence target and reason where appropriate
control: concrete Images selector for each available workflow
cases: repository-relative script path and named observed case per behavior
reference: measured | source-inspected | beyond-reference | unverified,
           exact reference build and case or source locator
```

The tracked catalogue contains public workflow selectors and evidence
identities only. Sprint delivery records stay in the current backlog and
allocation. Read those records during validation. A planned or deferred
row records owner, reason and visible roadmap status where the feature has
no producer. Availability declarations require actual route evidence and
limit disclosure even if the feature is marked done in the backlog.
Expected non-user-facing foundation stories are outside the showcase
denominator, tracked as an explicit reviewed scope policy. Do not infer
scope from missing test names.

Measured means a captured candidate/reference observation on a pinned
workload, host and reference. Source-inspected means a matching named
reference API or behavior was found in the pinned install, with plain
scope. Beyond-reference requires positive source or controlled observations
for the specific claimed difference. Unverified stays visible where the
comparison could not establish the claim. The standing gate validates
identity, evidence presence and observed workflow results. It cannot turn
source inspection into measured performance.

## Provider, ownership and gate map

| Consumer | Provider | Observable result |
|----------|----------|-------------------|
| Product More matrix | Existing `more.html` rows with stable attributes and one modifier per verdict | User can tell workflow status, tier/source limits, configured reference and evidence type |
| Workflow coverage check | New `tests/browser/workflow-coverage.mjs`, catalogue, tracked backlog/allocation and production viewer routes | Identifies missing, orphaned or stale rows, controls, tier dispositions or permanent cases by workflow key |
| Browser behavior gate | Existing `viewer-browser` case modules plus F-251 to F-264 named cases | Browser opens actual local release viewer and independently observes reachable actions, pixels, documents or refusals |
| Reference renderer and candidate | Existing `tools/oracle/run.mjs`, `compare produce`, `compare gate` | Reports exact input and build identities with comparable results per selected view |
| Latency comparison | Existing `tools/bench` qualified axis where candidate and both reference builds can complete equal workload | Release timings with run order and host/baseline metadata |

The gate builds the same viewer assets and uses the same release server that
ships the showcase. It validates rendered More rows and selected Images
controls through that server. Runtime probe scenarios first open the right
source and tier with the permanent fixture before evaluating reachability.
Check enabled user action from the actual UI under those conditions, rather
than counting a hidden element or a test-only control. A visible control
plus start signal alone cannot certify that workflow. Keep the existing
named browser suites in the gate, correlate existing case selectors on
success, and add a focused new case for a missing product route. Existing
unit tests may count as secondary implementation evidence.

Modify the `viewer-browser` gate and existing CI job through its normal
entry point. Static fixture validation precedes running browser cases to
avoid turning a typo into a GPU failure. Every mounted state and temporary
fixture is owned by its case. Cleanup closes the browser, server and
synthetic service even after a failure. The inventory itself is stateless
view/build metadata. No production provider, hot path or wire change.

## Reference comparison and source identity

The S50 goal asks for the opening stable Cornerstone3D 5.28.0 build at
`ef81b5b0b3cdff1a59b234dedc19432fd26b33bf`. Verify exact registry metadata for
Core, DICOM Image Loader, Metadata, Tools and Utils and the installed
transitive decoder artifacts before running. The S50 qualification belongs to
F-262. The registry lists loader decoder pins `codec-charls@1.2.7`,
`codec-libjpeg-turbo-8bit@1.2.7`, `codec-openjpeg@1.3.6`,
`codec-openjph@2.4.11`, `codec-libjxl@1.1.1` and
`jpeg-lossless-decoder-js@2.2.1`. Record each installed artifact digest and
its usage by the isolated browser build. Use isolated npm profiles and
the same comparator, approved corpus digests, Ocelli candidate build, view
parameters, measurements and browser settings for 5.8.2 and 5.28.0. Profile
directories and outputs stay under the ignored oracle output tree. Never
silently overwrite the baseline or retune thresholds.

Build with the current Ocelli checkout and record source tree, exact install
lock/dependency and wasm digests, release profiles, per-view disposition,
selected and compared counts and representative axes. Compare decoded values
and frame identity through corresponding decoded/slice records, geometry
through the current sidecar/independent truth route, and availability by
exact refusal or success. Extend the harness where a required observation
does not yet exist. For latency, use common first-completed-frame and
subsequent-frame completion events under existing qualified bench workload
and host policy. Take warmup-separated timed samples and alternate the two
reference runs. Include host, engine versions, adapter and share the input
selection digest. This is a descriptive delta against stable reference,
without inventing a pass band. Include only synthetic identifiers or
permitted corpus row IDs in checked-in evidence.

Keep D-11's known 5.8.2 verification path applicable until a reviewed
reference decision changes it. A comparison that cannot start either
version, collect matching scopes or reach a required axis records that
axis as unavailable, with the missing producer or host named. A missing
view does not make a passing report. Promotion or retention of the
official baseline follows the sprint-level D-11 decision. Verify it against
the same full view inventory and unchanged tolerances when applying a
new pin, and regenerate qualifying reports if the integrated tree changes.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test and wrong implementation rejected | Stage |
|----|--------------------------------|----------------------------------------|-------|
| AC1 | All scheduled user-facing capabilities have a linked More row, accessible action on Images and a real named case | `workflow-coverage.mjs --inventory` with the built viewer and case paths. Compare the declared S47-S50 scope to allocation and existing release/schedule rows. A library-only route, duplicate alias or removed control fails by workflow key | integrated static and browser |
| AC2 | Reference version, method and claim match exact evidence | `f-262-verdicts` validates rendered row methods against evidence, with 5.8.2, stable profile and unverified examples. A 5.8.2 inspection cannot qualify a 5.28.0 measured claim | integrated |
| AC3 | Missing evidence and status drift fail the permanent gate for the intended reason | `f-262-inventory-negative` removes a control, case, tier row and qualifying evidence one at a time from otherwise valid synthetic inputs. Restore each and assert green | implementation and integrated |
| AC4 | Cases open, settle and change real source or tier state without fabricated fallback | Reuse named positive and refusal cases registered in `viewer-browser`, including release and re-open for asynchronous workflows. A selector-only demo cannot produce the expected pixel, document or action outcome | integrated browser |
| AC5 | Existing mature stack and new S50 workflows keep their behavior | Full `viewer-browser` gate including stack, colour, volume, remote, links, measurements, document and conformance cases | integrated |
| AC6 | Every feature has an observed tier result or a specific unmeasured/unavailable disposition | Real adapter or CPU route using ordinary resolution and existing forced-refusal controls. Forced refusal is not a measurement of hardware output | integrated or equipped evidence |
| AC7 | Both pinned reference builds run the same approved representative corpus and Ocelli build | Pair reports from the official oracle route with digest and comparison validation. A deliberately wrong candidate frame identity or missing view rejects. Compare decode, identity, geometry, availability and latency before modifying More's parity claims | integrated and equipped evidence |
| AC8 | Future feature additions acquire evidence through the permanent workflow | One positive synthetic planned-to-available transition and a negative transition with missing case/route, both with valid inventory and tree metadata | implementation |

## Dependencies, write ownership and verification

Wait for the full F-262 allocation dependency set. Among S50 stories these
are F-203, F-242, F-251, F-254, F-255, F-256, F-257, F-258, F-259, F-260,
F-261 and F-264. Keep F-273/F-278's equipped study hold separate from the
controlled dual-reference exercise. Finish viewer workflow edits and
collect exact integration evidence before sealing the catalogue. Own
the private catalogue and validator, affected browser gate registration,
More and Use, reference report, and LLD. Management of the reference
lockfile and D-11 entry belongs to the explicitly reviewed baseline decision.
Serialize browser/GPU runs. Focused checks are Node fixture/negative tests,
current release viewer coverage, both explicit reference probes and exact
artifact verification. Verify the feature profile against the final staged
tree, followed later by consolidated sprint verification.

## Boundary and tier

- wasm-bindgen: untouched.
- Pixels across the boundary: no new crossing.
- Render-loop allocation: none.
- unsafe: none.
- Tier A (WebGPU): applicable production workflows and actual adapter evidence.
- Tier B (WebGL2): applicable production workflows and actual adapter evidence.
- Tier C (CPU): applicable production workflows and named unsupported paths.

## Tests, parity and documentation

Appendix B families are reported by actual named capabilities. The catalogue
links viewport/interaction, blend, VOI, transfer syntax, segmentation,
adapter and meaningful workflow outcomes separately. No percentages are
reported without a pinned denominator and acquisition date. Update
`docs/lld/feature-availability.md`, `docs/lld/oracle.md`, the More matrix and
Use. Feed verified claims to F-294's README pass. Ensure Later roadmap work links to its own delivery record.

## Deviations

D-04, D-07 and D-11 constrain the evidence route. No new deviation is
approved by this draft.

## Open questions

None for the qualification work. A promotion decision depends on the reviewed
observations and its separate D-11 approval. The dual control keeps the
incumbent pin. A failed or incomplete reference observation prevents
changing affected parity claims.

## Hosted CI and equipped verification

On 2026-12-07 the operator approved a hosted CPU scope for the existing
Ubuntu viewer job. It validates the full staged catalogue before opening
the browser and runs the registered CPU workflows with independently
verified local synthetic fixtures. Its receipt names the GPU workflows
that remain due on the equipped host under D-04. The full viewer gate on
the equipped Mac still requires real GPU workflow evidence and the native
terminal Scrubber receipt at the exact sprint tree.

The hosted MPEG-2 Scrubber cases generate the same two synthetic ES and TS
workloads with the existing encoder and DICOM writer. Their manifest binds
the actual Part 10 bytes, generator inputs and independently decoded 60
frame identities. The equipped cases keep the approved corpus digests.
Both scopes check the same native request ownership and physical canvas.
