# F265 decimation controls independent review, pass 1

Reviewed original root-authored `/private/tmp/F265-root-decimation-controls/diagnostic.test.ts`, SHA256 `566056570e4bc706b7aaa8c5c0afd105e61ed2c27dd33413c6fe2c9f4da17f63`.

Verdict: **0 defects, 1 smaller issue, 0 nitpicks**.

S1, threshold control: the original `[0,1,2,3]`, width two, expects x coordinates `[0,0.5,1,1.5]`. An incorrect implementation that decimates at equality also selects all four vertices because each column contains two distinct extrema. This test cannot discriminate the forbidden equality-decimation path. Replace only the values with `[0,0,0,0]`, retaining the exact x gold. Equal extrema then collapse to one vertex per column under the incorrect branch, while the required full-resolution branch retains four.

Source-only review against `.claude/plans/F-265-design.md`, final Coordinator decimation boundary clarification. No test execution, product edits, browser, native work or acquisition. Recording-context controls prove selected command indices and path breaks only, not browser pixels or measured allocation. The scaffold records actual draw calls and literal golds do not call the extrema helper to derive their expectations.

Verified golds:
- 1000 samples across width 100 map index i to x=i/10. Column 3 selects extrema at indices 32 then 35, preserving temporal order. The unpanned total limit 200 and per-column limit two match the clarification.
- Sixteen samples across width two select indices 1, 3, 9, 10. Original NaNs at 2 and 7 require M, M, M, L. The final 9 to 10 segment stays joined.
- A visible interval [0.25,0.75) contains no sample centres, but neighbours at times zero and one map to x=-5 and 15. Both must remain for the crossing segment.
- Thirty samples across width three leave column one entirely NaN. Selected indices 2, 5, 22, 25 require M, L, M, L with no fabricated middle-column vertex.

The rounded inverse-x assertions identify selected integer sample indices. They do not independently prove exact sub-sample coordinate precision or y amplitude. No generic rounding tolerance or expected value is obtained from candidate output. These are bounded controls, not whole-feature acceptance.
