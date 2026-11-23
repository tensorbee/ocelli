# F-270 independent decoder checkpoint, pass 2

Reviewed 2026-11-15. Bounded repair review, not story approval.

**Author**: GLM, implementation, tests and supplemental generator. Root
Codex authored the reviewed design amendments and fixture qualification.
**Reviewer**: independent Codex agent `/root/review_f241_identity`, with no
F-270 implementation or design authorship.

**Result**: 3 defects, 0 smells, 0 nitpicks. Pass 1's coefficient finding
is closed for its specified domain. Its qualified packet-domain finding
is closed on the retained small geometry controls. Checked geometry,
clippy and factual test documentation still need repair. No checkpoint or
whole-story approval is supplied.

## Source identity and scope

Reviewed `/private/tmp/ocelli-s48-f270`, base/HEAD
`bcb40b67de72f7682c7499105e0a81e369389726`, full 123-path staged tree
`20f9138023563094e2cdacae9b62c48de06ecd7f`. Independently compared every
read-only index entry to the complete tree listing before execution and
after the probes. They match. The unstaged diff is empty and the initial
nonignored untracked inventory is empty. No index mutation or write-tree
operation was used.

Read the canonical instructions and microscope command, approved plan,
four prior reports named in the assignment, and the current worker handoff.
Loaded canonical DICOM expert/tooling instructions before fixture work.
The full provider/consumer union supplies context, while this pass focuses
on the coefficient bound, packet presence, their permanent controls and
provenance repairs relative to the frozen first implementation.

| Reviewed file | SHA-256 |
|---|---|
| Worker `.claude/plans/F-270-design.md` | `7ac0ef76ec93437f9072c5d43be88c9982fd64f10231b21c36b4991ac1c0cc6e` |
| Vendored `ebcot/decoder.rs` | `d5205837574b4efdc09298980042f2d8ebd60956549b86e230a00989dfce9d06` |
| Vendored `packet/reader.rs` | `4002ff0e607033b1353fea55ae9d40f7b75d6bea5da8b1f9b6b3268cad30e867` |
| `generate_jpeg2000_zero_domain.py` | `45dcc325655924fd550f8238bcd0d800fc57e7f82bbc01c25a0a1467af3364f6` |

Isolated source was extracted directly from the staged tree under
`/private/tmp/F270-pass2-review/source`. A separate actual-base archive
is under `base-source`. Product mutations and reviewer diagnostic tests
were confined to those copies, with separate output directories outside
both author source and vendor. Mutated provider bytes were restored and
compared exactly with the candidate after execution.

## Own execution

Host: native macOS aarch64, rustc 1.97.1, Node 24.13.0 for plain WebAssembly
execution. No browser, GPU or timing acquisition ran. Every exit below is
from the actual process, not the last command of a pipeline.

| Command or selected control | Own exit | Observation |
|---|---|---|
| `bin/ocelli.sh test ocelli-codec --test jpeg2000` | 0 | 26 tests |
| Same with `--release` | 0 | 26 tests |
| Direct offline locked vendored `cargo test --lib`, target directory outside vendor | 0 | 347 debug tests |
| Same with `--release` | 0 | 347 release tests |
| Supplemental generator, verification mode | 0 | All 17 assets reproduce byte-identically |
| Original matrix generator, verification mode | 0 | All 42 codestreams and references reproduce exactly |
| Independent varied 1x2 OpenJPEG encode and decode | 0 each | Known source `[0,313]`, exact generated codestream and reference bytes |
| `bin/ocelli.sh gate pins` | 0 | Current recorded hashes accepted |
| `python3 scripts/tests/test_pin_and_size_check.py` | 0 | 25 tests, including negative probes |
| `bin/ocelli.sh clippy ocelli-codec` | 101 | D2 below, two F-270 test denials |
| Same clippy on the unmodified actual-base archive | 0 | The two denials are absent on base |
| Native public decomposition diagnostic, current debug/release and actual-base debug | 0 diagnostic status | Caught actual panics described in D1, not passing refusal evidence |
| Isolated public-adapter wasm32 harness build | 0 | Real adapter dependency, no wasm-bindgen or browser shim |
| Node plain WebAssembly harness | 0 diagnostic status | N30/31 atomic errors and retry, N32/64/255 actual traps |

The first base-clippy attempt accidentally included this reviewer's appended
public diagnostic. It exited 101 on three diagnostic indexing expressions.
That setup is not baseline product evidence. Restoring the test file to its
exact base blob and rerunning gave exit 0. The failed setup is preserved in
the tool history and is not conflated with D2.

