# F-299 review, rust pass 1

**Reviewed**: staged tree `b5aeac6a7043ccadacb269520bcb78125110c737` from `git write-tree`, HEAD `b162a76b` plus the staged change set. Scope is the Rust half only, plan Approach steps 1 and 2, acceptance rows AC1 to AC7 and AC15. Mutations and challenge tests ran in a `git worktree add` of HEAD under the review scratchpad with the staged patch applied, removed afterwards. This report is the only file the pass wrote in the canonical worktree.
**Author / reviewer**: the author is the F-299 Rust-half implementer. The reviewer is an independent Claude Opus 5.5 subagent that wrote none of the story's plan, code or documents.
**Result**: 0 defects, 0 smells, 2 nitpicks

## Known and not a finding

`gate guards` is red on the DECODE_EXPORTS digest in `ci/guard-probe-budget.json`, waiting on the operator. Not edited, not counted.

## What was checked, by execution

- **Test suites.** `cargo test -p ocelli-wasm --no-default-features --features decode-worker --test remote_independent` passes 36 of 36, including the four `f299_` tests. `bin/ocelli.sh test ocelli-dicom` exits 0. `python3 -m unittest scripts/tests/test_pin_and_size_check.py` runs 125, OK. `python3 scripts/pin_and_size_check.py` reports the decode module within budget. Clippy with `-D warnings` is clean for `ocelli-dicom --all-targets`, for `ocelli-wasm --features decode-worker --all-targets` natively, and for `ocelli-wasm` on `wasm32-unknown-unknown`.
- **The WadoUriPart10 arm is bounded exactly as the multipart arm is.** `crates/ocelli-dicom/src/dicomweb.rs:630` calls `parse_part10_with_limits` with `decoded_dataset_max: limits.decoded_max` and maps `ParseError::SizeLimit` to `SourceError::SizeLimit` and anything else to `InvalidPart10 { part: 0, error }`, the multipart arm's mapping with index 0. The `encoded_body_max` check at the top of `consume_borrowed` applies to both arms.
- **Challenge, oversized decoded data set.** The author's AC1 case is Explicit VR Little Endian, where decoded equals encoded. I built a Deflated Explicit VR Little Endian Part 10, PS3.5 A.5, of 4,382 bytes that inflates to 4,194,370. Through `consume_borrowed` with `WadoUriPart10` it refuses `SizeLimit` under a 1 MiB decoded cap and admits one instance under 8 MiB. A 66,562-byte file inflating to 68,157,506 bytes refuses `too-large` through `stage_part10` with the slot still ticketed, and refuses `too-large` through `stage_body` in a multipart wrapper too, so the two routes agree past the 64 MiB `MAX_STAGED_BYTES`.
- **No preamble.** `wado_uri_part10_without_preamble_refuses_as_part_zero` and the route half of AC6 (`file.get(132..)`) both refuse, `InvalidPart10 { part: 0 }` and `not-part10`.
- **instance_identity.** Challenge cases outside the author's tests: `2.25.3` followed by two NULLs refuses, an empty value refuses, two NULLs as the whole value refuse, and a space-padded `2.25.30 ` refuses. One NULL is stripped and the value kept, per the author's AC2 test. `instance_uid_text` has exactly one call site per UID tag in the crate (AC3 grep). `ExpectedInstanceIdentity` derives `PartialEq` over exactly its three fields, so `parsed != *expected` is the old three-way comparison. Callers of `requested_instance_identity` outside the plan's list, `rendered_capture.rs:154` and `volume.rs:6846`, see no behaviour change for that reason.
- **The refactor.** `admitted_body` keeps the original order of checks: `usize::try_from(len)`, then `staged.is_some()`, then the slot, ticket 0, ticket match and length. In `stage_body` the identity `try_new` still runs before the slot checks, and the identity proof still runs after the parse and before any state change. `stage_parsed` is the old tail line for line, minus `drop(kind)`, which owned only the boundary string. Challenge: a second `stage_part10` on a staged route, a wrong ticket, ticket 0, and a length one above or below the allocation each refuse `staged`.
- **D3.** `stage_part10` answers a `u32` frame count and `staged_identity` answers the UID text joined by `\`. No pixel or sample bytes cross the boundary. Both exports go through the existing `with` and `refused` helpers.
- **Casts, unwrap, expect.** The diff adds no `as` cast and no `unwrap` or `expect`. The test-only `unwrap_or(u16::MAX)` and `unwrap_or(u32::MAX)` follow an `assert!` that the conversion succeeds. The `unreachable!` calls are in test fixtures over lengths the fixtures fix.
- **Prose.** No em-dash and no prose semicolon in added lines.

## Mutations

| Mutant | Result |
|---|---|
| New arm through the unbounded `parse_part10(raw)` | red, `wado_uri_part10_is_one_bounded_instance` |
| New arm without the `SizeLimit` mapping | red, same test |
| `validated_instance_uid_text` keeps the NULL | red, `instance_identity_reads_the_triple_and_strips_one_null` |
| `validated_instance_uid_text` strips every trailing NULL | green on the whole shipped `ocelli-dicom` suite, red only on my challenge case, see N1 |
| `requested_instance_identity` skips the comparison | red, `f241_requested_identity_refuses_each_static_fault` |
| Waveform branch of `stage_parsed` without `self.slot = None` (`remote.rs:846`) | red, three `remote_waveform` tests |
| A partial triple read as "take it from the file" | red, `f299_stage_part10_proves_a_supplied_triple_and_refuses_a_partial_one` |
| A supplied triple ignored in favour of the file's | red, same test |

## Implementer choices outside the plan

- **`wrong-uid` for a missing or invalid file identity.** Right. With a requested triple, `stage_body` already answers `wrong-uid` for a file whose own UID is absent or malformed, because `requested_instance_identity` refuses with the same `InvalidValue` before comparing. With no requested triple the same file now answers the same code, so the two routes keep one vocabulary for one condition. `attribute` would split it by entry point. See N2 for the enum's doc line.
- **`admitted_body`.** Right. It removes a duplicated block that both entry points need, the checks and their order are unchanged, and it changes nothing on refusal.
- **The edited f245 test.** Right. `WadoUriPart10` is now admitted, so asserting `UnsupportedRepresentation` for it would be false. The edit keeps the frames kind on the unsupported assertion and adds the positive claim that the admitted kind refuses these non-Part 10 bytes as `InvalidPart10 { part: 0 }`, which is the "never falls back" property the test exists for.

## Defects

None.

## Smells

None.

## Nitpicks

- N1, `crates/ocelli-dicom/src/dicomweb.rs:297`. PS3.5 6.2 allows one trailing NULL pad on a UI value. Replacing `strip_suffix('\0')` with `trim_end_matches('\0')` leaves the whole shipped suite green, so the "exactly one" half of the rule is unguarded. The behaviour is correct today and the line predates this story, but AC2 now claims it. Smallest regression: an `instance_identity` case with SOP Instance UID `2.25.3` followed by two NULLs, expected `InvalidValue`.
- N2, `crates/ocelli-wasm/src/remote.rs:190`. The `WrongUid` doc says "The requested or parsed identity triple disagrees". Under `stage_part10` with no requested triple it also covers a file whose own triple is unreadable, as `stage_part10`'s own doc says. Adding "or the parsed triple is unreadable" would make the enum match both routes.

## Not exercised

A release `bin/ocelli.sh wasm` rebuild. The size check ran against the decode package already on disk, whose bindings name both new exports. A waveform staged through `stage_part10`, which shares `stage_parsed` with `stage_body` but has no test of its own on this route. `gate guards` and the worker handler slice, which is F-300's.
