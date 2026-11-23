# F-277 acquisition coordinator independent review, pass 2

Date: 2026-11-16. Reviewer: Codex /root/review_f279. Repair author: root Codex.

**0 defects, 0 smells, 0 nitpicks.** All three pass-1 defects are closed in the bounded temporary coordinator. Root's final review and a distinct acquisition grant remain necessary. This review does not establish an idle window, acquire a baseline, approve a figure or complete F-277.

Exact reviewed script SHA-256 before and after own controls: `b8e4d9dd7a62b2ebca69e939ab5b109a7f49c15a293a84af4dcff63734874400`. The exact prior script remains `/private/tmp/S48-root-coordination-repair/F277-before.py`, SHA-256 `6dc38098aeefe9d9e43e5d52988cb529181c7699b63166b3e044c1ca615e7868`. Read the complete delta against that prior reviewed source. The instrument tree remains `fa29caa6ae761ba8924d50be24b70610469ac0ae`, with no tracked source/index changes supplied by this repair.

## Independent fake-only proof

Own retained control program `/private/tmp/S48-F277-independent-pass2-fake-controls.py` returned actual exit 0. Log: `/private/tmp/S48-F277-independent-pass2-fake-controls.log`. Results: `/private/tmp/S48-F277-independent-pass2-fake-results.json`. Previous failing witness results remain untouched at `/private/tmp/S48-F277-coordinator-independent-fake-results.json`.

The new controls import the coordinator without main entry, replace all process/observation providers before lifecycle calls, and use only small disposable text metadata. No real subprocess, viewer, benchmark, HWM collector, browser, GPU, build, corpus image read or actual acquisition was executed. The fake main control receives a fake already-parsed mode object. It neither parses --acquire nor obtains an execution grant.

D1 is closed. Returned incomplete cleanup now raises into the recorded second attempt, and the handle remains available when both pair attempts are uncertain. Own fake control exercised actual run_pair through acquire_body and main, rather than checking only the handle in isolation. Two pair cleanup attempts returned uncertainty. Main then performed the third final owned abort, retained PID and cleanup evidence, and released the handle only after confirmed group absence/reaping. Its actual return was 1, preserving the invalid outcome. The pair retained both attempts and the final verdict retained the authoritative PID and final cleanup result. No normal success was manufactured.

D2 is closed. The fixture manifest is explicitly pinned, must contain exactly two distinct well-formed absolute identities, and is physically verified before acquisition. Afterward the original frozen snapshot is used, the current manifest must still match its reviewed pin and snapshot, and every original physical file is rehashed and sized. Own two-small-file control accepted clean and restored inputs, and rejected empty, removed, duplicate and repointed manifests plus changed physical bytes. No original synthetic fixture bytes were read by this reviewer.

D3 is closed. An unstarted actual Sampler.stop returns an invalid summary without join, while revoking write privilege. The acquisition finalizer independently catches shutdown failure and still captures after observation. Own fake stop failure returned invalid-session exit 3 with shutdown error and after observation retained. Own fake start failure propagated only after its unstarted summary and after observation were retained. Neither test launched a thread. The original write-lock revocation remains in the actual sampler, so this repair does not weaken the delayed-observation write boundary.

## Regression and scope check

Argparse still runs before effects, requires exactly one explicit mode and leaves help/no-mode/invalid arguments outside execution. Fresh-directory refusal is unchanged. The three fixed serial pairs, no-retry behavior, exact source/binary pins and historical prebuild attribution remain intact. Fixture identity validation strengthens preflight and after checks without changing fixture preparation or the instrument. Diagnosis still reuses the runner's fixed arithmetic. Diagnosis failure, underfloor derivation failure and upper-bound-invalid observations remain explicit nonzero outcomes with their evidence preserved. No tolerance, memory bound, sample sequence or acceptance figure changed.

Whole-group cleanup remains independent of leader status. The signal handler still sets a flag, preserving single-threaded cleanup ownership. Host command errors cannot masquerade as clean observations. Sampler shutdown and after-observation exceptions are explicitly invalid evidence. This review requires the documented bounded cleanup and retained failure outcome, not an impossible guarantee that arbitrary repeated OS failures can always be recovered.

The preflight-only path remains separate from acquisition. This source review and its fake results are not a substitute for root's actual source pin checks, readiness decision, exclusive host conditions or later raw measurement review. No command was issued to GLM or another agent, no canonical report or tracked source was edited, and no measurement is claimed.
