# F-265 draw-storage component review, pass 2

**Reviewed**: staged tree `127c50adec00b36c396ebf6c025d25b4da0436e1`, repair over `164d2a6e3343ecc1c175878c9adebeb42f278e88`.
**Author / reviewer**: GLM authored the source, tests and repair. Codex root independently reviewed these changes. Earlier root contract and diagnostic preparation had separate independent preflight.
**Result**: 0 defects, 0 smells, 0 nitpicks within this prerequisite component.

## Acceptance challenged

All five prior findings close. The inventory now distinguishes implemented readout/caliper code from missing viewer routes. Missing style fields use defaults and only invalid supplied values take the planned no-touch draw disposition. Test comments distinguish output identity from allocation inspection. The adaptive refusal arm is reseeded with non-null stale fields. The new handoff labels each actual blob/hash by its explicit path, while the failed handoff remains byte-identical to its durable copy.

## Evidence

- Executed now on this exact tree: `/private/tmp/F265-root-draw-storage-repair-checks/results.json`, 71 module cases, scoped lint and types own0, source hashes stable.
- Executed now: `independent-storage-green/results.json` under that directory, the same 21 independent storage/normal/boundary controls own0.
- Executed now: `/private/tmp/F265-root-adaptive-storage-repair-mutation/results.json`. The same bad adaptive-reset implementation that previously passed every author case now fails one permanent case on stale30/40, with70 passing. The independent cross-helper composition also fails on stale major20. Both failures are value assertions, not loading, syntax or undefined-output errors. Product source was untouched.
- Prior original-source composition and wrong-index/restoration receipts remain attributed to164d, not relabelled as current-tree executions. This repair changes comments and the permanent test seed, with no helper-body change.
- Read now: actual127c staged blobs and SHA-256 values match the corrected repair handoff. Original failed handoff hash matches its preserved copy.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

Caller-owned extrema/grid storage, explicit optional style defaults, legacy geometry/readout/caliper behavior and the shared meaningful grid emitter remain unchanged from the bounded behavior inspected in pass1. Supplied-result branches contain scalar writes and return the supplied reference. This is source-level construction inspection, not measured heap evidence. The new permanent adaptive test rejects the demonstrated wrong implementation. Only the two assigned files change, without tolerance, entrypoint, serving, native, worker or gate changes.

## Limitations and handoff

This closes only the draw-storage prerequisite review. Preparation, traces, labels/grids, decimation, native wire production and local/remote viewer integration remain implementation obligations. Browser and full feature acceptance remain open. No GPU, browser, allocation/RSS/timing, security, CSP or probe acquisition ran. No completion, integration or merge is claimed. GLM is now stopped by the operator until2026-11-19 04:00 Europe/London. Codex continues the authorized implementation.
