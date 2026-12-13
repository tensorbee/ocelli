# F-320, use the registered option keys in loadVideo

**Status**: approved
**Epic ref**: E38.88
**Sprint**: S53
**Estimate**: 1w

Layer TS, milestone M22. The backlog depends on F-241. The allocation calls
for exercising every registered key and the existing unknown-key refusal
through `loadVideo`.

## Normative source, transcribed

HLD §10, `docs/hld/07-concurrency-and-typescript.md`:

> Framework bindings, DICOMweb fetch and authentication

HLD §27.2 R2, `docs/hld/24-agent-code-standards.md`:

> Tests derive from the spec or the oracle, never from reading the implementation

## What the specification does not cover

The HLD does not specify the TypeScript registry, `VideoSourceOptions`, or
the loader's refusal shape. F-230 supplies the shared refusal contract.
F-241 supplies the video entry point, its input routes and its startup policy.

## Problem and reproducer

On Ocelli `81d03e14`, `packages/core/src/options.ts` checks
`VIDEO_SOURCE_OPTION_KEYS` against `keyof VideoSourceOptions` and registers it
in `OPTION_KEY_LISTS`. The public `loadVideo` passes a separate literal,
`VIDEO_LOAD_KEYS`, to `refuseUnknownOptions`. The lists' contents currently
match, so validating today's keys alone cannot expose the gap. A prospective
option can pass the completeness check and still be refused by the loader.

Run the new registry identity case through the package entry point in
`npm test -- packages/core/src/video.test.ts`. With a call-through spy on
`refuseUnknownOptions`, the initial `VideoSourceOptions` guard must receive
the exact registered array. On the current source the arguments contain an
equal array with a different identity. A complete valid load is the positive
control for reaching the intended entry point.

## Scope, API and compatibility

`loadVideo(options: VideoSourceOptions): Promise<VideoSource>` continues to
require `canvas` and `moduleUrl`, allows `mpeg2ModuleUrl` and `worker`, and
takes exactly one of `stream`, `instance` and `dicomweb`. Keep the current
validation order and `OcelliError` fields for invalid option shapes. The root
package exports `loadVideo` and `VideoSourceOptions`. The duplicate list is a
source-module export with no references outside `video.ts` and no export in
`packages/core/package.json`, so remove it when the shared import lands.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Package `loadVideo` through `index.ts` | `refuseUnknownOptions`, `VIDEO_SOURCE_OPTION_KEYS` | Reject an unknown own string or symbol before reading route options, transferring the canvas, creating a worker or fetching | Existing `InvalidOptions` or `UnknownOption` with the bounded key text |
| `OPTION_KEY_LISTS.VideoSourceOptions` and `OPTION_LISTS_COMPLETE` | The same `VIDEO_SOURCE_OPTION_KEYS` tuple and the `MissingVideoSource` assertion | Type checking catches missing or extraneous declared keys | Types gate and options registry suite |
| Valid `loadVideo` callers | Existing input normalization, worker startup and DICOMweb fetch | Stream retains MPEG-2 routing and the optional module URL, Part 10 bytes go to the worker, DICOMweb retains its nested validation | Matching startup, open route and existing ownership behavior |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|----------------------------|
| `loadVideo`, fresh canvas, no worker created | Valid stream, instance or DICOMweb options | Existing startup and open path, returns a `VideoSource` | Existing route-specific refusals remain in force |
| Same entry with an otherwise valid candidate | Unknown own key | Promise rejects with `UnknownOption` and the existing `option` metadata | Canvas stays transferable, worker factory and fetch stay idle, same canvas can be used with corrected options |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Presentation canvas and worker startup | Existing loader after guard and route validation | Caller canvas and the operation's captured worker factory | Canvas transfer, then existing worker readiness and open | An unknown option rejects before acquisition. A corrected retry may use the same canvas. Existing post-transfer cleanup and worker ownership rules apply |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|------------------------------|------------------------|
| AC1 | The initial guard receives the registered tuple itself | In `video.test.ts`, call `loadVideo` via `index.ts` with a valid input, retain the real validator under a scoped call-through spy, and check argument identity against `OPTION_KEY_LISTS.VideoSourceOptions` | A parallel tuple with the same seven strings passes shape tests but fails identity | Implementation, test RED on `81d03e14`, GREEN on repair |
| AC2 | Every registered key reaches its existing valid route | Compact scripted-worker matrix in `video.test.ts`: MPEG-2 stream with `canvas`, `moduleUrl`, `mpeg2ModuleUrl`, `stream` and `worker`, plus valid `instance` and `dicomweb` calls using those mutually exclusive keys in separate inputs. Assert the posted input kind and the MPEG-2 module choice | Omission of a valid option, an unchecked fake success or a union fixture supplying all input keys at once | Implementation and feature verification |
| AC3 | An unknown own key refuses before startup and corrected input still opens | Pass a valid DICOMweb input with an extra string or symbol key, observe the existing `OcelliError` code and key, zero canvas transfers, worker factory calls and fetches, then retry corrected input with the same canvas | A bypassed guard, deferred validation after irreversible transfer, or refusal from the nested payload instead of the top-level API | Implementation and independent feature review |

## Approach

Add `VIDEO_SOURCE_OPTION_KEYS` to `video.ts`'s existing `./options.js`
import and pass it to `refuseUnknownOptions` at the start of `loadVideo`.
Remove `VIDEO_LOAD_KEYS`. `options.ts` imports `VideoSourceOptions` as a
type, so this does not introduce a new runtime import edge. Keep validation
in the same function and reuse the existing `FakeWorker`, canvas doubles and
DICOMweb fixture builder for the coverage.

## Dependencies, write ownership and resources

F-241 supplies the current video API, with refusal infrastructure from
F-230. Product and test writes are limited to `packages/core/src/video.ts`
and `packages/core/src/video.test.ts`. The public API LLD and sprint completion
ledgers are shared integration writes. The scripted-worker checks need no GPU.

## Verification and evidence reuse

Run `npm test -- packages/core/src/video.test.ts packages/core/src/options.test.ts`
and `npm run typecheck`. Run the feature profile from `/verify` after staging
the final owned tree. Preserve AC1's before-and-after assertion results. A
change to the loader, registry, test or staged completion metadata requires
applicable checks on that revision. No wasm export, boundary packet or canvas
publication behavior changes, so the focus is the shell's actual public
entry point and its real guard. Sprint verification still runs the browser
gate at the final integrated tree.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): n/a, the guard runs before tier selection
- Tier B (WebGL2): n/a, the guard runs before tier selection
- Tier C (CPU): n/a, the guard runs before tier selection

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | Runtime and compile-time declarations share one tuple, all registered fields reach their routes, and unknown own keys refuse before side effects | `packages/core/src/video.test.ts`, existing census in `packages/core/src/options.test.ts` |

## Parity surface covered

Appendix B's VIDEO viewport is the existing consumer. This change establishes
behavior of the TypeScript input guard and produces no new decode or
presentation parity observation. F-241 AC11 remains outside this story.

## Deviations

None. Existing video boundary deviation D-32 remains applicable.

## LLD impact

Update the video source section of `docs/lld/public-api.md` to state that the
registered tuple supplies the runtime loader guard.

## User-facing documentation impact

No change to README or viewer guides. The existing public signature, supported
options and error behavior all continue to apply.

## Open questions

None. The allocation specifies the provider and coverage. The guarded public
options and compatibility behavior are already defined by F-230 and F-241.
