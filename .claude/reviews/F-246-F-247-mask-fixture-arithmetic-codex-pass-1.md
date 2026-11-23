# F-246 and F-247 shared mask fixture arithmetic, author audit1

Finding on canonical staged tree6afd50e24020f09359b25f3f51e4e1d6f2763676:
1 defect,0 smells,0 nitpicks. This is an author-side arithmetic audit, not
independent approval of the correction.

F246 AC12 and F247 AC21 call LINEAR_EXACT centre128 width256 an unrounded
identity at stored128. With the specified output0to255, PS3.3 2026d
C.11.2.1.3.2 gives127.5. Blending half mask255 and half127.5 gives191.25,
Grey191. Quantizing127.5 to128 first gives the claimed191.5/Grey192, so the
old expected result rewards precisely the early quantization it should reject.

Correcting the inputs to centre127.5 width255 retains the approved identity
intent. Stored0/128 then map to0/128, the half mask blend is191.5, ramp
index769 and Grey192. The old setup reaches ramp index768 and Grey191.
Independent exact-rational and IEEE32 step calculations both confirm these
numbers, own0, under /private/tmp/F246-F247-independent-mask-fixture. The
separate LINEAR40/400 and invert fixtures are unchanged. No tolerance moves.

Official formula actually read from DICOM PS3.3 2026d:
https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.2.html
The existing Rust formula and fixed Grey ramp were inspected only to verify
that the declared application output range and final quantizer match the
approved fixture assumptions. The expected identity and counterexample are
computed from the cited formula, not candidate code. No implementation of
F246 or F247 exists or ran in this audit. Required baselines remain deferred.

Both canonical plans now carry the parameter correction and explicit review
boundary. A different reviewer must approve these changes before either
fixture is implemented. Prior approved design decisions remain unchanged.
