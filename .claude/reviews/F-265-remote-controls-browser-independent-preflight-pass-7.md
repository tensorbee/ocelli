# F265 DOM wheel fixture correction source preflight, pass 7

Result: **0 defects, 0 smells, 0 nitpicks. Empirically bounded driver correction approved for this harness.**

Reviewed `/private/tmp/F265-remote-controls-DOM-wheel-draft.mjs`, SHA-256 `cf77742294f4aed6483d9f58b18f3725b8e7ec2ec1711bb5960d71ca55696f27`, against accepted visible-caliper draft `73c4577afdec517f977c7ee9cd68016ddfaed687f6c201b1258d5f4e56475373`. Read root's diagnostic log and results under `/private/tmp/F265-controls-DPR2-wheel-diagnostic/`.

The prior source-only report correctly declined to infer a driver scaling correction from a timeout. New actual evidence now discriminates the path: protocol400 at DPR2 delivers DOM deltaY200, deltaMode0, Ctrl true. Native view becomes span1.4170419894978412 and start-.2075209947489206, exactly the approved raw200 wheel response from initial span1.002 at its centre. Bound CSS668x609, native1336x1218, current rectangle and browser DPR2 agree. This isolates the observed mismatch to generated input rather than application DPR arithmetic.

The narrow draft adds passive observation at window capture without modifying the event and sends400*dpr through the pinned browser driver. It explicitly requires the resulting actual DOM event to equal deltaY400, mode0 and Ctrl true BEFORE waiting for unchanged span2.004/start-.501/amplitude1. Consequently a future engine correction fails at the input-contract assertion instead of silently changing the gesture or accepting a new gold. DPR1 retains protocol400. No application wheel formula, coordinate mapping or product source changes.

The exact diff only adds the DOM observation, documented empirically pinned input correction and assertion. All pointer, pixel, source, native calibration, pan and visible current caliper checks remain unchanged. The fixture's intent is DOM400 at both DPRs, and that intent is now independently observed rather than assumed from the driver argument. The original timeout and raw200 diagnostic must remain preserved.

Read-only source and existing-receipt review only. No runtime/tests, builds, native/browser/GLM execution, product/index changes, measurements or nested agents. The corrected actual browser execution remains required. This approval is specific to the observed pinned engine fixture behavior, not a general rule that wheel deltas must be scaled by DPR.
