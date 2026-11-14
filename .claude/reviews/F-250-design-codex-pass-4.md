# F-250 design independent final confirmation, Codex pass 4

Reviewed SHA-256: `6f8c988b645f73185c14664725fd40b90f02544c1ca3ecdbfdcdd7c0416bb268`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: ready. Counts: 0 defects, 0 smells, 0 nitpicks in this narrow confirmation.

All pass3 findings are closed. Approach2 now aggregates aligned descendant results bottom-up and refuses incomplete row/depth/charset walks before publication. It agrees with compare_rows and AC12. The shared-writer order now explicitly requires F-202, completed F-249 remote flow, then F-250. Full clipped/bulk comparison now follows F-249's actual dicom-object equality, with NaN unequal even to the same payload and signed zeros equal, matching the locked PrimitiveValue implementation checked in pass3. Ordinary rows retain their separate shown-text policy and no numeric tolerance is introduced.

The displayed private path is deterministic: A's raw path when present, otherwise B's. Both original paths are retained for value lookup and both swapped reservation orders are asserted. This closes the presentation nit without changing the canonical comparison identity.

Rechecked the final equality, private-key, incomplete-walk, parent, Approach, dependency and fixture clauses against the three pass3 defects and nitpick. No remaining blocker was found within this bounded confirmation. This is design readiness, not implementation acceptance. No product tests, browser clipboard runs, builds or gates were performed. No patient data or F-273 plan was opened. No plan/product edits, staging or commits were made. No operator decision remains.
