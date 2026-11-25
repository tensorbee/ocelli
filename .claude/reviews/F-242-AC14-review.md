# F-242 AC14 review, transcriptions against PS3.5, H.262 and H.222.0

Reviewer: independent standards reviewer, read-only, canonical checkout on `sprint/s49` at 72c290f5.
Date: 2026-11-24.
No decoder source was opened. dwv, Horos, Grok, libmpeg2 and ffmpeg were not opened. Only the standards below were read.

## Editions read

| Standard | Edition read | Status at ITU or NEMA | How obtained |
|----------|--------------|-----------------------|--------------|
| ITU-T H.262 (ISO/IEC 13818-2), third edition | Rec. ITU-T H.262 (2000)/Amd.4 (02/2012), "Prepublished version", which carries the full consolidated third edition text approved 29 February 2012 (its Summary lists the fourteen corrigenda and amendments it consolidates) | The in-force record is H.262 (02/2012) with Amd.1 (03/2013), and ITU marks that record payment-only. The Amd.4 prepublished PDF is still served free | `dologin_pub.asp?lang=e&id=T-REC-H.262-201202-T!Amd4!PDF-E&type=items`, read with pdftotext |
| ITU-T H.262, second edition | H.262 (02/2000) | Superseded, served free | `dologin_pub.asp?lang=e&id=T-REC-H.262-200002-S!!PDF-E&type=items` |
| ITU-T H.222.0 (ISO/IEC 13818-1) | H.222.0 v9 (08/2023) | Superseded by H.222.0 (04/2025), approved 2025-04-13, which ITU marks payment-only | `dologin_pub.asp?lang=e&id=T-REC-H.222.0-202308-S!!PDF-E&type=items` |
| DICOM PS3.5 | PS3.5 2026e | Current | `dicom.nema.org/medical/dicom/current/output/html/part05.html` |

Not obtained: H.262 Amd.1 (03/2013) and H.222.0 (04/2025), both payment-only. ISO/IEC 23002-1, which the 02/2012 H.262 Annex A now normatively references, is an ISO purchase and was not read. IEEE Std 1180-1990 was not read. DICOM PS3.6 was not read, and the four UIDs were confirmed against PS3.5 A.4.5 instead.

What the Amd.4 text is: its cover says Amendment 4, but its body is the whole Recommendation, clauses 1 to 8 and every annex, with the third edition Summary. Every H.262 verdict below is against that text, and was also diffed against 02/2000 for the clauses the code reads. Amd.1 (03/2013) is the one in-force component not read.

## Clause numbering, 02/2000 against 02/2012

Every H.262 clause and table number the plan, the LLD and the code cite exists in 02/2012 with the same title as in 02/2000. That covers 4.1, 5.2.1, 5.2.3, 6.1.1 to 6.1.3 with their subclauses, 6.2.1 to 6.2.6, 6.3.1 to 6.3.17.4, 7.2 to 7.6.8 with every subclause cited, 8.5, Annex A, Annex B, Tables 6-1, 6-2, 6-5, 6-7, 6-8, 6-9, 6-12, 6-13, 6-14, 6-17, 6-18, 6-19, 7-1 to 7-14, 8-1 to 8-5, 8-8, 8-11, B.1 to B.16, and Figures 6-13, 6-14, 7-2 and 7-3. The printed page numbers the code quotes are 02/2000 pages and do not hold in 02/2012.

Content differences between the two editions that touch what this decoder reads:

1. Annex A. 02/2000 has the saturated integer IDCT and requirements 1 to 5, requirement 2 being conformance to IEEE Std 1180-1990. 02/2012 keeps the real-number and integer-number IDCT definitions, drops the saturated form and requirements 1 to 5, and requires instead that the IDCT "conforms to all requirements specified in ISO/IEC 23002-1 and its Annexes A and B". See D1.
2. Table 8-3 names `0010` HighP, which 02/2000 reserved. Tables 8-8, 8-11 and 8-12 gain a HighP column. See S1.
3. Tables 6-7, 6-8 and 6-9 gain code points and revised informative names. Table 6-9 value 1 is now 0.2126, 0.7152, 0.0722 (02/2000 printed 0.2125, 0.7154, 0.0721), and value 8 is now YCgCo, which 02/2000 reserved. The Y, Cb, Cr formulae gain a clamp to 0 to 255. The 6.3.6 sentence that an absent sequence display extension leaves the matrix "implicitly defined by the application" is unchanged.
4. The picture header loop payload is now `content_description_data()`, 8 bits per round with every ninth bit 1, where 02/2000 had `extra_information_picture`. The bit layout is unchanged.
5. The 7.6.3.1 sentence that the [low:high] restriction does not apply to the scaled dual-prime vectors is present in both editions.

## Citations checked

Verdicts: confirmed, wrong number, wrong content, not checkable. "2012" is H.262 (02/2012), "2023" is H.222.0 (08/2023), "2026e" is PS3.5 2026e.