## Closed prior findings and mutation evidence

The positive-pass guard runs before affected shifts and signed conversion.
The budget is now `u32` end to end, removing the reader's `as u8` truncation.
For P at most 31, each magnitude bit is at most bit 30 and their union is at
most `i32::MAX`. Both signs fit. The encoder/decoder control independently
starts with positive and negative `i32::MAX`. The 32, 37 and 255 rejection
controls and zero-pass 255 all-zero acceptance run in debug and release.
The public malformed-QCD test returns `DecoderFailure`, preserves the
sentinel and successfully decodes its valid 71 by 71 sibling into the same
buffer. This closes pass 1 D1 within the explicit coefficient support
contract. It does not prove later transforms safe on every extreme input.

Packet presence is checked before LRCP header availability and parsing.
The either-axis rule is correct and the qualified odd singleton, x-only,
y-only and even singleton controls pass. The multi-precinct refusal and
ordering remain in place. This closes the qualified packet-consumption
failure on those domains, subject to D1's separate arithmetic boundary.

Replayed mutations against the isolated exact staged source, preserving
baseline 0, semantic RED and exact-restoration 0. Records and complete logs
are in `/private/tmp/F270-pass2-review/mutations.json` and its named logs.

| Mutation | Selected observation | Exit / restoration |
|---|---|---|
| M1 removes only the magnitude guard | Public QCD test panics in debug and returns unexpected `Ok(())` in release. Vendored refusal test also fails in both profiles | 101 each. Restored public debug/release 0 |
| M2 removes the resolution-presence skip | Among 14 F-270 adapter tests, only odd singleton and single-zero-axis controls fail, with 32768 instead of 32769 | 101, restored 14/14 exit 0 |
| M3 adds skip when all resolution bands have zero width or height | Among the same 14 tests, only varied even 1x2 fails, giving `[157,157]` instead of `[0,313]`. Even 1x1 still passes | 101, restored 14/14 exit 0 |

The baseline EBCOT selection also passes 15 tests before mutation. These
are real assertions failing on wrong behavior, not compiler errors or
already-red baselines. Older 19-mutation evidence remains attributed to the
previous source and is not relabelled as a rerun here.

## D1. The checked geometry obligation still reaches unchecked shifts

**Where**: new `packet/reader.rs:85` to `:97`, through newly exposed
`subband.rs:55`, into unchanged `wavelet.rs:31` to `:32`. The earlier
`subband_layout_at` path at reader line 350 already invokes the same helper.
`codestream.rs:621` accepts the raw decomposition byte without its field
bound. The new packet-presence helper therefore does not establish the
plan's checked, target-width-safe geometry requirement.

**Native actual trigger**: start from tracked `rev16_n1_full.j2k`, change
COD's decomposition count to 64 or 255, and replace style-0 QCD with the
matching `3*N+1` entries, exponent 16 and guard 2. Through the public
lossless adapter the current debug and release implementations panic at
`1usize << k`, instead of returning `Err`. The diagnostic catches the
panic, observes the output still at its sentinel, then decodes the valid
sibling successfully into that same buffer. Counts 31, 32 and 63 return
`DecoderFailure` on native. The same actual public 64/255 panic reproduces
on the bcb40b67 base. Logs: `current-shift-debug.log`,
`current-shift-release.log` and `base-shift.log` under the review scratch.

**Target-width boundary**: independently built an isolated wasm32 cdylib
calling the real public adapter, then executed it in Node WebAssembly.
Counts 30 and 31 return an error with unchanged sentinel and valid retry.
Count 32 traps with `RuntimeError: unreachable`, as do 64 and 255.
`wasm-public-results.json`, the harness source and build log retain this
actual target observation. A separate exact-helper wasm probe also traps
at `(n,k)=(66,32)` and on addition at `(u32::MAX,1)`.

Visually checked T.800 (06/2019), printed page 28, Table A.15, physical
page 36: the decomposition field allows 0 to 32. Thus 64/255 are malformed
field controls, while 32 is within the specified field range. None of
these header edits establishes that the complete modified codestream is
well-formed, and no successful decode is expected from its retained packet
bodies. The required behavior is safe arithmetic and a returned refusal.

