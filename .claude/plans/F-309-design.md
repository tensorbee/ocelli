# F-309, Platform-aware corpus decode digests

**Status**: approved
**Epic ref**: E2.9
**Sprint**: S52
**Estimate**: 1w (provisional, about 3 days of work)

## Normative source, transcribed

### The operator's ruling, 2026-12-08

Quoted as relayed for this design round:

> Do not edit the existing Mac digests in corpus/decode-digests.tsv. The Mac arm64 digests stay authoritative for the equipped verification on the Mac, where all seven rows pass.
>
> The decode-digest check records the platform and the imagecodecs version with each lossy digest, keeps lossless rows exact (one digest) on every platform, and lets Linux carry its own REVIEWED digests instead of a standing exception.
>
> It is in S52 first because /complete-feature needs a /verify feature profile (--floor plus corpus) recorded at each story's tree, verify_ledger.py assert refuses corpus=fail, and a Linux corpus run may not be recorded as pass while these rows fail.

### The backlog row, `docs/sprints/BACKLOG.md`

| F-ID | Epic | Sprint | Story | Layer | Estimate | Depends |
|------|------|--------|-------|-------|----------|---------|
| F-309 | E2.9 | S52 | Platform-aware corpus decode digests: corpus/decode-digests.tsv records the platform and the imagecodecs version beside each lossy row's decode digest, lossless rows stay one exact digest on every platform, and Linux x86_64 carries its own reviewed digests for the seven lossy JPEG 2000, HTJ2K and JPEG XL rows instead of a standing exception, with the Mac arm64 digests unchanged and authoritative for the equipped verification | Test | 1w | - |

The `allocation.json` notes add: "Ocelli's decoders are not involved. Until this lands, corpus/decode-digests.tsv is not edited, the Mac digests stay authoritative, and a Linux gate corpus run is never recorded as passing."

### HLD section 25 and 25.1, `docs/hld/22-testing-and-tolerance.md`

| **Layer** | **What it proves** | **Where it comes from** |
|----|----|----|
| Conformance | Each transfer syntax decodes correctly | Published DICOM test corpora |

> Write it down once and hold it. Tuning tolerance per failure is how a suite stops meaning anything.

> A tolerance change is a pull request with a rationale, reviewed like code.

### Decision D14, `docs/hld/11-decision-log.md`

| D14 | Attestation claims measured divergence | Claim bit-exact reproducibility | Honest, publishable, and actually achievable |

### Deviation D-05, `docs/hld/DEVIATIONS.md`

> The corpus lives under ignored `corpus/data`, with a committed manifest of per-case checksums and metadata

### Today's check, `scripts/corpus_check.py`

`DECODE_HEADER = "path\tfile_sha256\tdecode_sha256"`. `verify_decode_digests` reads one row per path, refuses a duplicate path, and for each name in the route module's `READ_BACK` compares `routes.decode_array_sha256(routes.read_back(dataset, name))` with the single recorded digest, after the file's own SHA-256 matches the manifest. The route module is `scripts/tests/test_corpus_synth.py`. Its `decode_array_sha256` hashes `"{dtype.str} {shape}\n"` followed by the C-contiguous bytes.

The routes that matter here, from `READ_BACK`:

| Rows | Route | Library that does the arithmetic |
|------|-------|----------------------------------|
| `j2k_lossy*`, `htj2k_lossy*` | `pylibjpeg` | pylibjpeg-openjpeg 2.5.0, bundling OpenJPEG 2.5.0 |
| `jpegxl_lossy*`, `jpegxl_xyb_rgb8` | `jpegxl` | imagecodecs 2026.10.10, bundling libjxl 0.12.0 |
| `jpeg_baseline_rgb8*`, `jpeg_extended_12*` | `jpeg8-rgb`, `jpeg8` | imagecodecs, libjpeg-turbo 3.2.0 |
| `jpegls_*near_lossless*` | `pyjpegls` | pyjpegls 1.5.1, CharLS |

