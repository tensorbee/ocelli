# F-270 temporary quiet-acquisition orchestration review, pass 1

Reviewer: Codex /root/review_f279. Date: 2026-11-16.

**2 defects, 1 smell. Changes required before acquisition.** Static review only. No timing, benchmark, build, viewer, browser or GPU child was started.

Reviewed `/private/tmp/S48-F270-quiet-acquire.py` SHA-256 `a02705b6eb0f92d740a1d35b86b18c9d22fc3ad3cd3389b09b56d39005b9405d`. The findings apply to that exact script. Production sources inspected read-only were `tools/bench/run.mjs`, `tools/bench/src/runners/decode_transfer_syntax_jpeg2000.mjs`, its subjects entry and the shell bench dispatch.

## D1: before source identity does not pin the index

The before branch asserts HEAD is bcb40b67 and verifies no unstaged tracked diff, but never compares its index tree with that commit's tree. A staged change passes both assertions and is retained as the supposedly baseline source. This matters independently of the correct fixed executable hash because the script executes the checkout's shell, benchmark orchestration and registry. Pin the exact expected before tree, or require cached diff against bcb40b67 to be empty, in addition to the existing HEAD and worktree checks. Keep the after exact-tree assertion and actual binary checks.

## D2: successful leader exit has no process-group completion proof

Owned group termination/liveness is checked only inside the exception arm. On normal completion `cleanup` remains null, and a leader that exits while a descendant remains can produce an acquisition success. It can also contaminate the subsequent side's idle window. Check group completion after every leader outcome, preserve the actual leader exit, and stop/reap only descendants belonging to this invocation if needed. A remaining or unverifiable owned group must make the acquisition invalid. Do not kill unrelated processes or replace an actual benchmark failure with a cleanup success. Retain cleanup evidence on both success and interruption.

## S1: launcher success does not prove a measured subject record

The wrapper does not read `run.json`. The actual benchmark orchestration returns 0 when a selected population has no runnable subject, and its runner-failure exit is a separate condition. Thus a status-0 wrapper observation is not by itself evidence that the named JPEG 2000 measurement exists. Root's stated independent raw-record review prevents treating that as automatic timing acceptance, but a small explicit structural check would make the handoff safer. Before claiming successful acquisition, require the exact selected subject to be measured once with a positive finite duration and the existing runner's expected detail fields. Use the instrument's unchanged contract, not a new timing threshold. Preserve invalid records and report them as invalid rather than overwriting them. This is an orchestration evidence check, not permission to tune or rebaseline the product benchmark.

## Confirmed boundaries

Argparse runs before output creation, sampling and subprocess launch. Help exits without acquisition, and missing/invalid side exits through argument validation. The output directory is refused if present, and mkdir's non-existing default prevents a competing directory creation from silently overwriting prior evidence. Neither side uses --accept or --build. Actual subprocess exit is retained, and interrupted waits terminate only their owned process group with escalation. Source/binary identities are checked again after the run. The idle statement correctly delegates qualification to root rather than inferring it automatically from a load number.

The sampler retains command exit/stdout/stderr for ps, vm_stat and pressure. Nonzero sampling-command exits do not enter observation_errors, so root must assess these fields and cannot treat an empty errors array as proof that full-duration conditions were successfully observed. This is an explicit qualification limit, alongside exclusive resource ownership and the actual raw timing record. No automatic idle acceptance is present.

No script or repository file was edited. No execution controls were needed for these direct static findings. This temporary review is not source-code approval, measurement acceptance or whole-feature completion. Root confirmed that the latest operator instruction explicitly restores GLM assignments. Execution remains root-owned and was not attempted by this reviewer.
