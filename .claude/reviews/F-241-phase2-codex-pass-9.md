# F-241 phase 2 review, pass 9

**Reviewed**: `a585ea0b..865bf11acc6b717488c0136e6a821ad6af7014be` in
`/private/tmp/ocelli-s48-f241`, branch `work/f-241-glm`. HEAD was pinned and
rechecked after inspection. The worktree was clean. The range contains two
commits, `ed6166db` and `865bf11a`, changing 17 files with 563 insertions
and 212 deletions, including generated synthetic binary fixtures.
**Author / reviewer**: GLM authored the repair under Claude's phase 2 pass 8
brief. Codex independently reviewed it without editing product or plan.
**Result**: 1 defect, 1 smell, 0 nitpicks. Phase 2 remains open. This report
does not claim the whole story complete.

## Acceptance challenged

- S1 of the exact fix-round brief: malformed hvcC arrays must not become an
  in-band fallback or an accepted configuration. Challenged truncation
  after an already valid SPS, beyond the existing empty-record test.
- R18 and R19: inspected the discard walks, codec guard and CRA distinction,
  reran their demux and native planning tests, and checked fixture bytes.
- R20: replayed the native no-parameter-sets seek refusal and inspected the
  new description flag on MP4, Annex B and transport-stream consumers.
- S3: inspected both new delta-parameter fixtures through the public sample
  table and sample-head APIs, including whether their first start is usable.
- The adjacent EOS-CRA reorder observation was checked against the actual
  output-flag rule rather than inferred from the table's raw permutations.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-codec --test video_demux` | Pinned HEAD, committed synthetic fixtures | Now | 0, 71 passed |
| `bin/ocelli.sh test ocelli-wasm --features video-worker --lib` | Pinned HEAD, native driver and fake decoder | Now | 0, 105 passed |
| `cargo clippy -p ocelli-codec -p ocelli-wasm --all-targets -- -D warnings` | Pinned HEAD | Now | 0 |
| `RUSTFLAGS='--cfg web_sys_unstable_apis' cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features video-worker --no-deps -- -D warnings` | Pinned HEAD, explicit R9 target | Now | 0 |
| Execute both committed fixture generators with temporary working directories | `craft_flag1.py` and `craft_hevc.py` at pinned HEAD | Now | 0 each, seven and eight generated files respectively agree byte for byte with committed fixtures |
| Public `demux` probe, linked to the current compiled ocelli-codec library | `hevc_flag1.mp4`, plus the two one-field variants in D1 | Now | Rust compilation 0, probe 0, both malformed variants incorrectly accepted |
| Public `demux` and `sample_head` probe of the two delta-set fixtures | Committed files, identities below | Now | Rust compilation 0, probe 0, neither first start carries the required parameter sets |
| Independent Python RBSP reader and permutation calculation | Committed `hevc_eos_cra.h265` | Now | 0, SPS reorder bound 1, raw CRA-group depth 2, output-eligible depth 1 |
| Exact fix-round brief and self-reviews 11 to 13 | Preserved Claude scratchpad and worker scratch notes | Prior claims read now | Their mutation and full-profile claims were not adopted as executions by this reviewer |

The probes wrote only temporary programs and literal synthetic variants,
deleted on exit. No product source was mutated. Test and lint exits above
come directly from the producing commands, with no output pipeline.

Fixture SHA-256 identities:

```text
hevc_cra_flag1.h265 eafe4ce8ddd7be447d57a94b68acdd49f640fd500abd95e6168acd5854fefbdd
hevc_eos_cra.h265 470ef6978b4059f0cea403938e395ccc9f8c1e9fbe2a0e7f14ce05140d5a67b8
hevc_sets_on_delta.mp4 c81fd6278347e1617d53a18c2633a70d9392ed08d15758c6d3b00952aad5e385
h264_sets_on_delta.mp4 5b4b23ca012bd62b23128d571ef1e24505c42a2571bcf5f2e50fdd24fe2d5165
```

## Defects

### D1, hvcC truncation after the first SPS is still accepted

**Where**: `crates/ocelli-codec/src/video/mp4.rs:710`, early return at
line 723, consumed by `SampleEntry::configuration` around lines 660 to 675.

**Trigger**: copy `hevc_flag1.mp4` and change its hvcC body's byte 22,
`numOfArrays`, from 3 to 4. Keep every box size, sample and other byte intact.
The fourth declared array has no bytes within the hvcC record. Repeat with
the sample entry changed from hvc1 to hev1.

**Expected / actual**: both should refuse with the named truncated hvcC
error. Both currently return a twelve-sample table with
`description_has_sps == true`. The unmodified input is the positive control
and also returns twelve samples. The public API probe produced:

```text
hevc_flag1.mp4 OK samples=12 has_sps=true
hvc1_truncated_fourth_array.mp4 OK samples=12 has_sps=true
hev1_truncated_fourth_array.mp4 OK samples=12 has_sps=true
```

