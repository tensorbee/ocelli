# F-271 CI amendment review, Codex pass 1

Reviewed 2026-11-15. Plan-only review of the new lead amendment under Verification and evidence reuse in canonical `.claude/plans/F-271-design.md`, SHA-256 `8c7f611627a995189c869ee0b6b3a637986b488af408f2e731bd15639687d356`.

**Result: 0 defects, 0 smells, 0 nitpicks. Approvable design amendment.** No implementation or new staged union is approved by this report.

The amendment addresses an actual integration omission. The F-271 worker test arm in reviewed tree `efb1360bb8b80396e4243b987e01c751593a2b04` chains workspace tests, featured clippy, featured pixel tests and featured example tests with `&&`. The current Rust CI job still invokes only `cargo test --workspace`. Its existing unconditional position after toolchain setup is reachable on the automatic push and pull-request events. Replacing that invocation with `bin/ocelli.sh gate test` reaches the full chain in the intended order and preserves failure propagation.

The current `scripts/ci_floor_check.py` explicitly requires a gate-name invocation for a multi-command floor arm. Its `name_required` predicate checks either unextractable statements or more than one extracted command. This is stronger than merely finding the new commands elsewhere in CI. Therefore the proposed gate-name step is consistent with the actual guard contract and does not waive or weaken a gate. The test arm remains CPU-only and does not run the host-tool measurement. Existing Rust setup supplies the same toolchain and components as the direct workspace invocation.

I independently tested the proposed edit in `/private/tmp/F271-codex-ci-amendment`, using the actual unchanged CI-floor checker module with its input paths redirected to isolated copies. The runner bytes were copied from the frozen F-271 worker and the workflow from canonical current CI. Actual checker returns were baseline 1, proposed replacement 0, restoration of the direct command 1. The harness itself exits 0 after asserting those statuses. Receipts are `baseline.log`, `amended.log` and `removed.log` in that directory. This is a plan feasibility and regression check, not execution of GitHub Actions or the full test gate.

The assignment's floor receipt reports CI and guards failures on the earlier tree. I read its concrete multi-command test-gate refusal. I did not rerun or independently claim its whole floor count. The planned unmutated guard control, permanent regression mutation and final feature verification still belong to the implemented new staged union.

Adding `.github/workflows/ci.yml` to the story write set is the necessary scope change. The amendment preserves the original reviewed tree's evidence as historical and explicitly requires independent review and verification of the new union. No gate list, exclusion, arithmetic, budget or tolerance changes are authorized. GLM may implement this narrow wiring repair, then submit the complete final union for implementation pass 3.

No product, CI workflow, plan, index, commit or publication was changed by this reviewer. Only independent scratch inputs and this canonical report were written.
