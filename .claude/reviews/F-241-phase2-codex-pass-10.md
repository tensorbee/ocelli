# F-241 phase 2 review, pass 10

**Reviewed**: fix 9, commits `865bf11acc6b717488c0136e6a821ad6af7014be`
to pinned `f85daaa9b00926e30c7299fa0e6c082c0b618057`, in
`/private/tmp/ocelli-s48-f241`.
**Author / reviewer**: GLM authored the repair. A separate Codex agent
independently reviewed it and changed no product or plan source.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded repair.
Pass 9 D1 and S1 are resolved. This is not whole-story acceptance.

## Source identity

HEAD remained pinned and git status remained clean before the report.
Repeated final SHA-256 checks were unchanged:

| Source | SHA-256 |
|--------|---------|
| `crates/ocelli-codec/src/video/mp4.rs` | `85804f62f5f2897f8ac867be9460b7e3d01975c9c8fb965215f7b2876f3fe1e1` |
| `crates/ocelli-codec/tests/video_demux.rs` | `a032b824f1083d236136597ecb4764b86670f08ae735f62e96a30c5ec037d2f3` |
| `craft_flag1.py` | `bb1664c5e074d68980b8e3181301b16125354656a3053a1c3b8b4fed4e4150b0` |
| `craft_hevc.py` | `c6dfc72b031fa4ee39bdd4958d8a3a966360fe82df4150057fe1fbeb269ad2a7` |
| `.claude/plans/F-241-design.md` | `e2f65dd65bed4657dcfbd656022a5e973e8c2de132f9f35f190c844803448c05` |

The two generator names in this table are under
`crates/ocelli-codec/tests/fixtures/video/`. No new GLM source change was
observed while this pass ran.

## Evidence executed by this reviewer

| Command or probe | Direct exit | Observation |
|------------------|-------------|-------------|
| `bin/ocelli.sh test ocelli-codec --test video_demux` | 0 | 73 passed |
| `bin/ocelli.sh test ocelli-wasm --features video-worker --lib` | 0 | 105 passed |
| Independent Python MP4/NAL and Exp-Golomb audit | 0 | Every picture's referenced PPS is already present in both delta fixtures. Late fourth-array body and length failures occur after three complete valid arrays |
| Both generators run by subprocess in a temporary directory | 0 each | All 17 generated fixtures byte-identical to pinned tracked fixtures |
| `git diff --quiet` for EOS-CRA bytes against base | 0 | No EOS-CRA fixture-byte change |
| Official H.265 PDF retrieval and pdftotext | 0 | Rechecked the RASL PicOutputFlag-zero condition in the pinned 07/2024 source |

The exact prompt `/private/tmp/S48-glm-F241-fix9.md`, prior independent
pass 9 and the complete repair diff were read. No browser or GPU command
ran concurrently with GLM. No feature profile or host acceptance measurement
was executed by this reviewer.

## D1, retained SPS after full declared array walk

`hvcc_sps` retains the first SPS and returns it only after every declared
array and NAL has been bounded. A later failure propagates instead of
returning the earlier SPS. The count-zero no-SPS path still returns None,
and the legitimate hev1 in-band fallback remains covered by the passing
existing suite.

The permanent public demux tests cover the original 3-to-4 declared-array
mutation with no extra bytes under hvc1 and hev1. Two generated fixtures
cover a later one-byte NAL length field and a declared eight-byte body with
only two bytes present, again under both entry kinds. Each requires the
hvcC truncation error, not an unrelated failure. The unchanged complete
record remains the positive control. An independent record walk found
VPS, SPS and PPS complete before either new failure.

## S1, availability before first use and semantic sensitivity

The independent fixture audit reads stsz sample sizes, length-prefixed NALs,
RBSP emulation prevention and Exp-Golomb PPS references, without using the
production demuxer or the generator functions. Both streams have picture
PPS references `[0,0,0,0,1,0,0,0,1,0,0,0]`. Their first sample carries PPS 0
before its own picture. The next delta carries PPS 1. Later starts at decode
indices 4 and 8 reference PPS 1 and carry no parameter sets. Thus the prior
missing-first-PPS defect is removed while a start-samples-only walk still
misses the distinct PPS needed to read the later discard flag.

The audited h264 fixture SHA-256 is
`b9217b66e660a323738b9507fd8af83bb54f3cea8a4165f7421b2baba9d2ff3c`.
The HEVC fixture SHA-256 is
`381ca295f715d00cb250dae4efb280489a2cba45efb72a5c7138a99feec9e2e4`.
This establishes parameter-set availability for the header fixtures, not a
claim that these hand-written parser fixtures decode complete pictures in
a browser hardware decoder.

The worker's scratch mutation scripts and log receipts were inspected.
The final early-return mutation has exit 101 with exactly the two new
late-array tests failing and 71 others passing. The final start-samples-only
mutation likewise has exit 101 with exactly the H.264 and HEVC delta tests
failing and 71 others passing. Two earlier S1 attempts failed to compile,
and are not semantic RED evidence. These mutation executions belong to
GLM, not this reviewer. The production walks were re-read to confirm that
only parameter sets before each sample's first VCL enter the tables.

## Spec and EOS-CRA boundary

The availability rule is supported directly by H.264 08/2024 clause
7.4.1.2.1, in addition to the fixture's PPS syntax/semantics citation.
The changed HEVC docstring correctly distinguishes raw permutation depth
from output-eligible depth. H.265's RASL output-flag rule remains the
reason the EOS-CRA raw depth of two does not require raising its signalled
bound of one. Bytes and tolerances are unchanged. The pass 9 depth analysis
is retained, rather than relabelled as a new browser observation here.
Primary references:
[H.264 08/2024](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-H.264-202408-I%21%21PDF-E&lang=e&type=items),
[H.265 07/2024](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-H.265-202407-S%21%21PDF-E&lang=e&type=items).

## Handoff

No new material finding or operator decision in this bounded diff. GLM's
remaining final checks need their own actual exit records. This review
neither certifies that battery nor marks F-241 complete. Whole-story browser
behavior, actual decoder lifecycle, equipped-host measurements and remaining
acceptance rows retain their existing owners and status.

No patient data, corpus data or F-273 plan was opened. No product/plan edit,
staging or commit was performed by this reviewer.
