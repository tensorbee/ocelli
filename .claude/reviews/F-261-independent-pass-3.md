# F-261 review, pass 3

**Reviewed**: Reconciled source tree `8a926f879fd89e3afae4bab68b7a73d9074c12f4`
over canonical `49944eaa10097c994f55897b10cff6aa4c632ed8`, then the
documentation-only source tree `14a04f63e8c4fd891224a5f5c774b760e9a701e9`.
The original release timing operand was `a91dbdb67afc8c98b03214fab954ddbee628fa79`
at `d547a1eb`.
**Author / reviewers**: Codex implementation, mac259 for the documentation,
feature evidence and timing review, f264_review for the independent
coexistence and reconciliation review. Earlier review passed the acquired
plane, late CPU resize and Tier B Window scope documented in pass 2.
**Result**: 0 defects, 0 smells, 0 nitpicks after the documented follow-up.

## AC13 finding and clearing

1. AC13. Use lists slab, fusion, named-plane and cursor restrictions for
   Between slices but omits its same-cell exclusion with applied or
   pending segmentation. The separate segmentation guidance says to
   return to a drawn plane before applying an overlay and gives no
   acquired fractional exception. A visible between-slice plane still
   refuses Apply with `seg-mode`, and an applied or pending overlay
   prevents enabling Between. The three physical SEG replays confirm
   both directions. Add a reader-facing sentence in the Between-slices
   workflow that instructs clearing the overlay before enabling Between
   and returning to a drawn acquired image before applying an overlay.
   See `examples/folder-viewer/src/use.html:968` and `:1004`, and the
   actual caller decisions in `page.html:7155`, `:7184` and `:19684`.

The independent follow-up reviewed `ocelli-f261-doc-clarifications.patch`
SHA-256 `b08df03733185e568f92ff9115d662f2f1c9c5f7ea1034be7561eb023c7feb67`.
Use now directs clearing an applied overlay before enabling Between and
waiting for the acquired image after turning Between off before applying
an overlay. More names the overlay refusal on the fractional plane.
The plan's LLD section now names the actual spatial-plane and applied
facts subsection in `volumes.md` and the opt-in benchmark extension.
It retains the existing viewport and availability statements and the
unchanged cache rationale. Fresh separate-index replay and whitespace
check passed. The proposal changes only the plan, More and Use.
The active combined source was unchanged during this review.

## Source and function evidence

- AC1 to AC4. The prior provider and worker controls cover the two physical
  interpolations with non-unit spacing and positive metadata, absent
  upper neighbour, both legal endpoints and named invalid-index refusal.
  Read the mode-5 conversion and held acquired facts separately from the
  integer stack map. The named facts export emits five little-endian
  f64 values only for its current matching cell and residency. Existing
  plane and slab facts keep their independent wire lengths. The preview
  retains the provider and volume implementation objects from the
  physical coexistence release. The previous passes retain the original provider review.
- AC5 to AC9. The standing admitted synthetic browser witness uses scrambled
  display and physical positions, verifies named refusal for nonuniform
  positions, separates display interpolation from fractional movement,
  observes the coalesced half-step and tests a physical byte 191, a
  101.5 sample and the modality-rewrite control. The archived registered
  run's tree is `0e32e839`, direct exit 0. Only the pass 2 historical
  review object IDs differ on final standalone `a91dbdb6`. Prior positive
  A/B selector receipts are linked from the working progress record.
- AC10 and AC11. Pass 2 clears addressed GPU Window restoration and the
  transactional CPU resize, including actual refusal and successful
  retry. The final standalone browser log names exact resize, window,
  source generation and admitted remote probe cases. GPU and CPU
  providers report distinct successful physical paths. The newer
  c831 coexistence receipts directly pass SEG on A/B/C and fusion,
  independent Window and addressed fractional cursor on A/B. They
  demonstrate physical retained surfaces and accepted peers in that
  prior composition. Their recorded source is c831.
- F-251, F-254 and F-256 composition continuity. Renderer, volume provider,
  canvas and volume worker source comparison against c831 is exact.
  The conflict resolution keeps internal CodecPending 96 and assigns
  the existing named fractional resize refusal 99. Source reading
  confirms that the volume path checks owner before publication and
  existing acquired-state and fusion guard branches retain independent
  cells.
- F-259 and F-264 continuity. The new candidate's drawn page is reversible
  back to both input pages using separate Git indexes. Removing the
  F-261 change yields the original current JPEG XL retry state and
  segmentation editing owner. Removing the delivered changes yields the
  prior physically observed c831 page. The reverse checks compared exact blob IDs. The protected decoder, native
  export, segmentation source, oracle, release gates and delivered-only
  records retain their exact canonical blobs. F-264's editor still gates
  on local acquired non-MPR image and its acquired working SEG cannot
  become a fractional or remote overlay.

## Independent coexistence clearing

The independent reviewer reproduced the documentation-only tree using a
separate index and checked the final staged diff. The ordinary stack
position and fractional spatial index have separate owners. A matching
request seeds the fractional route, and the held fractional plane keeps
ownership until the ordinary acquired frame returns. The same-cell
segmentation refusal checks generation and residency. The neighboring
acquired cell can still request facts. New ownership replaces the old
pending job. Both fusion panes refresh admission when they relinquish
their owners.

The actual page VM loads the production F-264 editing and F-261
fractional helpers. The physical editor still requires a local acquired
image. The product README remains focused on use and the LLD rows retain
their existing F-259 and F-264 contributors.

## AC12 recorded timing

I verified both old and corrected archive digests, recomputed each
selected median from five 12-sample pages and checked the exact source,
release profile, host, tier, expected warm index, series, viewer, volume
worker, glue and module hashes. A and B each have seven direct zero exits.
C has the selected wrapper's six direct zero exits and recorded CPU
provider. The physical release is common to all three modes and all
selected results. Tier A's preflight burst and the separate B retry and
postflight activity remain in the original independent review. The final
B-clean bracket supports the same observed idle-host convention.
No timing threshold was added or applied.

| Selected receipt | Provider | Whole median ms | Half-step median ms | Accepted per mode |
| --- | --- | ---: | ---: | ---: |
| A, run-A.KzDFWE8W | WebGPU, Apple M4 Max Metal | 3.700 | 2.200 | 60 |
| B-clean, run-B.Sx2fLuuL | WebGL2, Apple M4 Max ANGLE Metal | 3.950 | 2.500 | 60 |
| C, run-C.BISe9q8B | CPU | 60.350 | 60.450 | 60 |

The original accepted-modes table selected 3.900 ms from the earlier
B-r2 run despite the independent review clearing B-clean. The reconciled
archive now explicitly selects B-clean and reports 3.950 and 2.500 ms.
The old receipt and its checksum are preserved. The final selection
check directly returned 0.

## Verification boundary

This review binds the source and earlier observations. The combined
release, browser and feature profile have their own execution receipts.
