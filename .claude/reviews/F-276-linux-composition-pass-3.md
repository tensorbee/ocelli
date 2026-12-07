# F-276 review, Linux composition pass 3

**Reviewed**: `70d7f4604cddc29319ed2e3fbfea558caa13a037..dae2635de6c6ed3397e408cbfa4078ada6a92fb0`, implementation tree `dc3625d6a9dd46a8f928a890436e32b8a4de3ee6`. No implementation edits during review.
**Author / reviewer**: Transferred Codex volume worker / new Linux Codex reviewer `/root/f276_pyramid`. The reviewer did not author the implementation or earlier repair.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC2, AC4, AC6 and AC8 were composed through `generate_pyramid`,
`level_bytes` and `cut_level_brick`. A separate scratch fixture constructed
an I16 volume of dimensions [257,1,3], with constant spatial slices -2000,
10 and 40, and padding [-2000,-1999] on only the first slice. The common
affine transform was slope 2 and intercept -1024.

PS3.3 C.7.5.1.1.2 excludes the original stored padding before the modality
transform. Exact-overlap weights from the approved plan give level 1
slice means 10 and 30. Each later level must read level zero and give
(10 + 40) / 2 = 25. Averaging the two preceding children would give 20.
The executed public generation and brick reads returned 25 at both later
levels. This checks the DICOM padding path across multiple generated levels,
beside the standing raw-source level-zero control.

The same fixture generated over a caller-appended axis, repeated generation
without change, refused a short descriptor array while preserving the entire
volume, and accepted a valid retry without changing the previously observed
bytes. It ran from the isolated worker's actual built libraries, with an
explicit refusal if dependency artifacts were ambiguous.

The normative text was read directly from
[PS3.3 C.7.5.1.1.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.5.html#sect_C.7.5.1.1.2)
and [PS3.3 C.11.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.html).

## Evidence

All commands below executed on Linux with pinned Rust 1.97.1. Regular
commands used `CARGO_TARGET_DIR=/tmp/ocelli-s50-targets/f-276`.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume --test pyramid --locked` | Reviewed implementation, committed synthetic fixtures | Now | 0, all 42 passed, none ignored or filtered |
| `bin/ocelli.sh cargo test --locked -p ocelli-volume -p ocelli-pixel` | Reviewed implementation, both default-feature crate suites | Now | 0, including the shared auto-window padding consumer |
| `bin/ocelli.sh clippy ocelli-volume` | Reviewed implementation | Now | 0 |
| `bin/ocelli.sh clippy ocelli-pixel` | Reviewed implementation | Now | 0 |
| `bin/ocelli.sh cargo check --locked -p ocelli-volume --target wasm32-unknown-unknown` | Reviewed implementation | Now | 0 |
| Scratch public-API composition fixture compiled with `rustc --edition=2024 --test` against this target's unambiguous rlibs | Source under `.claude/scratch/F-276-composition.rs`, synthetic case above | Now | 0, 1 selected passed and 42 standing cases filtered |
| Controlled integer padding-exclusion mutation, exact AC2 selector | Separate Git archive of reviewed HEAD under `/tmp/ocelli-s50-f276-review-mutation`, distinct target `/tmp/ocelli-s50-targets/f-276-review-mutation` | Now | Test exit 101, semantic assertion returned stored [-1330,30] instead of [10,30] |
| Same exact AC2 selector on unchanged worker source after mutation run | Reviewed implementation, original target | Now | 0, 1 passed and 41 filtered |
| Old-source semantic padding RED | Original transfer progress note | Prior receipt only | Previously reported exit 101, not rerun here |

The mutation changed only the integer padding skip to an always-false
condition in the separate source copy. Its failure followed successful
compilation and named the intended assertion. The regular worker source
was never mutated. Local logs are `F-276-linux-mutation.log` and
`F-276-linux-restored.log` under `.claude/scratch`.

## Defects

None in this bounded pass.

## Smells

None in this bounded pass.

## Nitpicks

None.

## Verified clean

Checked both generated-level entry points, stored-domain range exclusion,
integer included-weight accounting, F32 finite-weight reuse, per-slab
rescale refusal and staged suffix publication. Inspected the unchanged
auto-window consumer of the extracted range predicate and executed its
crate regression suite. The production source search found no direct
in-tree generator caller outside this module and its fixtures. Shared
Wasm volume refusal mappings were unchanged by this feature.

## Limitations and handoff

This review adds bounded Linux observations and does not complete the
feature profile. The required floor plus corpus profile, final acceptance
and preparation metadata, and integration remain with the sprint lead.
No corpus, GPU, browser or comparison evidence was acquired here. The new
review document is separate from the implementation tree named above.
