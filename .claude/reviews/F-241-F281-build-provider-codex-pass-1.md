# F-241 and F-281 build-provider reconciliation review pass1

Disposition: changes required. Counts: 2 defects, 0 smaller issues,
0 nitpicks. D2 duplicates the complementary reviewer's test finding and must
be deduplicated in root's final review. Source-only, no artifact acceptance.

Frozen worker staged tree10dc3db1d618978fa5cda3196b36b716750191bc,
HEAD091c85ad86d4faa1a208f84feda3651bb804b278. Reviewed exactly the six-path
delta from5da715b903020502c92287c7555d20a735a38052, with canonical F-281
provider6134e92 and full branch three-way basebcb40b67 as reference. At final
hashing all six working and staged blobs matched10dc byte-for-byte. Unstaged
source diff own0 and no staged delta from10dc observed.

## D1, video budget write bypasses path validation

scripts/pin_and_size_check.py1011-1012 invokes accept_video_budget before
any check_wasm_paths. With --accept-video alone no path scan runs at all.
With --accept-video --with-size the budget has already been written when
the later scan refuses a leaking package. The write is at848-854 and is not
conditional on path cleanliness. This is the composition of the retained
F-241 video accept path with F-281's new pre-write refusal, not authorization
to use either accept flag. No accept command or actual budget write was run.

Apply the same pre-write path validation to the video accept path as to the
render accept path, including the combined flags. Keep --scan-wasm-paths as
an early read-only exit. Add focused leaking-video refusal with byte-identical
budget before/after, clean explicit accept with a measured fixture and no
other budget write, and combined-flag coverage. This does not approve any
production re-baseline. Actual expected video size failure remains open.

## D2, canonical mandatory publication-order test becomes optional

scripts/tests/test_pin_and_size_check.py525-537 replaces canonical F-281's
unconditional release-command ordering assertion with an if-present branch.
When the scan is absent, the else merely asserts the same absence, so the
regression under test now passes. Worker publication integration is pending,
but that does not justify weakening the canonical check. Restore its
mandatory contract, or isolate the relevant canonical fixture without
claiming this worker publication route is integrated. Complementary reviewer
independently owns this same finding. No test was executed by this reviewer.

## Bounded preserved contracts

The actual wasm_remap_config body is byte-identical to6134e92, independently
compared as text. Canonical render/decode/panic callers are preserved. The
video fourth caller invokes that same helper before building, sends its
same TOML array after Cargo's separator, keeps pkg-video, no-default-features
and video-worker, and preserves the target-specific web_sys_unstable_apis
environment cfg. No separate remap or flag framework and no .cargo/config
edit is introduced. The dependency matcher viewer_build_check.py is also
byte-identical to canonical6134e92.

The scanner dynamically inspects actual pkg* directories containing wasm,
including present pkg-video and companion binding/package files. The
scan-only early return precedes vendor, pin and budget writes, including
when additional accept flags are supplied. On the normal render-size path,
a clean explicit render accept still runs the retained decode AND video
size checks. Their budgets and binding checks were not deleted to reconcile
F-281. Scoped unit-fixture patching of those unrelated module budgets/export
lists is confined to the path-scanner helper and not production validation.
Generated runbook/catalogue changes import canonical F-281 surfaces and add
video caller evidence. Budget metadata pins entry_sites86 to96, not a time
limit. The separate test regression above still needs correction.

## Qualification and source identities

Author focused-test/probe/staged-guard results are historical, not independent
execution. Serial release artifacts are still being produced. Actual final
video+render+decode hashes, proof the compiler received both cfg and remaps,
and actual scanner/unchanged-budget exits remain root/author acceptance work.
An expected size-gate failure is not approval to raise a budget. No tests,
builds, browser/GPU, timing/RSS/HWM, source/index edit, corpus payload read or
security probe ran here. Only this temporary report was written.

Six reviewed SHA256 values:

- bin/ocelli.sh: d98e5c6d92ab31c0849a21cdc55e54026e7205454bccf58aa41bd1b99d31ebc0
- scripts/pin_and_size_check.py: aa2e6a4006334c9b5e6a2b9abbfa3a0261a4d6c1fee6d67ccd256624d68cf757
- scripts/tests/test_pin_and_size_check.py: 36258a82ed27df1cfb31f3e3bf6fa294bfc4353b3f07ae8381e940f6dfde7e49
- scripts/guards/catalogue.py: 9fa78bdceab80b4111b3f6bcd2f4cab3701f64f4c9975d0e182951f295f2a8dc
- ci/guard-probe-budget.json: 30fcff0fbc35b2c14aca05d8e3aaff05751500335638183e80b8381cdafbdc1d
- docs/runbooks/guard-verification.md: 2f5b867949d1e4915ff982d4c071b7fe0a55406ee8c604e1359631832de748ff

Root Codex concurs with the two deduplicated findings and assigned GLM repairs. The mandatory publication command is being reconciled from the already approved canonical F-281 source, with generated adapters synchronized. Production budget acceptance is still unauthorized. The subsequent author artifact handback reports video 2943774 bytes, but source repair, independent review and a size ruling remain open.