So the J2K and HTJ2K rows are not decoded by imagecodecs at all. The ruling's "imagecodecs version" is honoured on every lossy row, and the route's own package is recorded beside it (decision 3 below).

### The Mac's recorded lossy errors, the provenance of every bound below

- `scripts/tests/test_corpus_synth.py`, above `TRANSFORM_MAX`: "JPEG 2000 at ratio 20 gives 0.00003, HTJ2K at qstep 0.001 gives 0.00063". Against a 16-bit full scale of 65535, 2/65535 is 0.0000305 and 41/65535 is 0.000626. 1 or 3 would print 0.00002 or 0.00005, and 40 or 42 would print 0.00061 or 0.00064, so the recorded figures are exactly 2 and 41 stored units.
- `crates/ocelli-codec/tests/jpegxl.rs`: `const IMAGECODECS_LOSSY_ERROR: u32 = 18`, "imagecodecs `jpegxl_decode` of `jpegxl_lossy_12.jxl` against the 12-bit ramp".
- `scripts/tests/test_corpus_synth.py`: `JPEGXL_XYB_MAX_ABS = 21`, "This ceiling is that encode's measured maximum absolute error".

All three were measured on the Mac before the S52 development host moved to Linux.

## What the specification does not cover

The HLD says nothing about decode digests or host platforms. Every decision below is this plan's, made under the operator's ruling.

1. **Table format, a migration that keeps every Mac digest byte-identical.** New header `path\tfile_sha256\tplatform\tdecoder\tdecode_sha256`. A lossless row has platform `any` and decoder `-`. Every existing lossy row becomes `darwin-arm64` with the Mac's decoder identity. No `decode_sha256` or `file_sha256` value changes. A permanent test reconstructs the pre-migration file from the migrated rows and asserts its SHA-256 (AC1).
2. **Platform key** is `f"{sys.platform}-{platform.machine()}"`, giving `darwin-arm64` and `linux-x86_64`. Python's version is not in the key, because the arithmetic is in the compiled codec and the wheel versions below pin it. `linux-aarch64` is a distinct key from `darwin-arm64` on purpose.
3. **Decoder identity** is a comma-separated `name=version` list read from `importlib.metadata.version`: always `imagecodecs`, as the ruling requires, plus `pylibjpeg-openjpeg` for the `pylibjpeg` route and `pyjpegls` for the `pyjpegls` route. Bundled library versions (OpenJPEG, libjxl, libjpeg-turbo, CharLS) are not separate fields, because on one platform key a wheel version selects exactly one wheel, whose hash `uv.lock` pins. pydicom is not in the identity, because it only splits Fragments. The Mac rows' identity is taken from `pyproject.toml`'s exact pins and `DECODED_WITH`, which the Mac asserted: `imagecodecs=2026.10.10` plus `pylibjpeg-openjpeg=2.5.0` or `pyjpegls=1.5.1`.
4. **Which rows are lossy** is the manifest transfer syntax in `corpus_synth.LOSSY_TRANSFER_SYNTAXES`, read through the route module, which already imports `corpus_synth`. That is sixteen rows, including JPEG-LS near-lossless. `.111` recompression is not in the set and stays one exact row. Linux carries sixteen platform rows, nine of whose digests equal the Mac's and seven of which differ, as the operator decided on 2026-12-08.
5. **Row selection.** For a lossy path the check uses only the row whose platform equals the running key. There is no fallback to another platform or to `any`. A missing row fails naming the running key and the keys that do exist.
6. **The review rule**, the tolerance decision the ruling authorises (see "Review rule" under Approach). Applied on every run of `--decode-digests` and again, with two extra observations, by the record command.
7. **Decoder identity drift fails.** If the running identity differs from the selected row's, the lossy row fails naming both, so a codec bump is a deliberate re-record and never a silent digest change.

## Problem and reproducer