| File:line | Claim | Standard clause | Verdict |
|-----------|-------|-----------------|---------|
| .claude/plans/F-242-design.md:24 | PS3.5 2026d, 8.2.5 and 8.2.6 | PS3.5 2026e 8.2.5, 8.2.6 | confirmed for content, edition now 2026e (N6) |
| F-242-design.md:27-32 | MP@ML: YBR_PARTIAL_420 or MONOCHROME2, 8 bits, at most 720x480 at 30 or 720x576 at 25 | 2026e 8.2.5, Table 8.2.5-1, Table 8-1 | confirmed |
| F-242-design.md:33-44 | Fragment rule, container list, precedence sentence | 2026e 8.2.5 | confirmed |
| F-242-design.md:45-47 | MP@HL: Rows 720 or 1080, Columns 1280 or 1920, 25, 30, 50 or 60 | 2026e 8.2.6, Tables 8-2, 8-3 | confirmed, omits 1080 at 50 and 60 unsupported (N6) |
| F-242-design.md:54 | UIDs .4.100, .100.1, .101, .101.1 | 2026e A.4.5 | confirmed |
| F-242-design.md:62 | H.262 published without charge | ITU record of 02/2012 | wrong content (N5) |
| F-242-design.md:64 | clause 6 syntax and semantics | 2012 6.2, 6.3 | confirmed |
| F-242-design.md:65 | 7.2 and Annex B, Tables B-1 to B-15 | 2012 Annex B, B.1 to B.16 | wrong content (N4), already corrected in docs/lld/codecs.md:1217 |
| F-242-design.md:66 | 7.3 zigzag and alternate scans | 2012 7.3, Figures 7-2, 7-3 | confirmed |
| F-242-design.md:67 | 7.4, intra DC by intra_dc_precision, saturation -2048..2047, mismatch on coefficient 63 | 2012 7.4.1 to 7.4.5 | confirmed |
| F-242-design.md:68 | 7.5 and Annex A, IDCT definition and accuracy requirement | 2012 7.5, Annex A | wrong content for the accuracy requirement (D1) |
| F-242-design.md:69 | 7.6, frame, field, 16x8, dual prime, half-sample rounding, forming and combining | 2012 7.6.1 to 7.6.8 | confirmed |
| F-242-design.md:70 | clause 8, Main profile, Main and High levels | 2012 clause 8 | confirmed, 2012 adds HighP |
| F-242-design.md:72 | Annex A defines the ideal IDCT and requires an accuracy test | 2012 Annex A | partly confirmed, the test is now ISO/IEC 23002-1's (D1) |
| F-242-design.md:88 | PS3.5 8.2.8's precedence sentence | 2026e 8.2.5, 8.2.6 | wrong number (N1) |
| F-242-design.md:89 | rounded once and saturated as clause 7.5 says | 2000 Annex A, 2012 7.5 | wrong number (N2) |
| F-242-design.md:170 | AC4a, 7.6.3.6, 7.6.3.7, 7.6.2.1, 7.6.3.5 | 2012 same | confirmed |
| F-242-design.md:170 | dual prime in P-pictures only as 7.6.2 allows | 2012 7.6.1 | wrong number (N3) |
| F-242-design.md:194 | Field pictures f_code[s][1] 1 to 4, frame 1 to 5, Table 8-8 at Main, High-1440, High | 2012 Table 8-8 | confirmed |
| F-242-design.md:290 | 6.1.1.4.1 and 6.3.10 pairing, 7.6.3.5's four restrictions | 2012 6.1.1.4.1, 6.3.10, 7.6.3.5 | confirmed |
| F-242-design.md:294 | Table 8-11 Main profile bounds 352x288, 1440x1088, 720x576, 1920x1088 | 2012 Table 8-11 | confirmed |
| F-242-design.md:294 | 7.6.1 dual prime only in P with no B between | 2012 7.6.1 | confirmed |
| F-242-design.md:312-315 | 6.3.6, matrix implicitly defined by the application | 2012 6.3.6 | confirmed |
| F-242-design.md:461-465 | AC5 done, Annex A requirement 2, IEEE 1180 | 2012 Annex A | wrong content for the in-force edition (D1) |
| docs/lld/codecs.md:1201 | H.262 in force 02/2012 with Amd.1 (2013), payment-only | ITU record | confirmed |
| docs/lld/codecs.md:1202 | H.222.0 in force 04/25, payment-only | ITU record | confirmed |
| docs/lld/codecs.md:1206 | whether 02/2012 renumbers anything is open | 2012 | answered here, nothing cited is renumbered (S3) |
| docs/lld/codecs.md:1217 | Annex B carries B.1 to B.16 | 2012 Annex B | confirmed |
| docs/lld/codecs.md:1227 | 4.1 `/`, `//`, `DIV` | 2012 4.1 | confirmed |
| docs/lld/codecs.md:2336-2346 | Annex A four requirements including IEEE 1180 | 2000 Annex A, 2012 Annex A | confirmed for 2000, wrong content for 2012 (D1) |
| docs/lld/codecs.md:2367-2384 | IEEE 1180 ranges, generator and limits | IEEE Std 1180-1990 | not checkable, not obtained |
| docs/lld/codecs.md:2403-2416 | 7.6.4 half-sample `//`, 7.6.7.1 and 7.6.7.4 `(a + b) // 2`, 7.6.8 saturation | 2012 7.6.4, 7.6.7, 7.6.8 | confirmed |
| docs/lld/codecs.md:3206-3210 | 6.3.6 quotation | 2012 6.3.6 | confirmed |
| crates/ocelli-codec/src/video/mpeg2/quant.rs:20 | Table 7-4, 8, 4, 2, 1 | 2012 Table 7-4 | confirmed |
| quant.rs:35 | Table 7-6 linear 2 x code, non-linear column, code 0 forbidden | 2012 Table 7-6, all 31 rows | confirmed |
| quant.rs:57 | default intra matrix, non-intra all 16 | 2012 6.3.11, all 64 entries | confirmed |
| quant.rs:91 | 7.4.2.3 formula with k, `/` toward zero, 7.4.3 saturation | 2012 7.4.2.3, 7.4.3, 7.4.5 | confirmed |
| quant.rs:124 | mismatch on F[7][7], sum including DC, toggle LSB | 2012 7.4.4, 7.4.5 | confirmed |
| crates/ocelli-codec/src/video/mpeg2/idct.rs:1-12, 26 | Annex A real-number IDCT, round half away from zero | 2012 Annex A | confirmed for the definition |
| idct.rs:82 | Annex A saturate() to -256..255 | 2000 Annex A only | confirmed for 2000, absent from 2012, no output effect (D1 note) |
| crates/ocelli-codec/tests/mpeg2_idct.rs:180-253 | Annex A requirements 1, 3, 4 | 2000 Annex A only | confirmed for 2000, absent from 2012 (D1) |
| mpeg2_idct.rs:279-299 | requirement 2 incorporates IEEE 1180 | 2000 Annex A only | confirmed for 2000, wrong content for 2012 (D1) |
| crates/ocelli-codec/src/video/mpeg2/vlc.rs:169 | Table B.12, 12 rows | 2012 Table B.12 | confirmed, every row |
| vlc.rs:185 | Table B.13, 12 rows | 2012 Table B.13 | confirmed, every row |
| vlc.rs:217-238 | Table 7-2 reset 128, 256, 512, 1024, reset times | 2012 7.2.1, Table 7-2 | confirmed |
| vlc.rs:270-330 | dct_diff and half_range, QFS[0] range | 2012 7.2.1 | confirmed |
| vlc.rs:344-351 | B.14 EOB 10, B.15 EOB 0110, escape 0000 01 | 2012 Tables B.14, B.15 | confirmed |
| vlc.rs:363 | Table B.14, 110 rows plus EOB, escape, Notes 3 and 4 | 2012 Table B.14 | confirmed, every row compared by script |
| vlc.rs:480 | Table B.15, 111 rows plus EOB and escape | 2012 Table B.15 | confirmed, every row compared by script |
| vlc.rs:595-603 | Table 7-3 selection | 2012 Table 7-3 | confirmed |
| vlc.rs:683 | Figure 7-2 zigzag | 2012 Figure 7-2, all 64 | confirmed |
| vlc.rs:696 | Figure 7-3 alternate | 2012 Figure 7-3, all 64 | confirmed |
| vlc.rs:749 | Table B.16, 6-bit run, 12-bit two's complement, 0 forbidden, 1000 0000 0000 reserved | 2012 Table B.16 | confirmed |
| vlc.rs:846 | Table B.1, 33 increments and escape | 2012 Table B.1 | confirmed, every row |
| vlc.rs:944, 950, 969 | Tables B.2, B.3, B.4 | 2012 Tables B.2 to B.4 | confirmed, every row and flag |
| vlc.rs:1013 | Table B.9, 64 rows, cbp 0 note | 2012 Table B.9 | confirmed, every row |
| vlc.rs:1101 | Table B.10, -16 to 16 | 2012 Table B.10 | confirmed, every row |
| vlc.rs:1146 | Table B.11 | 2012 Table B.11 | confirmed |
| crates/ocelli-codec/src/video/mpeg2/picture.rs:324 | matrix download through scan[0] whatever alternate_scan, zero forbidden, intra first entry 8 | 2012 7.3.1, 6.3.11 | confirmed |
| picture.rs:691-707 | Table 8-8 vertical f_code bounds | 2012 Table 8-8 | confirmed for three levels, level-blind (S2) |
| picture.rs:1301 | picture header field widths, Table 6-12, full_pel and f_code 111 | 2012 6.2.3, 6.3.9, Table 6-12 | confirmed |
| picture.rs:1360 | extra_information_picture | 2012 6.2.3 content_description_data() | wrong name, same bits (N9) |
| picture.rs:1397 | picture coding extension 34 bits plus 20 composite bits, f_code 0 forbidden, 10 to 14 reserved | 2012 6.2.3.1, 6.3.10 | confirmed |
| picture.rs:1605-1640 | slice header, quantiser_scale_code, slice extension | 2012 6.2.4, 6.3.16 | confirmed |
| picture.rs:1839-1870 | Tables 6-17 and 6-18 codes | 2012 Tables 6-17, 6-18 | confirmed |
| picture.rs:1899-1905 | dct_type condition, Table 6-19 | 2012 6.2.5.1, Table 6-19 | confirmed |
| picture.rs:1930-1950 | 7.6.3.4 predictor resets, 7.6.3.5 P zero vector | 2012 7.6.3.4, 7.6.3.5 | confirmed |
| picture.rs:1978-1988 | Table B.9 note, pattern_code from cbp | 2012 Table B.9, 6.3.17.4 | confirmed |
| crates/ocelli-codec/src/video/mpeg2/motion.rs:269 | 7.6.4 int_vec DIV 2, half_flag, `//` 2 and 4 | 2012 7.6.4 | confirmed |
| motion.rs:410 | 7.6.3.1 r_size, f, low, high, range, delta, wrap, field-in-frame DIV 2 | 2012 7.6.3.1 | confirmed |
| motion.rs:518 | Table 7-11 m | 2012 Table 7-11 | confirmed |
| motion.rs:542 | Table 7-12 e | 2012 Table 7-12 | confirmed |
| motion.rs:571 | 7.6.3.6 derived vectors with `//` | 2012 7.6.3.6 | confirmed |
| motion.rs:657 | 7.6.3.7 chroma `/` toward zero | 2012 7.6.3.7 | confirmed |
| motion.rs:679 | 7.6.7.1 to 7.6.7.4 `(a + b) // 2` | 2012 7.6.7 | confirmed |
| motion.rs:703-707 | 7.6.8 add and saturate 0..255 | 2012 7.6.8 | confirmed, comment wording (N7) |
| crates/ocelli-codec/src/video/mpeg2/headers.rs:15-28 | Table 6-1 start codes, Table 6-2 identifiers | 2012 Tables 6-1, 6-2 | confirmed |
| headers.rs:81-90 | 6.3.3 mb_width, mb_height | 2012 6.3.3 | confirmed |
| headers.rs:101-103 | Table 6-9 Y = 219 E'Y + 16 studio range | 2012 Table 6-9 | confirmed |
| headers.rs:144-165 | 6.2.2.3, 6.2.2.4 field widths | 2012 6.2.2.3, 6.2.2.4 | confirmed |
| crates/ocelli-codec/src/video/mpeg2/colour.rs:42 | Table 6-9, 5 and 6 one matrix, 2 unspecified | 2012 Table 6-9 | confirmed |
| crates/ocelli-codec/src/video/mpeg2/session.rs:1186-1196 | Table 8-1 bits, Table 8-2 Main 100, Table 8-4 escaped | 2012 Tables 8-1, 8-2, 8-4 | confirmed |
| session.rs:1198-1231 | Table 8-3 0000 to 0011 have no name | 2012 Table 8-3 names 0010 HighP | wrong content (S1) |
| session.rs:1204-1224 | Table 8-11 bounds per level | 2012 Table 8-11 | confirmed |
| session.rs:1233-1246 | Table 6-5 chroma_format | 2012 Table 6-5 | confirmed |
| crates/ocelli-codec/src/video/ps.rs:116 | Table 2-39 pack header, all 80 bits, mux rate 0 forbidden, stuffing 0xFF, at most 7 | 2023 2.5.3.3, 2.5.3.4, Table 2-39 | confirmed |
| ps.rs:76-86 | 2.5.3.5, 2.5.3.6 system header skipped by header_length | 2023 2.5.3.5, Table 2-40 | confirmed |
| ps.rs:205-208 | 0xB9 end, 0xBA pack, 0xBB system header | 2023 2.5.3.2, 2.5.3.4, 2.5.3.6 | confirmed |
| ps.rs:52, pes.rs:190 | PS3.5 A.4's pad byte is one trailing zero | 2026e A.4 | wrong content (N8) |
| crates/ocelli-codec/src/video/pes.rs:23 | Table 2-21 no-header streams BC, BE, BF, F0, F1, FF, F2, F8 | 2023 Tables 2-21, 2-22 | confirmed |
| pes.rs:26-33 | video E0 to EF, audio C0 to DF | 2023 Table 2-22 | confirmed |
| pes.rs:68 | PES_packet_length 0 only for TS video, '10', scrambling, PTS_DTS_flags 01 forbidden | 2023 Table 2-21, 2.4.3.7 | confirmed |
| pes.rs:163 | PTS 33 bits in 3, 15, 15 with markers | 2023 Table 2-21 | confirmed |
| crates/ocelli-codec/src/video/ts.rs:20-39 | sync 0x47, PAT PID 0, table_id 0 and 2, section_length at most 1021, equation 2-11 mod 2^33, stream_type 0x02, 0x1B, 0x24 | 2023 Tables 2-3, 2-31, 2-34, 2.4.4.6, 2.4.4.10, eq. 2-11 | confirmed |
| crates/ocelli-codec/tests/mpeg2_quant.rs (all fixtures) | hand values for 7.4 | 2012 7.4 | confirmed, every worked value recomputed |
| crates/ocelli-codec/tests/mpeg2_motion.rs:378, 439 | four-tap `//` 4 values | 2012 7.6.4 | confirmed |

