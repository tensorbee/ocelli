# F-134 microscope review, pass 4

**Reviewed**: Staged tree `bcc950443dcb27c201cff1df8c64640f7c30ce93`. The launch and Tier C fixture adjustments touch eight paths after pass 3's staged tree `e6bb70d26f5cff8b805e63387a2a53da051bf134`. The product renderer, worker and Wasm source are unchanged by this repair.

**Author and reviewer**: Codex lead authored the changes and ran the equipped browser checks. Independent Codex `headless_review` reviewed the staged delta, inspected the run logs and ran the static controls.

**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- AC1 and AC2. The final asymmetric fixture rendered the expected point mask at the acquired seed plane alone and the reverse-drag box across all three acquisition slices. The signed slices preserve unequal horizontal and vertical spacing and distinct stack and spatial order. The fixed-shape ONNX fixture digest was `50f46ac66531aa481abee7605f5b4d3353ebc4ce2ed1e0e1a049ea3e6370b1cc`.
- AC3. The release suite observed supersession, queued revision rejection, GPU error rejection, release, source replacement and retry.
- AC4. The equipped macOS run used approved Chrome `159.0.8154.113` in headless mode. WebGPU reported Apple Metal 3 with `isFallbackAdapter: false`. The independent WebGL2 case reported the ANGLE Metal renderer for Apple M4 Max. Initial headless Tier C setup still observed a WebGL2 context with the disables in the Chrome launch flags. The final forced CPU fixture denies both GPU capabilities in its dedicated test worker and observes the actual CPU route. Both refusal cases recorded no model reads or runtime loads.
- AC5. The existing provider suite passed in the same approved Chrome on A, B and C. Tier A exercised numeric tensor output, atlas sampling, stale identity and physical device recovery. The 27 Wasm boundary tests passed.
- The launch policy covers the six browser entry points that previously selected a visible test window. It retains the equipped Chrome channel and version assertions and the existing equipped Linux launch mode. The standalone foreground benchmark is outside standing sprint verification.

## Evidence

| Command or control | Evidence stage | Exit and observation |
|--------------------|----------------|----------------------|
| Release `prompted-segmentation.mjs --device` and `--cpu` | Lead ran both on the reviewed staged product | 0. A applied both exact masks and passed the lifecycle controls. Physical B and forced C refused before reading or loading a model. |
| Release `gpu-tensor-provider.mjs` for A, B and C | Lead ran all three on the reviewed staged product | 0. All three reported the pinned version and expected tier. |
| `npx vitest run --config vitest.boundary.config.ts` | Lead reran after building the boundary module | 0. 27 tests passed. |
| Equipped-native catalogue preflight | Lead ran on the reviewed staged tree | 0. 81 workflow leaves and 62 invocations. Standing receipts require the later equipped sprint run. |
| Focused ESLint, staged diff check and Node assertions for the launch options | Independent controls on the reviewed launch delta | 0. Equipped Darwin uses headless approved Chrome, equipped Linux retains its prior mode and portable launches remain headless. |

## Defects, smells and nitpicks

None found in the reviewed changes.

## Limitations

The operator reported screen flicker during the earlier visible automated Chrome launches. The shared test launcher removes those visible macOS windows while retaining the physical GPU checks. The lead's macOS log query over the reported interval showed no matching resets or crashes. The evidence does not identify an underlying compositor or driver fault. The equipped Linux behavior was checked at the option boundary. This pass launched no additional browser and made no claim about equipped Linux runtime behavior.