On this host (Linux x86_64, Python 3.12.3, imagecodecs 2026.10.10, pylibjpeg-openjpeg 2.5.0, every input file matching the manifest), `bin/ocelli.sh gate corpus` fails only in `python3 scripts/corpus_check.py --decode-digests`, on `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm`. Digest prefixes, Linux against the table: `j2k_lossy` `4c06b095` against `0f26228e`, `htj2k_lossy` `ea1187d8` against `00ad67d4`, `jpegxl_lossy` `353e34e2` against `859a45a9`, `jpegxl_xyb_rgb8` `773bff18` against `4c095a5e`. Each `_empty_bot` twin digests the same as its source here, as on the Mac.

The decoders are deterministic per platform and the irreversible wavelet and VarDCT paths use floating point, so arm64 and x86_64 builds round differently. A single digest per file cannot hold on both hosts, and today the only alternatives are a failing Linux corpus record or an unrecorded exception. Without this story no S52 story can complete on the Linux host.

## Scope, API and compatibility

In scope:

- `corpus/decode-digests.tsv` migrated to the five-column format, then sixteen reviewed `linux-x86_64` rows appended by the new command.
- `scripts/corpus_check.py`: `DECODE_HEADER`, `platform_key() -> str`, `decoder_identity(route: str) -> str`, `LOSSY_REVIEW_MAX_ABS: dict[str, int]`, `SECOND_DECODER_MAX_ABS: dict[str, int]`, `review_lossy(name, decoded, reference) -> list[str]`, a rewritten `verify_decode_digests`, and `record_platform_digests(rows) -> int` behind `--record-platform-digests`.
- Tests, guard catalogue entries, `docs/lld/corpus.md`, `corpus/README.md`.
- At completion, the backlog row's "seven lossy" wording is reworded to all sixteen lossy rows, per the operator on 2026-12-08, through `/complete-feature`.

Non-goals: no change to any Mac digest value, to the manifest, to `corpus_synth.py`, to the read-back routes, to Ocelli's Rust decoders or to the oracle. No `--force` and no overwrite path. No tolerance change to `TRANSFORM_MAX`, `YBR_EIGHT_BIT_MAX` or `JPEGXL_XYB_MAX_ABS`.

Compatibility: `bin/ocelli.sh gate corpus` keeps its invocation. A checkout with the old three-column table fails on the header, which is the intended refusal.

`LOSSY_REVIEW_MAX_ABS`, keyed by source case name, with `_empty_bot` names resolved through `corpus_synth.EMPTY_BOT_CASES`:

| Case | Bound | Source of the value |
|------|-------|---------------------|
| `j2k_lossy.dcm` | 2 | Mac comment 0.00003, see Normative source |
| `htj2k_lossy.dcm` | 41 | Mac comment 0.00063 |
| `jpegxl_lossy.dcm` | 18 | `IMAGECODECS_LOSSY_ERROR` |
| `jpegxl_xyb_rgb8.dcm` | 21 | `JPEGXL_XYB_MAX_ABS` |
| `j2k_lossy_ybr_ict.dcm` | 2 | Mac digest equals Linux digest, so the Mac array is the measured one |
| `htj2k_lossy_ybr_ict.dcm` | 1 | as above |
| `jpeg_baseline_rgb8.dcm` | 4 | as above, and the existing comment's 4 of 255 |
| `jpeg_extended_12.dcm` | 2 | as above, and the comment's 2 of 4095 |
| `jpegls_near_lossless.dcm` | 3 | as above, inside `JPEG_LS_NEAR` |
| `jpegls_banded_near_lossless.dcm` | 0 | as above |

`SECOND_DECODER_MAX_ABS`: `jpeg2k` 0 for the four J2K rows through `imagecodecs.jpeg2k_decode`, `htj2k` 1 for the three HTJ2K rows through `imagecodecs.htj2k_decode`. Used only by the record command.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `bin/ocelli.sh gate corpus` | `verify_decode_digests` | unchanged chain, after file digests | `OK: N syntax decode digests match on <key>` or `FAIL: decode digests` with named rows |
| `/verify` feature and sprint profiles, `verify_ledger.py assert` | the `corpus` gate | `corpus=pass` only when the gate exits 0 | ledger record |
| Operator, new host | `record_platform_digests` | refuses unless every review passes | appended rows, or nothing written |
| `scripts/tests/test_corpus_synth.py` | `READ_BACK`, `read_back`, `decode_array_sha256`, `corpus_synth` | unchanged, still the route owner | none new |
| `corpus_tests` gate | `test_corpus_check.py`, `test_corpus_synth.py` | runs the new cases | red on any mutation in AC rows |
| Guard census and probe | `scripts/guards/catalogue.py` | new refusals and two declared constants | census green only with the recorded count |

