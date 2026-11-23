# F-277 design review, pass 1

**Reviewed**: coordinator-repaired draft, SHA-256
`5b5c284553ca9f5c073b7ce14c117e5d433cccbf3b32ef9b25fec90af9db51c0`.
**Author / reviewer**: GLM drafted the plan, the Codex coordinator applied
the decision repair, and a separate Codex agent reviewed it independently.
**Result**: 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

Traced the proposed public frame reader through source sizing, shared pool
rollback and the unchanged viewer refusal order. Challenged source sizing
with dimensions whose sample count fits usize but whose byte count does not.
Checked that the operator's memory choice remains conditional implementation
acceptance rather than treating the decision as a passed measurement.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read current unpack, sample-count and dimension validation | `stored_pixel.rs`, `image_plane.rs` | Now | Read. Existing unpack uses checked byte multiplication beyond checked sample_count |
| Read file_window_of and pool add_frame | `preview.rs`, `auto_window.rs` | Now | Read. Length refusal precedes padding and failed adds roll back |
| Read repaired policy, acceptance and verification | Plan hash above | Now | Read. Fixed total and conditional allowance proof are explicit |
| Python integer and bound arithmetic | Literal sizes, no frame allocated | Now | 0. Overflow counterexample and unchanged radiograph harness expectation verified |

No benchmark, fixture, browser, oracle or profile was executed.

## Defects

### D1, new source-byte product lacks an explicit checked operation

Scope and Approach item 4 require checking source length against
`sample_count() * bytes_per_sample`, but do not require checked multiplication
or define overflow mapping. `sample_count()` only checks the sample product.
For a 32-bit monochrome container with both dimensions 2147483648 on a
64-bit host, sample count is 4611686018427387904, while required bytes are
18446744073709551616, outside usize. The dimensions themselves are valid
nonzero u32 values. An ordinary multiply panics in debug or wraps in release,
before the intended pre-read refusal. Existing `unpack` explicitly uses
`checked_mul` and returns LengthOverflow.

**Repair**: retain that checked byte-product contract in the new reader and
map failure to FrameRead at the new API. Add an empty-source, huge-dimensions
case, with no large allocation, and ordinary valid/short/long controls.
Assert no container is read and no pool state changes on overflow.

### D2, the per-feature final verification still requests the sprint profile

Verification says `Final: bin/ocelli.sh gate --sprint`. The canonical
WORKFLOW explicitly forbids the sprint profile while any sprint story is
open, and run-sprint requires each feature's own profile before one final
consolidated sprint verification. Following the draft literally repeats
the forbidden profile per feature.

**Repair**: name the feature verification at the final owned integration
tree, including the focused arithmetic, bench and oracle checks required by
this diff. Reserve `gate --sprint` for the coordinator after every story is
completed or carried. Do not weaken the required feature checks.

## Smells

None recorded.

## Nitpicks

None recorded.

## Verified clean

The operator choice keeps 528194192 bytes and names the widened
`2 * P * 4 MiB` pool term with a 16 MiB fixed allowance. It explicitly
requires the smaller allowance to cover the binary, stacks and measured
allocator slack and forbids increasing the total if proof fails. The
selected change cancels algebraically at P=2: eight MiB moves from fixed
allowance to the named pool term. The existing zero-budget radiograph
expectation remains 259758560 bytes. This is arithmetic, not RSS evidence.

The capped API and shared counted-sample core avoid a full-frame vector.
Source refusal order and the two-half viewer mapping are specified, with
the unreadable-padding plus short-source case. The 1048577 constant frame
reads 524289 samples at stride two. The measurement procedure fixes paired
run counts, validity checks, base slack and changed-tree spread ordering,
and names a one-byte-per-pixel mutant that must be detected. The public API
change is acknowledged and no unrelated total increase is selected.

## Limitations and handoff

The instrument and numerical experiment remain implementation work. Neither
the paired HWM measurements nor the equipped resident-memory observation
nor the 16 MiB allowance proof passed during this review. Conditional proof
is an acceptance obligation, not a reason to request the same operator
choice again. This bounded pass does not recertify every historical OS or
allocator claim in the 1608-line draft.

Repair the checked sizing and profile instruction, then independently
review them. No patient data or F-273 plan was opened. No plan/product edit,
staging or commit was performed by this reviewer.
