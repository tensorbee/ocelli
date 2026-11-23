# F-241 Part 10 TypeScript component review, pass 2

Accepted bounded CPU component. Zero defects, zero smells, zero nitpicks.

Reviewed repaired tree `6e7d9351267e240a9e2f65d79d3293614c1b17ff` against
pass 1 tree `325590fd2ea4e90ca3f7b9bb356c5a337af06415`. The earlier accepted
component base is `557f945d7b6c594f91253b1e5672966df8850b17`. GLM changed
only the two video modules and their two test files. Independent input and
worker reviewers each returned zero findings. Codex root reviewed their
dispositions and ran independent CPU checks.

## Finding closure

All four pass 1 findings close. The getter test now requires the actual
packet, counts stateful UID and bytes reads and asserts captured values
unconditionally. Both loader variants hold actual readiness, assert one
held start and zero premature opens, mutate caller storage, then inspect
the original range and scalars without caller detachment. Loader-side
variant inversions refuse before transfer or worker construction.

Accepted native results require code zero and a nonzero unsigned32 epoch
before worker state changes. Each contradictory-result control separately
checks the previous accepted source, named failure, current-source show and
valid retry. The native producer already satisfies that schema.

Adoption preserves the producer revision high-water. The corrected comment
attributes old-reply filtering to source, frame and geometry qualifications.
Lifetime issue IDs, foreign-clear fencing and both earlier presentation
trace controls remain intact. No native, public API, dependency, budget or
build-provider change occurs in this repair.

## Verification and limits

Root independently confirmed the staged tree, ran typecheck and five focused
test files, each exit zero with 115 tests. Before and after source hashes
match. GLM records final lint, typecheck, 729 core tests and normal guards
passing. Root also reran staged content, prose, unsafe and bindgen guards at
the repaired tree, all exit zero. This report supplies no whole-feature verification receipt.

The UID-reread and late-caller-snapshot mutations failed on packet values.
The contradictory-success mutation failed its actual-handler control.
These ran at documented intermediate authored checkpoints with unchanged
production anchors. Final repaired source was separately rerun green.
Pre-stage hash restoration, a missing-backup recovery and later staged
restoration are distinguished in the evidence. No uniform final-tree
mutation execution is claimed.

The worker harness uses mocked native exports. Actual native extraction,
WebCodecs, canvas identity, cross-input races and the post-selection
interleaving witness remain browser work. Runtime measurements remain
deferred. Remaining library and folder work, full F-241 verification and
integration are open. This approval permits the next bounded browser wave,
not feature completion or merge.
