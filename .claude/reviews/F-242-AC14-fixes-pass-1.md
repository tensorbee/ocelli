# F-242 AC14 fixes, review pass 1

Reviewer: independent reviewer, read-only, worktree `ocelli-wt/f242d` at 2f69b302 on 72c290f5.
Date: 2026-11-25.
Scope: `git diff 72c290f5..2f69b302`, which answers `.claude/reviews/F-242-AC14-review.md`.
No decoder source was opened. dwv, Horos, Grok and every MPEG-2 decoder's source stayed closed. The only standards text used is what the AC14 note transcribes.

## The note's findings, closed or open

| Finding | Verdict | Evidence |
|---------|---------|----------|
| D1 | Closed in substance, wording not exact (see S1 below) | Plan `.claude/plans/F-242-design.md:461-470`, `docs/lld/codecs.md:2373-2387` and `:2408-2415`, `crates/ocelli-codec/src/video/mpeg2/idct.rs:8-12`, `crates/ocelli-codec/tests/mpeg2_idct.rs:4-9` and `:289-292` now state 02/2000 as the source of the statistics and ISO/IEC 23002-1 conformance as open with nobody having read it. No assertion or limit moved: every changed line in `git diff 72c290f5..2f69b302 -- crates/ocelli-codec/tests/mpeg2_idct.rs` is a `//` or `///` comment, checked by filtering the diff for non-comment lines, none found |
| S1 | Closed | `crates/ocelli-codec/src/video/mpeg2/session.rs:1212-1217` now names 0010 HighP in 02/2012 and keeps 0000, 0001 and 0011 reserved, with "above High" an inference only for those three |
| S2 | Closed in code, two test gaps and one doc gap (S2, S3, S4 below) | `Level` at `picture.rs:199-212`, `SequenceParams::level` at `:232-233`, mapped from `profile_and_level_indication & 0b1111` at `session.rs:537-543`, bounds at `picture.rs:713-771`. All six bounds per level match the note's Table 8-8 transcription (lines 56 and 145). Every refusal names the level and Table 8-8 |
| S3 | Closed | `docs/lld/codecs.md:1192-1241` adds the Amd.4 row, records the five differences and keeps Amd.1 (03/2013) and H.222.0 (04/2025) as unread. `:3376-3387` says the reconciliation is closed |
| N1 | Closed | Plan `:88` now 8.2.5, repeated in 8.2.6 |
| N2 | Closed | Plan `:89` attributes saturation to 02/2000 Annex A's `saturate()` and says 7.5 is silent in both editions |
| N3 | Closed | Plan `:170` now 7.6.1 |
| N4 | Closed | Plan `:65` and `:167` now B.1 to B.16, B.14 and B.15. No dash form remains in the plan |
| N5 | Closed | Plan `:62` says 02/2012 is payment-only and only the superseded editions and Amd.4 text are free |
| N6 | Closed | Plan `:24` heading notes the 2026e reconciliation and `:50` records the three omitted 8.2.6 points |
| N7 | Closed | `motion.rs:705-707` now says an intra macroblock forms no prediction and saturation removes out-of-range `f` |
| N8 | Closed for the four named files | `ps.rs:52-57`, `pes.rs:190-195`, `ts.rs:255-260`, `mp4.rs:55-60`. One unnamed residue, nitpick N2 below |
| N9 | Closed | `picture.rs:1426` reads `_content_description_data` |

## Findings

### Defect

None.

### Smells

**S1. The D1 wording is not exactly the ruling.** The ruling is that AC5 is met against H.262 (02/2000) Annex A, the IEEE 1180 statistics, that the in-force 02/2012 Annex A replaced that by a reference to ISO/IEC 23002-1, which nobody has read, and that 23002-1 conformance is open evidence with that reason, never a pass. Three departures:

- `.claude/plans/F-242-design.md:461` heads the bullet "done in S49 slice C, open against the in-force edition". No one of the five locations says "met against H.262 (02/2000) Annex A", and "open against the in-force edition" is wider than the ruling's "23002-1 conformance is open". Failure scenario: `/complete-feature` or `/sync-status` reads "done" in the status heading and records AC5 as passed, which the ruling forbids.
- `crates/ocelli-codec/src/video/mpeg2/idct.rs:8-9` says "These are the 02/2000 definitions. The in-force H.262 (02/2012) edition replaced that Annex A by a requirement of conformance to ISO/IEC 23002-1". Put straight after the definitions, this reads as 02/2012 having replaced the definitions. The note (difference 1) says 02/2012 keeps the real-number and integer definitions and drops only the saturated form and requirements 1 to 5. That retained definition is the reason decoded output is unaffected, and the header now argues against it. The plan `:467-468` and `docs/lld/codecs.md:2411-2412` use the same "replaced that Annex A" phrase, less misleadingly since no definition sentence comes just before it. `codecs.md:2380-2382` has it right.
- The reason is missing at `crates/ocelli-codec/tests/mpeg2_idct.rs:289-292`, which says only "stays open", and `docs/lld/codecs.md:2413-2414` refers back instead of giving it.

Fix: write the ruling's sentence verbatim in all five places. In the plan heading, write "met against H.262 (02/2000) Annex A, ISO/IEC 23002-1 conformance open". In `idct.rs`, say the 02/2012 edition keeps the real-number and integer definitions and replaced the numbered requirements and IEEE 1180 by ISO/IEC 23002-1.

**S2. Nothing tests the threading from the session's level read to the f_code check.** `crates/ocelli-codec/src/video/mpeg2/session.rs:537-543` maps the level nibble to `Level`. Mutating `0b1000 => Level::Main` to `Level::High` leaves the whole `cargo test -p ocelli-codec` suite green, and so does mutating `0b1010 => Level::Low` to `Level::High`. Every new test builds `SequenceParams` by hand at `tests/mpeg2_refuse.rs:2233-2240`. Failure scenario: a Main level stream (0x48, which is every corpus MPEG-2 clip) with a horizontal f_code of 9 decodes instead of being refused by Table 8-8 Main's bound of 8. That is S2's own failure, and the fix as tested cannot detect its return. Fix: add a session-level test in `tests/mpeg2_session.rs` or `tests/mpeg2_refuse.rs`. One Main level stream and one Low level stream, each with a P picture carrying an f_code one above that level's bound, should be refused through `Mpeg2Session` with the level's sentence.

**S3. The backward direction's bounds are mostly untested.** The new test `tests/mpeg2_refuse.rs:2220` (`the_table_8_8_f_code_bounds_follow_the_level`) sets only `f_code[0][*]` and leaves the backward pair at 15. The older field test checks one backward vertical value at High (`:2196-2199`). Mutating the loop at `picture.rs:730` so that the horizontal check runs only for direction 0 leaves `mpeg2_refuse`, `mpeg2_picture` and `mpeg2_session` green. Bounds with no test:
- backward horizontal, f_code[1][0], at every level,
- backward vertical, f_code[1][1], at Low, Main and High-1440 in field pictures, and at every level in frame pictures,
- every backward bound at its accepted edge.

6.3.10 makes f_code[1][t] 15 in I and P pictures, so a B picture is the only way to reach these bounds. Failure scenario: a Low level B picture with backward horizontal f_code 9 decodes. Fix: add B picture rows to the per-level loop, backward horizontal and backward vertical, each at the bound and one above it, in both frame and field pictures.

**S4. The code enforces Table 8-8 bounds that the LLD and plan do not transcribe.** `docs/lld/codecs.md:2729-2735` transcribes Table 8-8 for Main and High only. `.claude/plans/F-242-design.md:194` still says the field picture bound of 1 to 4 holds "at the Main, High-1440 and High levels", which is the wording the fix replaced. The Low level values (7, 4 and 3) and the High-1440 horizontal 9 now enforced at `picture.rs:717-726` exist only in the review note. Failure scenario: the next reader checks the code against the LLD as the repository's transcription, finds no Low row, and either removes the Low refusals or cannot verify them. That is the "fixture and code that share one untranscribed source" shape. Fix: extend the LLD's Table 8-8 paragraph to all four levels with the field and frame vertical bounds, citing the note's 02/2012 reading. Update plan `:194` to the per-level rule.