## Findings

### Defect

**D1. AC5 is closed against an Annex A the in-force edition withdrew.** `.claude/plans/F-242-design.md:461-465` records AC5 done because "Annex A requirement 2" and IEEE 1180's statistics pass. `docs/lld/codecs.md:2336-2346` and `:2367-2384`, `crates/ocelli-codec/tests/mpeg2_idct.rs:180-299` and `crates/ocelli-codec/src/video/mpeg2/idct.rs:1-12` describe Annex A as requirements 1 to 5 with IEEE Std 1180-1990 incorporated by requirement 2. That is the text of H.262 (02/2000). H.262 (02/2012) Annex A has no numbered requirements, no saturated integer IDCT and no IEEE 1180 reference, and requires conformance "to all requirements specified in ISO/IEC 23002-1 and its Annexes A and B". AC5 asks that the IDCT pass "the accuracy test Annex A specifies, over the input ranges and block count it specifies", so against the in-force edition AC5 is unproven, and the plan's "done" is a normative claim the in-force text does not support. Decoded output is not affected. The `f64` IDCT computes the definition both editions share, and the `[-256, 255]` saturation that 02/2012 dropped cannot change a pixel, because 7.6.8 clamps `p + f` to 0..255 with `p` in 0..255, so any `f` above 255 or below -256 lands on the same bound either way. The fix is to obtain ISO/IEC 23002-1, transcribe its Annex A and B requirements and run them in `mpeg2_idct.rs`. Until then, record AC5 as met against 02/2000 only and keep it open against the in-force edition.

