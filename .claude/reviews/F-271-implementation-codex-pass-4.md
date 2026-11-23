# F-271 implementation review, Codex pass 4

**Reviewed**: final 17-path staged tree `ecbfb4858250eb66a81607d082787d3345abda24` in `/private/tmp/ocelli-s48-f271`, HEAD/base `bcb40b67de72f7682c7499105e0a81e369389726`, no unstaged tracked difference.

**Author / reviewer**: GLM authored the catalogue selector repair. The coordinator authored the approved probe amendment and supplied late prefix feedback. This independent Codex reviewer approved that design and reviewed earlier implementation trees, but did not author this implementation or its selector.

**Result**: **0 defects, 0 smells, 0 nitpicks**. Clean bounded implementation review. Final feature-profile verification, including the full guards gate on this exact tree, remains open with the coordinator.

## Exact change and identity

Read-only `git diff --cached --exit-code ecbfb4858250eb66a81607d082787d3345abda24` and `git diff --exit-code` succeed before and after review. The staged union contains 17 paths against base. Only two paths differ from clean pass-3 tree `d7e48e97f8277a0da58fac3f6f239dce0dea4164`:

- `.claude/plans/F-271-design.md`, SHA-256 `d280095de5cba7304ed1bfc45469cf7dc2247a9830a7e4d2a0613dbb138b2b18`, exactly the independently approved probe amendment.
- `scripts/guards/catalogue.py`, SHA-256 `282f9ade088fbb2855270278cd76020b2f08d54613d8a976bd165a014f7a88ba`, changing the selector predicate, its explanation and no-candidate message.

All original pixel implementation, instrument, test gate, CI step, fixture bytes, LLD and retained TSV bytes remain identical to their prior reviewed trees. There is no unexplained change. Earlier review reports and failed verification receipts remain intact.

## Own acceptance challenges

The actual selector `_a_gate_whose_arm_names_a_test_suite` now requires the extracted command to begin with `python3 -m unittest discover` or `python3 -B -m unittest discover`, using its anchored regular expression, and requires the separate ` -p ` pattern option. On actual worker runner and CI inputs it chooses the unsafe gate's real discovery command, not the named test gate's Cargo package option.

I challenged the actual catalogue selector function, not a detached copy of its predicate. With unchanged runner/workflow inventory and a controlled `_ci_arm_commands` provider returning the valid Cargo command `cargo test -p ocelli-pixel -- --skip 'python3 -m unittest discover'` before the test gate's real commands, the real final selector still chooses the genuine unsafe discovery command. Both the former bare option predicate and the intermediate substring predicate would qualify that misleading Cargo command. A separate provider control confirms the actual selector accepts the plain Python invocation spelling as well as the real `-B` spelling. The final body is not replaced for these adjacent input controls.

An initial end-to-end adjacent-input assertion expected the arm parser to preserve the quoted Cargo pattern. It strips that quoted text before returning extracted commands, so that assertion failed as a review setup assumption, not product rejection evidence. The corrected provider-boundary control above explicitly supplies the command to the actual selector and distinguishes that boundary from the existing parser's current extraction. Both logs are retained.

I then invoked the **same existing permanent probe** through the real guard harness three times. Only the selector function was temporarily reconstructed in process memory from its exact current source to restore the previous broad option predicate. No author worktree file was changed:

| State | Actual harness return | Observation |
|---|---|---|
| Final selector | 0 | `ci-floor.narrowed-arm-command` reaches its declared refusal, one unmutated control green |
| Original broad ` -p ` selector | 1 | Same probe reports HARNESS: expected status occurred, but `and nothing in` is absent and the multi-command test-gate refusal occurred instead |
| Exact final selector restored | 0 | Same probe again reaches the declared refusal, one unmutated control green |

The harness driver exits 0 after asserting all three actual statuses. Its source uses the real catalogue builder and harness, not a reproduction of their expected strings. This is a meaningful regression against the actual original failure. Independent `python3 scripts/ci_floor_check.py` on the final worker exits 0.

Receipts are `/private/tmp/F271-codex-pass4/probe-red-green.log`, `selector-adjacent-final.log`, the initial qualified `selector-adjacent.log`, and `ci.log`.

## Verified clean

The two-tree catalogue diff changes only `_a_gate_whose_arm_names_a_test_suite`. The wrong pattern `test_nothing_at_all.py`, permanent probe identity, declared refusal marker `and nothing in`, probe inventory, gate selection and production CI-floor checker are untouched. The existing narrowed-arm builder still reduces the selected real discovery arm and plants its intended zero-test pattern. The repair chooses the consumer input the probe has always claimed to exercise, rather than relaxing its expected result.

The anchored command-head test addresses the coordinator's additional Cargo-argument concern. It reads the normalized arm strings already supplied by the existing parser. The configured current discovery commands use exactly the supported plain or `-B` forms. Missing suitable discovery still raises an assertion rather than silently dropping the probe.

The approved plan addition matches the implemented ownership expansion and preserves the producer-tree snapshot guard. No pixel arithmetic, threshold, budget, source policy, CI event or gate failure condition changes. Passes 2 and 3 remain substantive clean reviews of the unchanged implementation and CI bytes, with their exact identities and own runtime evidence.

## Verification boundaries and handoff

The author's full guards exit 0 belongs to intermediate tree `13828663c27f3848f16b1dbbdf83db45b4371d9b`, before the anchored-prefix follow-up. It is prior evidence only. The author's latest focused checks correspond to this final tree, and this review independently reproduces the meaningful probe result. The two failed author predicate-control setup attempts are not semantic RED evidence and were not counted as such.

The coordinator reports that the protected oracle-tree mismatch disappears when its producer guard runs serially after the concurrent oracle writer finishes. That is separately attributable runtime evidence, not a source repair or this review's execution. No producer guard weakening occurred. Final sequential feature verification must still run on `ecbfb485...`, including the complete guards gate, before completion. An earlier full-gate receipt is not transferred to this tree.

No GPU, browser, oracle, corpus/data, prohibited project or restricted F-273 plan was opened by this review. No author product, plan, CI, index or source file was edited, staged, committed or pushed. Only isolated runtime controls, scratch logs and this canonical report were written. This clean bounded review does not certify remote GitHub execution, the final feature profile or sprint readiness.
