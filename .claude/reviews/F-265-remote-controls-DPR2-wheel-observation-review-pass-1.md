# F265 DPR2 wheel observation review, pass 1

Result: **No DPR scaling correction justified by installed driver source. Actual DOM input evidence required before attribution.**

Read failing receipt `/private/tmp/S48-ef8-interactive-browser/remote-controls-DPR2.log`: waitRemoteView times out at the Ctrl-wheel expected-view condition. It does not contain actual delivered DOM wheel deltas, target or outgoing view and therefore does not distinguish input delivery, application eligibility, arithmetic or reply ownership.

## Installed primary driver

The page harness loadPlaywright resolves from tools/bench/package.json. The composition worktree's tools/bench/node_modules links to the canonical install. That package pins Playwright exactly1.62.1, and installed playwright-core/package.json also reports1.62.1. Its browser manifest lists Chromium151.0.7922.34, revision1234. The installed bundled primary source is tools/bench/node_modules/playwright-core/lib/coreBundle.js, SHA-256 `9393fa79e1c67c74edc26b610d65a4f7ed73d345a762465cc88340a33a2454ac`.

Client wheel at60719 forwards deltaX/deltaY to the channel. Server dispatcher53421 passes those scalars to apiWheel. apiWheel21048 forwards current cursor/buttons/modifiers and those unchanged deltas to the raw implementation. Chromium raw wheel35667 sends Input.dispatchMouseEvent with type mouseWheel, current x/y/modifiers and unchanged deltaX/deltaY. No deviceScaleFactor multiplication or division occurs in this path.

The [official Playwright Mouse contract](https://playwright.dev/docs/api/class-mouse) describes main-frame CSS coordinates and wheel amounts in pixels. The [official CDP Input.dispatchMouseEvent contract](https://chromedevtools.github.io/devtools-protocol/tot/Input/#method-dispatchMouseEvent) explicitly defines wheel deltaX and deltaY in CSS pixels. These primary sources do not support assuming protocol400 produces DOM200 at DPR2. They cannot rule out an actual installed Chromium emulation defect, which must be demonstrated separately.

## Application and discriminator

The approved page wheel formula consumes delivered DOM deltaY directly as `2 ** (-deltaY/400)`, without DPR. DPR applies once to pointer CSS-to-device mapping through actual native extent and canvas rectangle. Input scale compensation must never be added to application wheel math to satisfy this browser fixture.

Record actual wheel deltaY/deltaMode/ctrlKey, client point, target and default prevention, together with current canvas rectangle, current owner eligibility and current last view/ACK. Delivered DOM400 with Ctrl must preserve amplitude1 and change initial1.002 span to2.004, centre start to-.501. Delivered DOM200 would produce a different mathematically valid view under the approved formula, isolating an input-generation discrepancy. No delivered event, wrong target, changed CSS bound or inactive source instead points to routing/eligibility. Correct outgoing view but missing accepted ACK indicates ownership or worker handling rather than input scaling.

If an observed engine discrepancy proves protocol400 delivers DOM200 at DPR2, a narrowly documented test-driver correction can target actual DOM400 and assert that delivered value explicitly. Do not silently multiply input by DPR based only on the timeout. Retain exact expected view and eventual pixel golds. Check no default browser zoom changed viewport/DPR or canvas eligibility around the wheel action. Existing first-frame draw readiness alone does not establish later input delivery.

No product/index changes or runtime, tests, builds, native/browser/GLM execution, security checks, measurements or nested agents. This review reads installed source, official primary documentation and existing logs. It neither establishes a product bug nor approves an unobserved driver correction. Root's pending actual DOM diagnostic remains decisive.