**Scope and repair**: this is a confirmed inherited public parser/arithmetic
failure, not a newly introduced panic caused solely by the skip branch.
The new helper reuses the unsafe arithmetic, and the accepted amendment
explicitly requires a target-width-safe permanent implementation. Make the shared ceiling-by-power-of-two calculation total for reachable
exponents, and check the related endpoint and signed-offset calculations
at the accepted maximum and reference-grid endpoints. The retained
`b15_domain_start` and `ceil_div_i64` also contain signed shifts, so changing
only the first observed expression must not leave the same controls
panicking later. The coordinator owns the bounded design choice. This
finding does not require an unrelated decoder redesign or a silent parser
acceptance-policy change. Preserve named atomic refusal, valid retry and
normal zero/empty-domain controls. Add native debug/release and actual
wasm32 boundary regressions. Do not infer that rejecting 33+ alone repairs
32 on wasm32 or makes all malformed streams safe.

## D2. F-270's test additions fail the required clippy command

**Where**: `crates/ocelli-codec/tests/jpeg2000.rs:841` to `:847`,
`fixture_bytes` uses `expect`, and line 1211 slices the truncation control
without checked access. Own `bin/ocelli.sh clippy ocelli-codec` exits 101
with `expect_used` and `indexing_slicing` denials. Log: `clippy.log`.

Both constructs are present in the frozen first F-270 implementation,
but absent at the actual bcb40b67 base. Unmodified actual-base clippy exits
0, recorded in `base-clippy.log`. They are inherited by this repair pass
from earlier F-270 work, not inherited repository-baseline defects.
F-270 still owns them. Repair the tests using checked access and propagated
fixture-read errors, preserving their semantic assertions. Rerun clippy and
the affected tests. Do not add suppressions or weaken a gate.

## D3. Supplemental comments overstate the 1x1 control and misstate a domain

**Where**: `generate_jpeg2000_zero_domain.py:48` to `:49`,
`jpeg2000.rs:1270` to `:1276`, and reader test comment lines 712 to 716
claim the even 1x1 control must fail an empty-band shortcut. Own M3 shows
it stays green, exactly as the current handoff already discloses. The
varied 1x2 control is the effective discriminator. Keep the useful 1x1
positive geometry control but describe its actual coverage.

The generator's docstring at line 53 and build comment at line 308 give
resolution 1's 1x2 reduced domain as `[32,33) x [32,34)`. With original
extent `[64,65) x [64,66)` and exponent 1, B-14 gives
`[32,33) x [32,33)`, since `ceil(66/2)=33`. The nonempty classification
and fixture behavior are correct, but the stated endpoint is false.
Correct these comments without changing fixture bytes or expected values.
These are factual claims under microscope severity, not style preferences.

## Verified clean and remaining evidence

Independently encoded the new even-origin 1x2 source as explicit big-endian
unsigned words 0 and 313. OpenJPEG encode and decode each exit 0. The
codestream matches the tracked bytes exactly, SIZ is
`(65,66,64,64,64,64,64,64)`, PGX is `PG ML + 16 1 2` with those exact
samples, and the tracked reference is their little-endian representation.
Both OpenJPEG binary hashes match the qualified 2.5.4 tools. This supplies
an independently qualified source for the M3 discriminator.

Visually inspected the retained T.800 (08/2002) physical pages 65 and 66,
printed pages 49 and 50. B-16's zero-axis piecewise case and B.6's explicit
no-packet versus existing-empty-precinct distinction support the logic.
Independent B-14 arithmetic gives the odd singleton domains `[17,17)`,
`[33,33)`, `[65,66)`. The same reasoning applied independently to each axis
supports the x-only and y-only controls. The approved full matrix generator
and JSON are byte-identical to the frozen first implementation. Their
regeneration and the old adapter controls pass with no pin or tolerance
changes. Provenance and pin tests accept the current tree.

Prior qualification reports and the coordinator's broader PDF/float/matrix
receipts remain prior evidence. This limited fresh primary-source check
does not claim completion of every AC14 clause or the full three-column
measurement table. The original varied 65 by 63 source assertion stays
unqualified. Failed strip encodes and the earlier endian/setup mistakes
are not promoted to gold. No corpus data was accessed.

GLM should repair D1 to D3 through the coordinator's design and independent
review loop. The shared workflow already requires checked arithmetic,
meaningful mutations and actual command exits. The missed steps are target
boundary validation, checking clippy against the true base and reconciling
the comments after the discriminating fixture was added. No new workflow
rule is needed to restate those obligations.

Whole-story work remains separate: final 42-case three-column LLD table and
candidate digests, marker-only damage catalogue with pixel classification,
AC12 controlled timing, remaining feature verification and integration.
This pass did not run the catalogue, timing, browser, GPU or whole profile.
No author source, plan, index, status, commit or publication changed. Only
isolated scratch evidence and this canonical review were written.
