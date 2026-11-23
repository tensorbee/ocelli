# F-242 slice 6, MPEG-2 session and access-unit splitter, independent review pass 3

## Tree

- Reviewed: staged tree e8cf276282928dd860a6a1dec16f87069c61cc3f, against pass 2's tree b87186f4.
- Scope: `crates/ocelli-codec` and `docs/lld/codecs.md`. scripts/, corpus/manifest.tsv, scripts/tests/ and docs/lld/build-targets.md are not part of this review.
- Every command ran on a private `git archive e8cf2762` copy with its own CARGO_TARGET_DIR. The worktree was not touched.

## Commands

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 532 passed, 0 failed (18 binaries summed) |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 | clean |

## Pass 2 findings

| Finding | Status | Evidence |
|---|---|---|
| Smell 1, a lost field refused the stream | Closed | headers.rs:283-321 closes the pending field on a frame picture, a same-parity field, or a field of another temporal_reference at low_delay 0. Tests at headers.rs:653 and :678, and mpeg2_session.rs `a_stream_that_lost_one_field_splits_round_it_in_every_container` over all five containers. R1, R2, R6 below are killed. |
| Smell 2, 6.3.1 refusals untested | Closed | headers.rs `a_picture_header_with_no_coding_extension_after_it_is_refused_by_name` covers user data, a slice, a non-coding extension and end of stream. R4 and R5 are killed. |
| Smell 3, low_delay 1 mispairing | Closed as documented, with one claim wrong (S3 below) | headers.rs:205-215, codecs.md:2619-2628. |
| Nit 1, stale docs at picture.rs:418 and session.rs:407 | Closed | Both now match the session's B-frame header_downloads path and the I or P state drop. |
| Nit 2, test name | Closed | `an_open_groups_matrix_carrying_b_frames_download_applies_from_its_headers`. |
| Nit 3, wrapping and truncation label | Label closed, wrapping partly | `extension_bits` names the extension (R8 killed). The test doc is rewrapped, but codecs.md:2598 is a new 101-column line (N2). |

## Implementer decision points

(a) Verified. The MP4 path (mp4.rs:696-703) keeps only `StreamInfo` from the splitter, so a first sample with two top fields opens. The picture layer then refuses the second field (picture.rs:952), and the test checks that `out` is kept. In a bare ES the two lone fields both carry temporal_reference 0, so they share order (0, 0) and table.rs:107 refuses with DuplicatePresentationTime. A real single lost field cannot reach that. The 6.3.9 simple specification increments temporal_reference by one per coded frame in display order, which makes it unique within a group. The splitter makes a lone field only when the next picture belongs to another coded frame, so the two samples always carry different orders. A group header between them bumps `group`. Lone fields at low_delay 1 differ too, by N + K + 1 with K >= 0. Realistic shapes that still refuse the whole stream:
  - A field-coded stream truncated after the second field's picture header and before its coding extension. See S1: the same truncation after a frame picture's header is tolerated.
  - A coding extension lost or cut short. That is not new in this round and is out of scope.
  - A lost group header, after which two groups' temporal_references share one `group` and hit DuplicatePresentationTime. That is also not new in this round.

(b) Verified with a qualification. A random access point is an I-frame after a group header or a sequence header (session.rs:52). The pair after the lone field is reached by decoding from frame 0 through the lone field. The lone field is an I or P reference, so its refusal drops the state, and the pair is refused by the same name. The test asserts both refusals keep `out`, and that the next closed group's I frame decodes to 70. The test's pair is I+I and would decode on its own, which is the accepted plan item 1 cost. **Every** sample up to the next random access point is refused this way, not only the pair, and two docs say otherwise (S4).

(c) Not verified as written. 6.3.5 (H.262 line 2775) does exclude B pictures at low_delay 1. So the mispairings are I+I, I+P, P+P and P+I, and 6.3.10 with 6.1.1.4.1 catches only P+I. But an I+P mispair is not "decoded as a woven frame". The P field is really the next frame's first field, and the picture layer treats it as a P second field after an I first field. 7.6.3.5 (H.262 line 5076) then forbids it four things: same-parity field prediction, dual prime, macroblocks with no motion and no intra, and skipped macroblocks. picture.rs:1682, :1842 and :2108 refuse each by name. An ordinary P first field uses all four, so an I+P mispair is usually refused (S3).

## New findings

### Smell

