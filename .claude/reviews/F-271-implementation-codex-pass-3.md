# F-271 implementation review, Codex pass 3

**Reviewed**: final 16-path staged tree `d7e48e97f8277a0da58fac3f6f239dce0dea4164` in `/private/tmp/ocelli-s48-f271`, HEAD/base `bcb40b67de72f7682c7499105e0a81e369389726`, no unstaged tracked changes.

**Author / reviewer**: GLM authored the CI repair and original implementation. The coordinator authored the small CI design amendment. This independent Codex reviewer approved that amendment and reviewed the implementation in passes 1 and 2, but authored neither product repair nor CI implementation. The coordinator's verification is separately attributable.

**Result**: **0 defects, 0 smells, 0 nitpicks**. Clean bounded implementation review of the final union. Feature verification and completion remain separate.

## Identity and scope

Successful read-only `git diff --cached --exit-code d7e48e97f8277a0da58fac3f6f239dce0dea4164` and `git diff --exit-code`, before and after review, establish the supplied tree and absence of unstaged tracked material. There are 16 staged paths against base.

The exact delta from clean pass-2 tree `efb1360bb8b80396e4243b987e01c751593a2b04` is:

- `.claude/plans/F-271-design.md`, SHA-256 `8c7f611627a995189c869ee0b6b3a637986b488af408f2e731bd15639687d356`, exactly the independently reviewed CI amendment.
- `.github/workflows/ci.yml`, SHA-256 `014950ee8902365c2f267b33848614d58071fa236fef76dd7d182f91ef22d0dd`, replacing the Rust job's direct workspace-test step with `bin/ocelli.sh gate test` and adding its explanatory comment.

The original 14 implementation paths, including the product provider, instrument, fixture bytes, permanent controls, retained TSV, generator, manifests, LLD and expanded test arm, are byte-identical to pass 2. Its substantive review and own execution receipts remain evidence about those unchanged bytes. No unexplained change exists in the final union. The retained TSV therefore remains SHA-256 `af467fe75b25b890f364efd3b8c2ed3c18ac6d87e21ccae2a2f924ec1c9d6db3` without a new measurement claim.

## Acceptance challenged and own evidence

| Check | Input and ownership | Own result |
|---|---|---|
| `python3 scripts/ci_floor_check.py` | Actual final worker runner and workflow | Exit 0, every floor gate covered on push and pull request. Receipt `/private/tmp/F271-codex-pass3-ci.log` |
| Actual same checker with isolated current workflow, old direct command restored, then final workflow restored | Exact final runner copied into `/private/tmp/F271-codex-ci-pass3`, only checker input paths redirected | Actual checker returns 0, 1, 0. Harness exits 0 after asserting those statuses. The old-command refusal names missing gate-name invocation for the multi-command test arm |
| `python3 scripts/guard_probe.py --only ci-floor.missing-step` | Existing permanent catalogue probe over a real tracked-path sandbox | Exit 0, one unmutated control green and one refusal probe red for its declared reason. Receipt `/private/tmp/F271-codex-pass3-guard.log` |
| Exact tree and two-tree comparisons | Full 16-path staged union, clean pass-2 tree | Exit 0 for identity checks. Only the two paths above differ |

The isolated removal leaves the new explanatory comment naming the gate intact. Its checker failure therefore also confirms that prose naming the gate cannot substitute for the executable invocation. No author worktree bytes were mutated in these controls.

I examined the existing guard harness source rather than treating its success as an unspecified acceptance claim. `scripts/guards/sandbox.py` copies working content only for `git ls-files` paths, stages that owned sandbox and establishes its base. Because the author worktree has no unstaged tracked difference, those copied inputs correspond to the reviewed index. The existing missing-step probe deletes its declared executable CI step and requires the real checker refusal. It is a general guard recovery control, while the independent isolated test above specifically removes the new F-271 test-gate invocation. Neither copies ignored patient data.

## Verified clean

The CI edit occupies the same unconditional Rust-job position after checkout, pinned Rust toolchain with clippy/rustfmt and wasm target, cache, and Python setup. No existing job, event, step condition or setup changes. The runner is executable Bash with `set -euo pipefail` and changes directory to the repository root. Its test arm still runs workspace tests followed by featured clippy, featured pixel tests and featured example tests joined with `&&`. The named invocation uses the existing Linux CI runner path and preserves the arm's ordering and failure propagation. It does not run the external ICC measurement or add GPU/browser work.

The CI-floor checker requires a gate-name invocation for multi-command arms. The repair satisfies that requirement instead of changing it. Floor membership, gate implementations, comparison tolerances, budgets and refusal conditions are unchanged. The new comment accurately describes the four-command arm as workspace tests plus three featured invocations. The plan write-set addition is exactly the already reviewed amendment and its verification requirement.

All five implementation defects and the nitpick closed in pass 2 remain closed because the relevant bytes are unchanged. That report preserves the real-tool maximum and nonfinite refusal tests, isolated presence-only mutation, fresh normal/recovered table identity, default and featured pixel suites, correct generated feature-off/on pages and fixture generation. Repeating the unchanged measurements is not necessary to assess this two-path wiring repair.

## Prior receipts and limitations

The coordinator's earlier feature floor failure on the pass-2 tree is preserved as a real failure: CI coverage and then the guard harness's unmutated CI control refused. It is not a waiver. GLM reports its own 1 to 0 checker repair sequence, removal to 1 and restore to 0, and the existing probe recovery. My own independent checks above reproduce the substantive result.

The coordinator is running the final full feature profile and equipped checks separately. This report does not adopt pending logs as my own executions or claim remote GitHub Actions execution. No GPU, browser, oracle, corpus/data, prohibited source or restricted F-273 plan was opened. No product, CI, plan or index bytes were edited, staged, committed or pushed by this review. Only isolated checker inputs and this canonical report were written.

Final integration feature-profile evidence, release and wasm budgets, viewer/browser, oracle and corpus outcomes remain coordinator obligations before completion. Any change to the final reviewed union requires the corresponding review and verification identity to be refreshed.
