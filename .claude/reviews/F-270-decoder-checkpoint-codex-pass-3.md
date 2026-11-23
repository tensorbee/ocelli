# F-270 independent decoder checkpoint, pass 3

Reviewed 2026-11-15. Bounded repair review, not whole-story approval.

**Author**: GLM, product and tests. Root Codex authored the approved design
amendment. **Reviewer**: independent Codex agent `/root/review_f241_identity`,
with no F-270 implementation or design authorship.

**Result**: 1 defect, 0 smells, 0 nitpicks. All three pass-2 findings are
closed on their reviewed behavior. A scoped mandatory formatting failure
remains. The checkpoint is not yet clean, and whole-story acceptance remains
separate.

## Identity and coverage

Reviewed exact 123-path staged tree
`999cdd401355ebf5e89feecba03f863b390c55fc` in
`/private/tmp/ocelli-s48-f270`, base/HEAD
`bcb40b67de72f7682c7499105e0a81e369389726`. Independently compared the
complete read-only index inventory with the tree before tests and at the
end. They match. No unstaged or nonignored untracked files remain in the
author worktree. Plan SHA-256 is the approved
`d63b1f1a64f2bf1f50a73bd46ebfe9fa482da01d8bcb51cf2759acbe96a6b06e`.

Read the current handoff end and the returned runner transcript
`/private/tmp/S48-glm-F270-pass2-repairs.log`, including its failed QCD
length construction and mutation/restoration attempts. Inspected all ten
paths changed relative to checkpoint tree `20f9138023563094e2cdacae9b62c48de06ecd7f`
and their provider/consumer context. The full earlier plan, repository
instructions, microscope command and canonical DICOM skills were already
read in the preceding reviews.

Selected source SHA-256 identities:

| File | SHA-256 |
|---|---|
| Vendored `codestream.rs` | `f514a13d20f9bc6c2d6d8cdb07e0f755fc7acccc7c518c0c5d9900150839be62` |
| Vendored `subband.rs` | `6cf760746568afca47002d7e2ac983bb89d110fe8436293e0c0920eca94e6ab0` |
| Vendored `wavelet.rs` | `e83c6a0152fa42bcb3d1669ab11db9efa9e8e93b4c23386e8a5f55a870fa06f0` |
| Vendored `packet/reader.rs` | `f0d79867d2b52ed0df4dd61f5a7b20eb029ecf55fcb2ac514e5f186664e77de4` |
| `crates/ocelli-codec/tests/jpeg2000.rs` | `1ca023dee4b8444b62a8b19f1ffd63f1b9b8bc23ea88b685463e37cc3b587f49` |

Own isolated archive, harnesses, command logs and mutation records are under
`/private/tmp/F270-pass3-review`. All product mutations were confined there.
The four mutated provider files were restored and compared byte for byte
with the staged candidate. No author product, plan or index was edited.

## Own checks and execution

Native macOS aarch64, rustc 1.97.1. Node 24.13.0 executes plain WebAssembly.
No browser, GPU, timing or whole-profile run occurred. Every exit below is
the actual command status, not the end of a pipeline.

| Command or control | Exit | Observation |
|---|---|---|
| `bin/ocelli.sh test ocelli-codec --test jpeg2000` | 0 | 27 tests |
| Same with `--release` | 0 | 27 tests |
| Direct offline locked vendored `cargo test --lib`, target outside vendor | 0 | 350 debug tests |
| Same with `--release` | 0 | 350 release tests |
| `bin/ocelli.sh clippy ocelli-codec` | 0 | Complete codec all-target selection |
| Supplemental generator verification | 0 | 17 assets byte-identical |
| Matrix generator verification | 0 | 42 codestreams and references byte-identical |
| `bin/ocelli.sh gate pins` | 0 | Recorded provenance and hashes accepted |
| `python3 scripts/tests/test_pin_and_size_check.py` | 0 | 25 tests |
| `cargo fmt -p ocelli-codec -- --check` | 1 | D1 below, codec test formatting |
| Isolated wasm32 harness build and Node baseline | 0 each | Actual public adapter and actual shared-helper boundary observations |
| Wasm old-helper build / Node mutant | 0 / 1 | Semantic level-32 trap and helper failures |
| Wasm exact-restoration build / Node rerun | 0 / 0 | Same module hash and all baseline observations restored |

These are own executions. The author's final staged prose, content and
vendor-tests gate receipts remain separately attributed historical results.
`checks.json` and individual logs retain this pass's commands and exits.

## Pass-2 findings closed

**D1, checked geometry**: `parse_cod` rejects 33, 64 and 255 before their
levels can reach layout, precinct or transform geometry. Both image decode
consumers obtain their level from this marker parse. The parser test checks
the specific field refusal and accepts 0 and 32. The shared unsigned helper
returns zero for zero, one for nonzero input at or beyond the target width,
and otherwise computes quotient plus a nonzero-remainder indicator. That
avoids both an oversized shift and the old overflowing ceiling numerator.

For the accepted decode level range, signed B-15 offset powers are at most
2^31 and divisors at most 2^32. The coordinates arise from SIZ's u32 fields
and true tile bounds. The signed numerator and division remain within i64.
The zero-level path does not enter the detail-band offset calculation. The
new documentation states this local decode proof, rather than claiming
arbitrary public transform parameters or all malformed inputs are safe.

The permanent public control correctly reads the old QCD length as
big-endian and replaces exactly that segment with matching `3*N+1` entries.
It now reaches the intended geometry in the mutation. The level-32 edited
stream returns a defined refusal, preserves its sentinel and permits an
exact valid retry. The same holds for 33, 64 and 255. These remain robustness
inputs, not established fully valid codestreams.

