# F-279 cache fixture independent review, pass2

Verdict: 0 defects, 0 smells, 0 nitpicks. Both pass1 fixture-source smells are addressed. The fixture is suitable for the separately authorized constructor implementation assignment. This is not a compile, semantic test or F-279 acceptance verdict.

Reviewed immutable full tree `0fca70fb33852611e13d5cc45bf1d625c7941e4a` against `2bc92eed08076ca9f8423d1380c073f4e5237083`. The sole changed path is `crates/ocelli-cache/tests/shape.rs`. Complete delta inspected. Other fixture rows, literal arithmetic, API usage, check ordering and source-only limitations retain pass1's exact-source review.

The manual Debug formatter explicitly matches all FixtureError variants, reads the underlying PixelError/ShapeError payloads through their Debug implementations and preserves useful test-harness diagnostics. FrameAccepted remains distinguishable. There is no lint allow, discarded reason, wrapper error or changed constructor contract.

The ownership test now independently exercises every public rejection class with the same nonempty ten-byte payload and a separately recorded capacity16 allocation. Each row verifies the exact expected error plus returned pointer, capacity, length and all bytes. Length uses mono3x3 expecting9 bytes. Description uses odd-column YBR_FULL_4222x3 and therefore refuses before byte count. PlaneDimensions uses mono2x5 expecting exactly10 bytes with plane1x10. That final row has equal pixel products but distinct grids, so it cannot pass a check that compares area rather than rows/columns. It isolates plane mismatch without a preceding length refusal.

A clone-return limited to the description or plane branch can no longer escape the dedicated allocation identity check. The previous exact expected/actual and description-before-length-before-plane assertions remain unchanged elsewhere. No huge input allocation or unsafe pointer access is introduced. std::ptr::eq observes raw allocation identity without dereferencing a moved buffer.

No production ShapeError/ShapeRejection or fallible constructor exists at this stage. The new fixture still requires the approved API and public exports to land before meaningful compilation, clippy, semantic mutation or target execution. Rustfmt-only evidence is not promoted to RED/GREEN. AC5's caller migration, named oracle reasons and actual target checks remain separate work.

No Cargo, rustc build, browser, guard, security/CSP check, probe, performance, memory or encoding acquisition was executed here. Own work was immutable source/diff inspection. No tracked file, index, canonical record or artifact was edited. Final implementation must be independently reviewed and execute the approved desired-contract and restored mutation controls before component or feature acceptance.