Owner of platform selection and decoder identity: `corpus_check.py`. Owner of the bounds: `corpus_check.py`, declared in the census `CONSTANTS` ratchet.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| `--decode-digests`, migrated table, host with rows | a run | each lossless row matches its `any` row, each lossy row matches its running-key row, review passes, exit 0 | any failure lists every problem, exit 1, nothing written |
| `--decode-digests`, host key with no rows | a run | not reached | each lossy row fails, naming the key and the keys present |
| `--record-platform-digests`, key has no rows | a run with every review passing | missing lossy rows appended for the running key, exit 0 | any review failure writes nothing, exit 1 |
| `--record-platform-digests`, key fully recorded | a second identical run | `0 rows recorded`, file byte-identical, exit 0 | none |
| `--record-platform-digests`, existing row disagrees | a run after a codec bump | not reached | refuses naming the row and both identities or digests, nothing written |

Invariants: a lossless path has exactly one row, platform `any`. A lossy path never has an `any` row and has at most one row per key. No command rewrites or reorders an existing line.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| `corpus/decode-digests.tsv` | `record_platform_digests` | git blob of the file | `os.replace` of a sibling temp file holding the old bytes plus appended lines | every review runs before the temp file is written, a failure leaves the file untouched, a repeat appends nothing |

The check itself is read-only.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | The migrated table, projected to `path, file_sha256, decode_sha256` over its `any` and `darwin-arm64` rows in file order under the old header, has SHA-256 `f67dbd2e78ea78a4e4c60f12e91dcb43291be0d55b6ca7e55b10f8071662687c` (git blob `65b7459c` at `58c9722f`) | `test_the_migration_keeps_every_mac_digest_byte_identical` in `scripts/tests/test_corpus_check.py`, reading the tracked file | a migration that rewrites, reorders, drops or re-records a Mac row | implementation |
| AC2 | On this host the gate passes: `bin/ocelli.sh gate corpus` exits 0 with the sixteen `linux-x86_64` rows recorded | gate run, recorded by `/verify` | a Linux pass obtained by skipping lossy rows | implementation, Linux host |
| AC3 | A lossy row with no row for the running key fails with `syntax/case.dcm has no decode digest for platform <key>` and lists the keys present | `test_a_lossy_row_without_this_platform_fails_and_names_it` with a patched `platform_key` | falling back to the `darwin-arm64` row, to `any`, or passing when absent | implementation |
| AC4 | A lossless path carrying a non-`any` row fails, and the record command never writes one | `test_a_lossless_row_with_a_platform_row_fails`, `test_record_skips_lossless_rows` | platform-keying lossless rows, which would hide a lossless regression on one host | implementation |
| AC5 | A lossy path with an `any` row fails | `test_a_lossy_row_marked_any_fails` | a wildcard that lets one digest stand for every host | implementation |
| AC6 | A running decoder identity unequal to the selected row's fails naming both | `test_a_decoder_identity_change_fails` with a patched `decoder_identity` | ignoring the field, or comparing only imagecodecs | implementation |
| AC7 | Duplicate `(path, platform)` and a malformed platform field fail, five fields are required, the header is the new one | `test_duplicate_platform_rows_fail`, `test_a_malformed_platform_fails`, existing header and field-count cases updated | keying duplicates on path alone, which refuses every second platform | implementation |
| AC8 | `review_lossy` passes at exactly the bound, fails at bound plus one, fails a zero-error decode where the bound is positive, fails a shape or dtype unlike the reference, and fails a lossy case with no bound | `PlatformDigestReview` in `scripts/tests/test_corpus_synth.py` on synthetic numpy arrays, the expected bounds typed into the test from their cited sources rather than read from the constant | `<` for `<=`, a mean in place of the worst pixel, a decoder that returns its reference, a silently defaulted bound | implementation |
| AC9 | The check applies `review_lossy` to every lossy row whose digest matched, so a hand-typed row cannot bypass review | `test_a_matching_digest_that_fails_review_fails` with stubbed decode | review applied only at record time | implementation |
| AC10 | The record command refuses, writing nothing, when a review fails, when an `_empty_bot` twin's digest differs from its source's, or when the second decoder exceeds its bound | `test_record_writes_nothing_when_review_fails`, `..._when_twins_disagree`, `..._when_second_decoder_disagrees`, comparing file bytes before and after | partial appends, or recording first and reviewing after | implementation |
| AC11 | A second identical record run is a no-op, and a run where an existing row for the key disagrees refuses without editing it | `test_record_is_idempotent`, `test_record_never_rewrites_an_existing_row` | overwrite on mismatch | implementation |
| AC12 | All sixteen lossy rows get a reviewed `linux-x86_64` row on this host: the record command's printed review matches the measurements under Verification, the three JPEG XL rows passing the reference bound and twin agreement with no second decoder | the record run's output, pasted into the progress note | recording whatever this machine produced | implementation, Linux host |
| AC13 | On the Mac, `bin/ocelli.sh gate corpus` passes with the migrated table, all sixteen `darwin-arm64` rows selected and their identity matching | equipped verification | a migration or identity string that only works on Linux | external, operator on the Mac |

