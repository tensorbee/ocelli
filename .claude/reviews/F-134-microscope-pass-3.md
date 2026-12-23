# F-134 microscope review, pass 3

**Reviewed**: Two working deltas on base `2f7cac9f2b8a2a996eebcb91f00e9eed4bb0f077` after the bounded pass-2 review. The provider changed from blob `b6e2eeb41a360d62cf4578e742ffa217ffc0b714` to `49b07b3e7e5ca633d2a25676e47142e90942b060`. The browser fixture changed from blob `3f04178f7234fc27d7e063042b59406b306da6c8` to `91b43942accc7593efc7804ce4b571e1ba4dab3c`. Both reviewed deltas were unstaged at the time of inspection.

**Author / reviewer**: Codex lead authored both deltas. Independent Codex `f141_impl` reviewed and ran the offline controls.

**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- AC3. The provider `finally` still settles submitted work, disposes its tensors, releases the session and pops the three installed GPU scopes. When that cleanup completes, an earlier refusal propagates with its own name. A scope error after otherwise successful inference refuses before publication, with the current-attempt check still in effect.
- AC3. Verified the lifecycle fixture's `volumeNextId++` is intentionally writable. The evaluated callback borrows the production page's mutable counter to reserve one `acquired-facts` request identity before letting the delayed inference complete. The change only updates the ESLint declaration and matches the viewer's normal use of this counter.

## Evidence

| Command or control | Source and input | Evidence stage | Exit and observation |
|--------------------|------------------|----------------|----------------------|
| Offline Node execution of the actual TypeScript provider's `execute` function | Reviewed provider source transpiled in memory with an injected ONNX module and mocked device. Cases included success, GPU scope error, combined GPU scope error and model creation, metadata, output or execution failure, and stale identity during scope pop. | Executed in pass 3 | 0. All seven outcomes matched. All three scopes popped in order in every case. Every acquired session was released. |
| `./node_modules/.bin/eslint examples/folder-viewer/src/gpu-inference.ts examples/folder-viewer/tests/browser/prompted-segmentation.mjs`, `node --check` on the fixture and both working and staged diff checks | Reviewed working deltas | Executed in pass 3 | 0. |

## Defects

None found in the two reviewed deltas.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

Returning from the GPU provider remains conditional on valid output, completed cleanup and a current operation. Moving the error out of `finally` preserves model and tensor refusal reasons without allowing a successful but GPU-invalid candidate to publish. The fixture amendment changes no browser behavior and does not alter its request identity or receipt contract.

## Limitations and handoff

The test browser remained off throughout this pass. The provider test used mocked ONNX and WebGPU objects. It establishes control flow and cleanup behavior in Node, with physical GPU settlement and browser acceptance for the final repaired release still pending. Pass-1 browser receipts are attributable to their pre-repair build only.
