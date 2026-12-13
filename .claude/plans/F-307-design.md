# F-307, Trial port of dicom-tools-demo

**Status**: approved
**Epic ref**: E17.14
**Sprint**: S53
**Estimate**: 4w

## Normative source, transcribed

[HLD §12](../../docs/hld/09-migration.md)

> **Both libraries coexist** in the application, with a feature flag per viewport.
>
> stack viewports first, being the highest-volume and lowest-risk surface, then MPR, then 3D.
>
> **Shadow mode before cutover** on each viewport type: render both, diff, alert, and only then flip the flag.

[HLD decision D3](../../docs/hld/11-decision-log.md)

> Pixels never cross the boundary

## What the specification does not cover

The target's route formats, React tool state, mask serialization, local package
installation and release approval are project-specific. F-306 describes the
existing adapter seams. The target's native applications, server renderers
and mask operations remain owned by that application.

## Problem and reproducer

Ocelli base `81d03e14` exposes the browser stack API. The target base
`feature/operator-workspace` resolves locally to `e5565e8fc5a411d29688438a760e3db61285727d`.
On that ref, `git grep -n '<StackViewport' feature/operator-workspace --
frontend/src/pages` returns nine source sites. The Assurance Refinement
comparison site renders two panels. Report bounds is consumed from both
Assurance Refinement and Assurance Report. The December 2 inventory predates
this tree. A successful run against its four-screen list could miss active
consumers on the required branch.

## Scope, API and compatibility

Create a local trial branch from the pinned target ref. Install matched
`@ocelli/wasm`, `@ocelli/core` and `@ocelli/react` 0.1.0 tarballs from the
built Ocelli source. Use public exports and explicit same-origin module
URLs. Keep the app's stack props, routes, controls, mask formats and
permission rules. Keep the incumbent available per viewport for comparison
and rollback. Default selection stays with the incumbent until evidence
supports cutover. Operator approval controls pushing or merging the target.
Any Ocelli API defect exposed by the port is filed through sprint intake.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| Study single, Split Original and Split Pseudo | Packaged `createStackView` and one shared `openStackDecodePool` | Keep linked index and display. The app owns the original, pseudo and anonymous route selection | Correct image on each canvas and aligned overlay |
| Refine study | Same stack provider and F-305 overlay surface | Keep the app's tool state, key slices and saved mask schema | SVG hit target and painted preview track the committed frame |
| Assurance inventory / `EntryPane` | Same stack provider with one file or extracted frame per requested URL | Preserve per-file reset, frame selection and load refusal | Expected frame and display |
| Assurance Refinement comparison and series view | Same provider with two independent views and then a single view | Keep before/after state linked, distinct identities, masked badges and removed-panel behavior | Correct side, active slice and badge |
| Release Viewer and shared Report Bounds | Same provider and overlay, including both consumers of shared report bounds | Preserve released-study routing and bounds-tool coordinates | Release frame and correctly placed report bounds |
| Session clear, Reload, sign-out and permission reset | App lifecycle and packaged destroy, purge and eviction | Clear active DOM canvases before the generic reset. Keep cache scopes and late-result invalidation | No old frame appears after reset |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| View idle or showing a frame | Open, scroll, seek or switch variant | Publish overlay identity from the presented current frame and CSS-pixel map | Stale presentation cannot publish after a newer request or clear |
| Active overlay gesture | Pan, zoom, resize or frame change | Draw and hit-test against the same current transform. Cancel a gesture if its owning frame or view changes | Keep the saved mask intact on cancel |
| Linked views | Change index, window, pan, zoom, fit or invert | Each view gets the common intent and applies it to its own frame, extent and facts | One failed or removed panel cannot substitute its sibling's frame |
| Mounted or fetching | Clear, retry or unmount | Dispose the owned view, invalidate outstanding work, and rebuild on a valid retry | Failed load leaves a retryable state and cannot revive disposed content |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---|---|---|---|---|
| View, canvas and decode pool | App adapter and packaged stack | View instance, series, requested index and presented generation | Current presentation and overlay update | Dispose views before their pool. Repeating clear is harmless |
| Mask edit | App tool and save route | View/frame plus existing mask revision | App accepts the edit and the preview repaints | A stale gesture or save conflict keeps the last accepted edit |
| Local target trial | Named branch from target base | Target SHA plus Ocelli source, tarball hashes and browser identity | Local reviewed commit and parity report | Incumbent path stays selectable. Preserve existing target checkout |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Load the matched packed builds from the target's outside-workspace production build | Target `npm run build`, local HTTP/browser run with same-origin worker and wasm requests | Vite workspace aliases or a second dependency graph conceal a broken tarball | Implementation, port author |
| AC2 | Open and navigate every active target site on the pinned branch, including both linked pairs, assurance one-frame and series cases | Target browser parity matrix with the incumbent and the Ocelli flag. Capture approved synthetic frame results and each site verdict | Testing one mount of the shared wrapper misses per-site props and side identity | Independent review on equipped Mac |
| AC3 | Compare default and manual VOI, invert, PET window and colour behavior. Exercise pan, zoom, fit, resize, Reload and variant switching | Approved synthetic mono, PT and RGB frames through both flags. Record rendered frame diffs on matched presentation plus expected F-303 PET rounding | A valid-looking frame shows the wrong variant, window or pixel interpretation | Independent review on equipped Mac |
| AC4 | Navigate then pan, zoom and resize at DPR 2. Drag rectangles, polygons and curve bands, extend masks and interpolate between key slices | Real browser SVG and painted preview over a nonconstant synthetic frame with independent image and CSS landmarks. Compare saved shapes and hit tests with incumbent. Include edit/scroll/return and a cancelled drag | An old frame transform, double DPR or wrong slice revision quietly shifts an edit | Independent review on equipped Mac |
| AC5 | Load a delayed frame, clear or switch ownership, and deliver the old result. Retry a failed load | Target browser control with delayed synthetic routes and session reset, plus target frontend unit suite | A late response repaints after clear or Reload keeps a stale cache entry | Implementation and independent review |
| AC6 | Exercise the Study, Refine, Assurance item and Assurance series URL shapes with synthetic Part 10 responses | Target browser parity matrix through each route shape, with the trailing client frame selector separated from the file URL where applicable | A shared wrapper works with a standalone fixture URL while an actual trial call site supplies a different URL shape | Integrated, independent reviewer |
| AC7 | Record the actual packaged DPR 2 cine result and its host conditions as a limitation of the S53 trial | One full-duration packaged run for each F-301 pairing and cache mode, with presented counts, latency, focus and cold fetch census. Follow-up F-322 owns the original idle Mac procedure and two-engine comparison | A timer tick or prefetched frame is counted as a presentation, or the diagnostic is reported as a qualified pass | Integrated, independent reviewer |