## Approach

1. Add `platform_key`, `decoder_identity`, the two bound tables and `review_lossy` to `corpus_check.py`.
2. Rewrite `verify_decode_digests` to parse five fields into `dict[(path, platform)]`, classify each `READ_BACK` name as lossy or lossless, select, compare identity, compare digest, then review. Existing unavailable-syntax refusals are unchanged.
3. Migrate the table with a one-off transformation run by the implementer and checked by AC1. No migration code is kept in the script.
4. Add `record_platform_digests`. It verifies file digests, decodes every lossy row, runs `review_lossy`, the twin rule and the second-decoder rule, collects every failure, and only then writes.
5. Run it on this host and commit the sixteen rows.

### Review rule, the tolerance decision the ruling authorises

The ruling lets Linux carry "its own REVIEWED digests". This plan defines reviewed as follows, and it is a tolerance decision under HLD 25.1's "A tolerance change is a pull request with a rationale, reviewed like code".

1. **Against the generator's reference.** Shape and dtype equal `SYNTAX_REFERENCE[name]`'s `pixel_array`. The worst-pixel absolute error is at most the row's `LOSSY_REVIEW_MAX_ABS`, which is the Mac's own measured maximum and carries no margin. Where that maximum is above zero, the error must be above zero. Why the worst pixel and not the mean: `test_lossy_syntaxes_decode_to_the_right_shape_and_stay_close` and HLD 25.1 both bound the worst pixel, and the Mac means for the four differing rows were never recorded, so a mean bound would be invented. Means are printed, not gated.
2. **Twin agreement.** Each `_empty_bot` row digests the same as its source on the new host, as it does on the Mac.
3. **A second decoder, where one exists in the decoder interpreter.** J2K rows through `imagecodecs.jpeg2k_decode` (OpenJPEG 2.5.4) within 0, HTJ2K rows through `imagecodecs.htj2k_decode` (OpenJPH 0.32.0) within 1. Both bounds are this host's measured disagreement and no more. D-22 independently records OpenJPH and openjph-core differing on `.203` "at 41 of 6,144 samples by one", the same order. The J2K comparison shares OpenJPEG's source lineage with the route, so it catches a wrapper, dtype or byte-order fault and not an OpenJPEG arithmetic fault. The HTJ2K comparison is an independent implementation. JPEG XL has no second decoder, and its rows are reviewed by rules 1 and 2 alone, as the operator decided on 2026-12-08. The bound in rule 1 is the strict Mac maximum, also decided by the operator on 2026-12-08.

