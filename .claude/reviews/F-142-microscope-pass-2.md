# F-142 microscope review, pass 2

**Reviewed**: staged tree 7d75d1b61e969988cd762e0fd715829e35cb7f81 on S65 design commit eb1d9429.
**Author / reviewer**: Codex root implementation / independent Codex reviewer f142_review.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

Replayed AC1 through the setter and the emitted grouped Part 10
bytes. Replayed AC2 through a synthetic fixture produced by F-094's
TypeScript author and carried through the grouped Rust reader. Added
an AC4 lifecycle check that re-imports a mixed-alias duplicate, refuses
an edit atomically, repairs the duplicate, accepts distinct valid mixed
fields, applies a manual replacement and round trips the repaired group
again. This rejects both treating the two designators as distinct roles
and removing unrelated historical codes in the replacement.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| rustc test build with staged ocelli_dicom rlib b8aa6591b2e847c3 and serde_json rlib 1a9c337c82ea3dee | Scratch probe in /private/tmp/ocelli-s65-f142-review-pass2 | Executed now | 0 |
| probe review_ --test-threads=1 | Fresh assisted group, saved F-094 producer JSON, mixed-alias edit recovery and historical basic facade | Executed now | 0, four passed |

## Defects

None remain in the reviewed scope. D1's probe observed five literal
99OCELLI scheme attributes and zero OCELLI on new assisted provenance.
D2's probe read the exact significant leading spaces and LF from F-094
after grouped Part 10 persistence, with no version attributed to its
legacy algorithm.

## Smells

None.

## Nitpicks

None.

## Verified clean

A duplicate operator in both designators returned MalformedContext
during read and edit and left the entire group equal to the input.
After removing the duplicate, mixed distinct roles were readable.
The manual upgrade removed the algorithm pair, retained an unrelated
OCELLI context item and survived a second grouped round trip. Grouped
UT also retained Unicode and a literal backslash. The historical basic
facade kept the two measurements and promoted the first old OCELLI
operator at report level.

## Limitations and handoff

The review exercised synthetic native Rust document behavior. It did not
run the GPU, browser or sprint profiles. The pass is independent feature
review evidence for the identified tree.
