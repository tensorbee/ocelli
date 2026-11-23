# F-250 design independent final confirmation, Codex pass 3

Reviewed SHA-256: `bc025692d8aef93304f9a3b3ff22b748f4e9b0ff94449a6a8b380ca24cfce931`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: revisions required. Counts: 3 defects, 0 smells, 1 nonblocking nitpick.

## Remaining blockers

D1, Approach step2 still says Sequence results are computed from typed items regardless of the row cap. The new concrete compare_rows contract correctly refuses incomplete row/depth/charset walks and aggregates SQ parents bottom-up using the same trimmed-text/private-key child policy. Replace the remaining Approach sentence with that actual algorithm. The new AC12 is a good discriminator, but the prescribed implementation body must agree with it.

D2, the shared-writer order paragraph still says F-202 can land in either position for AC9. This contradicts the new strict F-249 source and integration prerequisite and indirect F-202 order. Replace the final order sentence with F-202's remote provider before completed F-249 before F-250, or simply rely on the strict prerequisite without promising an independent placement. The actual declared-dependency section is otherwise repaired.

D3, the new full-value float policy conflicts with the frozen provider contract. F-250 now says clipped/bulk F32/F64 use to_bits, making equal NaN payloads equal and signed zeros different. F-249 contract4 still mandates dicom-object equality on the element value. Locked dicom-core0.10.0 src/value/primitive.rs:4209 to4234 implements F32/F64 PartialEq with vector equality: NaN is unequal and signed zeros equal. Either use that actual equality in F-250 and pin its explicit outcomes, or amend F-249's frozen contract to the chosen bitwise exception too. An explicit lead policy is permitted, but these two plans must prescribe the same result. Do not infer the bit policy from dicom-object's existing equality.

## Nonblocking cleanup

N1, the parsed-row merge now preserves original object paths and canonical private keys, but deterministic displayed path/order for a private key with differing raw addresses is still not explicit. Pick A's path when present and B's otherwise, retaining per-side raw paths for source lookup, or state the chosen equivalent rule. This is a small presentation choice, not a reason to invent another walker.

## Confirmed repairs

compare_rows now uses actual parsed objects and F-249 rows. It rejects incomplete walks, names CompareError and its400 mapping, obtains private names/creator disclosure from aligned MetadataRow, preserves original paths for clipped/bulk lookup and aggregates parent results under the row policy. New AC11 pins unheld, changed and both-side410 invalidation/retry. New AC12 pins incomplete refusal and padded/private sequence controls. The stale dataset_text invariant, MetadataValue production test target, old prior-table-on-refusal policy, unnamed preview visibility widenings, unsorted JSON example and incorrect direct private-route test calls are removed. CompareError and compare_json are re-exported. The declared dependency is strict F-249. Existing clipboard intent, explicit denial, real read-back and no-log requirements remain.

Read all revised concrete signatures, merge/coverage/equality rules, consumer and lifecycle clauses, AC1/10/11/12, Approach, dependencies, write set and tests against the pass1 findings. Rechecked actual PrimitiveValue equality in the locked registry source above. The current byte-padding fixtures remain even length. No product implementation, Rust test, browser clipboard probe, gate or benchmark was run. No patient data or restricted F-273 plan was opened. No plan/product edits, staging or commits were made. No operator decision is needed for these consistency repairs.