Rejected alternatives: a bound of the Mac maximum plus a margin (no measurement justifies a margin, and a host that needs one should escalate), recording without review (what the ruling forbids), and a separate per-platform table beside the untouched three-column file (it cannot record the platform with each Mac lossy digest, which the ruling requires).

## Dependencies, write ownership and resources

Declared dependencies: none. Source-level: `corpus_synth.LOSSY_TRANSFER_SYNTAXES`, `SYNTAX_REFERENCE`, `EMPTY_BOT_CASES` and the route module, read only.

Write set: `corpus/decode-digests.tsv`, `scripts/corpus_check.py`, `scripts/tests/test_corpus_check.py`, `scripts/tests/test_corpus_synth.py`, `scripts/guards/catalogue.py`, `ci/guard-probe-budget.json`, `docs/runbooks/guard-verification.md`, `docs/lld/corpus.md`, `corpus/README.md`. The working tree at design time already has staged edits to `catalogue.py`, `guard-probe-budget.json` and `guard-verification.md` from the S52 release replan. **Ordering: F-309 starts only after F-298's work in progress, which holds those staged edits, is committed to the sprint branch**, so that F-309 edits those three files on top of it. No other story writes these files while F-309 is open. The corpus data and the `.venv` decoder interpreter are read only. No GPU and no browser.

## Verification and evidence reuse

Focused: `python3 scripts/corpus_tests.py`, `python3 scripts/corpus_check.py --decode-digests`, `python3 scripts/guard_census.py`, `python3 scripts/prose_check.py`. Final: `/verify` feature profile, which is `--floor` plus `corpus`, on this Linux host. This is development verification, not equipped evidence.

Measured on this host for the design, decoded through the route, against `SYNTAX_REFERENCE`, 6,144 samples per mono plane:

| Row (and twin) | dtype, shape | Max abs | Mean abs | Mac max | Linux digest equals Mac | Second decoder, max and mean against the route |
|----------------|--------------|---------|----------|---------|-------------------------|------------------------------------------------|
| `j2k_lossy` | u16, 64x96 | 2 | 0.2188 | 2 | no | imagecodecs OpenJPEG 2.5.4: 0, 0. opj_decompress 2.5.4 CLI: 0, 0 |
| `htj2k_lossy` | u16, 64x96 | 41 | 4.4181 | 41 | no | imagecodecs OpenJPH 0.32.0: 1, 0.2057. ojph_expand 0.33.0 CLI: 1, 0.2057. opj_decompress CLI: 0, 0 |
| `jpegxl_lossy` | u16, 64x96, 12 bits | 18 | 3.7622 | 18 | no | none available |
| `jpegxl_xyb_rgb8` | u8, 64x96x3 | 21 | 0.7648 | 21 | no | none available |
| `j2k_lossy_ybr_ict` | u8, 64x96x3 | 2 | 0.1066 | 2 | yes | imagecodecs OpenJPEG: 0 |
| `htj2k_lossy_ybr_ict` | u8, 64x96x3 | 1 | 0.0009 | 1 | yes | imagecodecs OpenJPH: 0 |
| `jpeg_baseline_rgb8` | u8, 64x96x3 | 4 | 0.7493 | 4 | yes | n/a |
| `jpeg_extended_12` | u16, 64x96 | 2 | 0.4941 | 2 | yes | n/a |
| `jpegls_near_lossless` | u16, 64x96 | 3 | 1.7233 | 3 | yes | n/a |
| `jpegls_banded_near_lossless` | u16, 32x32 | 0 | 0 | 0 | yes | n/a |

Every differing row's Linux maximum equals the Mac's recorded maximum, which is the observation that makes the strict bound workable. The scripts and outputs are in the session scratchpad and are not tracked.

