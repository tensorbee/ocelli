# F-270 formatter repair review, Codex pass 1

Date: 2026-11-16
Author: GLM through OpenCode
Reviewer: Codex root
Before tree: 6f60ffff606cda083409c4818cda7fd98f83aa71
After tree: b57657385a4f251750d98a8781eeaf3b9fa4e6d6

## Counts

1 defect, 0 smells, 0 nitpicks. The eight Rust-file repairs are clean. The provenance wording needs a bounded correction before the final source identity is used.

## D1: provenance inaccurately describes the formatter execution and proofs

PATCH-PROVENANCE says the fmt gate applied rustfmt. The gate is cargo fmt --all --check and changes no source. GLM applied the formatter after that check failed. State those actions separately. The paragraph also calls the retained per-file checks whitespace-only proofs, although GLM correctly reports that four files include trailing-comma canonicalization and reader import ordering. Call these formatter replay and comparison results, not eight successful whitespace-only proofs. Recompute the provenance document hash normally after correcting its text.

## Independent source and identity checks

Root independently replayed rustfmt on all eight preimages using the worker rustfmt.toml and an explicit edition2021 invocation. Each own exit is0 and every output is byte-identical to the repaired indexed file. Evidence: /private/tmp/S48-F270-root-format-replay.json. This proves the actual bounded formatter delta, including comma canonicalization and import sorting. The only other two changed paths are the provenance document and exact pin hashes. Root independently recomputed all22 current patched-file hashes and the provenance hash. No inventory, licence, allowlist, tolerance or budget changed.

The prior floor failed fmt with29 other floor gates passing and no corpus execution. The independent source review and earlier matrix/catalogue results retain their historical identities. The formatter replay establishes the narrow semantic bridge, but final verification must use the final staged tree. Rebuild the actual release timing executable before the quiet window. Re-execute the existing42-case three-column numerical check into a new output directory on the final source, preserving all old results. Do not rerun or overwrite the damage catalogue merely to change its historical label. A root-reviewed formatter bridge and the new matrix replay must be stated explicitly. Quiet AC12 and final feature profile remain open.
