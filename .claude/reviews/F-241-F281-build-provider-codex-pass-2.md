# F-241 and F-281 build-provider review pass2

Disposition: clean bounded source repair. Counts: 0 defects, 0 smaller issues,
0 nitpicks. Both pass1 findings close. No artifact size approval, production
acceptance or permission to re-baseline is inferred.

Pinned staged treea5b92d40a6d7667ad869068b165e71dbe77335c2,
HEAD091c85ad86d4faa1a208f84feda3651bb804b278. Compared the complete five-path
repair delta from reviewed10dc3db1d618978fa5cda3196b36b716750191bc. At final
hashing every repaired working/index blob matched its a5b tree bytes. No
staged delta from a5b or unstaged source delta observed.

D1 closes. main now runs the single path scan whenever accept-video,
with-size or accept-size is requested, before accept_video_budget. A path
failure skips the video write for accept-video alone and combined with-size.
The retained scan-only early return still precedes vendor/pin and budget
write paths. Clean explicit render accept still judges both independent
decode and video records. Existing build, matcher and graph contracts are
unchanged by this five-path repair.

Source tests include leaking video acceptance with unchanged video/render
budgets, clean isolated measured video acceptance, and combined video+size
leak refusal with byte-identical budgets. Their fixture records now originate
in setUp rather than being rewritten by the main helper before every call,
so the unchanged-budget witness does not mask the write being tested. These
are source-reviewed tests, not this reviewer's executed test results.

D2 closes. The publication-order assertion is unconditional again. The actual
canonical release command now requires redistribution validation followed by
scan-wasm-paths, so absence cannot satisfy the test. Both generated adapters
carry the exact new canonical command SHA256. A missing-step string control
is present, although that control alone is not evidence of an executed
checker-code mutant. The unconditional actual-command assertion preserves
the meaningful mandatory contract. No generated adapter was edited here.

Only the five repair paths changed from10dc: pin checker, tests, canonical
release command and its two adapters. Rust/Cargo/bin/shader build inputs are
therefore identical by tree comparison. Prior raw artifacts are explicitly
bridged from10dc rather than described as rebuilt at a5b. This source review
did not rehash or rebuild those modules. Root's reported video2943774 still
exceeds unchanged2426458 ceiling. That failure remains open for a separately
reviewed size ruling, with no baseline approval in this review. Root owns
actual checks and final acceptance.

No tests/probes/builds, browser/GPU, timing/RSS/HWM, production accept flag,
corpus payload read, source/index edit or security check ran. Own commands
only read diff/source and calculate identities. Only this temporary report
was written. Pass1's bounded preserved-provider conclusions carry forward.

Five repaired source SHA256 values:

- scripts/pin_and_size_check.py: fbe24f97d85ca2b88cca92b7212ccbd1fe0c3e91004116d54ea0918131f8b870
- scripts/tests/test_pin_and_size_check.py: 6bdbcedb93661bec14ac8a685745f7f357c60f7e2a26b61ddccb289df751944b
- .claude/commands/release.md: e3573d0f756196dadc63cb0d60faae3db566dd0d29d3c24c30a8e3a8c6394361
- .agents/skills/release/SKILL.md: 71ea3defb85f6a5569f617f33e6e604997d2ff093414b2052ca0516a53511b92
- .opencode/commands/release.md: 7e836ce62c850df74f3ed3cea741d2db545ab8709327f3a30df44bf9745581a0

## Root concurrence and actual checks

Root Codex accepts the bounded reconciliation after independent source review and own execution. The 46-test checker suite, skills sync check, census/runbook, resolved graphs, actual package path scan and staged content/prose/unsafe/bindgen guards all returned 0. The unchanged size gate returned 1 with only the video overrun. The production video budget hash stayed `edaa57a4e59da23d0d41d9ad3d3b82b0edd7110c4db40c22cfc92814d5bd0b18`. Exact commands/exits are `/private/tmp/S48-F241-root-reconcile-checks/results.json`.

Root scanned copies of the actual pre-remap module bytes and the rebuilt module bytes through the same scanner. The pre-remap set produced 16 path problems and the remapped set produced zero. These isolated wasm-byte controls complement the real full-package CLI scan, rather than substituting for it. Evidence is `/private/tmp/S48-F241-root-remap-counterfactual/results.json`.

Actual artifacts built at 10dc retain identical compile inputs at a5b: render 2209617 bytes, decode 16318, video 2943774. The video SHA256 is `cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f`. The observed remap change is minus 6002 bytes from the unremapped 2949776-byte build. Source validation and actual path removal are accepted. The existing video ceiling of 2426458 still fails by 517316 bytes. A separate reviewed design amendment is required before any video-only budget record changes. Full-feature, publication and runtime performance acceptance remain open.
