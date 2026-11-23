# F-271 design independent confirmation, Codex pass 2

Reviewed SHA-256: `31a04fcb2cf805800415292692253264174075742e4fa54790fa7c244a5ba7b7`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: approvable with one prose correction. Counts: 0 defects, 0 smells, 1 nitpick.

Pass 1 D1 is closed. The Rust doc comment now sends both parse and the featured method into private parse_with_matrix. It no longer requires a feature-off caller to invoke a compiled-out method. The feature-gated identity test and feature-off rustdoc absence observation remain explicit.

Pass 1 D2 is closed. The normal product graph now cites ocelli-cache to ocelli-pixel rather than the wasm dev-dependency. The instrument remains off by default and the example requires its feature.

Pass 1 D3 is closed. The proximity paragraph states 2.904 percent below the threshold for 4.8548e-5. Both the historical outcome introduction and OQ2 qualify keep by the selected 5e-5 convention. OQ2 now includes 25 discriminating, 21 voting, shipped 20, derived 1, ties 0, reported 4 per depth and the adopting threshold band. Independently recomputing `(5e-5 - 4.8548e-5) / 5e-5 * 100` gives 2.904 percent. The voting count 20 + 1 = 21 and total 21 + 4 = 25 remain consistent with pass 1's independent recount.

N1 remains: the shared-parser prose at 943 to 945 still calls the PCS matrix four by three, split across two lines. The concrete `[[f32; 3]; 3]` signature is correct. Change only that phrase to three by three. This is not a numerical or API policy change.

Read every original finding and adjacent decision, feature, API, acceptance and threshold clauses. No new material issue found in that bounded confirmation. No Rust instrument, Little CMS comparison, browser suite, wasm build or gate was run. Prior measurements and source observations retain their original scope. No patient data, Little CMS source or F-273 plan was opened. No product or plan files were edited, staged or committed. No new operator decision is needed.
