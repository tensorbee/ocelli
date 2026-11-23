# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 4

## Tree

- Reviewed: staged tree e167e82a203836824d7a9bbadc5e5675aae23cb2, against pass 3's tree e8cf2762.
- Scope: `crates/ocelli-codec` and `docs/lld/codecs.md`. scripts/, corpus/ and scripts/tests/ are not part of this review.
- Every command ran on a private `git archive e167e82a` copy with its own CARGO_TARGET_DIR. The worktree was not touched. The copy and its target were deleted afterwards, and nothing else was.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 534 passed, 0 failed, summed over every binary |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean |

## Pass 3 findings

| Finding | Status | Evidence |
|---|---|---|
| S1, 6.3.1 enforced on one path only, truncated field stream refused whole | Closed at unit boundaries, open inside a unit (new S1 below) | headers.rs:284-300 and :439-449 apply one rule after a frame picture, after a lone field and for the first picture. headers.rs:800 covers user data, a slice, a quant matrix extension and EOF on all three paths. mpeg2_session.rs:1138 runs all four through five containers, lone and not lone. A cut that lands inside the last picture header or its coding extension still refuses the whole stream. |
| S2, no test for a completed pair taking no third field | Closed | headers.rs:864 is the (0,01) (0,10) (1,10) (1,01) test giving [2, 2]. Pass 3's R10 is now killed (X10). |
| S3, I+P mispairing misdescribed | Closed | headers.rs:225-233 and codecs.md:2642-2651 match 7.6.3.5 (H.262 line 5076): no macroblock with macroblock_motion_forward 0 and macroblock_intra 0, no dual prime, no same-parity field select, no skipped macroblocks. The P+P description is right too. The real P first field of frame k+1 gets its opposite-parity reference from its mispaired first field and its same-parity reference from the forward frame, which is frame k-1, before the lost field. |
| S4, lost field costs one sample | Closed | headers.rs:196-199, :699 and codecs.md:2586-2596 now say every sample decoded through it up to the next random access point. |
| N1, 6.3.10 attributed to the session | Closed | headers.rs:226 says the picture layer. |
| N2, codecs.md:2598 at 101 columns | Closed, with a new one | 2598 is rewrapped. codecs.md:2659 is a new 119-column line (N1 below). |

## The implementer's design points

- **Only the unit straight after a picture header is read as its coding extension.** Verified against the 6.3.1 bullets (H.262 lines 2516-2523): "each picture_header() shall be followed immediately by a picture_coding_extension()" and "picture_coding_extension() shall only occur immediately following a picture_header()". `awaiting_coding` is set only in the PICTURE arm (headers.rs:405) and taken on every unit (:289). So the pending branch at :334 is reachable only for a PICTURE_CODING extension, since `without_coding_extension` has already taken `pending` for anything else. The extension bit offsets (identifier 4, f_code 16, intra_dc_precision 2, picture_structure 2) match 6.2.3.1.
- **`coding_due` guard.** Verified. A stray second coding extension after a complete one is ignored (scratch RV7: top, coding extension, coding extension, bottom splits as [2]). A late coding extension after user data is ignored after a lone field (RV6: [1, 1, 1]). Mutant X1, which drops the guard, is killed.
- **`slices_seen` gone.** Verified. Any sequence, group or non-second-field picture header now closes the open picture. A header followed straight by another header becomes a one-header sample (RV4: [1, 1, 1]). Before, such a header glued itself onto the next picture's access unit, so this is a real improvement.
- **"A slice with no picture header before it" still refuses the stream.** Acceptable. It fires only when no picture is open, which means at the start of the stream or right after a sequence or group header. The slice has no temporal_reference, so the splitter cannot give it a display position, and a sample of its own could not be ordered. Slices after an open picture join that picture's access unit, and the picture layer's raster-order checks refuse the glued sample (picture.rs:857 and :862), so that path is not quietly wrong. It needs a test and an LLD line (S3 below).
- **`CodedPicture.structure` as a `Result`.** Checked against the plan:
  - Plan item 8 says "A corrupt slice refuses the frame by name and keeps the last good frame". The state-transition row says a corrupt input refuses the frame by name, keeps the last good frame and resets to the next random access point.
  - AC10's list (4:2:2, scalable, level above High, size above MAX_PIXELS, vector outside its reference, corrupt slice) names neither reserved picture_structure 00 nor f_code. "Refusals by name" (plan line 127) names neither either.
  - So refusing these per sample at decode is consistent with the plan, and the LLD's `open` list (codecs.md:2573-2580) never claimed them.
  - Scratch RVC (f_code 0 in a P frame) and RVD (picture_structure 00 in a P frame) both open. Each refuses sample 1 by its own name, "an f_code of zero, which the specification forbids" and "a reserved picture_structure of 00". The next random access point then decodes.
  - Random access planning reads only `coding_type` (session.rs:987-1026), so a sample whose structure is an error keeps its kind, its references and its start. A broken I or P frame drops the state, as a lone field does.
  - The reference invariant at session.rs:526 is not reached any differently, because the references are planned from kinds alone.
  - Header-only downloads, session.rs:584 and :549: `apply_quant_matrix_extensions` parses the same coding extension, so it fails for the same sample. A broken B frame that carries a quant matrix extension, passed on the way to a later target, therefore drops the state and refuses that target with the B frame's reason. That is the documented "unless those headers are refused too" behaviour, and it is the right conservative outcome, because the download that 6.3.11 would apply is unknown.
  - The move leaves an asymmetry (S2 below).
