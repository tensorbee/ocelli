# F-251 review, pass 1

**Reviewed**: Worker tree `024ed8169c3e08b6af2415df9b9b62cc805ce49a` and composed runtime `a63925287af0730c0c43c2d08eeafa3ba756966c`
**Author / reviewer**: Codex implementation and independent reviewer qual_review
**Result**: 3 defects, 0 smells, 0 nitpicks

- Selecting a remote segmentation SOP already used bounded Part 10
  staging, but the viewer offered no way to apply the object as an
  overlay.
- The native acquired route preserved the LABELMAP and FRACTIONAL
  dispositions. The MPR reader collapsed both into the general Part 10
  refusal.
- Use told readers that all segmentation overlays were unavailable on
  Tier C. Local compressed MPR setup also omitted the decode module.

The borrowed frame-span path preserved fragment order and the prior
accepted byte range. The composed native and compressed smoke checks
painted exact matching pixels on all three tiers. Additional physical
checks were requested for transverse RTSTRUCT, surface outlines and a
held overlay reply during a source switch.
