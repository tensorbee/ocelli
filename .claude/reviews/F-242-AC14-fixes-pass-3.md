# F-242 AC14 fixes, review pass 3

Reviewer: independent reviewer, read-only, worktree `ocelli-wt/f242d` at f259811f on 9b1ff1e8.
Date: 2026-11-25.
Scope: `git diff 9b1ff1e8..f259811f`, which answers `.claude/reviews/F-242-AC14-fixes-pass-2.md`.
No decoder source was opened. dwv, Horos, Grok and every MPEG-2 decoder's source stayed closed. The only standards text used is what `.claude/reviews/F-242-AC14-review.md` transcribes, together with the Table 7-8 ranges the LLD already records at `docs/lld/codecs.md:2549-2553`.

## Pass 2's findings, closed or open

| Finding | Verdict | Evidence |
|---------|---------|----------|
| S1 | Closed | `crates/ocelli-codec/src/video/mpeg2/picture.rs:746-751` answers High-1440 and High with their own named refusals, "a horizontal f_code above 9 at the High-1440 level, which Table 8-8 forbids" and the same for High. The arm returns `Err`, so it can never skip the vertical check at `:753`. The comment at `:732-738` says the arm is unreachable and why it fails closed. The new test `tests/mpeg2_refuse.rs:2489` (`a_horizontal_f_code_of_9_at_the_high_levels_is_admitted_and_the_vertical_check_still_runs`) pins the at-bound horizontal 9 at both levels and the frame vertical refusal behind it. Both of pass 2's mutants go red, and so does the fail-open shape itself (below) |
| N1 | Closed | `tests/mpeg2_session.rs:166-167` adds 0x44 and 0x46 rows with a horizontal f_code of 9, decoded and checked against the I picture's samples through `expect`. Both mapping mutants go red (below) |
| N2 | Closed | `idct.rs:11-12` now says 02/2012 "keeps the real-number and integer definitions and drops the saturated form" |
| N3 | Closed | Plan `.claude/plans/F-242-design.md:194` now says above the two 9 bounds a value in 10 to 14 is refused as a reserved f_code where an f_code is read, 6.3.10. One wording note, N2 below |
| N4 | Closed for the numbers, citation residue N1 below | `docs/lld/codecs.md:2736-2740` now states each level's range. Recomputed from f_code n giving -(8 << (n - 1)) to (8 << (n - 1)) - 0.5: frame vertical, Low f_code 4 gives -64 to 63.5, Main, High-1440 and High f_code 5 give -128 to 127.5. Field vertical, Low f_code 3 gives -32 to 31.5, the other three levels' f_code 4 gives -64 to 63.5. All four agree with the LLD. They also agree with Table 7-8's end points as the LLD records them at `:2552-2553`, f_code 1 at -8 to 7.5 and f_code 9 at -2048 to 2047.5 |
| N5 | Closed, one new residue N3 below | The duplicated "The statistics are those of" sentence is gone from `docs/lld/codecs.md:2412-2418`, and the ruling's AC5 sentence still stands in the IDCT section above it, `:2380`. The ragged breaks at `tests/mpeg2_idct.rs:190` and `:499`, `tests/mpeg2_picture.rs:1030` and `docs/lld/codecs.md:2419` are reflowed |

## Findings

### Defect

None.

### Smells

None.

### Nitpicks

**N1.** `docs/lld/codecs.md:2736-2737` attributes the vertical vector ranges to "6.3.10's f_code definition". 6.3.10, as the LLD records it at `:1606-1608`, gives the f_code values and their reserved and forbidden codes, not vector ranges. The ranges are 7.6.3.1's `f = 1 << r_size` with r_size = f_code - 1, and Table 7-8, which the LLD itself cites for this range at `:2549-2553`. The numbers are right. Cite 7.6.3.1 and Table 7-8 instead.

**N2.** Plan `.claude/plans/F-242-design.md:194` now reads "each bound refused by name one above it, where above the two 9 bounds a value in 10 to 14 is refused as a reserved f_code where an f_code is read". The two `where` clauses chain awkwardly. Something like "each bound refused by name one above it, except that above the two 9 bounds a value in 10 to 14 is refused as a reserved f_code when the f_code is read, 6.3.10" reads cleanly.

**N3.** The N2 reflow of `crates/ocelli-codec/src/video/mpeg2/idct.rs` leaves a ragged break at `:16`, "pass. The operator", followed by a full-width line. Reflow the paragraph from `:11` to `:20`.

## Verified clean

- S1 mutants, each against `mpeg2_refuse`, `mpeg2_picture` and `mpeg2_session`, each restored with `git checkout`:
  - `picture.rs:720` High-1440 horizontal bound 9 to 8, as `Level::High1440 => (8, 5)` beside `Level::High => (9, 5)`: red, `a_horizontal_f_code_of_9_at_the_high_levels_is_admitted_and_the_vertical_check_still_runs`, `the_table_8_8_f_code_bounds_follow_the_level` and `the_table_8_8_backward_f_code_bounds_follow_the_level`.
  - High horizontal bound 9 to 8, `Level::High => (8, 5)`: red, the new test and the two Table 8-8 level tests, also `a_vertical_f_code_above_5_is_refused_by_name` and `a_vertical_f_code_above_4_in_a_field_picture_is_refused_by_name`.
  - The fail-open shape pass 2 described, the High-1440 bound lowered to 8 and its arm answered with `continue`: red, the new test at its second assertion, `tests/mpeg2_refuse.rs:2518`, so a vertical f_code above the bound behind a horizontal f_code of 9 is caught.
- A P frame picture at High-1440 with f_code [9, 6] on the unmutated tree is refused by "a vertical f_code above 5 in a frame picture at the High-1440 level, which Table 8-8 forbids". The new test asserts exactly that, at both levels, and passes.
- N1 mutants against `mpeg2_session`, each restored:
  - `session.rs:538` `0b0100 => Level::High` to `Level::Main`: red, `the_level_read_from_the_sequence_header_reaches_the_f_code_check`.
  - `session.rs:539` `0b0110 => Level::High1440` to `Level::Low`: red, same test.
- The corpus identity test. The only decode-path change replaces one unreachable arm with another, since the arm needs `horizontal > 9 && horizontal <= 9` at those two levels, so no accepted or refused stream can change. It was run anyway: `cargo test -p ocelli-codec --test mpeg2_corpus_identity -- --ignored` passed in 208.6 s.
- `cargo test -p ocelli-codec` passed every binary, mpeg2_refuse 71, mpeg2_session 50, mpeg2_picture 64 and mpeg2_idct 9 among them.
- `cargo clippy -p ocelli-codec --all-targets -- -D warnings` exits 0. The only warnings are the vendored `ritk-codecs`.
- `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` passed, 252 plus 5.
- `rustfmt --check --edition 2024` over the five `.rs` files changed in round 3 is clean.
- `bin/ocelli.sh gate docs` is ALL GREEN.
- `python3 scripts/prose_check.py` is clean over 2059 files.
- No pixel arithmetic changed in round 3. The `idct.rs`, `mpeg2_idct.rs` and `mpeg2_picture.rs` diffs are comment-only, and the `picture.rs` code change is the two refusal arms.

F-242 AC14 fixes, pass 3: 0 defects, 0 smells, 3 nitpicks.

Verdict: clean. Zero defects and zero smells. The three nitpicks are wording and can go in with the next round or the story's close.