### Smells

**S1. Table 8-3's reserved range is described from the superseded edition.** `crates/ocelli-codec/src/video/mpeg2/session.rs:1198-1203` says "Table 8-3 gives 0000 to 0011 no name". 02/2012 Table 8-3 names `0010` HighP. The refusal for 0000 to 0011, "an MPEG-2 level identification above High", is still right for HighP and is an inference for 0000, 0001 and 0011, which stay reserved. Behaviour is correct and the comment is not.

**S2. The Table 8-8 f_code check ignores the level.** `crates/ocelli-codec/src/video/mpeg2/picture.rs:691-707` applies the Main, High-1440 and High vertical bounds to every stream and keeps horizontal f_codes at 1 to 9, "the looser of the two levels this decoder's size cap admits". Since the slice 6 amendment, `F-242-design.md:294`, the session admits four levels. Table 8-8 gives Low level a horizontal 1 to 7, a frame vertical 1 to 4 and a field vertical 1 to 3, and Main level a horizontal 1 to 8. Those streams are out of conformance and are decoded instead of refused by name. A conforming stream decodes identically, so no pixel changes. The comment is stale and the refusal set is narrower than the clause.

**S3. The edition reconciliation is recorded as open when it can now be closed.** `docs/lld/codecs.md:1206` and `:3334-3337` say the 02/2012 reconciliation "remains open" because that PDF is unreachable. The Amd.4 (02/2012) prepublished PDF is served free and carries the consolidated text, and this review finds no cited clause, table or figure renumbered. The differences that matter are the five listed above under "Clause numbering". Every module header and the LLD still cite 02/2000 with its printed pages. The LLD's editions table should name the Amd.4 prepublished text, record the five differences and keep Amd.1 (03/2013) as the one in-force component unread.