- **End-of-stream sample as `Truncated { "MPEG-2 video" }`.** It is a named refusal at EOF ("the MPEG-2 video ends early") and it is true there, so it meets the letter of "refused by name". But the same variant comes back for two mid-stream 6.3.1 cases where the stream did not end early (S1 below, part b).
- **Mutants caught only by splitter unit tests.** Acceptable. X1, X5, X9 and X11 below are caught only by headers.rs:800. The session test can never see them, because its `after` is a sequence header, which closes the broken picture whatever structure it was given. The splitter is crate-internal and its own test exercises the pairing. A session-level guard would need a field after the broken header. That would be worth having but is not required.

## New findings

### Smell

**S1. A cut inside a unit still refuses the whole stream, and the docs claim otherwise. A 6.3.1 violation mid-stream is named as truncation.**

(a) Whole-stream refusals for a truncated tail:
- headers.rs:402-404 reads 13 bits of the picture header. `[sequence, frame(0), 00 00 01 00 00]` fails to split with `Truncated { "MPEG-2 picture header" }` (RV2).
- headers.rs:379-381, and :335-337 on the pending path, read the coding extension. `[sequence, frame(0), picture_header(1), 00 00 01 B5 8F]` fails with `Truncated { "MPEG-2 picture coding extension" }` (RV1).
- session.rs:786 keeps `picture_coding_type(picture)?` at open, and that reads vbv_delay and the f_codes of 6.2.3. A final P picture header cut 3 bytes in splits, but `Mpeg2Session::open` then refuses the whole stream with `Truncated { "MPEG-2 video" }` (RVB).
- The same capture cut a few bytes later, at the header's end, opens and refuses one final sample. Lead ruling S1 is "a truncated tail becomes a final sample refused by name". About 4 to 12 bytes per picture still break that ruling.
- headers.rs:213-215 ("never dropped") and codecs.md:2613-2615 ("the end of the stream cuts short, is a sample of its own too") claim the general case.
- Fix one of two ways. Treat a picture header or coding extension that the splitter cannot read as `without_coding_extension`, and keep the coding type error per sample in the session. Or narrow both docs to cuts at a unit boundary or inside the slices.

(b) Wrong refusal name:
- A picture header followed straight by a sequence, group or picture header (RVA) refuses with `Truncated { "MPEG-2 video" }`, "the MPEG-2 video ends early". So does a header and coding extension with no slices before the next header (RVE).
- The sample's bytes end at the next header's prefix, so `skip_stuffing` (picture.rs:1259) or `code_at` (picture.rs:1370) sees the sample's end as the stream's.
- The stream did not end early. The defect is 6.3.1's missing extension or 6.2.3.7's missing slice.
- codecs.md:2608-2612 lists the names for user data, a slice, another extension and EOF. headers.rs:209 says "anything else", so it includes these cases, yet neither doc gives them a name and no test covers them.
- Scenario: a stream with one header-only picture mid-stream reports a truncation to the viewer, and someone debugging it looks for a short file.

