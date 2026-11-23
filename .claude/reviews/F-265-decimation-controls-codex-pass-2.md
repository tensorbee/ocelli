# F265 decimation controls independent review, pass 2

Reviewed `/private/tmp/F265-root-decimation-controls/diagnostic.test.ts`, SHA256 `8058c9b7790863fe1fbd0fd35c771b9af76d1ed092bed14b293f65e486df9c63`.

Verdict: **0 defects, 0 smaller issues, 0 nitpicks** for these five prepared controls.

S1 is closed. The threshold fixture now uses `[0,0,0,0]`, width two, with unchanged exact x gold `[0,0.5,1,1.5]`. The visible count is four, equal to twice width, so the contract requires full resolution. An erroneous `>=` decimation branch selects only the equal-extrema singleton at each column, giving indices zero and two, x zero and one. It therefore fails this assertion meaningfully. The other four test bodies and literal golds retain their prior semantics. No product implementation is approved by this test-only review.

Source-only review against `.claude/plans/F-265-design.md`, final Coordinator decimation boundary clarification. No test execution, product edits, browser, native work or acquisition. Recording-context controls prove selected command indices and path breaks only, not browser pixels or measured allocation. The scaffold records actual draw calls and literal golds do not call the extrema helper to derive their expectations.

Verified golds:
- 1000 samples across width 100 map index i to x=i/10. Column 3 selects extrema at indices 32 then 35, preserving temporal order. The unpanned total limit 200 and per-column limit two match the clarification.
- Sixteen samples across width two select indices 1, 3, 9, 10. Original NaNs at 2 and 7 require M, M, M, L. The final 9 to 10 segment stays joined.
- A visible interval [0.25,0.75) contains no sample centres, but neighbours at times zero and one map to x=-5 and 15. Both must remain for the crossing segment.
- Thirty samples across width three leave column one entirely NaN. Selected indices 2, 5, 22, 25 require M, L, M, L with no fabricated middle-column vertex.

The rounded inverse-x assertions identify selected integer sample indices. They do not independently prove exact sub-sample coordinate precision or y amplitude. No generic rounding tolerance or expected value is obtained from candidate output. These are bounded controls, not whole-feature acceptance.
