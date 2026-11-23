# F-265 extra browser preflight, pass 2

Result: 0 defects, 0 smells, 0 nitpicks. Corrected source is approvable for the coordinator's actual browser execution.

Reviewed corrected `/private/tmp/F265-controls-extra-browser.mjs`, SHA-256 `21f182080236c6381867d30bd16706cc736ee737f3683f9b60864e5b36265233`, against the first reviewed draft SHA-256 `0ed828cbaa531b6aece29341e3bf902c6645d9772254d365159a0790952d691d`. The original 1D/1S report remains `/private/tmp/F265-controls-extra-browser-independent-preflight.md`. Accepted native/page baseline remains `ca7a821d6f45661ef81d74c722dabb2964200389`. Authority remains F-265 plan blob `d9bdce910baa9e92d2354fa42fb28e15bcd882f3`.

D1 is closed. Before starting the calibrated caliper, the draft now clicks the actual Amplitude minus button and waits for scale0.5 and drained RAF. The calibrated source still has minimum negative1.5mV and maximum positive0.5mV, range2. Thus `base=h/(2*1.25)=.4h per mV`, baseline is `.4h` within the lane, and the negative1.5mV plateau at half scale is `.4h + .3h = .7h`. The corrected three-lane pixel bands assert precisely that interior location. They avoid relying on a clipped final-lane stroke. No renderer, fixture calibration, tolerance or normative geometry changes are implied.

Scaling occurs before caliper pointer input, so the subsequent actual1s/2mV caliper remains nonempty when resize begins. Time indexing and calibrated value differences do not depend on amplitude scale. The start pointer is in lane0, and the shared caliper retains that start lane across the cross-lane endpoint. The captured pre-resize view therefore includes scale0.5 and must remain identical after resize. The three actual canvas trace bands and owner reference discriminate redraw of the retained calibrated source rather than merely completion of a resize callback.

S1 is closed. After the initial actual mouse move to the canvas center, the draft requires `#ecg-readout` to begin with `II: ` before pressing and panning. With three visible lanes, the center is the second channel. Only then does it assert that pan cleared the text while changing both axes by the independent50/20 CSS-pixel golds. This prevents absent readout from making the retirement assertion pass for the wrong reason.

Other source checks and cleanup conclusions from pass 1 remain unchanged. This is source preflight only. No browser, build, test, native, security, performance, measurement, GLM or nested-agent execution and no product/worktree/index mutation. No claim is made that this corrected draft has already passed in a browser.