**D2, test lint denials**: fixture reads and both matrix accessors now return
fallible results. All consumers propagate errors. The AC10 truncation uses
checked slice access. Source comparison confirms the original assertions
and fixtures are retained. Outside the added boundary test, the sequence of
assertion macros is unchanged. Actual all-target clippy passes without a
new waiver or a gate edit.

**D3, factual comments**: the generator and adapter/reader comments now
correctly describe the even 1x1 as positive geometry coverage and the varied
1x2 as the effective empty-band-shortcut discriminator. The level-1 reduced
y upper endpoint is 33. Own M3 replay below confirms those roles. No fixture
bytes, expectations, matrix pins or tolerances changed.

## Mutations and actual wasm32 boundary

Each isolated mutation began from GREEN, failed semantically and was restored
to exact provider bytes with a passing rerun. Records are in `mutations.json`.
The F-270 adapter selection contains 15 tests.

| Mutation | Own RED | Restored GREEN |
|---|---|---|
| G1 removes only the new field refusal | Public decomposition control exits 101 at downstream `subband.rs:74`, subtraction overflow. Named parser test also exits 101 | Public control exits 0 |
| G2 restores old unsigned ceiling | Both native totality tests exit 101, shift overflow at width and addition overflow at maximum input | Both exit 0 |
| M1 removes the coefficient-domain guard | Public QCD control exits 101, debug shift panic and release unexpected `Ok(())` | Debug and release exit 0 |
| M2 restores unconditional packet headers | Exactly odd singleton and single-zero-axis tests fail with 32768 versus 32769, exit 101 | 15/15 exit 0 |
| M3 adds the all-empty-bands skip | Only varied 1x2 fails, `[157,157]` versus `[0,313]`, exit 101. Even 1x1 stays green | 15/15 exit 0 |

The G1 downstream panic is mutation evidence that the new guard protects the
signed range proof. It is not a remaining panic of the restored product.
The author's earlier observation named multiplication overflow. This pass's
exact observed operation was subtraction overflow at the same signed-offset
site. No claim depends on those diagnostic strings being identical.

Reused the preceding independent public-adapter wasm harness, with its
matching-QCD construction, rebuilt against the isolated new source. For
direct helper testing, added a reviewer-only export in the isolated vendored
library root that calls the actual shared helper. It does not reimplement
the arithmetic. That export is absent from product source and is not a
shipped boundary or size claim. The standalone harness lock and sources
are retained with the generated modules.

Own Node results: level 0 returns 4, indicating successful decode and valid
retry. Levels 30, 31, 32, 33, 64 and 255 return 7, indicating refusal,
sentinel preservation and valid retry. Eleven actual wasm32 helper cases
also pass: zero at exponents 0, 31, 32 and 33, u32 maximum at 0, 1, 31, 32
and 33, `(66,32)`, and `(1,u32::MAX)`. The extreme outputs match the direct
integer derivation, including ceiling of u32 maximum divided by two as
2^31 and ceiling at exponent 31 as two.

With only the shared helper reverted, retaining the field guard, Node exits
1. The public level-32 caller traps and nine helper cases fail. Counts above
32 still refuse through the retained guard. Exact restoration returns Node
0 and the same generated module SHA-256 as baseline:
`9c2b0705317919985017372e77135c0f35053e62ac347fb1cf400cad970568d1`.
The mutant module SHA-256 is
`586a5d5f7f5bff0916138c0991153004eb2ae556ef09a978440168fec59e82be`.
`wasm-cycle.json`, generated modules, source and Node JSON retain the proof.
This is actual plain wasm32 execution, with no browser or GPU claim.

The author's initial little-endian QCD-length construction produced an
unrelated structural refusal and masked the combined mutation. It remains
a failed setup, not semantic RED. Their piped diagnostic statuses also do
not replace this pass's directly captured mutation exits. The current
big-endian control and own G1/G2 observations supply the required evidence.

## D1. The changed codec tests still fail mandatory formatting

**Where**: `crates/ocelli-codec/tests/jpeg2000.rs`, including the new boundary
assertions and the fixture-read edits at lines 1309, 1329, 1350, 1372 and
1391. Several independent `let` statements were joined onto one line by
the fallibility repair. Own `cargo fmt -p ocelli-codec -- --check` exits 1
and identifies only this codec test file. Log: `fmt.log`.

The wrapper's mandatory fmt gate runs `cargo fmt --all --check`, so this
scoped failure is a concrete outstanding gate issue, not a preferred style.
Other formatting differences in the same file predate this repair round,
but the joined statements and new assertions are newly introduced here.
F-270 owns the file and must format it before claiming a clean checkpoint.

**Repair and regression**: run the normal formatter over the owned codec
test file, preserving tokens, tests and fixture expectations. Stage the
result, confirm the scoped format check and affected tests pass, then
obtain the narrow fresh review of that mechanical diff. Do not change the
fmt gate. This finding does not reopen the closed arithmetic or lint
behavior and requires no new design decision.

## Remaining acceptance and handoff

The coefficient-domain controls and zero-precinct controls retain their
prior semantics, with fresh mutation proof above. Original matrix and
supplemental asset regeneration is exact. The corrected comments agree
with their observed discriminatory cases. No new algorithm defect or smell
was established in this bounded repair.

GLM or the coordinator owns the formatting-only repair and its fresh review.
Final 42-case three-column LLD record, marker-only damage catalogue, quiet
AC12 timing, full feature profile and integration remain open as before.
The varied 65 by 63 source assertion remains unqualified. This review did
not rerun the whole marker catalogue or claim complete malformed safety.

Only isolated scratch evidence and this canonical report were written.
No patient data, corpus/data, F-273 plan, forbidden source, nested agent,
source/index edit, commit or push was used.