**S1. A truncated field-coded stream is refused whole, while the same truncation after a frame picture's header is dropped quietly. 6.3.1 is enforced on one path only.** headers.rs:259-265 and :414-418, compared with the non-pending path at :322-330.
- Scenario 1: `[sequence, field(top, tr 0), picture_header(0)]` ends at EOF and fails with "a picture header with no picture coding extension after it". `[sequence, frame(tr 0), picture_header(1)]` returns Ok with 1 access unit, and the header-only tail is dropped. A capture cut at the wrong 10 to 20 bytes of a field-coded stream therefore fails to open at all, which is the whole-stream refusal this round set out to remove.
- Scenario 2, the strictness gap: `[sequence, picture_header(0), user_data, coding_extension(frame), slice]` is accepted on the non-pending path. The same order after a lone field is refused. Both violate the 6.3.1 rule that "each picture_header() shall be followed immediately by a picture_coding_extension()".
- Both were confirmed with scratch tests in my copy. Pick one rule for both paths. Either refuse on both, or treat a pending header at EOF like a frame header at EOF: close the lone field and drop the tail.

**S2. No test covers "a completed pair takes no third field". Mutant R10 survives.** headers.rs:316-319, the `structures.push` in the pair branch.
- The mutation deletes the push. With it gone, the access unit still holds one structure after its second field, so `awaits_second_field` stays true.
- At low_delay 1, a top+bottom pair followed by a bottom-first frame then glues the bottom field into the finished pair as a third field. The field order changing at an edit or at a pulldown cadence break is one way to get there. The session then refuses that sample as "a picture after its sample's coded frame is complete", and the following field is left lone.
- A scratch test passes on the tree and fails under R10: `sequence_with(true), picture(0,01), picture(0,10), picture(1,10), picture(1,01)` must split as `[2, 2]`. Add it.

**S3. The LLD and the splitter doc misdescribe what an I+P mispairing at low_delay 1 does.** codecs.md:2626-2628 ("Every other mispairing decodes as a woven frame of two coded frames' fields") and headers.rs:212-215.
- I+P is subject to 7.6.3.5's four restrictions as described under (c). It decodes only when the P field happens to use opposite-parity prediction and intra macroblocks alone. Typically it is refused, a different outcome from the one documented.
- P+P does decode woven, but its same-parity reference is taken from `forward` (picture.rs:987-990). After a lost first field that is the field before the lost one, so the woven field is also predicted from a stale field.
- Say both, because D14 asks the docs to describe measured behaviour rather than assumed behaviour.

**S4. Two docs say a lost field costs one sample, but it costs every sample up to the next random access point.** headers.rs:196-198 ("only that sample is refused"), headers.rs:638 ("only that sample is lost"), and codecs.md:2593-2594 ("a lost field refuses one sample rather than the stream").
- The round's own test refuses sample 2 after the lone sample 1 (mpeg2_session.rs, the `for sample in [1, 2]` loop). Under session.rs:52's random access rule, every I or P frame decoded through a lone reference field fails until the next group or sequence header. So does every B frame that needs one of those frames.
- In a long-GOP broadcast stream that can be dozens of frames. The text should say the lone sample and every sample decoded through it up to the next random access point.

### Nit

**N1.** headers.rs:214 says 6.3.10's coding-type rule is one "the session applies to a pair". It is in the picture layer, picture.rs:957-967, and codecs.md:2625 says so correctly. The two docs disagree.

**N2.** codecs.md:2598 is 101 columns. The rewrap joined "differ, so no relation is checked." to the old "The refusal that named field pictures outside MP4 as unsupported" line. This is the wrapping class of pass 2's Nit 3.

No em-dash and no prose semicolon in the added lines.

## Mutations

The implementer's M1 to M5 list was not found in the worktree or the project's .claude, so I could not re-run them by name. R1 to R5 target the same new branches (same parity, other temporal_reference, the low_delay guard, the EOF pending check, the identifier check) and stand in for the re-run. R6 to R10 are my own, on the new close path and helpers. Each ran on the private copy and was restored from a saved original after the run.

| # | Mutation | Result | Killed by |
|---|---|---|---|
| R1 | drop `same_parity` from the close condition | Killed | `a_field_of_the_first_fields_parity_opens_the_next_access_unit` |
| R2 | drop `other_reference` | Killed | `a_field_of_another_temporal_reference_opens_the_next_access_unit_at_low_delay_0` |
| R3 | `other_reference` ignores low_delay | Killed | `a_low_delay_pair_may_carry_two_temporal_references` |
| R4 | drop the EOF `pending` refusal | Killed | `a_picture_header_with_no_coding_extension_after_it_is_refused_by_name` |
| R5 | drop the pending path's identifier check | Killed | same |
| R6 | lone field closed at the extension's prefix instead of `second.prefix` | Killed | `a_stream_that_lost_one_field_splits_round_it_in_every_container` (sample bytes) |
| R7 | new access unit's `anchor` not set | Killed | 3 headers tests |
| R8 | picture coding extension named "MPEG-2 extension" | Killed | `a_short_extension_is_named_by_its_own_extension` |
| R9 | the new picture after a lone field starts with no structure | Killed | 2 headers tests |
| R10 | the pair branch does not push the second field's structure | **Survived** | none (S2) |

## Counts

Defects 0, Smells 4, Nits 2.