**S2. Moving picture_structure refusals to decode leaves the picture header's refusals at open, so one corrupt picture refuses the stream or one sample depending on which field is corrupt.** session.rs:786 compared with :787.
- A reserved picture_structure, an f_code of 0 or a reserved f_code in the coding extension now refuses one sample (RVC, RVD).
- A reserved picture_coding_type, a picture_coding_type of 100, a full_pel_forward_vector of 1 or a forward_f_code other than 111 (picture.rs:1300-1325) still refuses the whole stream at `open`. So does the RVB truncation.
- The LLD's open list (codecs.md:2573-2580) does not name these either, so the documented open refusals and the actual ones differ.
- Scenario: one bit flip in a broadcast capture gives a stream that plays with one bad frame, or one that does not open at all, depending on whether the bit lands in the picture header or in the coding extension two bytes later.
- `plan` needs the coding type, so this is not free to fix. Either document it as the remaining whole-stream refusal and add it to codecs.md:2573, or plan an unreadable coding type as a non-reference sample that refuses at decode.

**S3. "A slice with no picture header before it" has no test and no LLD line.** headers.rs:424-429.
- The outcome is defensible (see the design points), but nothing pins it. Mutating it to accept, or to glue the slice anywhere, goes undetected.
- The test should assert `Err(Malformed { "MPEG-2 video", "a slice with no picture header before it" })` for two streams. One is `[sequence(), slice_unit(), picture(0, 0b11, &[])]`, a slice before any picture. The other is `[sequence(), picture(0, 0b11, &[]), sequence(), slice_unit(), picture(1, 0b11, &[])]`, a mid-stream picture header lost after a repeat sequence header, which shows that one lost header there refuses the stream.
- Both give that error today (RV3). codecs.md should say this is the one header loss that still refuses the stream, and why.

### Nit

**N1.** codecs.md:2659 is 119 columns ("field, run through the same five containers. The splitter's pairing, its refusals and its zero bytes have unit tests in"). This is the wrapping class of pass 3's N2.

**N2.** The stored structure error in session.rs:625 is not pinned. Mutant X6 replaces an `Err` structure with `Frame` and survives, because `decode_picture` re-parses the headers and refuses with the same reason. The stored error is observably different only when an MP4 sample holds a first field and then a header with no coding extension. There the mutant would say "a frame picture after a first field picture" instead of the 6.3.1 name. Either test that MP4 shape or note that the `Result` is kept for it.

**N3.** headers.rs:169-171: `awaits_second_field` treats a reserved picture_structure 00 as a field, so a following field of either parity with the same temporal_reference is glued into the 00 sample. RV5 with different temporal_references splits [1, 2], which is correct. With equal ones, the next pair's first field would join the refused sample and its second field would be left lone, so two samples are refused instead of one. This only happens in a stream that is already malformed.

No em-dash and no prose semicolon in the added lines.

## Mutations

The implementer's M1 to M11 list was not found in the worktree, the project's .claude or the shared scratchpad. The `f242s6-impl` folder holds only a replace helper and logs with no mutation names. So the "by name" re-run could not be done. X1 to X5, X8, X9 and X11 target the design points the brief names (the coding_due guard, `without_coding_extension`, the removal of `slices_seen`, the EOF path) and stand in for it. X6, X7 and X10 are my own. Each ran over the `mpeg2` lib tests, `mpeg2_session` and `mpeg2_refuse`, and was restored from a saved original. The restored files were compared byte for byte against the tree.

| # | Mutation | Result | Killed by |
|---|---|---|---|
| X1 | drop `coding_due` from the non-pending coding extension branch | Killed | headers.rs:800 only |
| X2 | `without_coding_extension` never takes `pending` | Killed | headers.rs:800, mpeg2_session.rs:1138 |
| X3 | skip the EOF `awaiting_coding` handling | Killed | both |
| X4 | close only a picture with a structure (the old slices-seen shape) | Killed | both |
| X5 | the header after a lone field gets structure `0b10` instead of none | Killed | headers.rs:800 only |
| X6 | session treats an `Err` structure as `Frame` | **Survived** | none (N2) |
| X7 | session `picture_structure(picture)?` back at open | Killed | mpeg2_session.rs:1138 |
| X8 | EOF closes only a picture with a structure | Killed | both |
| X9 | any extension, not only PICTURE_CODING, counts as the coding extension | Killed | headers.rs:800 only |
| X10 | pass 3's R10, the pair branch drops the second field's push | Killed | headers.rs:864 |
| X11 | `awaiting_coding` read and not cleared | Killed | headers.rs:800 only |

Scratch probes, which assert nothing and print the outcome, give the evidence above. RV1 and RV2 are truncations inside a unit. RV3 is a slice with no picture. RV4 is a header followed by a header. RV5 is reserved 00. RV6 is a late coding extension after a lone field. RV7 is a duplicate coding extension. RVA, RVB, RVC, RVD and RVE are the session cases.

## Counts

Defects 0, Smells 3, Nits 3.
