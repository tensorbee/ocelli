# F-241 shared statistics provider, pass 1

Accepted bounded provider with zero defects, zero smells and two nonblocking
nitpicks. Fulltree18a320ccb6d6c4242fe694e031913f6915cae111 over e3dcf74c
changes only geom stats/tests and the prior polygon nit corrections.
Root passed all11 scoped checks with source/index stable, including existing
native measure, colour ROI and pre-window value/ROI integration controls:
`/private/tmp/S48-F241-root-query-statistics-18a320cc/results.json`.
Independent review: `/private/tmp/S48-F241-query-statistics-review.md`.

One two-pass implementation preserves ordered first-sample initialization,
population denominator, signed-zero extrema, finite/empty/count refusals and
existing square-root provider. Borrowed dense and borrowed f32/membership
iterators exercise literal RGB oracles without collecting channel vectors.
A count-minus-one denominator mutation fails numeric controls, then exact
restoration passes. Prior polygon lifetime/capacity nits are closed.

N1. Clone documentation must permit independent iterator cursors and scope
nonallocation to the intended borrowed representations. Generic owned Vec
inputs can clone their samples. The approved query must capture immutable
borrowed frame/mask data. N2. Correct row-major coordinate comments and keep
the mutation receipt precise: its RGB test fails first on R sd, not B, and a
reversed exact pair does not establish general floating-point order independence.
Carry these into the next bounded native query-engine grant.

This is not actual video readout, production bitset membership, Session/live
source identity or an exported query ABI. No query/module browser or combined
memory claim follows from borrowed statistics tests. No canonical product
integration, measurement, ledger, commit or push.