### Nitpicks

**N1.** `crates/ocelli-codec/src/video/mpeg2/picture.rs:740` and `:743`, the High-1440 and High horizontal refusal sentences, cannot be reached. The guard is `horizontal > 9 && horizontal <= 9`. They are equivalent mutants and harmless. A one-line comment saying 10 to 14 are refused where they are read would stop a later reviewer from hunting a test for them.

**N2.** Residue of N8 and N9 outside the files the note named. `crates/ocelli-codec/tests/video_demux.rs:2016` still says "PS3.5 A.4's pad byte". `crates/ocelli-codec/tests/mpeg2_picture.rs:1021` and `:1028` still say `extra_information_picture` without naming 02/2000.

**N3.** `crates/ocelli-codec/src/video/mpeg2/idct.rs:28-29` and `:78` call it "Annex A's `saturate()`" with no edition. The function exists only in 02/2000 (the note's idct.rs:82 row).

**N4.** Comment reflow left orphan fragments: `mp4.rs:60` ("/// pad and"), and `tests/mpeg2_idct.rs:188`, `:219`, `:267` and `:494`, each a two- or three-word line.

## Verified clean

- The level is read once from the first sequence header. `check_sequence` validates it at `session.rs:1382`, and a repeat header whose fields differ, `profile_and_level_indication` among them, is refused by 6.1.1.6 at `session.rs:1385-1389`. The one `SequenceParams` the session builds carries the level to every `decode_picture` and `decode_field_picture` call.
- All six bounds per level agree with the note's Table 8-8. Low is horizontal 7, frame vertical 4 and field vertical 3. Main is 8, 5 and 4. High-1440 and High are 9, 5 and 4. Values 10 to 14 and 15 are handled where they are read, and the `<= 9` guard keeps them out of this check.
- Mutation catalogue, 22 bound mutants, each run against `mpeg2_refuse`, `mpeg2_picture` and `mpeg2_session`, every one red:
  - Low: horizontal 7 to 6 and to 8, frame vertical 4 to 3 and to 5, field vertical 3 to 2 and to 4.
  - Main: horizontal 8 to 7 and to 9, frame vertical 5 to 4 and to 6, field vertical 4 to 3 and to 5.
  - High-1440, split from High: horizontal 9 to 8, frame vertical 5 to 4 and to 6, field vertical 4 to 3 and to 5.
  - High, split likewise: horizontal 9 to 8, frame vertical 5 to 4 and to 6, field vertical 4 to 3 and to 5.
  - Horizontal 9 to 10 at High-1440 and High is an equivalent mutant (N1).
  - A forward-only loop is red.
  - The backward-horizontal-skip mutant and the two session-mapping mutants survived (S2, S3).
  - `picture.rs` and `session.rs` were restored with `git checkout` after each run.
- Conforming streams still decode:
  - `cargo test -p ocelli-codec` passed every test binary, mpeg2_refuse 69, mpeg2_picture 64, mpeg2_session 49 and mpeg2_idct 9 among them.
  - The ignored corpus test `mpeg2_corpus_identity -- --ignored` passed over all five colour clips in 261.8 s. All six corpus MPEG-2 streams carry profile_and_level_indication 0x48, Main profile at Main level, with forward f_codes 1 or 15, so they sit inside the Main bounds.
  - `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` passed, 252 plus 5.
  - `cargo test -p ocelli-dicom --test video_stream` passed, 33.
- `cargo clippy -p ocelli-codec --all-targets -- -D warnings` exits 0. The only warnings are from the vendored `ritk-codecs`.
- `rustfmt --check --edition 2024` over the eleven changed `.rs` files is clean.
- `bin/ocelli.sh gate docs` is ALL GREEN.
- `python3 scripts/prose_check.py` is clean over 2057 files.
- No pixel arithmetic changed: the `idct.rs`, `motion.rs`, `ps.rs`, `pes.rs`, `ts.rs` and `mp4.rs` diffs are comment-only.

F-242 AC14 fixes, pass 1: 0 defects, 4 smells, 4 nitpicks.

Verdict: not clean. S1 to S4 must be answered and another pass run.
