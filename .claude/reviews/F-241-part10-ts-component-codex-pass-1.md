# F-241 Part 10 TypeScript component review, pass 1

Changes required. Four defects, zero smells, zero nitpicks.

Reviewed tree `325590fd2ea4e90ca3f7b9bb356c5a337af06415` against accepted
component base `557f945d7b6c594f91253b1e5672966df8850b17`. GLM authored
the seven-path TypeScript slice. Codex root consolidated independent input
and worker reviews. This is a CPU component review, not whole-feature
acceptance, browser proof or performance evidence.

## Required repairs

1. The UID capture test in `video.test.ts` returns the same UID on every
   getter read and conditionally inspects an empty held-request array.
   Require the actual posted request, a changing getter, exactly one read
   and unconditional assertions of the captured value. Protect the bytes
   getter too if the test claims all three fields. A UID reread mutation
   must fail this control.
2. The loader snapshot test only asserts successful loading. Hold the
   actual ready response, mutate caller input before releasing it and
   inspect the posted original subarray range. Cover raw and instance
   inputs, raw scalar capture and attached caller storage. Exercise both
   selected-variant inversions through the loader with no canvas transfer
   or worker creation. Do not use allocation-count spies as a substitute
   for these observations.
3. The worker result validator accepts a success carrying a nonzero
   refusal code or epoch zero. Enforce the native success variant, code
   zero and a nonzero unsigned32 epoch, before changing accepted state.
   Actual-handler negative controls must preserve the preceding accepted
   source and permit a subsequent valid retry. The current Rust producer
   does not emit these contradictory results. This is a validation gap,
   not an observed native or browser failure.
4. Adoption resets `canvasRevision` to zero while the adjacent comment and
   handoff claim its producer high-water is preserved. Remove that reset
   and retain the association resets and lifetime issue allocator. No
   concrete runtime failure from the reset alone is claimed. The repair
   makes the stated invariant agree with the code.

## Evidence and limits

Root independently ran typecheck and five focused test files, all exit zero
with 113 tests. Before and after source hashes match. Root also ran staged
content, prose, unsafe and bindgen guards, each exit zero. Root independently
confirmed the staged tree above. GLM reports final lint, typecheck and 727
core tests passing. Green tests do not discharge the four findings.

The prior input-shape, scalar-capture, detached-buffer, private-dispatch and
initial-load cleanup corrections are present in production source. Existing
`readMetadata` remains public as in the accepted base. Both earlier
presentation traces are fixed. Geometry IDs remain unique across adoption,
and a foreign clear fences older frame replies using the producer revision.

The new CPU harness drives the actual worker handler with mocked native
exports. Metadata object parsing and empty-input dispatch now follow the
native contract. This is not native execution or WebCodecs composition.
The worker mutation proves preselection stale-source rejection. It does not
independently prove the second guard after selection's await. That guard is
present in source, with browser interleaving evidence still owed.

Intermediate mutation restoration errors were caught and corrected before
this frozen tree. They are retained as diagnostics, not passing evidence.
Browser source is unchanged in this slice. All production-browser rows,
deferred measurements, remaining library and folder work and full feature
verification remain open. No integration or completion is approved.
