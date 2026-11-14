# F-274 design independent confirmation, Codex pass 2

Reviewed SHA-256: `1450a1a2917809e819403a30bc264a1d08b9e40da86f2432f82fe00fb0055eb2`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: revisions required. Counts: 1 defect, 0 smells, 1 nitpick.

D1 remains partially open. Round 3 S1 still says the only CPU departure is a SIGMOID source, and Deviations still says The floor's CPU path departs only for a SIGMOID source. Both then separately describe the second departure for a VOI LUT Sequence target. Qualify the exclusivity clause itself with targets without a VOI LUT Sequence, as already done correctly in other repaired passages. The Deviations sentence One departure from the cornerstone floor is stated plainly should also name multiple departures or the specific function-copy policy it counts. These are conflicting current contract claims, not an additional numerical issue.

N2 remains partially open. The round 3 inventory and the F-279 build-order paragraph still cite line 824 instead of a stable branch description. The explicit dropped-fn mutation list still omits AC7. AC17's numbered rejected implementation and the explicit top-level mutation still say the row fn is empty, rather than the scan's top-level windowFunction being empty. Distinguish the actual nonempty frame row from the wrong field the mutation reads.

Pass 1 D2 is closed: all broad never-read assertions now say never read by the CPU LUT build. Pass 1 D3 is closed: AC12 inventories the preserved-list empty-function fixture, the helper guard and the rejected LINEAR fallback. The guard-only mutation is now explicitly separate from the top-level function mutation, with the correct browser outcomes. Pass 1 N1 is closed: callback function retention is qualified to GPU.

Reviewed every original finding and adjacent CPU, Reset, VOI LUT, acceptance and mutation paragraphs against the pass 1 source reasoning. Existing source did not change. No product tests, browser runs or new measurements were performed. The numerical figures remain historical or static derivations. No patient data or F-273 plan was opened, and no plan or product files were edited. Exact remaining fixes are the two paragraphs above. No operator decision is needed.
