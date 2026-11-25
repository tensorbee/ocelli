# F-242 AC14 fixes, review pass 2

Reviewer: independent reviewer, read-only, worktree `ocelli-wt/f242d` at 9b1ff1e8 on 2f69b302.
Date: 2026-11-25.
Scope: `git diff 2f69b302..9b1ff1e8`, which answers `.claude/reviews/F-242-AC14-fixes-pass-1.md`, and a re-read of the whole `git diff 72c290f5..9b1ff1e8` for anything new.
No decoder source was opened. dwv, Horos, Grok and every MPEG-2 decoder's source stayed closed. The only standards text used is what `.claude/reviews/F-242-AC14-review.md` transcribes.

## Pass 1's findings, closed or open

| Finding | Verdict | Evidence |
|---------|---------|----------|
| S1 | Closed | The ruling's sentence now stands at all five sites pass 1 named. Plan `.claude/plans/F-242-design.md:461-472`, heading "met against H.262 (02/2000) Annex A, ISO/IEC 23002-1 conformance open". `crates/ocelli-codec/src/video/mpeg2/idct.rs:8-15` now says 02/2012 keeps the definitions and replaces the numbered requirements and IEEE 1180 (see N2 for one residue). `crates/ocelli-codec/tests/mpeg2_idct.rs:289-296` gives the reason. `docs/lld/codecs.md:2376-2383` and `:2412-2419` give the ruling verbatim with "for that reason, never a pass". No assertion or limit moved in `mpeg2_idct.rs`. Its round 2 diff is comment-only |
| S2 | Closed for Main and Low | `crates/ocelli-codec/tests/mpeg2_session.rs:149` (`the_level_read_from_the_sequence_header_reaches_the_f_code_check`) drives a 0x48 and a 0x4A stream through `Mpeg2Session` with an I picture then a P picture whose forward horizontal f_code is one above the level's bound, through the new `picture_with_f_codes` in `tests/mpeg2_stream/mod.rs:518`. Both of pass 1's surviving mapping mutants at `session.rs:538-541` now go red (below). The High and High-1440 arms are still unpinned, N1 |
| S3 | Closed | `crates/ocelli-codec/tests/mpeg2_refuse.rs:2355` (`the_table_8_8_backward_f_code_bounds_follow_the_level`) drives f_code[1][0] and f_code[1][1] in B frame and B field pictures at all four levels, each at its bound and one above it. The skip-direction-1 horizontal mutant and all sixteen backward vertical mutants go red (below) |
| S4 | Closed | `docs/lld/codecs.md:2734-2745` now transcribes all four levels' horizontal, frame vertical and field vertical bounds and cites the AC14 note's 02/2012 reading. Plan `:194` states the per-level rule. Values agree with the note (lines 56 and 145) and with `picture.rs:717-727`. One wording residue each, N3 and N4 |
| N1 | Closed, and the change introduces S1 below | `picture.rs:732-736` comments the unreachable arm. The two refusal sentences were replaced by `Level::High1440 \| Level::High => continue` at `:744` |
| N2 | Closed | `tests/video_demux.rs:2016-2019` now frames A.4's pad byte as this decoder's reading. `tests/mpeg2_picture.rs:1021-1022` and `:1029` name the 02/2000 and 02/2012 field names |
| N3 | Closed | `idct.rs:32-34` and `:83-85` now say H.262 (02/2000) Annex A's `round()` and `saturate()` |
| N4 | Closed for the named orphans, residue N5 | `mp4.rs:59-63` reflowed. The two- and three-word lines at `tests/mpeg2_idct.rs` are gone |

## Findings

### Defect

None.

### Smells

**S1. The High-1440 and High horizontal arm fails open, and the bound value 9 is no longer pinned.** `crates/ocelli-codec/src/video/mpeg2/picture.rs:744` answers an unreachable horizontal refusal with `continue`, which skips the vertical check for that direction instead of refusing. Today it changes no stream: `horizontal_bound` is 9 for both levels, the guard is `horizontal > 9 && horizontal <= 9`, so the arm is never reached, and 10 to 14 are refused by `read_f_code` at `:1542-1543` for all four f_codes at `:1492-1493`. But at 2f69b302 an edit of either level's horizontal 9 was caught, because the arm returned a named refusal. Now it is not:
- mutant `Level::High1440 => (8, 5)` at `:720`: `mpeg2_refuse`, `mpeg2_picture` and `mpeg2_session` all green,
- mutant `Level::High => (8, 5)`: all green,
- under the High-1440 mutant, a reviewer probe (added and removed) decoding a frame P picture with f_code `[9, 6]` at High-1440 got "a P picture without a forward reference", so the vertical 6, above Table 8-8's 5, passed the check. On the unmutated tree the same probe is refused by the vertical sentence.

Failure scenario: a later reading of Table 8-8 tightens High-1440's horizontal bound, the guard now admits the arm, and a High-1440 stream with a horizontal f_code of 9 and an out-of-range vertical f_code decodes silently instead of being refused. That is the quiet-acceptance shape the check exists to prevent, behind an arm the comment says is unreachable. Fix: keep the arm a named refusal (the pre-round-2 sentences, or one sentence naming the level), so an unreachable arm fails closed, and keep the comment.

### Nitpicks