### Nitpicks

**N1.** `F-242-design.md:88` cites "PS3.5 8.2.8's precedence sentence". 8.2.8 is H.264 High Profile Level 4.2. The MPEG-2 precedence sentence is in 8.2.5 and repeated in 8.2.6.

**N2.** `F-242-design.md:89` says the IDCT result is "saturated as clause 7.5 says". 7.5 says nothing of saturation in either edition. The saturate() function is 02/2000 Annex A's and 02/2012 has none.

**N3.** `F-242-design.md:170` (AC4a) says dual prime is used "in P-pictures only as 7.6.2 allows". The rule is 7.6.1's. The code cites 7.6.1 correctly at `picture.rs:1873-1876`.

**N4.** `F-242-design.md:65` and `:167` write "Tables B-1 to B-15" and "B-14 and B-15". Annex B has B.1 to B.16 in dot notation. The LLD already records the correction at `docs/lld/codecs.md:1217` and the plan text was left as it was.

**N5.** `F-242-design.md:62` says H.262 "is published by ITU-T without charge". The in-force 02/2012 record is payment-only. Only superseded editions and the Amd.4 prepublished text are free.

**N6.** `F-242-design.md:24` names PS3.5 2026d. The current edition is 2026e, whose 8.2.5 and 8.2.6 carry the transcribed text unchanged in substance. The 8.2.6 summary at `:45-47` omits that 1080 by 1920 at 50 and 60 progressive is not supported, that Frame Time Vector is an alternative to Frame Time, and that aspect_ratio_information shall be 0011.

