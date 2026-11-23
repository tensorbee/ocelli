# F-241 converted query design, pass 3

Approved component design. Zero defects, zero smells, zero nitpicks.
Reviewed proposal SHA256
`42353e22a8dad3a924a08572cec5c8fe14ac50d9ba183028650d3cdf9a93c7b9`.
Independent reports are
`/private/tmp/S48-F241-readout-design-review-3.md` and
`/private/tmp/S48-F241-readout-design-consumer-review-2.md`.
Only approval bookkeeping and current accepted-source references follow that
review in the plan. No query implementation is claimed or granted here.

The caller-scratch polygon path shares existing geometry math, validates
capacity before mutation and fallibly reserves at the query owner. The old
public entry preserves existing folder policy. Its192000-byte edge allocation
is dropped before the membership mask. Result storage is reserved first so
later allocation failures have a bounded refusal path. The audited remaining
geometry/statistics providers add no hidden heap allocation.

Both storage phases fit the existing proposed sublimit. Earlier native plus
named external payload is480848 bytes. Later nominal payload is987899.
Actual native capacities must fit920032 after reserving128544 associated
payload bytes. These are per native query transaction bounds, not a global
browser transport queue, allocator or combined high-water proof. Final memory
acceptance remains deferred under the unchanged target.

Prior u32-before-intent, native matrix/range-qualified white oracle, physical
association, immutable committed RGB, scalar-only readback, shared statistics
and take_bulk ownership requirements remain intact. Dense and filtered
iterators are two actual representations, not a speculative abstraction.

Implementation starts only on a complete reconciled accepted provider tree
under a bounded GLM grant. Real matched WASM/Chrome controls, semantic mutants,
resolved graph/cross-target compilation and release sizes remain required.
No canonical product integration, ledger, measurement, commit or push.
