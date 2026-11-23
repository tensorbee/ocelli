# F-241 held-copy review repairs, pass 2

Changes required. One defect, zero smells, zero nitpicks.

Reviewed GLM tree `6797b8d350705b50fcfb444940946fbb6a5e7e9c`, browser
SHA256 `7711b1ac7bfbf34ba85a12748743e9531d7a36f2ebc3ac78fa9d0cf25f5e5441`,
against unapproved fd717376. Codex root and independent reviewers
review_f241_identity and review_f279 checked the sole browser delta.

Pass1 D1 is closed. Actual original shown replies are appended by request
id and bound to the posted epoch. Exactly A16 and B success precede
release. Complete reply histories remain unchanged through late close,
the worker task barrier and resize. Named public events now use name,
with copied sequence and payload facts, and complete event histories are
compared after release and resize. The pixel proof and earlier39 checks
remain intact. No production shown epoch field is invented.

Pass1 D2 is partly repaired. Row-owned source and worker are captured
before load completion and finally attempts both close and termination.
However, cleanup evaluation, close and terminate errors only log, even
when the row otherwise succeeds. That can leave a passing suite without
successful cleanup. Fail an otherwise passing row on cleanup error while
preserving an existing primary assertion failure.

Failed setup also abandons pending waits. The reached-hold promise is
created before armedAck, so an arm failure can leave its listener and
60-second rejection alive after the row exits. The concurrent Node
releaseWait observer fixes only that separate promise. Cancel or safely
observe every pending wait, keeping failures visible to their awaiters.

GLM reports final41 passing and an intentional assertion-failure probe in
both rows. The probe demonstrates finally attempts with healthy cleanup.
It does not establish cleanup-error propagation or pending-wait cleanup.
Root has deferred its next replay until this remaining finding is repaired.
No new root execution, native mutation, performance, whole-feature or
integration acceptance is claimed.
