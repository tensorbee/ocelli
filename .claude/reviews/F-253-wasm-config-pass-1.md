# F-253 Wasm configuration review, pass 1

**Reviewed** Staged merge tree 1e3f5f8a8e3915acafcddd9173d0cc9364d59223.

**Result** 1 defect, 0 smells, 0 nitpicks.

## D1. Volume surface operations break the shipping video feature lint

`ocelli-wasm::surface_state` compiles under the shared wasm32 render feature. The render canvas still needs to find the current surface row for resize and reattach, both of which use the shared state. The slab move and refusal plan, rebind, and window-chain stale marking are only called by the volume worker in shipping binaries.

The existing `wasm` gate's standalone `video-worker` Clippy step rejects `MovePlan` and its methods and the five volume-specific methods of `SurfaceState` as dead code. The individual Wasm release builds ran before the target lint and did not detect the warning as a failure.

Compile the move plan and the five methods only for `volume-worker` or tests. Keep the shared canvas operations in every current render configuration and keep the host transition tests. Verify with the existing strict Wasm gate.
