# F-265 shared helper repair independent review, pass3

Frozen full tree `057da5035cabc983a61311ecda8adc7c4dc616c6` over `91e17216dd30b93a282a85907f60a2dd67655766`, worktree `/private/tmp/ocelli-s48-f265-glm`. Read-only immutable delta/source and author handoff, against prior pass2 and the independently reviewed fifth boundary control. No execution, probes, tests, builds, browser, measurements, security checks or subagents by this reviewer.

**0 defects, 0 smaller issues, 0 nitpicks** in this bounded shared-helper slice. Carried D2 closes. Earlier default-span D1 remains closed. Rendering, readout/caliper, producers, serving/public API, browser and whole F265 remain open.

The adaptive branch now computes startingPx once and tests finite positive before entering the while loop. Thus the reviewed finite-large-scale counterexample returnsnull/null before Infinity can skip the loop and escape as the minor. The finite check is on the actual100-unit pixel product, not merely the earlier effective pxPerUnit. Corrected comments explain that finite effective scale does not guarantee a representable product.

Every adaptive minor reaching the loop is finite positive. Repeated doubling keeps that invariant until either it reaches the unchanged8px floor or the explicit overflow guard returnsnull/null. The final major is independently finite-checked. A finite valid minor remains available if only its fivefold major overflows. The exact subnormal positive11.71875/58.59375 is preserved, since its starting value is representable and positive and no amplitude/iteration cap was added. The voltage path independently checks final100/500uV pitches and is unchanged. No grid constants or thresholds change.

The only two-file delta adds this guard, explanatory comments and one permanent test equivalent to the independently reviewed fifth control. It also checks a subsequent ordinary12/60 voltage grid, which is an honest stateless-call recovery control. Prior thirteen normal helper golds, four boundary controls, parser and stable difference-first default span are unchanged. The tiny-scale positive still rejects a unit-step accumulator or arbitrary iteration bound. No tolerance, grouping, calibration, sample copying or view policy changes.

Author handoff reports intended semantic RED of the new control (one fail,50 pass), then51 passing permanent tests, lint and typecheck. Root's direct permanent suite, thirteen normal golds and five independent boundaries were running at assignment. These are separately attributed execution receipts, not reviewer-run tests. The earlier missing-helper-export failures remain setup-only, while the independent fifth control's prior Infinity mismatch is meaningful semantic failure evidence.

Immutable SHA256 values:

- waveform.ts: `c0245a6de86e512f972f5ce89548b4bee226e8ac9a2e09a73ebfd8f04deb49d6`.
- waveform.test.ts: `5bc2c1e3ef5b7fb0d9f1249a5a3f0ef518bf78bec1da3c03cb65fa8036abb441`.

The newly recorded readout interface clarification is not implemented by this helper repair. This disposition supplies source review only for the finite helpers and does not close later sample/lane/canvas or lifecycle acceptance.