## Approach

Re-read the target's component and route consumers at the pinned SHA. Build
the public packages using the existing package gate and use the F-304
outside-workspace consumer as the packaging control. Adapt the existing
target wrapper and session glue once, keeping the app responsible for tool
policy. Bind the overlay to the present event and F-305 map. Drive the
production components from Playwright with target-shaped synthetic responses.
Use the existing comparison policy for any applicable Ocelli oracle view.
Keep the legacy app comparison and the cornerstone3D 5.8.2 oracle evidence
individually attributable. Record detected differences and open acceptance
by route. Preserve local trial evidence with both source identities.

## Dependencies, write ownership and resources

F-299, F-300, F-301, F-302, F-303, F-305 and F-306 are completed. Their open
external observations remain tracked individually. F-308 depends on F-307.
The port owns the target trial worktree, its frontend binding, tests and
package setup. The Ocelli sprint writer owns the sprint ledgers and guide
updates. Serialise the physical GPU and browser evidence with F-308.
Use the local Mac with Apple M4 Max and Chrome stable 159.0.8154.58, the selected
synthetic fixture set and approved corpus rows only.

## Verification and evidence reuse

Run target `npm run typecheck`, `npm test` and `npm run build`, then the
target browser matrix against the incumbent and trial at the same target
base and input. Use Ocelli's `bin/ocelli.sh gate packages` and document
the observed packaged DPR 2 cine result with the host conditions. On
2026-12-13 the operator accepted the observed 15 fps as a trial and 0.1.0
limitation. F-322 in S53.1 owns the full equipped baseline and target
comparison with the original 29.5 fps and 33.4 ms targets. Preserve artifacts
by source and package digests, browser, route fixture set and test revision.
Any change in those inputs invalidates the affected rows. After completion
metadata, run the feature profile on the staged tree.

## Boundary and tier

- wasm-bindgen lives in ocelli-wasm.
- Ocelli pixels stay in the worker. The existing app mask preview owns its own raster.
- The adapter adds no allocations in the render loop.
- No unsafe code is needed.
- Tier A (WebGPU) uses the packaged CPU stack route.
- Tier B (WebGL2) uses the packaged CPU stack route.
- Tier C (CPU) uses the packaged CPU stack route.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Unit | View lifecycle and cache invalidation at the target seam | Target frontend tests |
| Browser | Painted output, hit-testing, routing and session states through actual packages | Target browser parity matrix |
| Golden | Applicable Ocelli oracle views retain comparison evidence | Ocelli comparator and approved corpus |
| Bench | Presented-frame cadence and latency | F-301 cine driver and paired target driver |

## Parity surface covered

Appendix B STACK, window functions and applicable transfer-syntax examples.
The observed app tool behavior is target-specific. Coverage claims follow
the measured case inventory.

## Deviations

D-07, D-11 and D-36 apply. The port requires no new deviation.

## LLD impact

Record the proven integration, branch and comparison outcomes in
`docs/lld/migration.md` and the existing completion ledger.

## User-facing documentation impact

Update the migration guide with the observed integration path and measured
claims. Maintain the target's own local trial instructions and documented
rollback.

## Open questions

None. The operator directed the run to continue toward close readiness.
The trial covers all nine render sites on the pinned branch. Use the local
Mac's Chrome stable 159.0.8154.58 and approved synthetic route fixtures.
Keep the operator-only real-route verdicts open under F-299 AC16 and
report their status separately in the trial record.
