# F-132, worker-local GPU inference, review passes 2 and 3

Codex implemented the change against `75e483d9). The independent review
agent checked the Rust lease, worker entry point, ONNX binding and synthetic
browser observer without editing them.

Pass 2 closed the tier admission, true device ownership and request snapshot
findings. It reported one remaining observer defect. An empty unknown
message could pass the key check and numeric comparisons could coerce
nonnumeric dispatch counters. Pass 3 verified that unknown messages refuse
and counters must be safe positive integers. It found zero defects, smells
or nitpicks.

The final browser probe SHA-256 is
`906f3709b0920235bd4007198ed56eff755c1318ad78fbd1d40995e66ac41e18`.
The independent reviewer ran Node controls against the actual predicates
for null, empty and unknown messages, nested handle values and invalid
counters. Syntax and diff checks exited zero. The reviewer did not run
Cargo, Chrome or a GPU test.

The author exercised Chrome 159.0.8154.113 with WebGPU, WebGL2 and CPU worker
configurations. The WebGPU proof observed six dispatches on the bound
renderer, no runtime-created device, both numerical vectors, the occupied
destination refusal and a successful retry on a new physical device.
The tightened observer also refused a synthetic unexpected empty message.

## Pass 4, volume ABI declaration

The first staged feature run passed 29 gates and failed the WASM gate
because the exact volume ABI declaration did not name the two tensor
functions. The volume build was 3,734,143 bytes against its existing
4,583,005-byte ceiling. The remediation names both functions and adds a
test that removes each in turn. Product sources did not change.

The independent reviewer found zero defects, smells or nitpicks. Four
focused Python checks and both staged and unstaged diff checks passed.
The author also ran all 127 pin and size tests and checked the built
packages against their existing budgets. The final staged tree requires
fresh aggregate verification.
