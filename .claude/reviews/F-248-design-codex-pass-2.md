# F-248 design independent confirmation, Codex pass 2

Reviewed SHA-256: `c90c4ee35ba60cc53e77844b4c5ac9f3100d9488466bbf33e7801b891908d353`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: approvable with prose corrections. Counts: 0 defects, 0 smells, 2 nitpicks.

Pass 1 D1 is closed. Approach and the exact lib.rs write-set entry now re-export HistogramRefusal, histogram_frame and histogram_region_frame. The descriptive two compositions means the two functions and does not exclude the refusal enum from that actual export list.

Pass 1 S1 is closed. New numbered AC21 starts with a real graph, moves to an undrawable fixture, asserts both canvases and caption clear, names the no-histogram sentence and absence of a request, then returns to a drawable frame and expects its graph. It names the browser histogram suite and the stale-graph wrong implementation. The fault state row already identifies the clear beside faultShown. Existing drawable at page.html:2947 checks info.monochrome or info.colour, and the showIndex refusal path at 3095 calls faultShown before returning. The intended route is reachable without a grey commit. Implementation must use an inspectable unsupported-colour fixture, not a malformed file dropped before this selection path.

N1 remains from pass 1. Two scrubber citations still say 1889 to 1892 instead of 1888 to 1891, and both checked_region TooLarge citations still say 636 to 641 rather than the full relevant 634 to 641 block. Prefer the stable function name or actual block.

N2, clarify the old route sentence at 917 that says no hook fires. It should say no grey draw hook fires, while the new faultShown clear hook does run. The new explicit state and AC are authoritative and substantively clear, so this is a wording correction rather than missing behavior.

Rechecked each original finding and adjacent route, API, state, export inventory and acceptance clauses. Current-pair versus drawn-key guards and the sixth constant boundary are unchanged by these repairs. No new numerical policy, dependency or material issue was found. No browser run, fixture test, gate or benchmark was run. Source observations and arithmetic from pass 1 retain their scope. No patient data or F-273 plan was opened. No product or plan files were edited, staged or committed. No operator decision is required.