Invalidated by: any change to the decoder pins, the corpus files, `corpus_synth.py`'s references, or the bound constants. The Mac row (AC13) is owned by the operator and is not claimed by a Linux run.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): n/a, Python corpus tooling only
- Tier B (WebGL2): n/a, Python corpus tooling only
- Tier C (CPU): n/a, Python corpus tooling only

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit, stdlib | AC1, AC3 to AC7, AC9 to AC11, with stubbed decoders as `UnavailableDecodeDigests` does | `scripts/tests/test_corpus_check.py`, new class `PlatformDecodeDigests` |
| unit, tooled | AC8 on synthetic arrays, bounds typed from their cited sources | `scripts/tests/test_corpus_synth.py`, new class `PlatformDigestReview` |
| gate | AC2, AC12 | `bin/ocelli.sh gate corpus` on this host |
| external | AC13 | equipped verification on the Mac |

No pixel arithmetic is added, so no DICOM fixture applies. The review compares stored values only.

Mutations each test must reject, run red once during implementation: the lookup falling back to another key (AC3), the identity comparison removed (AC6), `<=` changed to `<` and the bound read as bound plus one (AC8), the zero-error rule removed (AC8), review moved after the write (AC10), the duplicate key reduced to path (AC7).

### Guard catalogue

The `corpus` entry in `scripts/guards/catalogue.py` gains the new refusals in `refuses` and its `limit` text: a lossy row with no row for the running platform, a lossless row with a platform row, a lossy row marked `any`, a decoder identity change, a malformed platform, a duplicate `(path, platform)`, a matching digest that fails review, a lossy case with no bound, and the record command's review, twin, second-decoder and existing-row refusals. Like F-229's, each is driven red by its named test, run by the `corpus-tests` gate, because a probe sandbox has neither the decoders nor the corpus. `CONSTANTS` gains `LOSSY_REVIEW_MAX_ABS` and `SECOND_DECODER_MAX_ABS`, not tunable, so widening a bound fails the census until it is recorded in a reviewed diff. The site count for `corpus` in `ci/guard-probe-budget.json` moves from 51 through `guard_census.py --record`, and the runbook paragraph for `scripts/corpus_check.py` is updated to match.

## Parity surface covered

none. This is corpus tooling, not a parity row.

## Deviations

none.

## LLD impact

`docs/lld/corpus.md`, the decode-digest paragraph: the five-column format, the platform key, decoder identity, the review rule and its sources, the record command, and the Mac rows as authoritative for equipped verification.

## User-facing documentation impact

`corpus/README.md`, "Coverage, and how it is checked" and the toolchain paragraph: how a new host records reviewed rows, and that a codec bump fails until re-recorded. README.md, `examples/folder-viewer/src/use.html` and `examples/folder-viewer/src/more.html` need no change, because none mentions decode digests and the viewer's behaviour does not change.

## Open questions

All three were answered by the operator on 2026-12-08, accepting each recommendation. None remains open.

1. **Strict bound with no margin.** Affects AC8, AC10, AC12. Options were (a) the Mac's measured maximum exactly, (b) the maximum plus one stored unit. **Answer: (a), operator, 2026-12-08.** This is the tolerance decision the ruling authorises. A future host over the bound is refused and escalated, and the bound is never raised to pass.
2. **JPEG XL has no second decoder.** Affects AC10, AC12 for three rows. Options were (a) reference bound and twin agreement only, (b) `djxl`, which is libjxl again, (c) Ocelli's jxl-oxide through a cargo test. **Answer: (a), operator, 2026-12-08.** The JPEG XL rows are reviewed by the reference bound plus twin agreement, with no second decoder.
3. **Sixteen Linux rows, not seven.** Affects AC2, AC12. Options were (a) every lossy row gets a `linux-x86_64` row, (b) a cross-platform lossy digest once two hosts agree. **Answer: (a), operator, 2026-12-08.** All sixteen lossy rows get a `linux-x86_64` row, and the backlog row's "seven" wording is updated when the story completes.
