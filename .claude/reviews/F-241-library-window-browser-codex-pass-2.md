# F-241 first library window browser controls, pass 2

One defect, zero smells, one nitpick at fulltree
`adb16554653f0f87ae97b1dce470e231def4d3a9`.
Independent report: `/private/tmp/S48-F241-LW1-evidence-repair-review.md`.
Root again passed all55 controls with stable source and pinned artifacts,
preserving every name and its order. Results:
`/private/tmp/S48-F241-root-LW1-evidence-repair-adb16554/results.json`.

D1 to D3 close: every point read enforces its qualified hash and extent, the
fixed native colour context is asserted, and the actual planted pre-write
branch and call delta are observed. The wrong-hash negative fails only its
intended row, with54 other passing rows and exact restoration.

D4 remains narrowly open. lwRequireBatch compares each request's original
records with the public suffix and rejects missing or doubled delivery.
However, it checks identity uniqueness only within the current batch. An
older native batch replayed under a newer request passes if both the new
diagnostic batch and public suffix contain those same old records. Require
every current (name, viewport, seq) identity to be absent from the prior
history as well. Preserve the existing checks and use a bounded replay
negative to exercise this exact direction. No callback-count gate is added.

N1: the receipt says it records public callback batches. __lwBatches actually
records diagnostic notices and the public history is flattened. Describe
the actual original-batch versus public-record comparison precisely.

These are remaining evidence and receipt issues, not a demonstrated product
bug. No native, TS, artifact, tolerance or budget change is required. LW6 and
later controls remain next. No feature completion, canonical integration,
ledger, commit or push.
