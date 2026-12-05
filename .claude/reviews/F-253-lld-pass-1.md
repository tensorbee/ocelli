# F-253 LLD review, pass 1

**Reviewed** Draft patch 097ba6dd876fdb56d8cff7418f6f347673571d7c over the integrated S49 source.

**Author and reviewer** Codex coordinator and separate Codex reviewer f253_wasm_review.

**Result** 3 defects, 0 smells, 1 nitpick.

- D1. The exact axis branch uses spacing times the axis direction's length. The draft called it spacing alone.
- D2. A stale or refused timing sample, or a tier mismatch, invalidates the slab figure. The draft implied dropping a sample and publishing a figure over the survivors.
- D3. The unbound attachment load depends on pass order. The draft said every unbound target preserved its previous colour at a discarded pixel.
- N1. The existing ray section's stack-only wording needs to be scoped to the ray pass now that a slab can take a camera.
