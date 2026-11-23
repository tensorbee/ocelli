# F242 normative groundwork independent review

Result:4D/3S/0N. Repair before implementation. Immutable final3c49b8c6768142a1b4b1ee4a17b81fd1981d7b4d over6838bdecffd024d24aaac91f2c857cc2fc3fcc74 changes only docs/lld/codecs.md,+203 lines. Blob8b854fbc9b51f1e4ae2a350db26f4ae48038c510. No tracked/index edits, product execution, encoding, native/browser/compiler work or delegated agents.

Primary sources checked directly: [ITU H.26202/2000](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-H.262-200002-S!!PDF-E&lang=e&type=items), [ITU H.222.008/2023](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-H.222.0-202308-S!!PDF-E&lang=e&type=items). Read official PDF text held in the documented opencode/f242 download directory. Official [H.262 edition record](https://www.itu.int/rec/T-REC-H.262-201202-I/en) confirms the in-force payment-only edition includes2013 amendment content. The older-edition limitation is honestly recorded and remains an AC14 obligation. No prohibited implementation source was opened.

## D1. Intra DC pipeline exception is false

Lines952-954 say DC bypasses saturation and mismatch. H.2627.4.5 has a common all64-coefficient saturation/parity loop after reconstruction. Only reconstruction bypasses weighting/quantiser scale. Include DC in the parity sum, with correction at[7][7]. Table7-4's encoded intra_dc_precision values are0..3, corresponding to8..11 bits, not field values8..11.

Repair wording and fixture rejection labels at991. A valid odd DC-only coefficient1 must leave[7][7]0. Excluding DC from the sum incorrectly toggles it to1. Existing DC100->800 is arithmetically correct but cannot discriminate saturation bypass because800 lies inside the clamp range.

## D2. Single-AC IDCT normalization and gold are wrong

The row at1021 omits C(0). For F(1,0)=8, AnnexA yields sqrt(2)*cos((2x+1)pi/16), not2*cos. Independent evaluation gives1.3870398453,1.1758756024,0.7856949584,0.2758993793 and symmetric negatives. Rounded row is[1,1,1,0,0,-1,-1,-1], not[2,2,1,0,0,-1,-2,-2]. This would reject a correct implementation.

The corrected F8 row also does not establish rejection of rounding each separable pass. Add a distinct valid coefficient3 case: final rounding gives[1,0,0,0,0,0,0,-1], while per-pass rounding loses its edge values. Retain once-after-both-passes policy.

## D3. PTS marker positions include a data bit

Line1084 lists zero-based MSB-first positions7,15,23,39. Table2-21 has only7,23,39. Position15 is payload value data, which happens to be1 for this PTS and masks the error. PTS0's valid five bytes21 00 01 00 01 have bit15=0. Correct the marker map, preserve the existing valid5400000 bytes, and add the zero example so an extra-marker check is rejected.

## D4. Combined SCR timebase is off by300 in prose

Lines1073-1075 correctly reconstruct base*300+extension but then describe it as27MHz units divided by300. That combined value counts system-clock ticks, nominally27MHz. The base alone is nominal90kHz. At1second, base90000/ext0 combines to27000000, not90000. State source system_clock_frequency, with27MHz labelled nominal. H.222.02.5.2 equations2-18..20 support this distinction.

## S1. Four-tap fixture does not reject the alleged competing route

Final1046 still compares against its alleged nested result18. The final four inputs are10,20,30,35. Define R as nearest rounding with halves away from zero, avoiding confusion between H.262's nearest // and Python's floor //. Actual nested rows give R((10+20)/2)=15 and R((30+35)/2)=33, then R((15+33)/2)=24, identical to direct R(95/4)=24. The alleged20 reuses10 and discards35. Retain gold24, but it does not discriminate nesting. Use[10,11,10,10]: direct R(41/4)=10, nested R((R(21/2)+R(20/2))/2)=R((11+10)/2)=11. Equivalently, using FLOOR divisions explicitly, ((10+11+1) DIV2 + (10+10+1) DIV2 +1) DIV2=11 versus (10+11+10+10+2) DIV4=10. Remove the unsupported claim that this proves an MPEG-1/MPEG-2 distinction. An unsigned four-tap(+2)>>2 rule is algebraically identical to nearest-quarter rounding, not distinguished by this row.

## S2. IDCT4096 vectors need a domain label

Line1022's pure mathematical DC4096 result255/-256 is correct, but4096 is outside the decoder coefficient range. Explicitly label these raw helper-only stress inputs, not post-reconstruction decoder blocks, or use2047->255.875->256->255 and-2048->-256 for decoder-domain saturation. Pure IDCT vectors also precede mismatch correction unless explicitly constructed otherwise. Preserve this separation when correcting D1.

## S3. Saturation row has wrong intermediate arithmetic and weak rejection labels

The QF26,W83,qs62 row says272858/32=8526. Actual53*83*62=272738, divided32 gives8523.0625, truncates8523. Negative counterpart truncates-8523. Final2047/-2048 saturation is correct and must remain. This saturated example cannot distinguish earlier rounding or clamping QF when QF26 is already in range. Correct intermediates and narrow its rejection claim rather than changing the final gold.

## Preserved evidence and limits

Independently decoded both supplied header byte strings arithmetically: pack has base90000,extension0,mux3750, all required markers and stuffing0. PES has length8, header length5 and PTS5400000. Their bytes and60-second interpretation are correct. Non-intra-1,W16,qs4=-6, intra-1,W19,qs2 truncates-2, mismatch10->11 and5->4, and nonlinear code26/qs72->108 check out. Explicit nondefault W entries are legitimate fixture inputs, but should not be mistaken for the displayed default matrix.

Only independent scalar/bit arithmetic was run, no video was encoded and no decoder tested. The temporary GLM log is not treated as a second authority, and final LLD still contains all issues above. Clause/edition checks, untouched valid rows and arithmetic findings are bounded preparation evidence, not decoder/AC14/feature completion.
