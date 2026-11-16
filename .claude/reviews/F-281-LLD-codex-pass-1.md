# F-281 LLD/source union independent review pass 1

Date: 2026-11-15. Author: Codex `/root/review_f279`. Independent reviewer: Codex `/root/review_f241_identity`.

**0 defects, 0 smells, 0 nitpicks. Bounded LLD/source union clean.** This review closes the documentation checkpoint, not the remaining root feature profile or integration work.

## Exact identity

Worker `/private/tmp/ocelli-s48-f281`, candidate staged tree `0c5015b976dede588eded1c26ebf4e509191f2d0`, implementation base `c2a3f2d1d08d761e44134c2e01eee22fa878b7c0`. Compared with independently clean source tree `4dd6f5b9279be55f8dc4c991565eb30c741625fc`.

Own git/tree/blob/hash checks prove that the only delta is `docs/lld/build-targets.md`, `docs/lld/guards.md` and `docs/lld/README.md`. All fourteen source/script/adapter/budget blobs from the reviewed implementation are identical. The complete approved plan remains SHA256 `b2c5590637a72cc9a4d5aa0de6fde42001665310e21bf00c4a73389e19d7bfa3`. Cached comparison with the candidate and unstaged tracked comparison each exit 0. The union has seventeen owned paths.

Documentation SHA256:

| Path | SHA256 |
| --- | --- |
| `docs/lld/README.md` | `e34b9a56f0ded575881cc8292ff77c21e5d8de157de0274e3ae6da6a91b7dda1` |
| `docs/lld/build-targets.md` | `56daa96c168b83b0a9494db3a8f572a5bca47bd5127305a77ea25d307e3f5338` |
| `docs/lld/guards.md` | `eb48db2f6c99ffbd0f50721c17f0ef398bf75980ee8d2bf89032f19d0de7bbe7` |

Own reproducible identity proof, including all fourteen unchanged source SHA256 values, is `/private/tmp/S48-F281-LLD-independent-evidence/identity-proof.json`, SHA256 `ebb371b7ba88610cc2c4f0dadc7a2ff4b843d895eb01dc41f7cd3c0b1d0f5ee2`. It independently matches `/private/tmp/F281-LLD-source-identity.json` rather than assuming that supplied proof is correct.

## Documentation assessment

The changes cover the approved plan's LLD impact: target-specific remap array and ordering, the three current wasm-pack callers, actual package discovery and scan, publication boundaries, replacement of the stale registry-path statement, guard probes and contributor index. Current shell source has exactly the documented wasm, wasm-decode and panic callers. Native remaps are not introduced. Generic flags refuse even when empty, target/build-scoped flags remain allowed, and spaces retain their argument boundaries.

The repaired logical/physical identity behavior is accurately described. Scanner source retains configured absolute HOME and resolved HOME, default cargo derives from the configured namespace, and cargo scanning retains both identities. The shell validates literal and resolved source identities against root/replacement namespaces while preserving literal remap arguments. The documentation does not claim that safe logical aliases are rewritten to physical namespaces or that a nonexistent cargo home is invalid.

Required pkg and pkg-decode outputs are distinct from discovered optional outputs. Conditional AC3 is correctly described: synthetic present/absent pkg-video behavior is established, while F-241's actual fourth build arm must adopt the helper and provide its own actual release scan and retained video-record proof when integrated. No foreign video implementation or artifact is represented as landed here, and the separate lazy module decision stays in force.

Literal text matching and binary matching are distinguished correctly. Text reuses the approved boundary matcher. WASM packed strings omit the left delimiter requirement while preserving the right name boundary. Percent-encoded and JSON-escaped text are explicitly outside this policy, and no claim to eliminate all absolute paths is made. The new zero-toolchain claim is confined to scan-only and its own level-1 probe, after Python starts. The catalogue snippet indeed removes tool lookup from PATH before invoking the direct scanner and the healthy result names sysroot omission. Older pin/vendor checks are expressly excluded from that claim.

The publication descriptions match current source: stage scans after both builds and before touching dist, cold release supplies its checkout PWD to builds and scan and scans before hashing, and release preflight retains redistribution before the separate scan. Accept refuses a reported leak before record rewrite, while normal size checking retains combined diagnostics. The guards description correctly attributes old semantic failure and repaired success to actual fixture controls and retains the inert-tool scope of shell probes.

The new current baseline and growth statements match the existing reviewed record: 2207285 bytes, unchanged 0.05 tolerance, integer ceiling 2317649, decode 16318 under its untouched 16455 record. Exact arithmetic is 2211825 minus 2151196 equals 60629, then minus the same-base remap reduction of 4540 equals net growth 56089. Previous F-050/F-039 history is retained. Per-commit byte attribution is not invented. Older measurements remain dated historical observations rather than current baseline claims. Cold-start/A4 acceptance stays open.

Both touched document headers include F-281 and date 2026-11-15. The README rows have the same contributor sets as their headers. Adding F-204 to the build-targets row repairs its pre-existing omission and agrees with the unchanged existing header contributor.

## Execution and limits

Own operations were lightweight read-only git comparisons, source/document reads and Python hash/arithmetic assertions. The identity/audit command returned actual exit 0. No compiler, artifact build, measurement, test suite, GPU, browser, network, GLM, security probe, nested agent, commit, push, source/index mutation or canonical edit occurred. No additional build is needed for this three-file documentation delta. The prior independently checked artifact identities and pure checks remain prior evidence on unchanged material, not newly executed claims.

Retained actual artifact identities from implementation pass 2 are render 2207285 bytes SHA256 `a2d8329f6be0c5d5faf11152e0736d6c803a4d3f94e4302588649a987ff3b0ff`, and decode 16318 bytes SHA256 `7bc0da3a80151ba92e162f0bca1572e21bf9f74e775b0addc7b084fb748e2df3`. The current LLD accurately reports the reviewed rebuilt artifacts. Author prose-gate success is author evidence, not a new reviewer gate.

Root retains the final feature profile and completion decision. F-241 actual video remap/artifact proof and preservation of F-277 additive benchmark registration remain integration obligations. These explicit conditionals do not make the present bounded documentation incorrect and are not waived by this clean result.