**N7.** `crates/ocelli-codec/src/video/mpeg2/motion.rs:703-706` says 7.6.8's saturation "removes a negative prediction in an intra macroblock". 7.6 says an intra macroblock forms no prediction, `p` is zero, and the saturation removes out-of-range values of `f`.

**N8.** `crates/ocelli-codec/src/video/ps.rs:52`, `pes.rs:190`, `ts.rs:255` and `mp4.rs:55` call one trailing zero byte "PS3.5 A.4's pad byte". A.4 requires even-length items and lets the last fragment be padded. It does not give the pad value for an MPEG-2 stream. The behaviour is a reasonable reading, and the attribution overstates the clause.

**N9.** `crates/ocelli-codec/src/video/mpeg2/picture.rs:1360` names the 8-bit loop payload `extra_information_picture`. 02/2012 6.2.3 names it `content_description_data()`. The bits read are the same.

## Scope notes

- PS3.3 C.7.6.3.1.2 and PS3.6 Table A-1 are F-241's transcriptions and were not re-read. The four MPEG-2 UIDs were confirmed against PS3.5 A.4.5.
- IEEE Std 1180-1990 and ISO/IEC 23002-1 were not obtained, so the generator, ranges and limits at `docs/lld/codecs.md:2367-2384` are not checkable here.
- Every VLC table was compared row by row, B.14 and B.15 by a script that parsed the 02/2012 text and the `const` arrays, the others by reading. Both scans, Table 7-6, Table 7-4, Table 7-2, both default matrices, Tables 7-11 and 7-12, Tables 6-17 and 6-18, the picture header and picture coding extension field widths, and the PES and pack header field widths were checked in full.

F-242 AC14: 1 defects, 3 smells, 9 nitpicks.
