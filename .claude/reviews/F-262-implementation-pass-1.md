# F-262 independent implementation review, pass 1

**Reviewed source** `7ff6208c09dc3caad86caf26e22e7afc87b978fa`

**Reviewers** Codex mac242 and qual_review

**Result** 3 defects, 0 smells, 0 nitpicks

The review covered the viewer gate dispatch, hosted CPU scope, their sealed browser evidence and the equipped native Scrubber admission. The reference renderer and comparator source were outside this pass. The equipped capture was running when source review finished. Its direct composite preflight had passed. The terminal native result, complete seal and rendered inventory verdict were still pending.

## Defect 1. Complete verification can accept the portable viewer profile

`bin/ocelli.sh:506` and `:927` select the same viewer gate for complete and standalone verification. Without the equipped environment, `workflow-gate.sh:27` selects portable and omits the terminal native AVC and Main 8 HEVC Scrubber. The inventory can succeed with those workflows pending. Complete sprint and release verification must require the equipped flag and approved Chrome version before running gates. The standalone named viewer gate can still exercise the portable profile.

The Bash control against the reviewed shell exited 1 because the test expected both complete aliases to refuse missing or malformed equipped settings and neither did. Against the private repair, all three focused Bash controls passed. They check the common complete-gate selector, identical declared registrations with explicit settings, and early refusal while standalone named dispatch still works.

## Defect 2. Hosted CPU verification can enter the ray GPU path

The hosted registration retains `volume-ray/default`. Its `volume-ray.mjs:1284` Tier C check verifies the actual refusal, then `:1296` launches a second actor with the ordinary graphics arguments. A resolved Tier A or B route can emit evidence that `workflow-coverage.mjs:287` rejects in the CPU scope. A graphics startup failure can also stop the CPU run after its refusal passed. The recorder should bind a hosted ray scope, retain the CPU refusal and report the GPU workflows as pending before any GPU launch.

An exact-main control with mock browser collaborators reached the GPU launch on the reviewed source. With the private repair it exercised `tier-c-unavailable`, closed the CPU actor, emitted the equipped-pending receipt and released its resources without reaching the GPU launch. The amended ordinary path still reached that launch. Invalid and unbound hosted settings refused before launch. Thirteen focused receipt tests passed against the repair, including scope mismatch and a GPU witness submitted under the hosted binding.

## Defect 3. The inventory accepts browser observations without rederiving them

`assemble-workflow-proof.mjs:28` derives the two observation arrays from the named receipt logs. `workflow-inventory.mjs:244` then trusts the arrays carried in the assembled proof after checking proof and registration identities. The equipped terminal native observation is independently reconstructed from its sidecars. The other arrays can be changed while preserving the genuine command receipts and recomputing the outer proof digest. The inventory must rederive both arrays from the sealed packet logs with the exact staged normalizers and compare them with the supplied proof before using their observations.

The ordinary fresh wrapper already runs the normalizer in the assembler. The consumer still needs to verify the derived records when reopening a proof. In the private remediation suite, changing the same-product route witness from selected frame 2 to 3 failed the viewer-evidence comparison. Dropping the scoped refusal failed the scoped-observation comparison. All seven focused inventory controls passed. These focused controls exercised the derived record boundary without opening a browser or presenting a replacement full proof.

## Scope verified

- The frozen parser returned 59 portable commands, 60 equipped commands and 54 hosted commands. The equipped profile adds the single terminal native invocation. Hosted declares the five device-only exclusions. Both reviewed shell files passed syntax checks.
- The corrected native preflight agrees with the recorder's common product identity and all 37 HTTP routes. The seal also checks the separate waveform and MPEG-2 asset manifests, exact native script and executable, Chrome and lock identities, fresh report ownership and the four ordered, approved native inputs.
- The staged catalogue mapped 76 leaves and 92 named cases to registered commands and normalizers. At review time, the initial 15 completed physical command logs matched their expected named packet counts. Whole-feature clearance requires replay of the remediated candidate and its separately sealed physical evidence.