**N1.** The session's High and High-1440 mapping arms are unpinned. Mutating `0b0100 => Level::High` to `Level::Main`, or `0b0110 => Level::High1440` to `Level::Low`, at `crates/ocelli-codec/src/video/mpeg2/session.rs:538-539` leaves `mpeg2_refuse`, `mpeg2_picture` and `mpeg2_session` green. The failure is a conforming High or High-1440 stream with a horizontal f_code of 9 refused by name, which is loud, not a wrong pixel, so this is a nitpick. A third and fourth row in `the_level_read_from_the_sequence_header_reaches_the_f_code_check` (0x44 and 0x46 with a horizontal f_code of 9, refused only for the missing reference or decoded) would pin them.

**N2.** `crates/ocelli-codec/src/video/mpeg2/idct.rs:11` says 02/2012 "keeps these real-number and integer definitions", and "these" follows a sentence listing the saturated form too. The AC14 note's difference 1 says 02/2012 drops the saturated form. `docs/lld/codecs.md:2380` says so. Write "keeps the real-number and integer definitions and drops the saturated form".

**N3.** Plan `.claude/plans/F-242-design.md:194` ends "each bound refused by name one above it". At High-1440 and High one above 9 is refused as "a reserved f_code" by 6.3.10, not by a Table 8-8 sentence, which is what the code and `tests/mpeg2_refuse.rs:2281`, `:2328`, `:2412` and `:2448` assert.

**N4.** `docs/lld/codecs.md:2735-2737` now attaches "the vertical vector range -128 to 127.5" to a sentence that includes Low's frame vertical f_codes of 1 to 4. By the r_size = f_code - 1 relation the LLD records at `codecs.md:1469` and `motion.rs:377` uses, f_code 4 gives -64 to 63.5 and f_code 3 gives -32 to 31.5, so the ranges stated hold for Main, High-1440 and High only. The note does not transcribe vector ranges, so the per-level range is the LLD's to state or drop.

**N5.** Prose residue from the round 2 edits. `docs/lld/codecs.md:2412-2414` says "The statistics come from H.262 (02/2000)" and then "The statistics are those of H.262 (02/2000) Annex A" in the next sentence. Ragged breaks moved rather than reflowed at `tests/mpeg2_idct.rs:190` and `:499`, `tests/mpeg2_picture.rs:1030` and `docs/lld/codecs.md:2419`.

## Verified clean

- Pass 1's survivors, rerun against `mpeg2_refuse`, `mpeg2_picture` and `mpeg2_session`, each restored with `git checkout`:
  - `session.rs` `0b1000 => Level::Main` to `Level::High`: red, `the_level_read_from_the_sequence_header_reaches_the_f_code_check`.
  - `session.rs` `0b1010 => Level::Low` to `Level::High`: red, same test.
  - `picture.rs` horizontal check skipped for direction 1: red, `the_table_8_8_backward_f_code_bounds_follow_the_level`.
- Backward vertical bound, direction 1 only, per level, frame and field, by plus one and by minus one, sixteen mutants: every one red, `the_table_8_8_backward_f_code_bounds_follow_the_level` each time, with `a_vertical_f_code_above_5_is_refused_by_name` and `a_vertical_f_code_above_4_in_a_field_picture_is_refused_by_name` also red for the High plus-one mutants.
- The `picture.rs` change removing the High-1440 and High horizontal refusal arms changes no accepted or refused stream on this tree: the arm needs `horizontal > 9 && horizontal <= 9`, and 10 to 14 are refused where every f_code is read, `picture.rs:1492-1493` and `:1542-1543`. Because it is a line in the decode path, the corpus identity test was run anyway: `cargo test -p ocelli-codec --test mpeg2_corpus_identity -- --ignored` passed in 209.5 s, and also in release in 6.3 s.
- The new session test's I picture gives the P picture its forward reference, so its refusal comes from the f_code check and not 7.6.2.2. The new B picture rows reach the 7.6.2 missing-backward-reference refusal at the bound, so at-bound acceptance by the f_code check is observed, not assumed.
- `picture_with_f_codes` writes each f_code as `{:04b}` into the same extension layout `picture` wrote, and `picture` now delegates to it with the old defaults (I 15 15 15 15, P 1 1 15 15, B 1 1 1 1), so no older session test changed its stream.
- `cargo test -p ocelli-codec` passed every binary, mpeg2_refuse 70, mpeg2_session 50, mpeg2_picture 64 and mpeg2_idct 9 among them.
- `cargo clippy -p ocelli-codec --all-targets -- -D warnings` exits 0. The only warnings are the vendored `ritk-codecs`.
- `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` passed, 252 plus 5.
- `rustfmt --check --edition 2024` over the eight `.rs` files changed in round 2 is clean.
- `bin/ocelli.sh gate docs` is ALL GREEN.
- `python3 scripts/prose_check.py` is clean over 2058 files.
- No pixel arithmetic changed in round 2: the `idct.rs` and `mp4.rs` diffs are comment-only, and the one `picture.rs` code line is the S1 arm.

F-242 AC14 fixes, pass 2: 0 defects, 1 smell, 5 nitpicks.

Verdict: not clean. S1 must be answered and another pass run. The nitpicks are worth taking in the same round.