**Why it is wrong**: S1 in the supplied phase 2 fix-round 8 brief preserves
truncation and out-of-range reads as named demux refusals. The new comment
at lines 654 to 655 explicitly promises whole-record validation for either
entry. `hvcc_sps` returns at the first SPS, so it never checks later array
headers or payload ranges. The discard seeder's ignored error does not
repair configuration validation. The existing test changes an empty record's
array count from zero to one, which fails before any SPS and misses this
case.

**Scope and regression**: hvc1 and hev1 share this reader. Retain the first
SPS while finishing the complete declared-array walk, then return it only
after all lengths have been checked. Add public demux cases for truncation
after a valid SPS and for a later array payload cut short, alongside an
unchanged complete-record control. Verify the returned error identifies the
hvcC truncation. The description passed onward must never contain an
unchecked tail. This is a partial repair of the prior finding, not a new
product decision.

## Smells

### S1, delta-set success probes start with a picture whose PPS is unavailable

**Where**: `craft_flag1.py:325`, especially line 331, and
`craft_hevc.py:441`, especially line 448, plus their two new success tests
in `video_demux.rs`.

Both configuration records contain no parameter arrays. Their first picture
references PPS id 0, but the first sample supplies no PPS. PPS id 0 arrives
only in the next delta sample. The public probes independently report:

```text
h264_sets_on_delta.mp4 record_has_sps=false first_start=true first_parameter_sets=false first_NAL_types=[7, 5]
hevc_sets_on_delta.mp4 record_has_sps=false first_start=true first_parameter_sets=false first_NAL_types=[32, 33, 19]
```

The HEVC availability requirement is H.265 7.4.2.4.2: a referenced PPS must
be available before activation. The first sample is consequently a malformed
start, not a conforming example of an otherwise usable stream learning a new
set from a delta sample. This is a test-fixture problem, not a demonstrated
fault in the new every-sample walk. The probes discriminate the loop change,
but give no positive case with all preceding pictures' required sets present.

**Repair**: provide an initial PPS for the first picture. Put a distinct PPS
id in the delta sample and have the later IDR or IRAP reference that id, so
the start-samples-only mutant still fails while every referenced parameter
set is available in time. Keep the existing test expectations on the later
discard and re-prove both codec mutants. Label these hand-built inputs as
header/demux fixtures rather than complete decoded-video evidence.

## Nitpicks

None recorded.

## Verified clean

The pass 8 avcC correction is present: the in-band record has eleven bytes,
PPS count zero and the profile-100 extension. Both generators reproduce the
tracked output exactly. The new configuration flag is present at every
constructor and the reset guard uses it. R20's first-group positive control
and `plan(9)` named refusal pass in the native suite. Both codec walks now
read leading parameter sets before skipping non-start samples. The new CRA
fixture contains one RASL, its signed composition offsets match the stated
order, and the cross-container comparison includes it by decode index.

The distinction between a CRA header bit and its derived discard is
consistent with H.265 7.4.7.1. The June 2026
[AVC registration](https://www.w3.org/TR/2026/DNOTE-webcodecs-avc-codec-registration-20260608/)
and [HEVC registration](https://www.w3.org/TR/2026/DNOTE-webcodecs-hevc-codec-registration-20260608/)
support the cited codec-string and decoder-record clause numbers. They do
not establish that those are the sample-entry semantic clauses. The source
keeps the unavailable ISO-text qualification, so that limitation is explicit.

### EOS-CRA observation resolved without changing its bound

The self-review's raw reorder observation is reproducible, but does not
prove a conformance defect. In
[H.265 (07/2024)](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-H.265-202407-S%21%21PDF-E&lang=e&type=items),
7.4.3.2.1 counts output-eligible pictures. Under 8.1.3, RASLs associated
with the EOS-following CRA have PicOutputFlag zero. The independently read
CRA group has POC values `[8,7,6,10,9]`. Its raw inversion depth is two.
Removing the two non-output RASLs leaves `[8,10,9]`, whose depth is one,
matching the SPS and VPS. Do not raise the bound to two on the raw-table
observation alone. This does not certify every unrelated fixture property.

## Evidence issues and limitations

GLM's final-check log again pipes clippy, tests, npm and gates through
`tail`, `grep` or `awk`, then prints `$?`. Those printed values identify the
pipeline's final stage, contrary to AGENTS.md's explicit rule. The log's
pass output is distinct from reliable command-exit evidence. The direct
reruns in this review supply exits for the demux tests, native video suite
and the two lint commands only. Other required checks still need direct
exits or correctly captured producing-command statuses before a receipt.

No browser or GPU command ran concurrently with GLM's final checks. No
actual WebCodecs decode, rendered frame identity, copy lifetime observation,
equipped-host comparison, size rebuild, corpus run or whole feature profile
was performed here. Historical mutation claims were read, not independently
re-proved. The actual wasm glue sequencing remains subject to its declared
browser evidence. Approach items 6 to 9 and the whole story's acceptance
inventory are not discharged by these phase 2 tests.

Next owner: GLM repairs D1 and S1, then an independent pass replays the
original triggers and adjacent cases. No patient data or F-273 plan was
opened. No product or plan edit, staging or commit was performed by the
reviewer.
