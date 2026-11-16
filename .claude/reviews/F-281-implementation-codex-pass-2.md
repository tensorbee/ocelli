# F-281 implementation independent review pass 2

Implementation author: Codex `/root/review_f279`. Independent reviewer: Codex `/root/review_f241_identity`. Date: 2026-11-15.

**0 defects, 0 smells, 0 nitpicks. Bounded checkpoint clean.** Both pass-1 defects are closed. This does not declare whole-story completion, approve an unreviewed integration tree, or substitute for root's final feature profile.

## Frozen scope

Worker `/private/tmp/ocelli-s48-f281`, base `c2a3f2d1d08d761e44134c2e01eee22fa878b7c0`, staged fourteen-path tree `4dd6f5b9279be55f8dc4c991565eb30c741625fc`. Prior independently reviewed tree is `170790a77060ccac9714f727f68f4c0f3d5cf778`. The approved complete plan is unchanged, SHA256 `b2c5590637a72cc9a4d5aa0de6fde42001665310e21bf00c4a73389e19d7bfa3`.

I reviewed the complete repair delta, current source and test callers, latest progress/AC handoff, prior findings, and the repaired RED/GREEN/build/gate logs. Only four paths differ from pass 1: shell remap helper, scanner and their two permanent test files. Budgets, history, catalogue/probe policy, cold release and stage implementation are unchanged. Cached comparison against the frozen tree and unstaged tracked comparison each returned actual exit 0, including after my checks. All fourteen source hashes are retained in the evidence directory. No author source, index, artifact output or canonical record was modified.

## Finding closure and consistency

D1 is closed. The scanner retains `configured_home = home.absolute()` in addition to the resolved physical home. Default cargo home now derives from the configured namespace, with both configured and resolved cargo spellings retained. Existing matcher behavior is unchanged. An independently replayed symlink-home fixture now refuses the exact logical home prefix that passed previously. Permanent controls exercise logical and physical spellings through the direct scanner and actual main accept orchestration, preserving the copied budget on refusal. The actual stage.mjs scratch subprocess likewise refuses both spellings before replacing the existing dist marker. Clean remapped paths and longer-name controls still succeed.

D2 is closed. Every computed remap source is resolved solely for validation. Both its original literal spelling and resolved identity are compared with `/` and each replacement namespace before the wasm-pack caller runs. Arguments retain the literal namespace and existing ordering. I independently reproduced the corrected Darwin inputs: CARGO_HOME `/private/tmp/../..`, CARGO_HOME `/private/tmp/../../cargo`, and HOME `/private/tmp/../..` all resolve as recorded, exit 1 and never call the inert build tool. The raw root control also refuses. Permanent tests additionally cover a symlink resolving to a replacement, resolved HOME `/checkout`, a safe cargo symlink retaining its literal remap argument, and a new nonexistent cargo directory succeeding. The existing three target-specific callers, generic rustflags precedence refusals and native route are preserved.

These changes do not weaken publication ordering or record atomicity. Stage still scans after both builds and before dist deletion/copy. Cold release still scans before hashing and supplies the cold checkout PWD. Accept writes remain gated by all preceding problems. Normal size mode continues collecting the size/licence diagnostics alongside path refusals. Required and optional package discovery, all-file scanning, unavailable-rustc behavior, binary packed-string right boundaries and generic registry/toolchain markers remain covered by the source and current controls.

The approved literal-text policy remains a limit, rather than a new defect. My controls still refuse raw literal text and accept ordinary percent-escaped and JSON slash-escaped text spellings. No encoded-form coverage, general decoder, additional policy or security-suite claim is made. This is consistent with the approved reuse of `_spells_root` and root's explicit pass-1 scope ruling.

## Own execution and actual artifacts

Own evidence is under `/private/tmp/S48-F281-independent-pass2-evidence`.

| Own operation | Actual result |
| --- | --- |
| `python3 scripts/tests/test_pin_and_size_check.py WasmPaths WasmRemapShell` | exit 0, 16 tests |
| `python3 scripts/tests/test_release_wasm.py` | exit 0, 15 tests |
| `controls.py`, isolated raw/encoded/alias and real-shell inert controls | exit 0, all expected observations asserted |
| `artifact-audit.py`, actual outputs/source/history/decode-record checks | exit 0 |
| Final frozen cached and unstaged comparisons | exit 0 each |

The pure test executions used PYTHONDONTWRITEBYTECODE and reviewer-owned PATH stubs that prevent real cargo, rustc or wasm-pack execution. Shell fixtures install their own inert tools ahead of those stubs. A first full 41-test pin invocation exited 1 because the unrelated package-licence orchestration test reaches a real dependency-graph check and the deliberate cargo stub returned 91 for cargo tree. Its exact failure and output are retained in `pin-tests.log` and `test-results.json`. That restricted-run setup is not a product regression, and I do not claim the full pin suite passed independently. The affected sixteen tests pass separately. The author full 41-test result remains author evidence.

All eighteen files in the actual two discovered package outputs have the same sizes and SHA256 hashes as my pass-1 artifact proof, and all independently checked raw known-prefix counts remain zero. The actual scanner over those files returns no problems. This own scan deliberately omits optional rustc metadata, while the author's actual final scan includes the available sysroot.

| Actual module | Bytes | SHA256 |
| --- | ---: | --- |
| Render | 2207285 | `a2d8329f6be0c5d5faf11152e0736d6c803a4d3f94e4302588649a987ff3b0ff` |
| Decode | 16318 | `7bc0da3a80151ba92e162f0bca1572e21bf9f74e775b0addc7b084fb748e2df3` |

The unchanged history remains arithmetically correct: 60629 accumulated growth minus 4540 same-base remap bytes equals 56089 total delta from 2151196. F-050 history is preserved under previous, tolerance stays 0.05 and decode budget is byte-identical to base. The named range still has 128 touching commits. No budget rewrite was needed after these repairs.

## Source identities and evidence bounds

| Repaired path | SHA256 |
| --- | --- |
| `bin/ocelli.sh` | `34dbaa4c39be539e7aad87e557ee5217c51800a9789f5c21a8103588140ce30d` |
| `scripts/pin_and_size_check.py` | `c021fa2691960d93d8b0808c0f131517a5d8ae440a1b9ed181b2009e2bc04ae2` |
| `scripts/tests/test_pin_and_size_check.py` | `d3d2501a123bff8448172ea11cd814fcf1728851f0229eea76ee58d2a67020b4` |
| `scripts/tests/test_release_wasm.py` | `1614d3f37e982dcc399cbd164e0e4a8374cb1d687699b98e7267d0a53a2a0a83` |

I inspected author semantic old-source failures, including the corrected stage control with one actual acceptance assertion failure rather than a fixture error. Earlier marker-reset and temporary-HOME/rustc setup mistakes remain identified as setup history. The inspected repaired full pin/release results, real render/decode rebuilds, panic/wasm gates, scan and guards/prose gates are author evidence. Their log hashes and relevant tails are retained in `author-logs.json`. No independent rebuild or named full gate is claimed here. Prior native cold-build evidence remains applicable to the unchanged native route.

F-241's actual video build arm and release-artifact remap proof remain pending foreign integration, distinct from synthetic optional-pkg-video controls. F-277's additive benchmark registration must be preserved on integration. Root owns full readiness, final feature verification and completion records. No actual compiler, GPU, browser, timing, GLM, nested agent, external/security probe, commit, push or canonical edit occurred during this review.
